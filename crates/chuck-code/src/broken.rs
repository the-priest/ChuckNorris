//! Can a file still be read after a change? Each language's own reader is
//! asked, where it is installed: Python, Node, rustfmt, gofmt, PHP, Ruby, the
//! shells, and ruff for a name that isn't there. None of them runs a line of
//! the file, and none reads the project's settings: it gets the text, and says
//! where it stops making sense.
//!
//! What was that way before the change isn't news: a template that is no JSON
//! yet, a file for a newer version than the one here.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Bigger ones are data, or came out of a machine.
const MOST: usize = 3 << 20;
/// (On Windows a program that wasn't used for a while is looked through by the virus scanner first.)
const PATIENCE: Duration = Duration::from_secs(if cfg!(windows) { 12 } else { 5 });

/// One thing that is wrong.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    /// 0: it didn't say.
    pub line: usize,
    pub what: String,
    /// The file can't be read at all; else it can, and would fail there.
    pub unreadable: bool,
}

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.line > 0 { write!(f, "line {}: {}", self.line, self.what) } else { f.write_str(&self.what) }
    }
}

fn at(line: usize, what: impl Into<String>) -> Vec<Broken> {
    vec![Broken { line, what: what.into().trim().chars().take(240).collect(), unreadable: true }]
}

macro_rules! rx {
    ($re:literal) => {{
        static R: OnceLock<regex::Regex> = OnceLock::new();
        R.get_or_init(|| regex::Regex::new($re).expect("valid regex"))
    }};
}

const PYTHON: &str = r#"
import sys
kind, b = sys.argv[1], sys.stdin.buffer.read()
def no(line, what):
    sys.stdout.buffer.write(("%d\t%s" % (line or 0, " ".join(str(what).split()))).encode("utf-8", "replace"))
    sys.exit(0)
if kind == "py":
    import warnings
    warnings.simplefilter("ignore")
    try: compile(b, "f", "exec", dont_inherit=True)
    except SyntaxError as e: no(e.lineno, e.msg + (": " + e.text.strip() if e.text and e.text.strip() else ""))
    except ValueError as e: no(0, e)
elif kind == "toml":
    try: import tomllib
    except ImportError: sys.exit(0)
    try: tomllib.loads(b.decode("utf-8"))
    except ValueError as e:
        import re
        m = re.search(r"\(at line (\d+), column \d+\)", str(e))
        no(int(m.group(1)) if m else 0, re.sub(r" \(at line.*", "", str(e)))
elif kind == "yaml":
    try: import yaml
    except ImportError: sys.exit(0)
    try:
        for _ in yaml.parse(b, Loader=getattr(yaml, "CSafeLoader", yaml.SafeLoader)): pass
    except yaml.YAMLError as e:
        m = getattr(e, "problem_mark", None)
        no(m.line + 1 if m else 0, getattr(e, "problem", None) or e)
elif kind == "xml":
    import xml.parsers.expat as x
    p = x.ParserCreate()
    try: p.Parse(b, True)
    except x.ExpatError as e: no(e.lineno, x.ErrorString(e.code))
"#;

/// (Node 22.13 and later reads TypeScript itself; an older one says nothing.)
const TYPES: &str = r#"
const m = require("module"), t = require("fs").readFileSync(0, "utf8");
if (m.stripTypeScriptTypes) try { m.stripTypeScriptTypes(t, { mode: "transform" }) } catch (e) {
  if (e.code === "ERR_INVALID_TYPESCRIPT_SYNTAX") { const l = /^[^\n]*:(\d+)\n/.exec(e.stack || ""); process.stdout.write((l ? l[1] : 0) + "\t" + e.message.split("\n")[0]) }
}"#;

/// What it says about `text`: (it was content, its output with its complaints). None: it isn't here, or took too long.
fn asked(argv: &[&str], text: &str) -> Option<(bool, String)> {
    let exe = crate::lsp::on_path(argv[0])?;
    let mut c = Command::new(exe);
    chuck_tools::tag(&mut c);
    c.args(&argv[1..]).current_dir("/").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).env("LC_ALL", "C.UTF-8").env("NO_COLOR", "1");
    // (what would load something of the user's into it)
    for k in ["NODE_OPTIONS", "BASH_ENV", "ENV", "RUBYOPT", "RUBYLIB", "PYTHONSTARTUP", "PYTHONPATH", "PHP_INI_SCAN_DIR", "NODE_PATH"] {
        c.env_remove(k);
    }
    let mut child = c.spawn().ok()?;
    let (mut to, mut out, mut err) = (child.stdin.take()?, child.stdout.take()?, child.stderr.take()?);
    let end = Instant::now() + PATIENCE;
    let (status, said) = std::thread::scope(|s| {
        s.spawn(move || { let _ = to.write_all(text.as_bytes()); });
        let read = |r: &mut dyn Read| { let mut b = Vec::new(); let _ = r.take(1 << 20).read_to_end(&mut b); let _ = std::io::copy(r, &mut std::io::sink()); b };
        let (o, e) = (s.spawn(move || read(&mut out)), s.spawn(move || read(&mut err)));
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st.success()),
                Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(4)),
                _ => { let _ = child.kill(); let _ = child.wait(); break None }
            }
        };
        let (o, e) = (o.join().unwrap_or_default(), e.join().unwrap_or_default());
        (status, format!("{}\n{}", String::from_utf8_lossy(&e), String::from_utf8_lossy(&o)).replace("\r\n", "\n"))
    });
    status.map(|ok| (ok, said))
}

/// `12<tab>what` from one of ours.
fn told(argv: &[&str], text: &str) -> Vec<Broken> {
    let said = asked(argv, text).map(|(_, s)| s).unwrap_or_default();
    said.lines().filter_map(|l| l.split_once('\t')).find_map(|(n, w)| Some(at(n.trim().parse().ok()?, w))).unwrap_or_default()
}

fn python(kind: &str, text: &str) -> Vec<Broken> {
    told(&["python3", "-I", "-c", PYTHON, kind], text)
}

/// A name nobody defines, used before it has a value, or a check that can only be true.
fn names(text: &str) -> Vec<Broken> {
    let said = asked(&["ruff", "check", "--isolated", "--no-cache", "--quiet", "--exit-zero", "--select", "F63,F7,F82", "--output-format", "concise", "--stdin-filename", "f.py", "-"], text);
    rx!(r"(?m)^f\.py:(\d+):\d+: F\d+ (?:\[\*\] )?(.+)$").captures_iter(&said.map(|s| s.1).unwrap_or_default()).take(6)
        .map(|c| Broken { line: c[1].parse().unwrap_or(0), what: c[2].trim().to_string(), unreadable: false }).collect()
}

/// `module`: with imports and exports.
fn javascript(text: &str, module: bool) -> Vec<Broken> {
    if text.contains("@flow") {
        return Vec::new();
    }
    let module = module || rx!(r#"(?m)^\s*(?:import\s*[\w{*'"]|export\s+[\w{*]|export\{)"#).is_match(text);
    let argv: &[&str] = if module { &["node", "--check", "--input-type=module", "-"] } else { &["node", "--check", "-"] };
    let Some((false, said)) = asked(argv, text) else { return Vec::new() };
    let Some(what) = rx!(r"(?m)^SyntaxError: (.+)$").captures(&said).map(|c| c[1].to_string()) else { return Vec::new() };
    // (HTML in it is React's, which Node doesn't read)
    if what.contains("Unexpected token '<'") {
        return Vec::new();
    }
    at(rx!(r"(?m)^\[?stdin\]?:(\d+)$").captures(&said).and_then(|c| c[1].parse().ok()).unwrap_or(0), what)
}

/// The scripts in a page, each at the line it has there.
fn page(text: &str) -> Vec<Broken> {
    let mut out = Vec::new();
    let of_type = rx!(r#"\btype\s*=\s*["']?([\w/+.-]*)"#);
    for c in rx!(r"(?is)<script\b([^>]*)>(.*?)</script\s*>").captures_iter(text).take(12) {
        let (head, body) = (c[1].to_lowercase(), c.get(2).expect("a group"));
        let is = of_type.captures(&head).map_or(String::new(), |t| t[1].to_string());
        // (one from elsewhere has nothing in it; one a server fills in is no script yet)
        if head.contains("src=") || body.as_str().trim().is_empty() || ["{{", "{%", "<%", "<?"].iter().any(|t| body.as_str().contains(t)) {
            continue;
        }
        let before = text[..body.start()].matches('\n').count();
        let found = match is.as_str() {
            "" | "text/javascript" | "application/javascript" => javascript(body.as_str(), false),
            "module" => javascript(body.as_str(), true),
            "importmap" | "application/json" | "application/ld+json" => json(body.as_str()),
            _ => Vec::new(),
        };
        out.extend(found.into_iter().map(|b| Broken { line: if b.line > 0 { b.line + before } else { 0 }, ..b }));
    }
    // (a script that never ends swallows the page)
    let low = text.to_ascii_lowercase();
    if out.is_empty() && low.matches("<script").count() > 0 && low.matches("</script").count() == 0 && !low.contains("/>") {
        out = at(low[..low.find("<script").unwrap_or(0)].matches('\n').count() + 1, "a <script> that is never closed");
    }
    out
}

fn json(text: &str) -> Vec<Broken> {
    match serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')) {
        Err(e) if !e.to_string().contains("recursion limit") => {
            let said = e.to_string();
            let what = said.split(" at line ").next().unwrap_or(&said);
            at(e.line(), if text.lines().any(|l| l.trim_start().starts_with("//") || l.trim_start().starts_with("/*")) { format!("{what} (JSON knows no comments)") } else { what.to_string() })
        }
        _ => Vec::new(),
    }
}

fn rust(path: &Path, text: &str) -> Vec<Broken> {
    let edition = path.ancestors().skip(1).filter_map(|d| std::fs::read_to_string(d.join("Cargo.toml")).ok())
        .find_map(|t| rx!(r#"(?m)^\s*(?:package\.)?edition\s*=\s*"(\d{4})""#).captures(&t).map(|c| c[1].to_string())).unwrap_or_else(|| "2021".into());
    let Some((false, said)) = asked(&["rustfmt", "--edition", &edition, "--emit", "stdout"], text) else { return Vec::new() };
    let found = rx!(r"(?m)^error(?:\[E\d+\])?: (.+)\n\s*--> <stdin>:(\d+):\d+");
    found.captures_iter(&said).take(3).map(|c| Broken { line: c[2].parse().unwrap_or(0), what: c[1].trim().to_string(), unreadable: true }).collect()
}

/// `name:12: what`, as gofmt, Ruby and the shells say it.
fn lined(argv: &[&str], text: &str, re: &regex::Regex) -> Vec<Broken> {
    let Some((false, said)) = asked(argv, text) else { return Vec::new() };
    re.captures(&said).map(|c| at(c["line"].parse().unwrap_or(0), &c["what"])).unwrap_or_default()
}

fn shell(path: &str, text: &str) -> Vec<Broken> {
    let first = text.lines().next().filter(|l| l.starts_with("#!")).unwrap_or("");
    let sh = if first.contains("zsh") || path.ends_with(".zsh") { "zsh" } else if first.contains("fish") || path.ends_with(".fish") { "fish" }
        else if first.is_empty() || first.contains("bash") { "bash" } else if first.contains("sh") { "sh" } else { return Vec::new() };
    let said = rx!(r"(?m)^\S*(?:sh|bash|zsh|-|Standard input|<stdin>)(?::? \(?line |:(?: line)? ?)(?P<line>\d+)\)?: (?P<what>.+)$");
    lined(match sh { "zsh" => &["zsh", "-f", "-n"], "fish" => &["fish", "--no-config", "-n"], "bash" => &["bash", "--norc", "-n"], _ => &["sh", "-n"] }, text, said)
}

/// Braces that don't meet: the one thing that makes a whole style sheet stop working.
fn braces(text: &str, lines_too: bool) -> Vec<Broken> {
    let b = text.as_bytes();
    let (mut i, mut line, mut open) = (0, 1, Vec::new());
    while i < b.len() {
        match b[i] {
            b'\n' => line += 1,
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let from = line;
                let Some(n) = text[i + 2..].find("*/") else { return at(from, "a comment that is never closed") };
                line += text[i..i + 2 + n].matches('\n').count();
                i += n + 3;
            }
            b'/' if lines_too && b.get(i + 1) == Some(&b'/') && (i == 0 || b[i - 1] != b':') => while i + 1 < b.len() && b[i + 1] != b'\n' { i += 1 },
            q @ (b'"' | b'\'') => {
                let mut j = i + 1;
                while j < b.len() && b[j] != q && b[j] != b'\n' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                // (an apostrophe in an address without quotes is none)
                if b.get(j) == Some(&q) {
                    i = j;
                }
            }
            b'{' => open.push(line),
            b'}' if open.pop().is_none() => return at(line, "a } with no { before it"),
            _ => {}
        }
        i += 1;
    }
    open.last().map(|l| at(*l, "a { that is never closed")).unwrap_or_default()
}

/// What is wrong with `text` as the file at `path`. Nothing: all right, or nobody here can tell.
pub fn broken(path: &Path, text: &str) -> Vec<Broken> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let ext = name.rsplit_once('.').map_or("", |x| x.1).to_string();
    if text.trim().is_empty() || text.len() > MOST {
        return Vec::new();
    }
    let filled_in = ["{{", "{%", "<%"].iter().any(|t| text.contains(t));
    match ext.as_str() {
        "py" | "pyi" if !text.lines().next().is_some_and(|l| l.starts_with("#!") && l.contains("python2")) => {
            let bad = python("py", text);
            if bad.is_empty() && ext == "py" { names(text) } else { bad }
        }
        "js" | "cjs" => javascript(text, false),
        "mjs" => javascript(text, true),
        "ts" | "mts" | "cts" => told(&["node", "--no-warnings", "-e", TYPES], text),
        "html" | "htm" => page(text),
        // (where comments are allowed, by whoever reads them)
        "json" if !(name.starts_with("tsconfig") || name.starts_with("jsconfig") || name.starts_with('.') || name == "devcontainer.json" || name == "settings.json"
            || path.components().any(|c| matches!(c.as_os_str().to_str(), Some(".vscode" | ".devcontainer" | ".zed")))) => json(text),
        "rs" => rust(path, text),
        "go" => lined(&["gofmt", "-e", "-l"], text, rx!(r"(?m)^<standard input>:(?P<line>\d+):\d+: (?P<what>.+)$")),
        "php" => {
            let Some((false, said)) = asked(&["php", "-n", "-l"], text) else { return Vec::new() };
            rx!(r"(?m)(?:Parse|Fatal) error:\s+(.+?) in .*? on line (\d+)$").captures(&said).map(|c| at(c[2].parse().unwrap_or(0), &c[1])).unwrap_or_default()
        }
        "rb" => lined(&["ruby", "-c"], text, rx!(r"(?m)^(?:-|<stdin>):(?P<line>\d+): (?P<what>.+)$")),
        "lua" => lined(&["luac", "-p", "-"], text, rx!(r"(?m)^luac[\d.]*: stdin:(?P<line>\d+): (?P<what>.+)$")),
        "sh" | "bash" | "zsh" | "fish" => shell(&name, text),
        "" if text.starts_with("#!") && text.lines().next().is_some_and(|l| l.contains("sh")) => shell(&name, text),
        "" if text.starts_with("#!") && text.lines().next().is_some_and(|l| l.contains("python3")) => python("py", text),
        "css" | "scss" | "less" if !filled_in => braces(text, ext != "css"),
        "toml" if !filled_in => python("toml", text),
        "yaml" | "yml" if !filled_in => python("yaml", text),
        "xml" | "svg" | "xsd" | "xsl" | "plist" | "ui" if !filled_in => python("xml", text),
        _ => Vec::new(),
    }
}

/// Only what the change brought: `before` is the file as it was (None: new).
pub fn newly(path: &Path, before: Option<&str>, after: &str) -> Vec<Broken> {
    let now = broken(path, after);
    if now.is_empty() {
        return now;
    }
    let mut was: Vec<Broken> = before.map(|b| broken(path, b)).unwrap_or_default();
    if was.iter().any(|b| b.unreadable) {
        // (it couldn't be read before: whatever stops it now was very likely there)
        return if now.iter().any(|b| b.unreadable) { Vec::new() } else { now };
    }
    now.into_iter().filter(|b| match was.iter().position(|w| w.what == b.what) {
        Some(i) => { was.remove(i); false }
        None => true,
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(name: &str, text: &str) -> String {
        broken(Path::new(name), text).iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
    }

    fn here(exe: &str) -> bool {
        crate::lsp::on_path(exe).is_some()
    }

    #[test]
    fn a_file_that_cant_be_read_any_more_is_noticed_at_its_line() {
        // (who reads it, the file, what it says, what is found)
        let bad: &[(&str, &str, &str, &str)] = &[
            ("", "a.json", "{\n  \"a\": 1,\n}\n", "line 3: trailing comma"),
            ("", "a.json", "{\n  // what for\n  \"a\": 1\n}\n", "JSON knows no comments"),
            ("", "a.css", "a { color: red;\n\nb { color: blue }\n", "line 1: a { that is never closed"),
            ("", "a.css", "a { color: red }\n}\n", "line 2: a } with no {"),
            ("", "a.scss", "// don't {\na { &:hover { b: c }\n", "line 2: a { that is never closed"),
            ("python3", "a.py", "def f():\n    return 1\n  x = 2\n", "line 3: unindent"),
            ("python3", "a.py", "print('a'\nx = 1\n", "line 1: '(' was never closed"),
            ("python3", "a.py", "return 1\n", "line 1: 'return' outside function"),
            ("python3", "tool", "#!/usr/bin/env python3\nif x\n", "line 2: expected ':'"),
            ("python3", "a.svg", "<svg>\n<g>\n</svg>", "line 3: mismatched tag"),
            ("ruff", "a.py", "import os\n\ndef f(a):\n    return a + b + os.x\n", "line 4: Undefined name `b`"),
            ("node", "a.js", "let a = 1;\nfunction f( {\n  return a;\n}\n", "line 3:"),
            ("node", "a.js", "import x from 'y';\nexport const z = ;\n", "line 2: Unexpected token ';'"),
            ("node", "a.html", "<html>\n<script src='x.js'></script>\n<script>\nlet a = 1;\nlet a = 2;\n</script>\n</html>", "line 5: Identifier 'a' has already been declared"),
            ("", "a.html", "<html>\n<body>\n<script>\nlet a = 1;\n", "line 3: a <script> that is never closed"),
            ("bash", "a.sh", "#!/bin/bash\nif true; then\n  echo a\n", "syntax error"),
            ("sh", "a.sh", "#!/bin/sh\nfor x in a b; do\n  echo $x\nfi\n", "line 4:"),
            ("zsh", "a.zsh", "if true; then\n echo a\n", ""),
            ("php", "a.php", "<?php\nfunction a( { }\n", "line 2: syntax error"),
            ("ruby", "a.rb", "def a\n  1 +\nend\n", "line"),
            ("gofmt", "a.go", "package a\nfunc x( {\n}\n", "line 2: expected ')'"),
            ("rustfmt", "a.rs", "mod foo;\nfn main() { let x = 1\n println!(\"a\");\n}\n", "line 2: expected `;`"),
        ];
        for (who, name, text, what) in bad {
            if who.is_empty() || here(who) {
                let said = says(name, text);
                assert!(said.contains(what), "{name}: {text}\n-> {said:?}, not {what:?}");
            }
        }
    }

    #[test]
    fn what_is_all_right_is_left_alone() {
        let good: &[(&str, &str)] = &[
            ("a.json", "{\"a\": [1, 2, {\"b\": null}]}"), ("tsconfig.json", "{\n // mine\n \"a\": 1,\n}"), (".vscode/tasks.json", "{ /* x */ }"), ("a.json", ""),
            ("a.css", "@media (min-width: 3px) { a::before { content: \"}\"; background: url(http://x.org/a'b.png) } } /* { */"),
            ("a.py", "from __future__ import annotations\nimport os\nfrom x import *\n\nasync def f(a: int) -> str:\n    match a:\n        case 1: return f'{a!r:>{a}}'\n    print(undefined_perhaps, os)\n"),
            ("a.py", "#!/usr/bin/python2\nprint 'a'\n"),
            ("a.js", "#!/usr/bin/env node\nconst a = require('a');\nmodule.exports = { ...a, b: a?.b ?? 1, async *c() { yield 1n } };\n"),
            ("a.js", "import React from 'react';\nexport default () => <b>x</b>;\n"), ("a.js", "import('x').then(a => a);\nconst b = 1;\n"),
            ("a.mjs", "const a = await fetch('x');\nexport { a };\n"),
            ("a.html", "<script type=\"module\">import * as T from 'three'; await 1;</script><script type=\"text/x-template\"><b></script><script>var a = {{ a }};</script>"),
            ("a.ts", "enum E { A }\nnamespace N { export const z = 1 }\nclass X { constructor(private y: string) {} }\nexport const f = <T,>(a: T): T => a satisfies T;\n"),
            ("a.sh", "#!/bin/bash\nif [[ $a =~ ^x ]]; then b=(1 2); fi\ncat <<'E'\nif then {\nE\n"), ("a.sh", "#!/usr/bin/perl\nmy %x;\n"),
            ("a.rs", "mod foo;\nuse a::b;\nfn main() {}\n"), ("a.go", "package a\n\nfunc x() {}\n"), ("a.php", "<html><?php if ($a): ?>x<?php endif ?></html>"),
            ("a.rb", "def a = 1\nputs a\n"), ("a.toml", "[a]\nb = 1\n"), ("values.yaml", "a: !Ref b\n---\nc: [1, 2]\n"), ("templates/x.yaml", "a: {{ .Values.a }}\n  b: 1\n"),
            ("a.xml", "<?xml version=\"1.0\"?><a b=\"c\"/>"), ("notes.md", "{ ( ["), ("Makefile", "a:\n    b\n"),
        ];
        for (name, text) in good {
            assert_eq!(says(name, text), "", "{name}: {text}");
        }
    }

    #[test]
    fn only_what_the_change_brought_is_news() {
        let p = Path::new("x.json");
        assert_eq!(newly(p, Some("{\"a\": 1}"), "{\"a\": 1,}").len(), 1);
        assert!(newly(p, Some("{ // ours\n \"a\": 1}"), "{ // ours\n \"a\": 2}").is_empty(), "it had comments before");
        assert!(newly(p, Some("{"), "{}").is_empty());
        if here("ruff") {
            let p = Path::new("x.py");
            let got = newly(p, Some("print(a)\n"), "import os\nprint(a)\nprint(b)\n");
            assert_eq!(got.iter().map(ToString::to_string).collect::<Vec<_>>(), ["line 3: Undefined name `b`"]);
        }
        // and it never waits long, whatever is in the file
        let t = Instant::now();
        let deep = "[".repeat(200_000);
        for name in ["d.json", "d.py", "d.js", "d.rs", "d.go", "d.rb", "d.php", "d.sh", "d.yaml", "d.ts", "d.css"] {
            let _ = broken(Path::new(name), &deep);
        }
        assert!(t.elapsed() < Duration::from_secs(60), "{:?}", t.elapsed());
    }
}
