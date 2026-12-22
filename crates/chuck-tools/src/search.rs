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
    let home = std::env::var_os("HOME").is_some_and(|h| Path::new(&h) == base);
    let all = base == Path::new("/");
    let base = base.to_path_buf();
    walkdir::WalkDir::new(&base).follow_links(false).into_iter().filter_entry(move |e| {
        if e.depth() == 0 || !e.file_type().is_dir() {
            return true;
        }
        let n = e.file_name().to_string_lossy();
        !(SKIP.contains(&n.as_ref()) || home && e.depth() == 1 && (n.starts_with('.') || n == "snap") || all && e.depth() == 1 && matches!(n.as_ref(), "proc" | "sys" | "dev" | "run" | "tmp"))
    }).flatten().filter(|e| e.file_type().is_file())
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

/// One file's matching lines (all of them: the caller keeps the first few).
fn grep_file(rx: &regex::Regex, whole: &regex::Regex, root: &Path, p: &Path) -> Vec<String> {
    let text = if paper(p) { chuck_office::say(p).and_then(|t| t.ok()) } else { std::fs::read_to_string(p).ok() };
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
fn grep_named(rx: &regex::Regex, root: &Path, p: &Path, keep: usize) -> Result<(Vec<String>, usize), String> {
    use std::io::BufRead;
    let f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let rel = p.strip_prefix(root).unwrap_or(p).display().to_string();
    let (mut r, mut line, mut rows, mut hits) = (std::io::BufReader::with_capacity(1 << 16, f), Vec::new(), Vec::new(), 0);
    for n in 1.. {
        line.clear();
        if r.read_until(b'\n', &mut line).map_err(|e| format!("{}: {e}", p.display()))? == 0 {
            break;
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_end_matches(['\n', '\r']);
        if rx.is_match(text) {
            hits += 1;
            if rows.len() < keep {
                rows.push(format!("{rel}:{n}:{}", text.chars().take(220).collect::<String>()));
            }
        }
    }
    Ok((rows, hits))
}

/// `path:line:text` for each match of `pattern`, at most `max_hits`. Files
/// are searched on every core; the results come in the walk's order.
/// What a ```grep``` was asked, however it's written: (pattern, place). A
/// quoted pattern is what's in the quotes, and the shell's own flags
/// (`-rn`, `-i`) mean what they do there.
pub fn grep_spec(arg: &str) -> (String, String) {
    let mut arg = arg.trim();
    let (mut fold, mut word) = (false, false);
    while let Some((flag, rest)) = arg.split_once(char::is_whitespace)
        .filter(|(f, _)| f.len() > 1 && f.starts_with('-') && f[1..].chars().all(|c| "rRnHiEwsI".contains(c)))
    {
        fold |= flag.contains('i');
        word |= flag.contains('w');
        arg = rest.trim_start();
    }
    let quoted = arg.chars().next().filter(|q| matches!(q, '"' | '\'')).and_then(|q| {
        let end = arg[1..].char_indices().filter(|(i, c)| *c == q && !arg[1..][..*i].ends_with('\\'))
            .map(|(i, _)| i + 1).find(|e| arg[e + 1..].chars().next().is_none_or(char::is_whitespace))?;
        Some((arg[1..end].replace(&format!("\\{q}"), &q.to_string()), arg[end + 1..].trim().to_string())).filter(|(p, _)| !p.is_empty())
    });
    let (mut pat, place) = quoted.unwrap_or_else(|| arg.rsplit_once(char::is_whitespace).map_or((arg.to_string(), String::new()),
                                                                                          |(p, s)| (p.trim().to_string(), s.to_string())));
    if word {
        pat = format!(r"\b(?:{pat})\b");
    }
    if fold {
        pat = format!("(?i){pat}");
    }
    (pat, place.trim_matches(|c| c == '"' || c == '\'').to_string())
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

pub fn grep(root: &Path, pattern: &str, sub: &str, max_hits: usize) -> Result<String, String> {
    let base = if sub.trim().is_empty() { root.to_path_buf() } else { crate::fs::safe(root, sub).map_err(|e| e.to_string())? };
    grep_in(root, &base, pattern, max_hits)
}

/// The same in a file or folder anywhere; what is found is named as seen from
/// `root` (in it, or by its full name), so it can be read by that name.
pub fn grep_in(root: &Path, base: &Path, pattern: &str, max_hits: usize) -> Result<String, String> {
    let rx = regex::Regex::new(pattern).map_err(|e| format!("bad regex: {e}"))?;
    let whole = regex::RegexBuilder::new(pattern).multi_line(true).build().map_err(|e| format!("bad regex: {e}"))?;
    let t0 = std::time::Instant::now();
    if base.is_file() {
        let (mut rows, hits) = if paper(base) {
            let mut r = grep_file(&rx, &whole, root, base);
            let n = r.len();
            r.truncate(max_hits);
            (r, n)
        } else { grep_named(&rx, root, base, max_hits)? };
        if rows.is_empty() {
            return Ok(format!("no matches for /{pattern}/"));
        }
        if hits > rows.len() {
            rows.push(format!("… {} more matches (narrow the pattern)", hits - rows.len()));
        }
        return Ok(rows.join("\n"));
    }
    let mut big = Vec::new();
    let files: Vec<std::path::PathBuf> = files_of(base).take_while(|_| t0.elapsed() < LIMIT).filter(|e| {
        if e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| BINARY_EXT.contains(&x.to_lowercase().as_str())) && !paper(e.path()) {
            return false;
        }
        if paper(e.path()) {
            return e.metadata().is_ok_and(|m| m.is_file() && m.len() <= PAPER_BYTES);
        }
        let small = e.metadata().is_ok_and(|m| m.len() <= crate::fs::MAX_FILE_BYTES as u64);
        if !small && e.metadata().is_ok_and(|m| m.is_file()) {
            big.push(e.path().strip_prefix(root).unwrap_or(e.path()).display().to_string());
        }
        small
    }).map(|e| e.into_path()).collect();
    // never "no matches" about a file that wasn't looked in
    let unread = if big.is_empty() { String::new() } else {
        format!("\n[not searched, over {} MB: {}{} — name one to search it]", crate::fs::MAX_FILE_BYTES >> 20, big[..big.len().min(5)].join(", "),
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
    let mut rows: Vec<String> = found.into_iter().flat_map(|(_, r)| r).take(max_hits).collect();
    if rows.is_empty() {
        return Ok(format!("no matches for /{pattern}/{unread}"));
    }
    if hits > rows.len() {
        rows.push(format!("… {} more matches (narrow the pattern or the path)", hits - rows.len()));
    }
    Ok(rows.join("\n") + &unread)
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
    let g = globset::Glob::new(&pat).map_err(|e| format!("bad glob: {e}"))?.compile_matcher();
    let t0 = std::time::Instant::now();
    let mut out: Vec<String> = files_of(base).take_while(|_| t0.elapsed() < LIMIT).filter_map(|e| {
        g.is_match(e.path().strip_prefix(base).ok()?).then(|| e.path().strip_prefix(root).unwrap_or(e.path()).to_string_lossy().into_owned())
    }).collect();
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
    Ok(out.join("\n") + late)
}

/// A hash of every file's path, size and mtime: equal before and after a
/// command means it changed nothing.
pub fn fingerprint(root: &Path) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut rows: Vec<(String, u64, i128)> = walk(root).filter_map(|e| {
        let m = e.metadata().ok()?;
        let mt = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos() as i128;
        Some((e.path().strip_prefix(root).ok()?.to_string_lossy().into_owned(), m.len(), mt))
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
        let s = |a: &str| { let (p, w) = grep_spec(a); format!("{p} @ {w}") };
        assert_eq!(s(r#""DISK ERROR" ~/big.log"#), "DISK ERROR @ ~/big.log");
        assert_eq!(s("fn \\w+ src"), "fn \\w+ @ src");
        assert_eq!(s("TODO"), "TODO @ ");
        assert_eq!(s("-rni 'it is' \"My Documents\""), "(?i)it is @ My Documents");
        assert_eq!(s("-w log src/a.rs"), r"\b(?:log)\b @ src/a.rs");
        // a quote that only starts a word stays what it is
        assert_eq!(s(r#""name": package.json"#), r#""name": @ package.json"#);
        assert_eq!(s("->next src"), "->next @ src");
    }

    #[test]
    fn a_big_file_is_searched_when_named_and_never_silently_skipped() {
        let d = std::env::temp_dir().join(format!("chuck-bigsearch-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut b = b"caf\xe9 line\n".repeat(300_000);
        b.extend(b"the needle\n");
        std::fs::write(d.join("big.log"), b).unwrap();
        std::fs::write(d.join("a.txt"), "hay\n").unwrap();
        assert_eq!(grep(&d, "needle", "big.log", 80).unwrap(), "big.log:300001:the needle");
        let all = grep(&d, "needle", "", 80).unwrap();
        assert!(all.starts_with("no matches") && all.contains("not searched, over 2 MB: big.log"), "{all}");
        assert!(grep(&d, "line", "big.log", 3).unwrap().ends_with("… 299997 more matches (narrow the pattern)"));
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
}
