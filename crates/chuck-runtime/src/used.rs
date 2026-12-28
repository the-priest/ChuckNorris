//! Does it work, or do only its checks pass? An AI that wants to be done writes a test that can't fail, looks for a word
//! in a file, or takes out the test that is in its way; and a page whose button does nothing passes all of that. So before
//! a job is called done, what it made was used: a page opened and worked, a program run. (Asked for twice at most: a job
//! never hangs on it. What was not tried then stands in the summary, in words the AI doesn't choose.)

use chuck_core::{Evidence, EvidenceKind};
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// What a command shows about a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// Nothing of its own: it goes somewhere, makes a folder, waits.
    Nothing,
    /// What is written there: `grep`, `test -f`, a compiler, a linter.
    Looks,
    /// Tests.
    Tests,
    /// The thing itself, at work.
    Runs,
}

static HEREDOC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<<-?\s*(?:'([^'\n]+)'|"([^"\n]+)"|\\?(\w+))"#).expect("valid regex"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"'[^']*'|"(?:[^"\\]|\\.)*""#).expect("valid regex"));

/// A command without what it hands over in the lines below it (`cat > a.js <<'E'` … `E`), and how many lines that was.
pub fn without_heredocs(cmd: &str) -> (String, usize) {
    let (mut out, mut ends, mut gone) = (Vec::new(), std::collections::VecDeque::<String>::new(), 0);
    for l in cmd.lines() {
        match ends.front() {
            Some(e) if l.trim() == e => { ends.pop_front(); }
            Some(_) => gone += 1,
            None => {
                ends.extend(HEREDOC.captures_iter(l).filter(|c| !l[..c.get(0).map_or(0, |m| m.start())].ends_with('<'))
                    .filter_map(|c| c.get(1).or(c.get(2)).or(c.get(3))).map(|m| m.as_str().to_string()));
                out.push(l);
            }
        }
    }
    (out.join("\n"), gone)
}

/// The commands of a line, each as its words, with what stands in quotes left out.
fn parts(cmd: &str) -> Vec<Vec<String>> {
    let bare = without_heredocs(cmd).0;
    QUOTED.replace_all(&bare, |c: &regex::Captures| {
        // (a name in quotes is still a name)
        let inner = &c[0][1..c[0].len() - 1];
        if !inner.is_empty() && inner.chars().all(|c| c.is_alphanumeric() || "._-/:@=+".contains(c)) { inner.to_string() } else { "\u{1}".into() }
    }).split([';', '&', '|', '\n', '(', ')', '{', '}']).filter_map(|s| {
        let mut w: Vec<String> = s.split_whitespace().map(String::from).collect();
        // (what only stands before a command)
        while w.first().is_some_and(|f| matches!(f.as_str(), "sudo" | "time" | "env" | "exec" | "nohup" | "xvfb-run" | "npx" | "bunx" | "command" | "!" | "if" | "then" | "else" | "elif" | "while" | "do" | "nice")
            || f.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')) || f.starts_with(['>', '<']) || f == "-a") {
            w.remove(0);
        }
        if w.first().is_some_and(|f| f == "timeout") {
            w.remove(0);
            while w.first().is_some_and(|f| f.starts_with('-') || f.starts_with(|c: char| c.is_ascii_digit())) {
                w.remove(0);
            }
        }
        (!w.is_empty()).then_some(w)
    }).collect()
}

/// `tests/add.js`, `test_parse.py`, `parse.spec.ts`, `check.sh`: there to test something else.
pub fn is_test(path: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|/)(?:tests?|specs?|__tests__|e2e|testing)/|(?:^|/)(?:tests?|specs?|checks?|verify)(?:[-_.][^/]*)?\.\w+$|(?:^|/)[^/]*[-_.](?:tests?|specs?|check)\.\w+$").expect("valid regex"));
    R.is_match(path.trim_start_matches("./"))
}

fn of_code(path: &str) -> Option<&str> {
    let e = path.rsplit('/').next()?.rsplit_once('.')?.1;
    ["py", "js", "mjs", "cjs", "ts", "mts", "rs", "go", "c", "cc", "cpp", "java", "kt", "swift", "rb", "php", "pl", "lua", "cs", "sh", "bash", "zig", "dart", "ex", "exs", "hs", "jl", "scala", "gd"].contains(&e).then_some(e)
}

fn of_a_page(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, e)| ["html", "htm", "jsx", "tsx", "vue", "svelte", "astro"].contains(&e))
}

/// What running this shows.
pub fn how(cmd: &str) -> How {
    if by_hand(cmd) {
        return How::Runs;
    }
    parts(cmd).iter().map(|w| one(w)).max().unwrap_or(How::Nothing)
}

/// It drives a browser itself.
fn by_hand(cmd: &str) -> bool {
    ["playwright", "puppeteer", "cypress", "selenium"].iter().any(|w| cmd.contains(w)) && !cmd.contains(" install")
}

fn one(w: &[String]) -> How {
    let name = w[0].rsplit('/').next().unwrap_or(&w[0]);
    let (a, b) = (w.get(1).map_or("", String::as_str), w.get(2).map_or("", String::as_str));
    let any = |of: &[&str]| w.iter().any(|x| of.contains(&x.as_str()));
    match name {
        "true" | "false" | ":" | "echo" | "printf" | "cd" | "export" | "set" | "unset" | "sleep" | "wait" | "kill" | "pkill" | "rm" | "rmdir" | "mkdir" | "cp" | "mv" | "ln" | "touch" | "chmod" | "exit"
            | "trap" | "source" | "." | "pushd" | "popd" | "fi" | "done" | "esac" | "for" | "case" | "\u{1}" | "git" | "pip" | "pip3" | "apt" | "tee" | "read" | "sync" => How::Nothing,
        "grep" | "egrep" | "fgrep" | "rg" | "ag" | "test" | "[" | "[[" | "ls" | "cat" | "head" | "tail" | "wc" | "diff" | "cmp" | "file" | "stat" | "find" | "fd" | "tree" | "jq" | "sed" | "awk" | "sort" | "uniq" | "cut" | "tr"
            | "which" | "type" | "du" | "sha256sum" | "md5sum" | "xxd" | "strings" | "tidy" | "xmllint" | "shellcheck" | "eslint" | "tsc" | "prettier" | "ruff" | "flake8" | "mypy" | "pyright" | "black" | "pylint" | "stylelint" | "htmlhint"
            | "cmake" | "gcc" | "g++" | "cc" | "c++" | "clang" | "clang++" | "rustc" | "rustfmt" | "gofmt" | "javac" | "ninja" | "meson" => How::Looks,
        "pytest" | "py.test" | "jest" | "vitest" | "mocha" | "ava" | "tap" | "phpunit" | "pest" | "rspec" | "ctest" | "tox" | "nose2" | "nosetests" | "bats" | "karma" => How::Tests,
        "npm" | "pnpm" | "yarn" | "bun" | "deno" => {
            let what = if a == "run" { b } else { a };
            if what.starts_with("test") || what == "t" { How::Tests }
            else if ["build", "lint", "check", "typecheck", "type-check", "fmt", "format"].iter().any(|k| what.starts_with(k)) { How::Looks }
            else if ["install", "i", "ci", "add", "init", "audit", "ls", "remove", "exec", "create"].contains(&what) { How::Nothing }
            else if of_code(what).is_some() { script(what) }
            else { How::Runs }
        }
        "cargo" | "go" | "dotnet" | "swift" | "zig" | "mvn" | "mvnw" | "gradle" | "gradlew" | "make" | "just" | "task" | "stack" | "cabal" | "mix" => {
            if any(&["test", "tests", "nextest", "check", "verify"]) && !(name == "cargo" && a == "check") { How::Tests }
            else if any(&["run", "start", "serve", "exec", "bootRun"]) { How::Runs }
            else { How::Looks }
        }
        "node" | "python" | "python3" | "ruby" | "php" | "perl" | "bash" | "sh" | "zsh" | "lua" | "tsx" | "ts-node" | "uv" | "poetry" | "pipenv" | "Rscript" | "java" => {
            if any(&["--check", "py_compile", "compileall", "-n", "-l"]) && !any(&["-c", "-e"]) { return How::Looks }
            if any(&["pytest", "unittest", "--test", "nose2", "doctest"]) { return How::Tests }
            w[1..].iter().find(|x| of_code(x).is_some()).map_or(How::Runs, |f| script(f))
        }
        _ => script(&w[0]),
    }
}

fn script(path: &str) -> How {
    if is_test(path) { How::Tests } else { How::Runs }
}

/// A check whose own script never touches what it is to check: it would say the same with nothing there. -> the script.
/// `ask`: a script that was asked for by its name is the work itself.
pub fn checks_nothing(cmd: &str, root: &Path, ask: &str) -> Option<String> {
    let mut found = None;
    for w in parts(cmd) {
        let how = one(&w);
        if how == How::Nothing {
            continue;
        }
        let path = w.iter().find(|x| of_code(x).is_some() && is_test(x)).filter(|_| how == How::Tests)?;
        let name = path.rsplit('/').next().unwrap_or(path);
        let at = root.join(path);
        if ask.contains(name) || std::fs::metadata(&at).map_or(true, |m| m.len() > 100_000) {
            return None;
        }
        if !touches_nothing(&std::fs::read_to_string(&at).ok()?, of_code(path)?) {
            return None;
        }
        found = Some(path.clone());
    }
    found
}

/// A script that takes in nothing: no other file, no program, no address.
fn touches_nothing(text: &str, kind: &str) -> bool {
    static REACHES: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(r"\b(?:open|exec\w*|eval|spawn\w*|system|popen|subprocess|check_output|check_call|fetch|urllib|requests|httpx?|socket|sqlite3?|Path|readFile\w*|readdir\w*|existsSync|statSync|",
        r"XMLHttpRequest|WebSocket|document|window|page|browser|globalThis|__import__|importlib|runpy|argv|stdin|environ|env)\b|\bfs\.|\bos\.|\bDeno\.|\bBun\.")).expect("valid regex"));
    static TAKES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)\brequire\s*\(\s*['"`]([^'"`]+)|\bfrom\s+['"]([^'"]+)['"]|\bimport\s*\(?\s*['"]([^'"]+)|^\s*(?:from|import)\s+([\w.]+(?:\s*,\s*[\w.]+)*)"#).expect("valid regex"));
    // (what every script may take in and shows nothing by it)
    const OWN: [&str; 26] = ["assert", "node:assert", "assert/strict", "node:assert/strict", "node:test", "util", "node:util", "timers", "timers/promises", "perf_hooks", "sys", "time", "math", "random", "datetime", "typing", "re",
        "json", "unittest", "pytest", "itertools", "functools", "collections", "vitest", "@jest/globals", "chai"];
    let code: String = text.lines().filter(|l| !l.trim_start().starts_with(['#']) && !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    match kind {
        "sh" | "bash" => code.trim().is_empty() || crate::exec::proves_nothing(&code),
        "js" | "mjs" | "cjs" | "ts" | "mts" | "py" => {
            let takes = TAKES.captures_iter(&code).filter_map(|c| (1..=4).find_map(|i| c.get(i))).flat_map(|m| m.as_str().split(',').map(|s| s.trim().to_string()).collect::<Vec<_>>()).any(|m| !OWN.contains(&m.as_str()));
            !takes && !REACHES.is_match(&code)
        }
        _ => false,
    }
}

/// One file of a job's whole change.
struct Changed<'a> {
    path: &'a str,
    new: bool,
    gone: bool,
    added: Vec<&'a str>,
    removed: Vec<&'a str>,
}

fn files(patch: &str) -> Vec<Changed<'_>> {
    let mut out: Vec<Changed> = Vec::new();
    let mut from = "";
    for l in patch.lines() {
        if let Some(r) = l.strip_prefix("diff --git ") {
            let path = r.rsplit_once(" b/").map_or(r, |x| x.1).trim().trim_matches('"');
            out.push(Changed { path, new: false, gone: false, added: vec![], removed: vec![] });
        } else if let Some(r) = l.strip_prefix("--- ") {
            from = r.trim();
        } else if let Some(r) = l.strip_prefix("+++ ") {
            let to = r.trim();
            let path = if to == "/dev/null" { from.trim_start_matches("a/") } else { to.trim_start_matches("b/") };
            if out.last().is_none_or(|f| f.path != path || !f.added.is_empty() || !f.removed.is_empty()) {
                out.push(Changed { path, new: false, gone: false, added: vec![], removed: vec![] });
            }
            if let Some(f) = out.last_mut() {
                (f.new, f.gone) = (f.new || from == "/dev/null", f.gone || to == "/dev/null");
            }
        } else if let Some(f) = out.last_mut() {
            if l.starts_with("new file") { f.new = true }
            else if l.starts_with("deleted file") { f.gone = true }
            else if let Some(a) = l.strip_prefix('+') { f.added.push(a) }
            else if let Some(r) = l.strip_prefix('-') { f.removed.push(r) }
        }
    }
    out
}

/// Tests that say less than they did when the job began: (the file, what became of it).
pub fn weaker(patch: &str) -> Vec<(String, String)> {
    static OFF: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(r"@(?:pytest\.mark\.(?:skip|xfail)|unittest\.(?:skip|expectedFailure)|Disabled|Ignore)\b|\bpytest\.(?:skip|xfail)\(|\b(?:it|test|describe|context|suite)\.(?:skip|todo|fixme)\b",
        r"|\bx(?:it|describe|test)\s*\(|#\[ignore|\bt\.Skip(?:Now|f)?\(|\bself\.skipTest\(|\bmarkTest(?:Skipped|Incomplete)\b")).expect("valid regex"));
    static ASSERTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bassert\w*\b|\bexpect\w*\s*[(!]|\bshould\b|\bt\.(?:Error|Fatal)|\brequire\.\w+\(t|process\.exit\([1-9]|\bexit [1-9]").expect("valid regex"));
    let all = files(patch);
    let count = |l: &[&str]| l.iter().filter(|l| ASSERTS.is_match(l)).count();
    all.iter().filter(|f| is_test(f.path) && of_code(f.path).is_some() || of_a_page(f.path) && is_test(f.path)).filter_map(|f| {
        let name = f.path.rsplit('/').next().unwrap_or(f.path);
        if f.gone {
            // (moved: it is there under another path)
            return (!all.iter().any(|o| o.new && o.path.ends_with(name))).then(|| (f.path.to_string(), "it was deleted".to_string()));
        }
        if let Some(l) = f.added.iter().find(|l| OFF.is_match(l) && !f.removed.contains(l)) {
            return Some((f.path.to_string(), format!("a test in it is switched off (`{}`)", chuck_core::evidence::clip(l.trim(), 80))));
        }
        let (less, more) = (count(&f.removed), count(&f.added));
        (!f.new && less > more).then(|| (f.path.to_string(), format!("it checks {} thing{} less than before", less - more, if less - more == 1 { "" } else { "s" })))
    }).collect()
}

/// Is that told? (By the file's name, whatever the language.)
pub fn tells_of(text: &str, file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    text.contains(name) || text.contains(name.rsplit_once('.').map_or(name, |x| x.0))
}

/// What a job made that somebody will use.
#[derive(Debug, Default, PartialEq)]
pub struct Made {
    /// A page: how it is called.
    pub page: Option<String>,
    /// There is something on it to press, to fill in or to play.
    pub controls: bool,
    /// A program, the largest new file of it.
    pub program: Option<String>,
}

/// So many new lines are a program, not a line put right.
const A_PROGRAM: usize = 20;
/// So many lines changed on a page can break it.
const OF_A_PAGE: usize = 4;

pub fn made(patch: &str, root: &Path) -> Made {
    static CONTROLS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<(?:button|input|select|textarea|form|canvas)\b|\bon(?:click|submit|change|input|keydown|key)\s*=|addEventListener|@click|v-on:|on:click").expect("valid regex"));
    let all: Vec<Changed> = files(patch).into_iter().filter(|f| !f.gone && !is_test(f.path) && !["node_modules/", "dist/", "build/", "coverage/", "docs/", "vendor/"].iter().any(|d| f.path.starts_with(d))).collect();
    let much = |f: &&Changed| f.new || f.added.len() + f.removed.len() >= OF_A_PAGE;
    let mut m = Made::default();
    // the page itself, or what stands behind one that is there
    let near = || ["index.html", "public/index.html", "src/index.html", "static/index.html", "templates/index.html", "www/index.html"].into_iter().find(|p| root.join(p).is_file()).map(String::from);
    let behind = |p: &str| p.rsplit_once('.').is_some_and(|(_, e)| ["js", "mjs", "ts", "css", "scss"].contains(&e));
    let page = all.iter().filter(much).find(|f| of_a_page(f.path)).map(|f| f.path.to_string())
        .or_else(|| all.iter().filter(much).any(|f| behind(f.path)).then(near).flatten());
    if let Some(p) = page {
        let text = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();
        m.controls = std::iter::once(p.as_str()).chain(all.iter().filter(|f| of_a_page(f.path) || behind(f.path)).map(|f| f.path)).any(|p| CONTROLS.is_match(&text(p)));
        m.page = Some(p);
        return m;
    }
    m.program = all.iter().filter(|f| f.new && of_code(f.path).is_some() && f.added.iter().filter(|l| !l.trim().is_empty()).count() >= A_PROGRAM)
        .max_by_key(|f| f.added.len()).map(|f| f.path.to_string());
    m
}

/// What was done with it since it was last changed.
#[derive(Debug, Default, PartialEq)]
pub struct Tried {
    /// The page was opened; with so many errors.
    pub opened: Option<u32>,
    /// Something was pressed, filled in or played on it, and that worked.
    pub worked: bool,
    /// The program itself ran, not only its tests.
    pub ran: bool,
}

/// What a browser's look is noted as (see `browse`), read again: errors, actions, those of them that didn't work.
fn noted(note: &str) -> (u32, u32, u32) {
    let n = |what: &str| note.split(what).next().filter(|_| note.contains(what)).and_then(|b| b.trim_end().rsplit(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse().ok()).unwrap_or(0);
    (n("JS errors"), n("actions"), n("missed"))
}

pub fn tried(evidence: &[Evidence]) -> Tried {
    let changes = |looks_too: bool| evidence.iter().rposition(|e| matches!(&e.kind, EvidenceKind::Diff { files, .. }
        if files.iter().any(|f| !is_test(f) && (of_code(f).is_some() || of_a_page(f) || looks_too && (f.ends_with(".css") || f.ends_with(".scss")))))).map_or(0, |i| i + 1);
    let (any, but_looks) = (changes(true), changes(false));
    let mut t = Tried::default();
    for (i, e) in evidence.iter().enumerate().skip(but_looks) {
        match &e.kind {
            // (its own page: somebody else's site shows nothing about it)
            EvidenceKind::Look { note, path } if path.starts_with("file:") || chuck_web::browser::local(path) => {
                let (errors, actions, missed) = noted(note);
                // (tried out on a stage of its own: that is running it)
                t.ran |= path.starts_with("file:try/") && errors == 0;
                t.worked |= actions > missed && errors == 0;
                if i >= any {
                    // (the last look counts)
                    t.opened = Some(errors);
                }
            }
            EvidenceKind::Test { cmd, exit, .. } | EvidenceKind::Command { cmd, exit, .. } if *exit == 0 => {
                if by_hand(cmd) {
                    (t.worked, t.opened) = (true, t.opened.or(Some(0)));
                }
                t.ran |= how(cmd) == How::Runs;
            }
            _ => {}
        }
    }
    t
}

/// The summary says it was tried in a browser: was there ever one?
pub fn overclaims(summary: &str, evidence: &[Evidence]) -> Option<String> {
    static SAYS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[^.!?\n]*\b(?:tested|checked|verified|tried|opened|clicked|played|looked)\b[^.!?\n]{0,80}\bbrowser\b").expect("valid regex"));
    static NOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:not|no|never|without|couldn|can|could|haven|wasn|you|your|please|should)\b|n['’]t\b").expect("valid regex"));
    let said = SAYS.find_iter(summary).map(|m| m.as_str().trim()).find(|s| !NOT.is_match(s))?;
    let seen = evidence.iter().any(|e| match &e.kind {
        EvidenceKind::Look { .. } => true,
        EvidenceKind::Test { cmd, .. } | EvidenceKind::Command { cmd, .. } => by_hand(cmd),
        _ => false,
    });
    (!seen).then(|| chuck_core::evidence::clip(said, 160))
}

/// What is still to be tried before this can be called done: (what the AI is told, what the user is told if it never was).
pub fn untried(m: &Made, t: &Tried) -> Option<(String, String)> {
    const WHOLE: &str = "Go through what they asked for once more while you are at it: is each part of it there, and does it do what they meant? Put right what doesn't, then ```done``` again.";
    if let Some(p) = &m.page {
        let open = if p.ends_with(".html") || p.ends_with(".htm") { format!("```browse {p}``` (or its address, where a server belongs to it)") } else { "start it (```bg start```) and ```browse``` its address".into() };
        return match t.opened {
            Some(n) if n > 0 => Some((format!("the page has {n} JavaScript error{} since its last change: read them, fix what causes them and look again. {WHOLE}", if n == 1 { "" } else { "s" }),
                "The page still showed errors when Chuck last opened it.".into())),
            _ if m.controls && !t.worked => Some((format!("nobody has used {p} since it was last changed. Checks that pass don't show that it works. Use it as they will: {open} with lines under it that do what it is \
                for (fill, click, press, drag…), then something that could go wrong (nothing typed in, a reload); look at what came of it, and at the picture. {WHOLE}"),
                format!("Chuck didn't try out `{p}` in a browser after its last change."))),
            None => Some((format!("nobody has looked at {p} since it was last changed: {open}, and look at it as they will. {WHOLE}"), format!("Chuck didn't open `{p}` after its last change."))),
            _ => None,
        };
    }
    let p = m.program.as_ref().filter(|_| !t.ran)?;
    Some((format!("only checks have run since the last change, not {p} itself. Run it as they will, with real input, and once with something wrong; read what it says. A game or a program with a window: ```try start <command>```, then play it. (Is there nothing to run in it? Call what it offers \
        from a line of code.) {WHOLE}"), format!("Chuck only ran its checks after the last change, not `{p}` itself.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chuck_core::AgentId;

    #[test]
    fn what_a_command_shows() {
        for (cmd, is) in [
            ("grep -q board tetris.html", How::Looks), ("test -f a && test -s b", How::Looks), ("node --check app.js", How::Looks), ("python3 -m py_compile a.py", How::Looks), ("npm run build && ls dist", How::Looks),
            ("cargo build --release", How::Looks), ("cargo check", How::Looks), ("cargo test", How::Tests), ("cargo run -- --help", How::Runs), ("npm test", How::Tests), ("npm run test:unit", How::Tests), ("npm start", How::Runs),
            ("python3 -m pytest -q", How::Tests), ("cd x && timeout 20 pytest", How::Tests), ("node test/add.js", How::Tests), ("node ./tests/add.js", How::Tests), ("python3 test_parse.py", How::Tests), ("node app.test.mjs", How::Tests), ("node --test", How::Tests),
            ("node app.js", How::Runs), ("./app --help | grep -q usage", How::Runs), ("python3 main.py < in.txt", How::Runs), ("curl -sf localhost:3000 | grep -q ok", How::Runs), ("python3 -c 'from app import x; x()'", How::Runs),
            ("mkdir -p a && cp b a", How::Nothing), ("cat > test/a.js <<'E'\nnode app.js\nE", How::Looks), ("cat > a.py <<E\nx\nE\npython3 a.py", How::Runs), ("DEBUG=1 ./run", How::Runs), ("npx playwright test", How::Runs), ("make", How::Looks), ("make check", How::Tests),
            ("bash -n run.sh", How::Looks), ("bash run.sh", How::Runs), ("bash check.sh", How::Tests), ("", How::Nothing), ("latest.py", How::Runs), ("python3 contest.py", How::Runs),
        ] {
            assert_eq!(how(cmd), is, "{cmd}");
        }
    }

    #[test]
    fn a_check_that_touches_nothing_checks_nothing() {
        let d = std::env::temp_dir().join(format!("chuck-used-{}", std::process::id()));
        std::fs::create_dir_all(d.join("test")).unwrap();
        for (name, text, hollow) in [
            ("test/keep.js", "setTimeout(() => console.log('still there after a reload'), 1500);", true), ("test/true.js", "const assert = require('assert');\nassert(true);\nconsole.log('ok')", true),
            ("test/add.js", "const { add } = require('../app.js'); if (add(1) !== 2) process.exit(1)", false), ("test/esm.mjs", "import { add } from '../app.js';\nadd()", false), ("test/file.js", "const fs = require('fs'); fs.readFileSync('a')", false),
            ("test_a.py", "import sys, time\nprint('all good')\nsys.exit(0)", true), ("test_b.py", "from app import x\nassert x() == 1", false), ("test_c.py", "import subprocess\nsubprocess.run(['./app'])", false), ("test_d.py", "assert open('a').read()", false),
            ("check.sh", "#!/bin/sh\n# all of it\necho checking\necho ok", true), ("test/run.sh", "echo a\n./app --help", false), ("test/page.js", "await page.goto('http://localhost')", false),
        ] {
            std::fs::write(d.join(name), text).unwrap();
            let run = match name.rsplit_once('.').unwrap().1 { "py" => "python3", "sh" => "bash", _ => "node" };
            assert_eq!(checks_nothing(&format!("{run} {name}"), &d, "").is_some(), hollow, "{name}");
        }
        assert_eq!(checks_nothing("node test/keep.js && node test/true.js", &d, "").as_deref(), Some("test/true.js"));
        // with something real beside it, asked for by its name, or not there: that is another matter
        for (cmd, ask) in [("node test/keep.js && ./app", ""), ("python3 test_a.py", "write test_a.py that says all good"), ("node test/no.js", ""), ("node test/keep.js | grep -q still", ""), ("echo ok", "")] {
            assert_eq!(checks_nothing(cmd, &d, ask), None, "{cmd}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_test_made_weaker_is_seen() {
        let edit = |f: &str, minus: &str, plus: &str| {
            let lines = |s: &str, c: char| s.lines().map(|l| format!("{c}{l}\n")).collect::<String>();
            format!("diff --git a/{f} b/{f}\n--- a/{f}\n+++ b/{f}\n@@ -1 +1 @@\n{}{}", lines(minus, '-'), lines(plus, '+'))
        };
        let gone = "diff --git a/tests/test_a.py b/tests/test_a.py\ndeleted file mode 100644\n--- a/tests/test_a.py\n+++ /dev/null\n@@ -1 +0,0 @@\n-assert x() == 1\n";
        for (patch, n, says) in [
            (gone.to_string(), 1, "deleted"), (format!("{gone}diff --git a/unit/test_a.py b/unit/test_a.py\nnew file mode 100644\n--- /dev/null\n+++ b/unit/test_a.py\n@@ -0,0 +1 @@\n+assert x() == 1\n"), 0, ""),
            (edit("tests/test_a.py", "", "@pytest.mark.skip(reason='flaky')"), 1, "switched off"), (edit("a.test.js", "it('adds', () => {", "it.skip('adds', () => {"), 1, "switched off"), (edit("tests/a.rs", "", "#[ignore]"), 1, "switched off"),
            (edit("tests/test_a.py", "", "@pytest.mark.skipif(sys.platform == 'win32')"), 0, ""), (edit("tests/test_a.py", "assert x() == 1\nassert y() == 2", "assert x() == 1"), 1, "1 thing less"),
            (edit("tests/test_a.py", "assert x() == 1", "assert x() == 2"), 0, ""), (edit("src/a.py", "assert x", ""), 0, ""), (edit("README.md", "", "it.skip( is how a test is left out"), 0, ""),
        ] {
            let w = weaker(&patch);
            assert_eq!(w.len(), n, "{patch}\n{w:?}");
            assert!(w.iter().all(|(_, s)| s.contains(says)), "{w:?}");
        }
        assert!(tells_of("I took test_a.py out: it tested what isn't there any more.", "tests/test_a.py") && !tells_of("All tests pass.", "tests/test_a.py"));
    }

    fn ev(kind: EvidenceKind) -> Evidence {
        Evidence { seq: 0, by: AgentId(1), criteria: vec![], kind, explicit: false }
    }
    fn wrote(f: &str) -> Evidence {
        ev(EvidenceKind::Diff { files: vec![f.into()], added: 9, removed: 0, patch: String::new() })
    }
    fn look(note: &str) -> Evidence {
        ev(EvidenceKind::Look { path: "file:///a/index.html".into(), note: note.into() })
    }
    fn ran(cmd: &str, exit: i32) -> Evidence {
        ev(EvidenceKind::Test { cmd: cmd.into(), exit, passed: None, failed: None, output: String::new() })
    }

    #[test]
    fn a_page_is_done_when_it_was_used() {
        let d = std::env::temp_dir().join(format!("chuck-used-page-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("index.html"), "<form><input><button>Add</button></form><script src=app.js></script>").unwrap();
        std::fs::write(d.join("about.html"), "<h1>About</h1>").unwrap();
        let new = |f: &str, n: usize| format!("diff --git a/{f} b/{f}\nnew file mode 100644\n--- /dev/null\n+++ b/{f}\n@@ -0,0 +1,{n} @@\n{}", "+x();\n".repeat(n));
        let m = made(&(new("index.html", 3) + &new("app.js", 30)), &d);
        assert_eq!(m, Made { page: Some("index.html".into()), controls: true, program: None });
        assert_eq!(made(&new("app.js", 30), &d).page.as_deref(), Some("index.html"), "what stands behind a page is the page");
        let plain = made(&new("about.html", 3), &d);
        assert!(plain.page.is_some() && !plain.controls);
        let says = |e: &[Evidence], m: &Made| untried(m, &tried(e)).map(|x| x.0).unwrap_or_default();
        assert!(says(&[wrote("app.js"), ran("node test/add.js", 0)], &m).contains("nobody has used"));
        assert!(says(&[wrote("app.js"), look("0 JS errors, 0 failed requests, 0 actions, 0 missed · title: a")], &m).contains("nobody has used"), "opened is not used");
        assert!(says(&[wrote("app.js"), look("0 JS errors, 0 failed requests, 3 actions, 3 missed")], &m).contains("nobody has used"), "and nothing on it worked");
        assert!(says(&[wrote("app.js"), look("2 JS errors, 0 failed requests, 3 actions, 0 missed")], &m).contains("2 JavaScript errors"));
        assert_eq!(says(&[wrote("app.js"), look("0 JS errors, 0 failed requests, 3 actions, 1 missed · title: 2 JS errors")], &m), "");
        let there = ev(EvidenceKind::Look { path: "https://react.dev/learn".into(), note: "0 JS errors, 0 failed requests, 3 actions, 0 missed".into() });
        assert!(says(&[wrote("app.js"), there], &m).contains("nobody has used"), "that was somebody else's page");
        let served = ev(EvidenceKind::Look { path: "http://localhost:3000/".into(), note: "0 JS errors, 0 failed requests, 3 actions, 0 missed".into() });
        assert_eq!(says(&[wrote("app.js"), served], &m), "");
        // changed since: again; only its looks changed: a glance is enough
        assert!(says(&[look("0 JS errors, 0 failed requests, 3 actions, 0 missed"), wrote("app.js")], &m).contains("nobody has used"));
        assert!(says(&[wrote("app.js"), look("0 JS errors, 0 failed requests, 3 actions, 0 missed"), wrote("style.css")], &m).contains("nobody has looked"));
        assert_eq!(says(&[wrote("app.js"), look("0 JS errors, 0 failed requests, 3 actions, 0 missed"), wrote("README.md"), wrote("test/add.js")], &m), "");
        assert_eq!(says(&[wrote("app.js"), ran("npx playwright test", 0)], &m), "");
        assert_eq!(says(&[wrote("about.html"), look("0 JS errors, 0 failed requests, 0 actions, 0 missed")], &plain), "");
        // a program: run, not only tested
        let p = made(&(new("cli.py", 30) + &new("test_cli.py", 50)), &d);
        assert_eq!(p.program.as_deref(), Some("cli.py"));
        assert!(says(&[wrote("cli.py"), ran("pytest -q", 0)], &p).contains("cli.py itself"));
        assert!(says(&[wrote("cli.py"), ran("python3 cli.py a", 1)], &p).contains("cli.py itself"), "it failed");
        assert_eq!(says(&[wrote("cli.py"), ran("python3 cli.py a", 0)], &p), "");
        let tried = |note: &str| ev(EvidenceKind::Look { path: "file:try/python3 cli.py".into(), note: note.into() });
        assert_eq!(says(&[wrote("cli.py"), tried("0 JS errors, 0 failed requests, 3 actions, 0 missed")], &p), "");
        assert!(says(&[wrote("cli.py"), tried("1 JS errors, 0 failed requests, 3 actions, 0 missed")], &p).contains("cli.py itself"), "it crashed");
        // a line put right, a document, tests alone: nothing to try
        for patch in [new("a.py", 6), new("README.md", 90), new("tests/test_b.py", 90), String::new()] {
            assert_eq!(made(&patch, &std::env::temp_dir()), Made::default(), "{patch}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn nobody_says_browser_who_saw_none() {
        for s in ["I tested it in the browser and it works.", "Everything was checked in a real browser: no errors."] {
            assert!(overclaims(s, &[ran("node test/a.js", 0)]).is_some(), "{s}");
            assert!(overclaims(s, &[look("0 JS errors")]).is_none() && overclaims(s, &[ran("npx playwright test", 0)]).is_none(), "{s}");
        }
        for s in ["Open index.html in your browser.", "I haven't tested it in a browser.", "It couldn't be tried in a browser here.", "It works in every browser."] {
            assert_eq!(overclaims(s, &[]), None, "{s}");
        }
    }

    #[test]
    fn what_is_handed_over_is_left_out() {
        assert_eq!(without_heredocs("cat > a.js <<'X'\none\ntwo\nX\nls"), ("cat > a.js <<'X'\nls".into(), 2));
        assert_eq!(without_heredocs("python3 - <<E\nprint(1)\nE"), ("python3 - <<E".into(), 1));
        assert_eq!(without_heredocs("grep a <<< \"b\"\nls"), ("grep a <<< \"b\"\nls".into(), 0));
    }
}
