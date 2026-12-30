//! Code by its shape: the project's files, where names are defined (by each
//! language's definition patterns, Python's by indentation so a method knows
//! its class), whole-word mentions, and the repo map — what an agent reads
//! first to know a project. The fallback when no language server is there,
//! and always honest that it is one.

use chuck_win::names::Real;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// Files bigger than this aren't source anyone reads.
pub const MAX_FILE_BYTES: u64 = 16 << 20;
const SKIP_EXT: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "ico", "svg", "pdf", "zip", "gz", "xz", "zst", "tar",
    "so", "o", "a", "bin", "pyc", "lock", "woff", "woff2", "ttf", "otf", "mp3", "mp4", "wav", "ogg", "onnx", "wasm",
    "db", "sqlite", "jar", "class", "exe", "dll"];

/// A definition found in the code.
#[derive(Clone, Debug, PartialEq)]
pub struct Def {
    pub path: String,
    /// 1-based.
    pub line: usize,
    /// UTF-16 column where the declaration (or its name) starts.
    pub col: usize,
    pub kind: String,
    pub container: String,
    pub text: String,
}

/// A use of a name.
#[derive(Clone, Debug, PartialEq)]
pub struct Ref {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// Files worth knowing about, relative to `root`: git's view when it's a
/// repository (so .gitignore counts), else a walk that skips build, vendor
/// and hidden folders. Regular files only.
pub fn project_files(root: &Path, limit: usize) -> Vec<String> {
    if root.join(".git").exists() {
        // core.fsmonitor would run a program the repository names: off
        let out = Command::new("git").args(["-c", "core.fsmonitor=false", "-C"]).arg(root)
            .args(["ls-files", "-co", "--exclude-standard", "-z"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
        if let Some(o) = out.ok().filter(|o| o.status.success()) {
            return String::from_utf8_lossy(&o.stdout).split('\0').filter(|f| !f.is_empty())
                .filter(|f| root.join(f).symlink_metadata().is_ok_and(|m| m.is_file()))
                .take(limit).map(String::from).collect();
        }
    }
    let mut out = Vec::new();
    let walk = walkdir::WalkDir::new(root).follow_links(false).sort_by_file_name().into_iter()
        .filter_entry(|e| e.depth() == 0 || !(e.file_name().to_string_lossy().starts_with('.')
            || e.file_type().is_dir() && chuck_tools::snapshot::SKIP.contains(&e.file_name().to_string_lossy().as_ref())));
    for e in walk.flatten() {
        if e.file_type().is_file() {
            if let Ok(rel) = e.path().strip_prefix(root) {
                out.push(rel.to_string_lossy().into_owned());
                if out.len() >= limit {
                    break;
                }
            }
        }
    }
    out
}

/// A source file's text, or None (too big, binary).
pub fn source(root: &Path, rel: &str) -> Option<String> {
    let p = root.join(rel);
    let ext = Path::new(rel).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if SKIP_EXT.contains(&ext.as_str()) || p.metadata().ok()?.len() > MAX_FILE_BYTES {
        return None;
    }
    chuck_tools::letters::read_text(&p).ok().map(|t| t.0)
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("valid regex")
}

/// The definition pattern for a file's extension (Python is handled apart).
fn pattern(ext: &str) -> Option<&'static Regex> {
    static P: OnceLock<Vec<(&'static [&'static str], Regex)>> = OnceLock::new();
    let ps = P.get_or_init(|| vec![
        (&["js", "mjs", "cjs", "jsx", "ts", "tsx"][..], re(r"^\s*(?:export\s+)?(?:default\s+)?(?:async\s+)?(?:function\*?\s+(\w+)|class\s+(\w+)|(?:const|let)\s+(\w+)\s*=\s*(?:async\s*)?(?:\([^)]*\)|\w+)\s*=>|interface\s+(\w+)|type\s+(\w+)\s*=)")),
        (&["go"][..], re(r"^(?:func\s+(?:\([^)]*\)\s*)?(\w+)|type\s+(\w+))")),
        (&["rs"][..], re(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:(?:async|const|unsafe|extern\s+\S+)\s+)*(?:fn|struct|enum|trait|mod|type|union)\s+(\w+)")),
        (&["sh", "bash"][..], re(r"^\s*(?:function\s+)?([A-Za-z_][\w-]*)\s*\(\)\s*\{?")),
        (&["c", "h", "cpp", "hpp", "cc", "cxx"][..], re(r"^(?:[\w:<>*&\s]+?\s)?\**(\w+)\s*\([^;]*\)\s*\{?\s*$|^(?:struct|class|enum)\s+(\w+)")),
        (&["java", "kt", "cs", "swift"][..], re(r"^\s*(?:(?:public|private|protected|internal|open|data|abstract|final|static|sealed)\s+)*(?:class|interface|enum|object|struct|fun|func)\s+(\w+)")),
        (&["rb"][..], re(r"^\s*(?:def|class|module)\s+([\w.?!]+)")),
        (&["php"][..], re(r"^\s*(?:abstract\s+|final\s+)?(?:function|class|interface|trait)\s+(\w+)")),
        (&["lua"][..], re(r"^\s*(?:local\s+)?function\s+([\w.:]+)")),
    ]);
    ps.iter().find(|(exts, _)| exts.contains(&ext)).map(|(_, r)| r)
}

const NOT_NAMES: &[&str] = &["if", "for", "while", "switch", "return", "catch", "sizeof"];

/// (name, line, col, kind, container) for each definition in one file.
pub fn defs_in(rel: &str, text: &str) -> Vec<(String, usize, usize, &'static str, String)> {
    let ext = Path::new(rel).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "py" || ext == "pyi" {
        return py_defs(text);
    }
    let Some(rx) = pattern(&ext) else { return Vec::new() };
    let mut out = Vec::new();
    for (i, ln) in text.lines().enumerate() {
        if let Some(c) = rx.captures(ln) {
            if let Some(m) = c.iter().skip(1).flatten().next() {
                if !NOT_NAMES.contains(&m.as_str()) {
                    out.push((m.as_str().to_string(), i + 1, utf16(&ln[..m.start()]), "definition", String::new()));
                }
            }
        }
    }
    out
}

/// Python by indentation: functions, classes (with their methods' class as
/// container) and module-level assignments.
fn py_defs(text: &str) -> Vec<(String, usize, usize, &'static str, String)> {
    static D: OnceLock<Regex> = OnceLock::new();
    static A: OnceLock<Regex> = OnceLock::new();
    let d = D.get_or_init(|| re(r"^([ \t]*)(?:async\s+)?(def|class)\s+([A-Za-z_]\w*)"));
    let a = A.get_or_init(|| re(r"^([A-Za-z_]\w*)\s*(?::[^=]*)?=[^=]"));
    let mut out = Vec::new();
    // what we are inside: (indent, Some(class) | None for a function)
    let mut stack: Vec<(usize, Option<String>)> = Vec::new();
    let mut in_string: Option<&str> = None;
    for (i, ln) in text.lines().enumerate() {
        // skip the inside of triple-quoted strings (docstrings full of "def")
        if let Some(q) = in_string {
            if ln.contains(q) {
                in_string = None;
            }
            continue;
        }
        let t = ln.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = ln.len() - t.len();
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        for q in ["\"\"\"", "'''"] {
            if t.matches(q).count() % 2 == 1 {
                in_string = Some(q);
            }
        }
        if let Some(c) = d.captures(ln) {
            let name = c[3].to_string();
            // directly in a class body: a method of it; in a function: a plain function
            let container = stack.last().and_then(|(_, c)| c.clone()).unwrap_or_default();
            let kind = if &c[2] == "class" { "class" } else if container.is_empty() { "function" } else { "method" };
            out.push((name.clone(), i + 1, utf16(&c[1]), kind, container));
            stack.push((indent, (&c[2] == "class").then_some(name)));
        } else if indent == 0 {
            if let Some(c) = a.captures(ln) {
                out.push((c[1].to_string(), i + 1, 0, "variable", String::new()));
            }
        }
    }
    out
}

/// Length in UTF-16 code units (what LSP columns count).
pub fn utf16(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// "Store.save" -> (Some("Store"), "save"); "save" -> (None, "save").
pub fn split(name: &str) -> (Option<&str>, &str) {
    let n = name.trim();
    match n.trim_matches('.').rsplit_once('.') {
        Some((cont, leaf)) if !n.starts_with('.') => (Some(cont.rsplit('.').next().unwrap_or(cont)), leaf),
        _ => (None, n),
    }
}

pub fn valid_name(s: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| re(r"^[A-Za-z_$][\w$]*$")).is_match(s)
}

/// The text of line `n` (1-based) of a file.
pub fn line_of(root: &Path, rel: &str, n: usize) -> String {
    chuck_tools::letters::read_text(&root.join(rel)).ok().map(|t| t.0)
        .and_then(|t| t.lines().nth(n.saturating_sub(1)).map(|l| l.trim_end().to_string())).unwrap_or_default()
}

/// Definitions of `name` by syntax.
pub fn defs(root: &Path, name: &str) -> Vec<Def> {
    let (cont, leaf) = split(name);
    let mut out = Vec::new();
    for rel in project_files(root, 5000) {
        let Some(text) = source(root, &rel) else { continue };
        if !text.contains(leaf) {
            continue;
        }
        for (n, line, col, kind, container) in defs_in(&rel, &text) {
            if n == leaf && cont.is_none_or(|c| c == container) {
                let t = text.lines().nth(line - 1).unwrap_or("").trim().to_string();
                out.push(Def { path: rel.clone(), line, col, kind: kind.into(), container, text: t });
            }
        }
    }
    out
}

fn word(name: &str) -> Regex {
    re(&format!(r"(?:^|[^\w$]){}(?:[^\w$]|$)", regex::escape(name)))
}

/// Files that mention `word` as a whole word (optionally only these extensions).
pub fn mentions(root: &Path, w: &str, exts: Option<&[&str]>) -> Vec<String> {
    let rx = word(w);
    project_files(root, 5000).into_iter().filter(|rel| {
        exts.is_none_or(|e| Path::new(rel).extension().is_some_and(|x| e.contains(&x.to_string_lossy().to_lowercase().as_str())))
    }).filter(|rel| source(root, rel).is_some_and(|t| rx.is_match(&t))).collect()
}

/// Whole-word uses of `w`, definitions left out.
pub fn text_refs(root: &Path, w: &str, defs: &[Def], limit: usize) -> Vec<Ref> {
    let rx = word(w);
    let mut out = Vec::new();
    for rel in project_files(root, 5000) {
        let Some(text) = source(root, &rel) else { continue };
        for (i, ln) in text.lines().enumerate() {
            if rx.is_match(ln) && !defs.iter().any(|d| d.path == rel && d.line == i + 1) {
                out.push(Ref { path: rel.clone(), line: i + 1, text: ln.trim().to_string() });
                if out.len() >= limit {
                    return out;
                }
            }
        }
    }
    out
}

/// Is it there to try the code out, not to be the code?
fn is_test(rel: &str) -> bool {
    let l = rel.to_lowercase();
    let name = l.rsplit('/').next().unwrap_or("");
    l.split('/').rev().skip(1).any(|d| matches!(d, "test" | "tests" | "spec" | "specs" | "__tests__" | "fixtures" | "testdata" | "examples" | "benches" | "benchmarks" | "docs"))
        || name.starts_with("test_") || name.starts_with("tests.") || ["_test.", ".test.", ".spec.", "_spec."].iter().any(|m| name.contains(m))
}

struct Mapped {
    rel: String,
    lines: usize,
    /// What it defines, a class with its methods as one; and the name alone.
    names: Vec<(String, String)>,
    score: f64,
}

/// A project at a glance, in at most `max_chars`: folder by folder, each
/// file with what it defines. What the rest of the code uses most comes
/// first when there isn't room for everything; tests last.
pub fn repo_map(root: &Path, max_chars: usize) -> String {
    use std::collections::{BTreeMap, HashMap, HashSet};
    let files = project_files(root, 5000);
    let texts: Vec<(String, String)> = files.iter().filter_map(|rel| Some((rel.clone(), source(root, rel)?))).collect();
    // every word of every file: in how many files is it?
    let n_threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    let chunk = texts.len().div_ceil(n_threads).max(1);
    let parts: Vec<(Vec<Mapped>, HashMap<&str, u32>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = texts.chunks(chunk).map(|c| sc.spawn(move || {
            let (mut out, mut used) = (Vec::new(), HashMap::new());
            for (rel, text) in c {
                out.push(Mapped { rel: rel.clone(), lines: text.lines().count(), names: names_of(rel, text), score: 0.0 });
                let words: HashSet<&str> = text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| w.len() > 2 && !w.starts_with(|c: char| c.is_ascii_digit())).collect();
                words.into_iter().for_each(|w| *used.entry(w).or_insert(0) += 1);
            }
            (out, used)
        })).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let (mut all, mut used): (Vec<Mapped>, HashMap<&str, u32>) = (Vec::new(), HashMap::new());
    for (m, u) in parts {
        all.extend(m);
        u.into_iter().for_each(|(w, n)| *used.entry(w).or_insert(0) += n);
    }
    if all.is_empty() {
        return "(no readable source files)".into();
    }
    // a name everybody writes (new, get, main…) says little about who is used
    let common = (all.len() as f64 * 0.35).max(12.0);
    let worth = |w: &str| { 
        let n = used.get(w).copied().unwrap_or(1).saturating_sub(1) as f64;
        // (a type says more about a file than one more function)
        (if n > common { 0.5 } else { (1.0 + n).ln() }) * if w.starts_with(|c: char| c.is_uppercase()) { 1.6 } else { 1.0 }
    };
    for m in &mut all {
        let mut v: Vec<f64> = m.names.iter().map(|n| worth(&n.1)).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        m.score = v.iter().take(12).sum::<f64>() + (m.lines as f64 + 1.0).ln() * 0.2 + if m.names.is_empty() { 0.0 } else { 1.0 };
        let main = matches!(Path::new(&m.rel).file_stem().and_then(|s| s.to_str()), Some("main" | "lib" | "index" | "app" | "mod" | "__main__" | "server" | "cli"));
        if main || !m.rel.contains('/') {
            m.score += 3.0;
        }
        if is_test(&m.rel) {
            m.score *= 0.15;
        }
    }
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| all[*b].score.total_cmp(&all[*a].score).then(all[*a].rel.cmp(&all[*b].rel)));
    let row = |m: &Mapped, most: usize| {
        let name = m.rel.rsplit('/').next().unwrap_or(&m.rel);
        let mut o = format!("  {name} ({})", m.lines);
        if most > 0 && !m.names.is_empty() {
            // the most used of them, in the file's own order
            let mut by: Vec<usize> = (0..m.names.len()).collect();
            by.sort_by(|a, b| worth(&m.names[*b].1).total_cmp(&worth(&m.names[*a].1)).then(a.cmp(b)));
            by.truncate(most);
            by.sort();
            let shown: Vec<&str> = by.iter().map(|i| m.names[*i].0.as_str()).collect();
            o += &format!(": {}{}", shown.join(", "), if m.names.len() > most { format!(", … +{}", m.names.len() - most) } else { String::new() });
        }
        o
    };
    // as much as fits: the files that matter with their names, the others by name, the rest counted
    let dirs = all.iter().map(|m| m.rel.rsplit_once('/').map_or("", |d| d.0)).collect::<HashSet<_>>().len();
    let mut room = max_chars.saturating_sub(dirs.min(200) * 30) as i64;
    let mut rows: HashMap<usize, String> = HashMap::new();
    for (rank, i) in order.iter().enumerate() {
        let (m, part) = (&all[*i], rank as f64 / all.len() as f64);
        let most = if is_test(&m.rel) { 4 } else if all.len() < 40 { 40 } else if part < 0.1 || rank < 15 { 18 } else if part < 0.35 { 8 } else { 4 };
        let r = [most, 3, 0].iter().map(|n| row(m, *n)).find(|r| (r.len() as i64) < room);
        let Some(r) = r else { break };
        room -= r.len() as i64 + 1;
        rows.insert(*i, r);
    }
    let mut by_dir: BTreeMap<&str, (Vec<usize>, usize)> = BTreeMap::new();
    for (i, m) in all.iter().enumerate() {
        let d = by_dir.entry(m.rel.rsplit_once('/').map_or("", |d| d.0)).or_default();
        if rows.contains_key(&i) { d.0.push(i) } else { d.1 += 1 }
    }
    let mut out = format!("{} files, {} lines (lines in brackets)\n", all.len(), all.iter().map(|m| m.lines).sum::<usize>());
    let mut unseen: Vec<String> = Vec::new();
    for (d, (own, more)) in &by_dir {
        if own.is_empty() {
            unseen.push(format!("{d}/ {more}"));
            continue;
        }
        out += &format!("{}/{}\n", if d.is_empty() { "." } else { d }, if *more > 0 { format!(" (and {more} more)") } else { String::new() });
        let mut own = own.clone();
        own.sort_by(|a, b| all[*a].rel.cmp(&all[*b].rel));
        own.iter().for_each(|i| out += &format!("{}\n", rows[i]));
    }
    if !unseen.is_empty() {
        let n = unseen.len();
        unseen.truncate(25);
        out += &format!("not shown, files per folder: {}{} (glob and grep find them)", unseen.join(", "), if n > 25 { format!(" … {} more folders", n - 25) } else { String::new() });
    }
    out.trim_end().to_string()
}

/// What a file defines, in its order: (as shown, the name alone).
fn names_of(rel: &str, text: &str) -> Vec<(String, String)> {
    let ds = defs_in(rel, text);
    let ext = Path::new(rel).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut names: Vec<(String, String)> = Vec::new();
    if ext == "py" || ext == "pyi" {
        // classes with their methods: Store[__init__, save, load]
        let mut kept: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for (name, _, _, kind, container) in &ds {
            match *kind {
                "class" if container.is_empty() => names.push((name.clone(), name.clone())),
                "function" if !names.iter().any(|x| x.1 == *name) => names.push((format!("{name}()"), name.clone())),
                "method" => if let Some(last) = names.iter_mut().rev().find(|x| x.1 == *container) {
                    let n = kept.entry(container.to_string()).or_insert(0);
                    if name.starts_with("__") && name != "__init__" {
                        continue;
                    }
                    *n += 1;
                    if *n > 12 {
                        if !last.0.ends_with(", …]") {
                            last.0.pop();
                            last.0 += ", …]";
                        }
                    } else if last.0.ends_with(']') {
                        last.0.pop();
                        last.0 += &format!(", {name}]");
                    } else {
                        last.0 += &format!("[{name}]");
                    }
                },
                _ => {}
            }
        }
    } else {
        let mut seen = std::collections::HashSet::new();
        for (name, ..) in &ds {
            if name != "tests" && seen.insert(name.clone()) {
                names.push((name.clone(), name.clone()));
            }
        }
    }
    names
}

/// The code of a definition, numbered as a ```read``` numbers it: from the
/// attributes above it to where its block ends, at most `most` lines.
pub fn code_at(root: &Path, rel: &str, line: usize, most: usize) -> Option<String> {
    let text = source(root, rel)?;
    let ls: Vec<&str> = text.lines().collect();
    let at = line.checked_sub(1).filter(|i| *i < ls.len())?;
    let dent = |l: &str| l.len() - l.trim_start().len();
    let mut from = at;
    while from > 0 && from + 12 > at && ["@", "#[", "///", "//", "/**", "*"].iter().any(|m| ls[from - 1].trim_start().starts_with(m)) {
        from -= 1;
    }
    let ext = Path::new(rel).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut end = at;
    if matches!(ext.as_str(), "py" | "pyi" | "rb" | "ex" | "exs" | "lua" | "nim" | "jl") {
        // (a signature over several lines closes at the indentation it began with)
        let mut open = 0i32;
        for (i, l) in ls.iter().enumerate().skip(at) {
            if i > at && open <= 0 && !l.trim().is_empty() && dent(l) <= dent(ls[at]) {
                if matches!(l.trim(), "end" | "end;") {
                    end = i;
                }
                break;
            }
            open += l.chars().map(|c| match c { '(' | '[' => 1, ')' | ']' => -1, _ => 0 }).sum::<i32>();
            if !l.trim().is_empty() {
                end = i;
            }
        }
    } else {
        let (mut depth, mut seen) = (0i32, false);
        for (i, l) in ls.iter().enumerate().skip(at).take(most + 1) {
            let mut quote = None;
            let mut last = ' ';
            for c in l.chars() {
                match quote {
                    Some(q) => if c == q && last != '\\' { quote = None },
                    None => match c {
                        '"' | '`' => quote = Some(c),
                        '/' if last == '/' => break,
                        '{' => (depth, seen) = (depth + 1, true),
                        '}' => depth -= 1,
                        _ => {}
                    },
                }
                last = if last == '\\' && c == '\\' { ' ' } else { c };
            }
            end = i;
            if depth <= 0 && (seen || l.trim_end().ends_with(';')) {
                break;
            }
        }
    }
    let last = end.min(from + most - 1);
    let mut o: String = (from..=last).map(|i| format!("{:5}  {}\n", i + 1, ls[i].chars().take(400).collect::<String>())).collect();
    if last < end {
        o += &format!("… on to line {} and further: ```read {rel}:{}```\n", end + 1, last + 2);
    }
    Some(o)
}

/// An absolute path inside `root`, as a relative one (None: outside it).
pub fn rel_in(root: &Path, p: &Path) -> Option<String> {
    let root = root.real().ok()?;
    let p = p.real().unwrap_or_else(|_| p.to_path_buf());
    p.strip_prefix(&root).ok().map(|r| r.to_string_lossy().into_owned())
}

pub fn abs(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_shows_what_matters_and_counts_the_rest() {
        let d = std::env::temp_dir().join(format!("chuck-map-{}", std::process::id()));
        let put = |n: &str, t: String| { let p = d.join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); };
        put("core/engine.py", "class Engine:\n    def start(self):\n        pass\n\ndef lonely():\n    pass\n".into());
        for i in 0..60 {
            put(&format!("parts/p{i:02}.py"), format!("from core.engine import Engine\ndef part_{i:02}_with_a_rather_long_name():\n    return Engine()\n"));
            put(&format!("tests/test_p{i:02}.py"), format!("def test_part_{i:02}_does_what_it_should_do_every_time():\n    assert True\n"));
        }
        let m = repo_map(&d, 1500);
        assert!(m.starts_with("121 files") && m.contains("core/\n  engine.py (6): Engine[start], lonely()"), "{m}");
        assert!(m.contains("tests/ 60") && m.contains("parts/ (and "), "{m}");
        assert!(m.len() < 1900, "{}", m.len());
        assert!(repo_map(&d, 100_000).contains("test_p59.py (2): test_part_59"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_definition_comes_with_its_code() {
        let d = std::env::temp_dir().join(format!("chuck-code-at-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.py"), "import os\n\n@cached\ndef f(\n    a,\n):\n    if a:\n        return 1\n\n    return 2\n\nx = 1\n").unwrap();
        std::fs::write(d.join("b.rs"), "/// Does it.\nfn g(s: &str) -> bool {\n    let q = \"}\"; // }\n    if s == q { return true }\n    false\n}\nfn h() {}\nstruct U;\nconst X: u8 = 1;\n").unwrap();
        let c = |f: &str, l: usize| code_at(&d, f, l, 50).unwrap();
        let n = |t: String| { let v: Vec<&str> = t.lines().map(|l| l.split_whitespace().next().unwrap()).collect(); format!("{}-{}", v[0], v[v.len() - 1]) };
        assert_eq!((n(c("a.py", 4)), n(c("b.rs", 2)), n(c("b.rs", 7)), n(c("b.rs", 8))), ("3-10".into(), "1-6".into(), "7-7".into(), "8-8".into()));
        assert!(code_at(&d, "b.rs", 2, 3).unwrap().contains("```read b.rs:4```") && code_at(&d, "b.rs", 99, 3).is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn python_methods_know_their_class() {
        let src = "import os\nLIMIT: int = 3\nclass Store:\n    \"\"\"def fake(): in a docstring\n    \"\"\"\n    def save(self):\n        def helper():\n            pass\n    async def load(self):\n        pass\n\ndef save(x):\n    return x == 1\n";
        let d = defs_in("a.py", src);
        let got: Vec<(&str, usize, &str, &str)> = d.iter().map(|(n, l, _, k, c)| (n.as_str(), *l, *k, c.as_str())).collect();
        assert_eq!(got, vec![("LIMIT", 2, "variable", ""), ("Store", 3, "class", ""), ("save", 6, "method", "Store"),
                             ("helper", 7, "function", ""), ("load", 9, "method", "Store"), ("save", 12, "function", "")]);
    }

    #[test]
    fn other_languages_by_pattern() {
        let rs = "pub(crate) async fn run() {}\nstruct Kernel;\n    pub const fn new() -> Self {}\n";
        assert_eq!(defs_in("k.rs", rs).iter().map(|d| d.0.as_str()).collect::<Vec<_>>(), ["run", "Kernel", "new"]);
        let ts = "export default async function load() {}\nexport const save = async (x) => x\ninterface Opts {}\nif (x) {}\n";
        assert_eq!(defs_in("a.ts", ts).iter().map(|d| d.0.as_str()).collect::<Vec<_>>(), ["load", "save", "Opts"]);
        assert_eq!(defs_in("x.go", "func (s *S) Save() {}\ntype S struct{}\n").iter().map(|d| d.0.as_str()).collect::<Vec<_>>(), ["Save", "S"]);
        assert!(defs_in("notes.txt", "fn x").is_empty());
        assert_eq!(utf16("a😀b"), 4);
        assert_eq!(split("Store.save"), (Some("Store"), "save"));
        assert_eq!(split("pkg.Store.save"), (Some("Store"), "save"));
        assert_eq!(split("save"), (None, "save"));
    }

    #[test]
    fn a_project_by_shape() {
        let d = std::env::temp_dir().join(format!("chuck-syntax-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::create_dir_all(d.join("node_modules/x")).unwrap();
        std::fs::write(d.join("src/store.py"), "class Store:\n    def save(self):\n        pass\n    def __repr__(self):\n        pass\n\ndef make_store():\n    return Store()\n").unwrap();
        std::fs::write(d.join("src/main.py"), "from store import make_store\nmake_store().save()\nsaver = 1\n").unwrap();
        std::fs::write(d.join("node_modules/x/index.js"), "function make_store() {}\n").unwrap();
        std::fs::write(d.join("logo.png"), [0u8, 1, 2]).unwrap();
        let m = repo_map(&d, 10_000);
        assert_eq!(m, "2 files, 11 lines (lines in brackets)\nsrc/\n  main.py (3)\n  store.py (8): Store[save], make_store()");
        let defs = defs(&d, "make_store");
        assert_eq!(defs.len(), 1, "vendored code isn't the project's");
        assert_eq!((defs[0].path.as_str(), defs[0].line, defs[0].text.as_str()), ("src/store.py", 7, "def make_store():"));
        assert_eq!(super::defs(&d, "Store.save").len(), 1);
        assert!(super::defs(&d, "Other.save").is_empty());
        let refs = text_refs(&d, "make_store", &defs, 50);
        assert_eq!(refs.iter().map(|r| (r.path.as_str(), r.line)).collect::<Vec<_>>(), [("src/main.py", 1), ("src/main.py", 2)]);
        assert_eq!(text_refs(&d, "save", &[], 50).len(), 2, "whole words: not `saver`");
        let _ = std::fs::remove_dir_all(&d);
    }
}
