//! Finding things in a folder: grep, glob, and a cheap fingerprint that says
//! whether anything changed (so a shell command that edited files counts as
//! a change, and earlier verification stops counting).

use crate::snapshot::SKIP;
use std::hash::{Hash, Hasher};
use std::path::Path;

fn walk(root: &Path) -> impl Iterator<Item = walkdir::DirEntry> {
    walkdir::WalkDir::new(root).follow_links(false).into_iter()
        .filter_entry(|e| e.depth() == 0 || !(e.file_type().is_dir()
            && SKIP.contains(&e.file_name().to_string_lossy().as_ref())))
        .flatten()
        .filter(|e| e.file_type().is_file())
}

/// How long a search may go on before it says what it has.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(20);

/// The files of a folder for a search; in a home or the whole system, what
/// programs keep for themselves is left out (named, it is searched).
fn files_of(base: &Path) -> impl Iterator<Item = walkdir::DirEntry> {
    all_of(base, false).filter(|e| e.file_type().is_file())
}

fn is_home(base: &Path) -> bool {
    std::env::var_os("HOME").is_some_and(|h| Path::new(&h) == base)
}

/// Files and folders; `hidden`: a home's hidden folders too, but for what is only kept to be faster or was thrown away.
fn all_of(base: &Path, hidden: bool) -> impl Iterator<Item = walkdir::DirEntry> {
    let home = is_home(base);
    let all = base == Path::new("/");
    let base = base.to_path_buf();
    walkdir::WalkDir::new(&base).follow_links(false).sort_by_file_name().into_iter().filter_entry(move |e| {
        if e.depth() == 0 || !e.file_type().is_dir() {
            return true;
        }
        let n = e.file_name().to_string_lossy();
        !(SKIP.contains(&n.as_ref()) || home && e.depth() == 1 && (n.starts_with('.') && (!hidden || n == ".cache") || n == "snap") || hidden && n == "Trash" || all && e.depth() == 1 && matches!(n.as_ref(), "proc" | "sys" | "dev" | "run" | "tmp"))
    }).flatten()
}

fn cut_short(t0: std::time::Instant) -> &'static str {
    if t0.elapsed() > LIMIT { "\n[it was stopped after 20 s, so there may be more: name a smaller folder]" } else { "" }
}

/// The folder's files at a glance, shallowest first (at most `max`, three
/// folders deep; dependencies and build output left out), and how many more
/// there are past those. Cheap on any folder: it stops looking at `max * 20`.
pub fn listing(root: &Path, max: usize) -> (Vec<String>, usize) {
    let seen: Vec<(usize, String)> = walkdir::WalkDir::new(root).follow_links(false).max_depth(3)
        .sort_by_file_name().into_iter()
        .filter_entry(|e| e.depth() == 0 || !(e.file_type().is_dir()
            && SKIP.contains(&e.file_name().to_string_lossy().as_ref())))
        .flatten().filter(|e| e.file_type().is_file())
        .filter_map(|e| Some((e.depth(), e.path().strip_prefix(root).ok()?.to_string_lossy().into_owned())))
        .take(max * 20).collect();
    let mut files = seen;
    files.sort();
    let more = files.len().saturating_sub(max);
    let mut shown: Vec<String> = files.into_iter().take(max).map(|(_, p)| p).collect();
    shown.sort();
    (shown, more)
}

const BINARY_EXT: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "ico", "pdf", "zip", "gz", "xz", "zst", "so",
    "o", "a", "bin", "pyc", "lock", "woff", "woff2", "ttf", "mp3", "mp4", "onnx", "wasm"];

/// A document: its words are inside (Word, Excel, PowerPoint, PDF…).
fn paper(p: &Path) -> bool {
    let e = chuck_office::ext(p);
    e == "pdf" || chuck_office::read::can(&e)
}

/// The largest document that is searched along with a folder.
const PAPER_BYTES: u64 = 60 << 20;
/// Bigger text is looked through when it is asked for by name.
const BIG: u64 = 16 << 20;

/// One file's matching lines (all of them: the caller keeps the first few).
fn grep_file(rx: &regex::Regex, whole: &regex::Regex, root: &Path, p: &Path) -> Vec<String> {
    let text = if paper(p) { chuck_office::say(p).and_then(|t| t.ok()) } else { crate::letters::read_text(p).ok().map(|t| t.0) };
    let Some(text) = text else { return Vec::new() };
    // most files don't match at all: one pass over the whole text says so, far faster than line by line
    // (`whole` is the pattern with ^ and $ at every line, as the line-by-line match reads them)
    if !whole.is_match(&text) {
        return Vec::new();
    }
    let rel = p.strip_prefix(root).unwrap_or(p).display().to_string();
    text.lines().enumerate().filter(|(_, l)| rx.is_match(l))
        .map(|(i, line)| format!("{rel}:{}:{}", i + 1, line.chars().take(220).collect::<String>())).collect()
}

/// The same for one file asked for by name, whatever its size (a log of
/// gigabytes) and encoding: read line by line. -> (the first `keep`, how many there are)
/// and, of a log with more of them than that, what kinds of lines they are.
fn grep_named(rx: &regex::Regex, root: &Path, p: &Path, keep: usize) -> Result<(Vec<String>, usize, Option<String>), String> {
    use std::io::{BufRead, Read, Seek};
    let mut f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    // what it's written in, from how it begins
    let mut some = Vec::new();
    let _ = std::io::Read::take(&mut f, 1 << 20).read_to_end(&mut some);
    let wide = some.starts_with(b"\xff\xfe") || some.starts_with(b"\xfe\xff");
    // (no text: its words are looked for all the same)
    let mut letters = crate::letters::Lines::new(&some).unwrap_or(crate::letters::Lines::new(b"").expect("nothing is text"));
    if wide {
        // (its lines don't end where a byte says so)
        let mut rows = grep_file(rx, rx, root, p);
        let n = rows.len();
        rows.truncate(keep);
        return Ok((rows, n, None));
    }
    f.rewind().map_err(|e| format!("{}: {e}", p.display()))?;
    let rel = p.strip_prefix(root).unwrap_or(p).display().to_string();
    let (mut r, mut line, mut rows, mut hits) = (std::io::BufReader::with_capacity(1 << 16, f), Vec::new(), Vec::new(), 0);
    let mut kinds = crate::kinds::Kinds::default();
    for n in 1.. {
        line.clear();
        if r.read_until(b'\n', &mut line).map_err(|e| format!("{}: {e}", p.display()))? == 0 {
            break;
        }
        let text = letters.text(&line);
        let text = text.trim_end_matches(['\n', '\r']);
        if rx.is_match(text) {
            hits += 1;
            kinds.add(n, text);
            if rows.len() < keep {
                rows.push(format!("{rel}:{n}:{}", text.chars().take(220).collect::<String>()));
            }
        }
    }
    let kinds = if hits > keep { kinds.say() } else { None };
    if kinds.is_some() {
        rows.truncate(10);
    }
    Ok((rows, hits, kinds))
}

/// What a ```grep``` was asked, however it's written.
#[derive(Debug, Default, PartialEq)]
pub struct GrepAsk {
    pub pattern: String,
    /// Files and folders to look in (none: everywhere).
    pub places: Vec<String>,
    /// Only files with such a name (`*.py`).
    pub only: Vec<String>,
    /// Named as a place, and not there.
    pub absent: Vec<String>,
}

/// A quoted pattern is what's in the quotes and all that follows is where to
/// look; of words without quotes the last ones that are there are places. The
/// shell's own flags (`-rn`, `-i`, `--include=*.py`) mean what they do there.
pub fn grep_ask(arg: &str, there: impl Fn(&str) -> bool) -> GrepAsk {
    let arg = arg.trim();
    // (from, to, in quotes)
    let mut words: Vec<(usize, usize, bool)> = Vec::new();
    let mut at = 0;
    while let Some(i) = arg[at..].find(|c: char| !c.is_whitespace()) {
        let from = at + i;
        let q = arg[from..].chars().next().filter(|q| matches!(q, '"' | '\''));
        let end = q.and_then(|q| arg[from + 1..].char_indices().filter(|(i, c)| *c == q && !arg[from + 1..][..*i].ends_with('\\')).map(|(i, _)| from + 1 + i + 1)
            .find(|e| arg[*e..].chars().next().is_none_or(char::is_whitespace)));
        let to = end.unwrap_or_else(|| arg[from..].find(char::is_whitespace).map_or(arg.len(), |i| from + i));
        words.push((from, to, end.is_some() && to - from > 2));
        at = to;
    }
    let bare = |w: &(usize, usize, bool)| arg[w.0..w.1].trim_matches(['"', '\'']).to_string();
    let (mut fold, mut word, mut plain) = (false, false, false);
    let mut ask = GrepAsk::default();
    // how many words a flag takes, itself included (0: it isn't one)
    let mut flag = |ws: &[(usize, usize, bool)], only: &mut Vec<String>| -> usize {
        let Some(f) = ws.first().filter(|w| !w.2).map(|w| &arg[w.0..w.1]) else { return 0 };
        let value = |v: &str| v.trim_matches(['"', '\'']).to_string();
        if let Some(v) = f.strip_prefix("--include=").or(f.strip_prefix("--glob=")).filter(|v| !v.is_empty()) {
            only.push(value(v));
            return 1;
        }
        match (f, ws.get(1)) {
            ("--include" | "--glob" | "-g", Some(v)) => { only.push(bare(v)); return 2 }
            ("-A" | "-B" | "-C" | "-m" | "--exclude-dir" | "--exclude" | "-t" | "--type", Some(_)) => return 2,
            ("--ignore-case", _) => fold = true,
            ("--fixed-strings", _) => plain = true,
            ("--word-regexp", _) => word = true,
            _ if f.starts_with("--exclude") || f.starts_with("--color") || matches!(f, "--recursive" | "--line-number" | "--extended-regexp" | "--perl-regexp" | "--hidden") => {}
            _ if f.len() > 2 && matches!(f.get(..2), Some("-A" | "-B" | "-C" | "-m")) && f[2..].bytes().all(|b| b.is_ascii_digit()) => {}
            _ if f.len() > 1 && f.starts_with('-') && f[1..].chars().all(|c| "rRnHiEFPwsIol".contains(c)) => {
                fold |= f.contains('i');
                word |= f.contains('w');
                plain |= f.contains('F');
            }
            _ => return 0,
        }
        1
    };
    let mut rest = &words[..];
    loop {
        let n = if rest.len() > 1 { flag(rest, &mut ask.only) } else { 0 };
        if n == 0 || n >= rest.len() { break }
        rest = &rest[n..];
    }
    let wild = |w: &str| w.contains('*') && (w.starts_with("*.") || w.starts_with("**/") || w[..w.find('*').unwrap_or(0)].rfind('/').is_some_and(|i| there(&w[..i.max(1)])));
    match rest.first() {
        None => {}
        Some(w) if w.2 => {
            let q = arg[w.0..].chars().next().unwrap_or('"');
            ask.pattern = arg[w.0 + 1..w.1 - 1].replace(&format!("\\{q}"), &q.to_string());
            rest = &rest[1..];
            // (one name with spaces in it)
            let all = rest.first().map(|f| arg[f.0..].trim_matches(['"', '\'']).to_string());
            if let Some(one) = all.filter(|a| rest.len() > 1 && there(a)) {
                ask.places.push(one);
                rest = &[];
            }
            while let Some(w) = rest.first() {
                let n = flag(rest, &mut ask.only);
                if n == 0 {
                    let b = bare(w);
                    if there(&b) { ask.places.push(b) } else if wild(&b) { ask.only.push(b) } else { ask.absent.push(b) }
                }
                rest = &rest[n.clamp(1, rest.len())..];
            }
        }
        Some(first) => {
            let mut n = rest.len();
            while n > 1 {
                let b = bare(&rest[n - 1]);
                if b.starts_with("--") && flag(&rest[n - 1..n], &mut ask.only) == 1 {}
                else if there(&b) { ask.places.insert(0, b) }
                else if wild(&b) { ask.only.push(b) }
                else if b.starts_with(['/', '~']) && n == rest.len() { ask.absent.push(b) }
                else { break }
                n -= 1;
            }
            ask.pattern = arg[first.0..rest[n - 1].1].to_string();
        }
    }
    if plain {
        ask.pattern = regex::escape(&ask.pattern);
    }
    if word {
        ask.pattern = format!(r"\b(?:{})\b", ask.pattern);
    }
    if fold {
        ask.pattern = format!("(?i){}", ask.pattern);
    }
    ask
}

/// What a ```glob``` was asked: (pattern, place), however it's written:
/// `*.pdf ~/Documents`, `~/Documents/**/*.pdf`, `src`.
pub fn glob_spec(arg: &str, there: impl Fn(&str) -> bool) -> (String, String) {
    let q = |s: &str| s.trim().trim_matches(['"', '\'']).to_string();
    let arg = arg.trim();
    if let Some((p, s)) = arg.split_once(char::is_whitespace).filter(|(p, s)| p.contains(['*', '?', '{', '.']) && there(&q(s))) {
        return (q(p), q(s));
    }
    let one = q(arg);
    if !one.is_empty() && there(&one) {
        return ("**/*".into(), one);
    }
    // the folders before the first wildcard are the place
    if one.starts_with(['/', '~']) || one.starts_with("../") {
        let cut = one.find(['*', '?', '[', '{']).unwrap_or(one.len());
        if let Some(i) = one[..cut].rfind('/') {
            return (one[i + 1..].to_string(), if i == 0 { "/".into() } else { one[..i].to_string() });
        }
    }
    (one, String::new())
}

/// `path:line:text` for each match of `pattern`, at most `max_hits`. Files
/// are searched on every core; the results come in the walk's order.
pub fn grep(root: &Path, pattern: &str, sub: &str, max_hits: usize) -> Result<String, String> {
    let base = if sub.trim().is_empty() { root.to_path_buf() } else { crate::fs::safe(root, sub).map_err(|e| e.to_string())? };
    grep_in(root, &base, pattern, max_hits)
}

/// The same in a file or folder anywhere; what is found is named as seen from
/// `root` (in it, or by its full name), so it can be read by that name.
pub fn grep_in(root: &Path, base: &Path, pattern: &str, max_hits: usize) -> Result<String, String> {
    grep_over(root, &[base.to_path_buf()], &[], pattern, max_hits)
}

/// The same in several at once, and only in files named so.
pub fn grep_over(root: &Path, bases: &[std::path::PathBuf], only: &[String], pattern: &str, max_hits: usize) -> Result<String, String> {
    let mut names = globset::GlobSetBuilder::new();
    for o in only {
        // (`src/*.py` is a place and a name)
        for g in if o.contains('/') { vec![o.trim_start_matches("./").to_string(), format!("**/{}", o.trim_start_matches("./"))] } else { vec![format!("**/{o}")] } {
            names.add(globset::Glob::new(&g).map_err(|e| format!("bad glob: {e}"))?);
        }
    }
    let names = names.build().map_err(|e| format!("bad glob: {e}"))?;
    let look = |pattern: &str| -> Result<(Vec<String>, usize, String), String> {
        let (mut rows, mut hits, mut notes) = (Vec::new(), 0, String::new());
        let mut seen = std::collections::HashSet::new();
        for b in bases {
            let (r, n, note) = grep_rows(root, b, &|p| only.is_empty() || names.is_match(p), pattern, max_hits)?;
            hits += n;
            notes += &note;
            // (a file named twice, once by its folder)
            rows.extend(r.into_iter().filter(|r| bases.len() == 1 || seen.insert(r.clone()) || { hits -= 1; false }));
        }
        Ok((rows, hits, notes))
    };
    let (mut rows, mut hits, mut notes) = look(pattern)?;
    // `a\|b` is "or" to the grep of a shell
    let either = pattern.replace(r"\|", "|");
    if rows.is_empty() && either != pattern && !either.contains("||") && !pattern.replace(r"\|", "").contains('|') {
        if let Ok(r) = look(&either) {
            (rows, hits, notes) = r;
            if !rows.is_empty() {
                notes += "\n[`\\|` was read as \"or\"; that is written `|` here]";
            }
        }
    }
    let kind = if only.is_empty() { String::new() } else { format!(" in {}", only.join(", ")) };
    if rows.is_empty() {
        // (never "it isn't there" about what wasn't looked at)
        let hidden = if bases.iter().any(|b| is_home(b)) { "\n[hidden folders (~/.config, ~/.local, …) weren't searched: name one to look in it]" } else { "" };
        return Ok(format!("no matches for /{pattern}/{kind}{notes}{hidden}"));
    }
    rows.truncate(max_hits);
    if hits > rows.len() {
        rows.push(format!("… {} more matches (narrow the pattern or the path)", hits - rows.len()));
    }
    Ok(rows.join("\n") + &notes)
}

/// -> (what was found, how much there is, what to say about it)
fn grep_rows(root: &Path, base: &Path, wanted: &dyn Fn(&Path) -> bool, pattern: &str, max_hits: usize) -> Result<(Vec<String>, usize, String), String> {
    let rx = regex::Regex::new(pattern).map_err(|e| format!("bad regex: {e}"))?;
    let whole = regex::RegexBuilder::new(pattern).multi_line(true).build().map_err(|e| format!("bad regex: {e}"))?;
    let t0 = std::time::Instant::now();
    if base.is_file() {
        // (named itself: looked in, whatever it is called)
        return if paper(base) {
            let mut r = grep_file(&rx, &whole, root, base);
            let n = r.len();
            r.truncate(max_hits);
            Ok((r, n, String::new()))
        } else { grep_named(&rx, root, base, max_hits).map(|(r, n, k)| (r, n, k.map_or(String::new(), |k| format!("\n{k}")))) };
    }
    let mut big = Vec::new();
    let files: Vec<std::path::PathBuf> = files_of(base).take_while(|_| t0.elapsed() < LIMIT).filter(|e| {
        if !wanted(e.path().strip_prefix(root).unwrap_or(e.path())) {
            return false;
        }
        if e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| BINARY_EXT.contains(&x.to_lowercase().as_str())) && !paper(e.path()) {
            return false;
        }
        if paper(e.path()) {
            return e.metadata().is_ok_and(|m| m.is_file() && m.len() <= PAPER_BYTES);
        }
        let small = e.metadata().is_ok_and(|m| m.len() <= BIG);
        if !small && e.metadata().is_ok_and(|m| m.is_file()) {
            big.push(e.path().strip_prefix(root).unwrap_or(e.path()).display().to_string());
        }
        small
    }).map(|e| e.into_path()).collect();
    // never "no matches" about a file that wasn't looked in
    let unread = if big.is_empty() { String::new() } else {
        format!("\n[not searched, over {} MB: {}{} — name one to search it]", BIG >> 20, big[..big.len().min(5)].join(", "),
                if big.len() > 5 { format!(" and {} more", big.len() - 5) } else { String::new() })
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16).min(files.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let late = std::sync::atomic::AtomicUsize::new(0);
    let mut found: Vec<(usize, Vec<String>)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads).map(|_| s.spawn(|| {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(p) = files.get(i) else { break };
                if t0.elapsed() > LIMIT {
                    late.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    continue;
                }
                let rows = grep_file(&rx, &whole, root, p);
                if !rows.is_empty() {
                    mine.push((i, rows));
                }
            }
            mine
        })).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    let late = late.into_inner();
    let unread = if late == 0 { unread } else { format!("{unread}\n[stopped after 20 s: {late} files weren't searched; name a smaller folder]") };
    found.sort_by_key(|(i, _)| *i);
    let hits: usize = found.iter().map(|(_, r)| r.len()).sum();
    Ok((found.into_iter().flat_map(|(_, r)| r).take(max_hits).collect(), hits, unread))
}

/// Files matching a glob, relative to root.
pub fn glob(root: &Path, pattern: &str, max: usize) -> Result<String, String> {
    glob_in(root, root, pattern, max)
}

/// The same in a folder anywhere, named as [`grep_in`] names them.
pub fn glob_in(root: &Path, base: &Path, pattern: &str, max: usize) -> Result<String, String> {
    let pattern = pattern.trim().trim_matches(['"', '\'']);
    let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
    let pat = if pattern.contains('/') || pattern.starts_with("**") { pattern.to_string() } else { format!("**/{pattern}") };
    // (`*` stays within a folder, `**` goes through them, as in a shell)
    let made = |any_case: bool| globset::GlobBuilder::new(pat.trim_end_matches('/')).literal_separator(true).case_insensitive(any_case).build()
        .map(|g| g.compile_matcher()).map_err(|e| format!("bad glob: {e}"));
    // a folder may be what is looked for, unless everything is
    let last = pat.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    let folders = !last.trim_matches('*').is_empty();
    let t0 = std::time::Instant::now();
    let look = |g: &globset::GlobMatcher, hidden: bool| -> Vec<String> {
        all_of(base, hidden).take_while(|_| t0.elapsed() < LIMIT).filter(|e| e.file_type().is_file() || folders && e.file_type().is_dir() && e.depth() > 0).filter_map(|e| {
            g.is_match(e.path().strip_prefix(base).ok()?)
                .then(|| format!("{}{}", e.path().strip_prefix(root).unwrap_or(e.path()).to_string_lossy(), if e.file_type().is_dir() { "/" } else { "" }))
        }).collect()
    };
    let (exact, loose) = (made(false)?, made(true)?);
    let mut note = "";
    let mut out = look(&exact, false);
    if out.is_empty() {
        // written another way, or in a hidden folder of the home (.config, .local, .steam…)
        let home = is_home(base);
        out = look(&loose, home);
        if !out.is_empty() && !out.iter().any(|f| exact.is_match(f.trim_end_matches('/'))) {
            note = "\n[capitals differ from the pattern]";
        }
    }
    let late = cut_short(t0);
    out.sort();
    let n = out.len();
    out.truncate(max);
    if n == 0 {
        return Ok(format!("no files match {pattern}{late}"));
    }
    if n > max {
        out.push(format!("… {} more", n - max));
    }
    Ok(out.join("\n") + note + late)
}

/// A hash of every file's path, size and mtime: equal before and after a
/// command means it changed nothing. (A log that grew isn't a change: the
/// server that writes it does that whatever the command was.)
pub fn fingerprint(root: &Path) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut rows: Vec<(String, u64, i128)> = walk(root).filter_map(|e| {
        let m = e.metadata().ok()?;
        let mt = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos() as i128;
        let log = e.path().extension().is_some_and(|x| x == "log");
        let (len, mt) = if log { (0, 0) } else { (m.len(), mt) };
        Some((e.path().strip_prefix(root).ok()?.to_string_lossy().into_owned(), len, mt))
    }).collect();
    rows.sort();
    rows.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_told_from_a_pattern() {
        let there = |s: &str| ["src", "My Docs", "~/Documents", "/"].contains(&s);
        let g = |a: &str| { let (p, w) = glob_spec(a, there); format!("{p} @ {w}") };
        assert_eq!((g("*.rs"), g("*.rs src"), g("*.pdf \"My Docs\"")), ("*.rs @ ".into(), "*.rs @ src".into(), "*.pdf @ My Docs".into()));
        assert_eq!((g("~/Documents/**/*.pdf"), g("src"), g("/*.txt"), g("src/**/*.rs")), ("**/*.pdf @ ~/Documents".into(), "**/* @ src".into(), "*.txt @ /".into(), "src/**/*.rs @ ".into()));
        assert_eq!(g("my notes.txt"), "my notes.txt @ ");
    }

    #[test]
    fn a_search_means_what_it_would_in_a_shell() {
        let there = |s: &str| ["~/big.log", "src", "src/a.rs", "My Documents", "package.json", "docs", ".", "tests", "web"].contains(&s);
        let s = |a: &str| { let g = grep_ask(a, there); format!("{} @ {}{}{}", g.pattern, g.places.join(" + "),
            if g.only.is_empty() { String::new() } else { format!(" only {}", g.only.join(" ")) }, if g.absent.is_empty() { String::new() } else { format!(" no {}", g.absent.join(" ")) }) };
        assert_eq!(s(r#""DISK ERROR" ~/big.log"#), "DISK ERROR @ ~/big.log");
        assert_eq!(s("fn \\w+ src"), "fn \\w+ @ src");
        assert_eq!(s("TODO"), "TODO @ ");
        assert_eq!(s("-rni 'it is' \"My Documents\""), "(?i)it is @ My Documents");
        assert_eq!(s("-w log src/a.rs"), r"\b(?:log)\b @ src/a.rs");
        // a quote that only starts a word stays what it is
        assert_eq!(s(r#""name": package.json"#), r#""name": @ package.json"#);
        assert_eq!(s("->next src"), "->next @ src");
        assert_eq!(s("--offline docs src"), "--offline @ docs + src");
        // several places, names, and what isn't there
        assert_eq!(s(r#""offline" docs CHANGES.md src/a.rs"#), "offline @ docs + src/a.rs no CHANGES.md");
        assert_eq!(s(r#"-rn "a b" --include="*.py" ."#), "a b @ . only *.py");
        assert_eq!(s(r#"-rn --include=*.rs --include '*.toml' TODO src tests"#), "TODO @ src + tests only *.rs *.toml");
        assert_eq!(s("'x' src/*.rs -i"), "(?i)x @  only src/*.rs");
        assert_eq!(s("def main src web"), "def main @ src + web");
        assert_eq!(s("def main"), "def main @ ");
        assert_eq!(s("-F a.b( src"), r"a\.b\( @ src");
        assert_eq!(s("-n -A 3 foo.*bar /nowhere"), "foo.*bar @  no /nowhere");
        assert_eq!(s("import web/x"), "import web/x @ ");
        assert_eq!(s("-i"), "-i @ ");
    }

    #[test]
    fn several_places_are_searched_at_once() {
        let d = std::env::temp_dir().join(format!("chuck-many-{}", std::process::id()));
        for (f, t) in [("docs/a.md", "offline mode\n"), ("src/b.py", "x = 1\noffline = True\n"), ("src/c.txt", "offline\n"), ("CHANGES.md", "nothing\n")] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), t).unwrap();
        }
        let at = |l: &[&str]| l.iter().map(|p| d.join(p)).collect::<Vec<_>>();
        let g = |l: &[&str], only: &[&str], p: &str| grep_over(&d, &at(l), &only.iter().map(|o| o.to_string()).collect::<Vec<_>>(), p, 80).unwrap();
        assert_eq!(g(&["docs", "CHANGES.md", "src", "src/c.txt"], &[], "offline"), "docs/a.md:1:offline mode\nsrc/b.py:2:offline = True\nsrc/c.txt:1:offline");
        assert_eq!(g(&["."], &["*.py"], "offline").lines().count(), 1);
        assert_eq!(g(&["."], &["src/*.txt"], "offline").lines().count(), 1);
        assert_eq!(g(&["src"], &["*.rs"], "offline"), "no matches for /offline/ in *.rs");
        let r = g(&["src"], &[], r"True\|False");
        assert!(r.starts_with("src/b.py:2:") && r.contains("read as \"or\""), "{r}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_big_file_is_searched_when_named_and_never_silently_skipped() {
        let d = std::env::temp_dir().join(format!("chuck-bigsearch-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut b = b"caf\xe9 line\n".repeat(1_800_000);
        b.extend(b"the needle\n");
        std::fs::write(d.join("big.log"), b).unwrap();
        std::fs::write(d.join("a.txt"), "hay\n").unwrap();
        assert_eq!(grep(&d, "needle", "big.log", 80).unwrap(), "big.log:1800001:the needle");
        let all = grep(&d, "needle", "", 80).unwrap();
        assert!(all.starts_with("no matches") && all.contains("not searched, over 16 MB: big.log"), "{all}");
        assert!(grep(&d, "line", "big.log", 3).unwrap().ends_with("… 1799997 more matches (narrow the pattern or the path)"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn grep_glob_fingerprint() {
        let d = std::env::temp_dir().join(format!("chuck-search-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("src/a.py"), "def retry():\n    pass\n").unwrap();
        std::fs::create_dir_all(d.join("node_modules")).unwrap();
        std::fs::write(d.join("node_modules/x.js"), "retry").unwrap();
        let g = grep(&d, "retry", "", 10).unwrap();
        assert_eq!(g, "src/a.py:1:def retry():");
        // anchors are per line, as ever (the whole-file pre-check reads them so too)
        std::fs::write(d.join("src/c.py"), "x = 1\n    pass_through()\n").unwrap();
        assert_eq!(grep(&d, r"^\s+pass_", "", 10).unwrap(), "src/c.py:2:    pass_through()");
        assert_eq!(grep(&d, r"retry\(\):$", "", 10).unwrap(), "src/a.py:1:def retry():");
        assert_eq!(glob(&d, "*.py", 10).unwrap(), "src/a.py\nsrc/c.py");
        // the listing: shallowest first, dependencies left out, the rest counted
        let (files, more) = listing(&d, 2);
        assert_eq!((files, more), (vec!["src/a.py".to_string(), "src/c.py".to_string()], 0));
        let (files, more) = listing(&d, 1);
        assert_eq!((files.len(), more), (1, 1));
        let f1 = fingerprint(&d);
        assert_eq!(f1, fingerprint(&d));
        std::thread::sleep(std::time::Duration::from_millis(10));
        std::fs::write(d.join("src/b.py"), "x").unwrap();
        assert_ne!(f1, fingerprint(&d));
    }

    #[test]
    fn names_are_found_as_in_a_shell_and_folders_too() {
        let d = std::env::temp_dir().join(format!("chuck-names-{}", std::process::id()));
        std::fs::create_dir_all(d.join("GOG Games/Cuphead/Data")).unwrap();
        for f in ["GOG Games/Cuphead/Cuphead.exe", "GOG Games/Cuphead/unins000.exe", "GOG Games/Cuphead/Data/a.bin"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        assert_eq!(glob(&d, "**/Cuphead*.exe", 50).unwrap(), "GOG Games/Cuphead/Cuphead.exe");
        assert_eq!(glob(&d, "Cuphead*", 50).unwrap(), "GOG Games/Cuphead/\nGOG Games/Cuphead/Cuphead.exe");
        assert_eq!(glob(&d, "**/cuphead.EXE", 50).unwrap(), "GOG Games/Cuphead/Cuphead.exe\n[capitals differ from the pattern]");
        assert_eq!(glob(&d, "**/*", 50).unwrap().lines().count(), 3);
        assert_eq!(glob(&d, "**/nothing*", 50).unwrap(), "no files match **/nothing*");
        let _ = std::fs::remove_dir_all(&d);
    }
}
