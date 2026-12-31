//! Files named with an @ in what somebody says ("make @src/main.rs shorter"):
//! which there are to choose from while the name is typed, and which ones a
//! message names in the end. Only what exists is a file: `@anna`,
//! `me@home.org` and `@types/node` stay the words they are.

use chuck_win::names::slashed;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// A file or folder to choose (a folder ends with a `/`).
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub path: String,
    pub changed: Option<SystemTime>,
}

/// Everything in a folder worth choosing; what is built or installed isn't. A home or a disk full of files is looked
/// through for so long only, from the top down.
pub fn names(root: &Path, most: Duration) -> Vec<Name> {
    const MOST: usize = 60_000;
    let (t0, mut out, mut next) = (Instant::now(), Vec::new(), std::collections::VecDeque::from([(root.to_path_buf(), 0u8)]));
    let home = std::env::var_os("HOME").map(PathBuf::from);
    while let Some((dir, deep)) = next.pop_front() {
        // (what programs keep for themselves in a home is not in the list, but can be typed)
        let hides = home.as_deref() == Some(dir.as_path());
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && crate::snapshot::SKIP.contains(&n.as_str()) || hides && n.starts_with('.') || n.chars().any(char::is_control) {
                continue;
            }
            let p = e.path();
            let Some(rel) = p.strip_prefix(root).ok().filter(|r| r.to_str().is_some()).map(slashed) else { continue };
            if kind.is_dir() && deep < 24 {
                next.push_back((p.clone(), deep + 1));
            }
            out.push(Name { path: if kind.is_dir() { format!("{rel}/") } else { rel }, changed: e.metadata().and_then(|m| m.modified()).ok() });
        }
        if out.len() > MOST || t0.elapsed() > most {
            break;
        }
    }
    out
}

/// How well `typed` (small letters) fits a path: less is better. None: not at all.
fn fit(path: &str, typed: &str) -> Option<(u32, usize)> {
    let low = path.to_lowercase();
    let bare = low.trim_end_matches('/');
    let name = bare.rsplit('/').next().unwrap_or(bare);
    let begins_word = |s: &str| s.match_indices(typed).any(|(i, _)| i == 0 || !s[..i].ends_with(char::is_alphanumeric));
    let how = if name == typed || bare == typed.trim_end_matches('/') {
        0
    } else if name.starts_with(typed) {
        1
    } else if begins_word(name) {
        2
    } else if name.contains(typed) {
        3
    } else if begins_word(&low) {
        4
    } else if low.contains(typed) {
        5
    } else {
        // its letters in this order, close together: `srmn` is src/main.rs
        let (mut at, mut gaps, mut from) = (low.char_indices(), 0, None);
        for c in typed.chars() {
            let (i, _) = at.by_ref().inspect(|_| gaps += 1).find(|(_, x)| *x == c)?;
            from = from.or(Some(i));
            if from == Some(i) {
                gaps = 0;
            }
        }
        if gaps > 3 * typed.len() { return None }
        6 + gaps as u32 / 4
    };
    Some((how, low.len()))
}

/// What fits what is typed after the @, the best first. With nothing typed yet: what was changed last.
pub fn matching(all: &[Name], root: &Path, typed: &str, most: usize) -> Vec<String> {
    // (on Windows a path has its strokes the other way, and may begin with a drive)
    let typed = &if cfg!(windows) { typed.replace('\\', "/") } else { typed.to_string() }[..];
    let drive = cfg!(windows) && typed.as_bytes().get(1..3) == Some(b":/") && typed.as_bytes()[0].is_ascii_alphabetic();
    // (a place outside: what is in it)
    if drive || typed.starts_with(['/', '~']) || typed.starts_with("..") {
        let (dir, begun) = typed.rsplit_once('/').map_or((typed, ""), |(d, b)| (d, b));
        let Some(at) = place(root, &if dir.is_empty() || drive { format!("{dir}/") } else { dir.to_string() }) else { return Vec::new() };
        let mut out: Vec<String> = std::fs::read_dir(at).into_iter().flatten().flatten().take(20_000).filter_map(|e| {
            let n = e.file_name().into_string().ok()?;
            (n.to_lowercase().starts_with(&begun.to_lowercase()) && (begun.starts_with('.') || !n.starts_with('.')))
                .then(|| format!("{dir}/{n}{}", if e.path().is_dir() { "/" } else { "" }))
        }).collect();
        out.sort_by_key(|p| (!p.ends_with('/'), p.to_lowercase()));
        out.truncate(most);
        return out;
    }
    if typed.is_empty() {
        let mut files: Vec<&Name> = all.iter().filter(|n| !n.path.ends_with('/') && !n.path.split('/').any(|p| p.starts_with('.'))).collect();
        files.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| a.path.cmp(&b.path)));
        return files.into_iter().take(most).map(|n| n.path.clone()).collect();
    }
    let typed = typed.trim_start_matches("./").to_lowercase();
    // (`src/`: what is in it)
    let mut found: Vec<((u32, usize), &str)> = all.iter().filter(|n| !typed.ends_with('/') || n.path.to_lowercase() != typed).filter_map(|n| Some((fit(&n.path, &typed)?, n.path.as_str()))).collect();
    found.sort();
    // (letters strewn over a path are a guess: only where nothing else fits)
    if found.first().is_some_and(|f| f.0 .0 < 6) {
        found.retain(|f| f.0 .0 < 6);
    }
    found.into_iter().take(most).map(|f| f.1.to_string()).collect()
}

/// As it is written in a message.
pub fn written(path: &str) -> String {
    if path.contains(char::is_whitespace) { format!("@\"{path}\"") } else { format!("@{path}") }
}

/// How a message names a file that is somewhere on this computer: from the folder it is about, when it is in there.
pub fn called(root: &Path, p: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.parent().is_some());
    let name = match (p.strip_prefix(root), home.as_ref().and_then(|h| p.strip_prefix(h).ok())) {
        (Ok(r), _) if !r.as_os_str().is_empty() => slashed(r),
        (_, Some(r)) if !r.as_os_str().is_empty() => format!("~/{}", slashed(r)),
        _ => slashed(p),
    };
    written(&if p.is_dir() && !name.ends_with('/') { name + "/" } else { name })
}

/// Chuck is opened with these (`chuck .`, "Ask Chuck" in a file manager). -> where it works, and what is asked about: one
/// folder is where; files are asked about in the project they are in, else in the home.
pub fn opened(all: &[PathBuf], home: &Path) -> (PathBuf, Vec<PathBuf>) {
    if let [d] = all {
        if d.is_dir() {
            return (d.clone(), Vec::new());
        }
    }
    const ROOT: &[&str] = &[".git", "Cargo.toml", "package.json", "pyproject.toml", "setup.py", "requirements.txt", "go.mod", "Makefile", "CMakeLists.txt", "meson.build", "composer.json", "Gemfile",
        "pom.xml", "build.gradle", "build.gradle.kts", "CHUCK.md", "AGENTS.md", "CLAUDE.md"];
    // (the outermost with a .git, else the nearest that looks like a project; never the home itself, nor what is around it)
    let around = |p: &Path| p.ancestors().skip(1).take_while(|a| *a != home && !home.starts_with(a) && a.parent().is_some()).map(Path::to_path_buf).collect::<Vec<_>>();
    let mut same: Option<Vec<PathBuf>> = None;
    for p in all {
        let mut a = around(p);
        a.retain(|d| same.as_ref().is_none_or(|s| s.contains(d)));
        same = Some(a);
    }
    let same = same.unwrap_or_default();
    let at = same.iter().find(|d| d.join(".git").exists()).or_else(|| same.iter().find(|d| ROOT.iter().any(|r| d.join(r).exists())));
    (at.cloned().unwrap_or_else(|| home.to_path_buf()), all.to_vec())
}

/// The @ word that is being typed right before `upto` (a place in `text`). -> where it begins, and what is typed of the name
pub fn typing(text: &str, upto: usize) -> Option<(usize, &str)> {
    let before = text.get(..upto)?;
    let line = before.rfind('\n').map_or(0, |i| i + 1);
    let at = before[line..].rfind('@')? + line;
    if !starts(before, at) {
        return None;
    }
    let of = &before[at + 1..];
    match of.strip_prefix('"') {
        Some(q) => (!q.contains('"')).then_some((at, q)),
        None => (!of.contains(char::is_whitespace)).then_some((at, of)),
    }
}

fn starts(text: &str, at: usize) -> bool {
    text[..at].chars().next_back().is_none_or(|c| c.is_whitespace() || matches!(c, '(' | '[' | '{' | '"' | '\'' | ',' | ';' | ':' | '`' | '*'))
}

fn place(root: &Path, path: &str) -> Option<PathBuf> {
    Some(match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => PathBuf::from(std::env::var_os("HOME")?).join(rest.trim_start_matches('/')),
        Some(_) => return None,
        None => root.join(path),
    })
}

/// A file a message names.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    /// What stands after the @, with the lines meant, when some are (`src/a.rs:10-20`).
    pub spec: String,
    pub path: PathBuf,
    /// The lines, as they are asked for after a name (`:10-20`, or nothing).
    pub lines: String,
}

/// The files and folders `text` names, each once.
pub fn named(root: &Path, text: &str) -> Vec<Named> {
    static LINES: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let lines = LINES.get_or_init(|| regex::Regex::new(r"^(.+?)(?:#L|:L?)(\d+)(?:[-:]L?(\d+))?$").expect("a fixed pattern"));
    let mut out: Vec<Named> = Vec::new();
    for (at, _) in text.match_indices('@').filter(|(i, _)| starts(text, *i)) {
        let rest = &text[at + 1..];
        let mut spec = match rest.strip_prefix('"') {
            Some(q) => match q.split(['"', '\n']).next() { Some(s) if q[s.len()..].starts_with('"') => s, _ => continue },
            None => rest.split(char::is_whitespace).next().unwrap_or(""),
        };
        // (the end of the sentence isn't a part of the name, unless there is such a file)
        while !spec.is_empty() {
            // (Windows leaves the dot at the end of a name out: `a.rs.` would be there as well)
            let there = |p: &str| place(root, p).filter(|_| !cfg!(windows) || !p.ends_with(['.', ' '])).filter(|p| p.exists());
            let found = there(spec).map(|p| (p, String::new())).or_else(|| {
                let c = lines.captures(spec)?;
                let to = c.get(3).map_or(String::new(), |e| format!("-{}", e.as_str()));
                Some((there(c.get(1)?.as_str()).filter(|p| p.is_file())?, format!(":{}{to}", &c[2])))
            });
            if let Some((path, lines)) = found {
                if !out.iter().any(|n| n.path == path && n.lines == lines) && out.len() < 40 {
                    out.push(Named { spec: spec.to_string(), path, lines });
                }
                break;
            }
            match spec.chars().next_back() {
                Some(c) if !c.is_alphanumeric() && c != '/' => spec = &spec[..spec.len() - c.len_utf8()],
                _ => break,
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opened_with_files_it_works_where_they_belong() {
        let h = std::env::temp_dir().join(format!("chuck-opened-{}", std::process::id()));
        for f in ["code/shop/.git/HEAD", "code/shop/web/package.json", "code/shop/web/a.js", "code/shop/b.rs", "code/toy/setup.py", "code/toy/src/t.py", "Documents/letter.odt", "Documents/bill.pdf"] {
            std::fs::create_dir_all(h.join(f).parent().unwrap()).unwrap();
            std::fs::write(h.join(f), "").unwrap();
        }
        let o = |all: &[&str]| { let (at, files) = opened(&all.iter().map(|a| h.join(a)).collect::<Vec<_>>(), &h); (at.strip_prefix(&h).unwrap().display().to_string(), files.len()) };
        assert_eq!(o(&["code/shop"]), ("code/shop".into(), 0));
        assert_eq!(o(&["Documents"]), ("Documents".into(), 0));
        assert_eq!(o(&["code/shop/web/a.js"]), ("code/shop".into(), 1));
        assert_eq!(o(&["code/shop/web/a.js", "code/shop/b.rs"]), ("code/shop".into(), 2));
        assert_eq!(o(&["code/toy/src/t.py"]), ("code/toy".into(), 1));
        assert_eq!(o(&["code/toy/src/t.py", "code/shop/b.rs"]), ("".into(), 2));
        assert_eq!(o(&["Documents/letter.odt", "Documents/bill.pdf"]), ("".into(), 2));
        assert_eq!(o(&["code/shop", "Documents"]), ("".into(), 2));
        assert_eq!(opened(&[PathBuf::from("/etc/hostname")], &h).0, h);
        std::fs::remove_dir_all(&h).unwrap();
    }

    #[test]
    fn a_name_is_found_as_it_is_typed_and_only_a_file_is_one() {
        let d = std::env::temp_dir().join(format!("chuck-named-{}", std::process::id()));
        for f in ["src/main.rs", "src/window/main_menu.rs", "src/lib.rs", "docs/Read me.md", "node_modules/x/main.js", ".github/ci.yml", "domain.txt", "a.b.", "naïve/ü.txt"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, f).unwrap();
        }
        let old = SystemTime::now() - Duration::from_secs(5000);
        for f in ["src/lib.rs", "src/window/main_menu.rs", "domain.txt", "a.b.", "naïve/ü.txt"] {
            std::fs::File::options().write(true).open(d.join(f)).unwrap().set_modified(old).unwrap();
        }
        let all = names(&d, Duration::from_secs(5));
        assert!(!all.iter().any(|n| n.path.contains("node_modules")) && all.iter().any(|n| n.path == "src/window/"), "{all:?}");
        let m = |t: &str| matching(&all, &d, t, 8);
        assert_eq!(m("main"), ["src/main.rs", "src/window/main_menu.rs", "domain.txt"]);
        assert_eq!(m("win")[0], "src/window/");
        assert_eq!(m("SRC/ma"), ["src/main.rs"]);
        assert_eq!(m("src/")[..2], ["src/lib.rs", "src/main.rs"]);
        assert_eq!(m("srmn")[0], "src/main.rs");
        assert_eq!(m("read"), ["docs/Read me.md"]);
        assert_eq!(m("ü")[0], "naïve/ü.txt");
        assert!(m("zzz").is_empty());
        assert_eq!(m("").len(), 7, "files, not hidden ones: {:?}", m(""));
        assert!(m("")[..2].iter().all(|f| ["src/main.rs", "docs/Read me.md"].contains(&f.as_str())), "the newest first: {:?}", m(""));
        let there = slashed(&d);
        assert_eq!(m(&format!("{there}/sr")), [format!("{there}/src/")]);
        assert_eq!(matching(&all, &d.join("src"), "../doc", 8), ["../docs/"]);

        assert_eq!(typing("look at @src/ma", 15), Some((8, "src/ma")));
        assert_eq!(typing("@", 1), Some((0, "")));
        assert_eq!(typing("(@\"Read m", 9), Some((1, "Read m")));
        assert_eq!(typing("me@home", 7), None);
        assert_eq!(typing("@src/main.rs and", 16), None);
        assert_eq!(typing("@a\nb", 4), None);
        assert_eq!((written("a.rs"), written("a b.rs")), ("@a.rs".into(), "@\"a b.rs\"".into()));

        assert_eq!(called(&d, &d.join("docs/Read me.md")), "@\"docs/Read me.md\"");
        assert_eq!(called(&d, &d.join("src")), "@src/");
        assert_eq!(called(&d.join("docs"), &d.join("src/lib.rs")), format!("@{there}/src/lib.rs"));

        let of = |t: &str| named(&d, t).into_iter().map(|n| format!("{}|{}", n.path.strip_prefix(&d).unwrap().display(), n.lines)).collect::<Vec<_>>();
        assert_eq!(of("make @src/main.rs shorter, like @src/lib.rs."), ["src/main.rs|", "src/lib.rs|"]);
        assert_eq!(of("(@src/main.rs:10-20), @src/lib.rs#L5, @src/lib.rs:7:9 and @\"docs/Read me.md\"!"), ["src/main.rs|:10-20", "src/lib.rs|:5", "src/lib.rs|:7-9", "docs/Read me.md|"]);
        assert_eq!(of("what is in @src/ and @src/window?"), ["src/|", "src/window|"].map(|s| s.replace("src/|", "src|")));
        assert_eq!(of("@a.b. it is"), [if cfg!(windows) { "a.b|" } else { "a.b.|" }]);
        assert!(of("ask @anna, me@src/main.rs, npm i @types/node @nothing.txt @ @\"docs/Read me.md").is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
