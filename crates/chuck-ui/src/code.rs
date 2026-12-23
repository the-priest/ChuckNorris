//! Code in colour: which words of it are the language's own, which are text,
//! numbers and remarks. It knows how the languages people write are written
//! (their quotes, their remarks, their words), not what the code means.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Word,
    Text,
    Number,
    Remark,
    /// What is called, a key, a command, a tag.
    Name,
    /// A line that came, one that went (in a diff).
    Came,
    Went,
}

struct Speech {
    names: &'static str,
    line: &'static [&'static str],
    block: &'static [(&'static str, &'static str)],
    quotes: &'static str,
    words: &'static str,
}

const C_LIKE: &[(&str, &str)] = &[("/*", "*/")];

const SPEECHES: &[Speech] = &[
    Speech { names: "rust rs", line: &["//"], block: C_LIKE, quotes: "\"",
        words: "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while" },
    Speech { names: "js javascript jsx mjs ts typescript tsx vue svelte", line: &["//"], block: C_LIKE, quotes: "\"'`",
        words: "abstract any as async await boolean break case catch class const continue debugger default delete do else enum export extends false finally for from function get if implements import in instanceof interface keyof let new null number of private protected public readonly return set static string super switch this throw true try type typeof undefined var void while with yield" },
    Speech { names: "c h cpp c++ cc hpp cxx objc arduino ino glsl", line: &["//"], block: C_LIKE, quotes: "\"'",
        words: "auto bool break case catch char class const constexpr continue default define delete do double else endif enum extern false float for friend goto if ifdef ifndef include inline int long namespace new nullptr NULL operator pragma private protected public register return short signed sizeof static struct switch template this throw true try typedef typename union unsigned using virtual void volatile while" },
    Speech { names: "java kotlin kt scala groovy gradle dart", line: &["//"], block: C_LIKE, quotes: "\"'",
        words: "abstract as async await boolean break byte case catch char class const continue data def default do double else enum extends false final finally float for fun if implements import in instanceof int interface internal is late lateinit long match native new null object open override package private protected public required return sealed short static super suspend switch synchronized this throw throws trait true try val var void volatile when while with yield" },
    Speech { names: "cs csharp c# fs fsharp", line: &["//"], block: C_LIKE, quotes: "\"'",
        words: "abstract as async await base bool break byte case catch char class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach get goto if implicit in int interface internal is let lock long match module mutable namespace new null object of open operator out override params private protected public readonly record ref return sealed set short sizeof static string struct switch then this throw true try type typeof using var virtual void volatile while with yield" },
    Speech { names: "go golang", line: &["//"], block: C_LIKE, quotes: "\"'`",
        words: "any bool break byte case chan const continue default defer else error fallthrough false float64 for func go goto if import int int64 interface map nil package range return rune select string struct switch true type uint var" },
    Speech { names: "swift", line: &["//"], block: C_LIKE, quotes: "\"",
        words: "as async await break case catch class continue default defer do else enum extension false fileprivate final for func guard if import in init inout internal is lazy let mutating nil open override private protocol public repeat rethrows return self Self static struct super switch throw throws true try var weak where while" },
    Speech { names: "php", line: &["//", "#"], block: C_LIKE, quotes: "\"'",
        words: "abstract and array as break case catch class clone const continue default do echo else elseif enum extends false final finally fn for foreach function global if implements include instanceof interface isset match namespace new null or private protected public readonly require require_once return static switch throw trait true try unset use var while yield" },
    Speech { names: "python py python3 ipython starlark", line: &["#"], block: &[("\"\"\"", "\"\"\""), ("'''", "'''")], quotes: "\"'",
        words: "and as assert async await break case class continue def del elif else except False finally for from global if import in is lambda match None nonlocal not or pass raise return self True try while with yield" },
    Speech { names: "ruby rb elixir ex crystal", line: &["#"], block: &[], quotes: "\"'",
        words: "alias and begin break case class def defmodule do else elsif end ensure false fn for if in module next nil not or raise redo require rescue retry return self super then true undef unless until use when while yield" },
    Speech { names: "r julia jl", line: &["#"], block: &[], quotes: "\"'",
        words: "begin break do else elseif end export false FALSE for function global if import in let library local module mutable next nothing NULL repeat return struct true TRUE try using while" },
    Speech { names: "bash sh zsh shell fish console shellsession terminal", line: &["#"], block: &[], quotes: "\"'",
        words: "alias break case cd continue do done echo elif else end esac eval exec exit export fi for function if in local read return set shift source sudo then trap unset until while" },
    Speech { names: "powershell ps1 pwsh", line: &["#"], block: &[("<#", "#>")], quotes: "\"'",
        words: "begin break catch continue do else elseif end exit filter finally for foreach function if in param process return switch throw trap try until while" },
    Speech { names: "sql mysql postgresql postgres sqlite plsql", line: &["--"], block: C_LIKE, quotes: "'\"",
        words: "add all alter and as asc begin between by case cast check column commit constraint create cross database default delete desc distinct drop else end exists foreign from full group having if in index inner insert into is join key left like limit not null offset on or order outer over partition primary references replace returning right rollback select set table then transaction trigger union unique update using values view when where with" },
    Speech { names: "lua", line: &["--"], block: &[("--[[", "]]"), ("[[", "]]")], quotes: "\"'",
        words: "and break do else elseif end false for function goto if in local nil not or repeat return then true until while" },
    Speech { names: "haskell hs elm", line: &["--"], block: &[("{-", "-}")], quotes: "\"",
        words: "case class data deriving do else if import in infix instance let module newtype of qualified then type where" },
    Speech { names: "css scss less sass", line: &[], block: C_LIKE, quotes: "\"'", words: "important media import supports keyframes include mixin extend auto none inherit initial unset" },
    Speech { names: "json json5 jsonc", line: &["//"], block: C_LIKE, quotes: "\"", words: "true false null" },
    Speech { names: "yaml yml toml ini conf cfg properties env desktop systemd service nix hcl terraform tf dockerfile docker makefile make cmake gitignore nginx", line: &["#", ";"], block: &[], quotes: "\"'",
        words: "true false null yes no on off FROM RUN CMD COPY ADD ENV EXPOSE WORKDIR ENTRYPOINT ARG USER VOLUME LABEL ifeq ifdef ifndef else endif include export resource variable output module provider" },
    Speech { names: "html xml svg xhtml", line: &[], block: &[("<!--", "-->")], quotes: "\"", words: "" },
];

fn of(lang: &str) -> Option<&'static Speech> {
    let l = lang.trim().to_lowercase();
    SPEECHES.iter().find(|s| s.names.split(' ').any(|n| n == l))
}

/// What a language is called above its code.
pub fn name(lang: &str) -> String {
    let l = lang.trim();
    match l.to_lowercase().as_str() {
        l if l.starts_with("diff-") => name(&l[5..]),
        "" | "text" | "txt" | "plain" | "plaintext" | "output" => "".into(),
        "js" | "javascript" | "mjs" => "JavaScript".into(), "ts" | "typescript" => "TypeScript".into(), "jsx" => "JSX".into(), "tsx" => "TSX".into(),
        "py" | "python" | "python3" => "Python".into(), "rs" | "rust" => "Rust".into(), "rb" | "ruby" => "Ruby".into(), "go" | "golang" => "Go".into(),
        "sh" | "shell" | "bash" | "zsh" | "fish" | "console" | "shellsession" | "terminal" => "Terminal".into(), "ps1" | "powershell" | "pwsh" => "PowerShell".into(),
        "c++" | "cpp" | "cc" | "cxx" | "hpp" => "C++".into(), "cs" | "csharp" | "c#" => "C#".into(), "kt" | "kotlin" => "Kotlin".into(), "php" => "PHP".into(),
        "yml" | "yaml" => "YAML".into(), "md" | "markdown" => "Markdown".into(), "sqlite" | "sql" => "SQL".into(), "mysql" => "MySQL".into(),
        "postgres" | "postgresql" => "PostgreSQL".into(), "dockerfile" | "docker" => "Dockerfile".into(), "makefile" | "make" => "Makefile".into(),
        "json" | "html" | "css" | "xml" | "svg" | "toml" | "ini" | "csv" | "scss" | "jsonc" | "ics" => l.to_uppercase(),
        _ => { let mut c = l.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default() }
    }
}

/// The language a file is in, by its name.
pub fn of_file(path: &str) -> &str {
    let name = path.trim().rsplit('/').next().unwrap_or_default();
    name.rsplit_once('.').map_or(name, |(_, e)| e)
}

/// A diff as it is read: without the lines that are there for a program. A
/// file that is new is just what is in it (and `true`).
pub fn seen(diff: &str) -> (String, bool) {
    let lines: Vec<&str> = diff.lines().collect();
    let head = |i: usize| lines[i].starts_with("--- ") && lines.get(i + 1).is_some_and(|l| l.starts_with("+++ "));
    let files = (0..lines.len()).filter(|i| head(*i)).count();
    let fresh = files == 1 && lines.contains(&"--- /dev/null");
    let (mut out, mut i, mut hunk) = (Vec::new(), 0, 0);
    while i < lines.len() {
        let l = lines[i];
        i += 1;
        if head(i - 1) {
            if files > 1 {
                let new = lines[i].trim_start_matches("+++ ");
                let name = if new == "/dev/null" { l.trim_start_matches("--- ").trim_start_matches("a/") } else { new.trim_start_matches("b/") };
                if !out.is_empty() {
                    out.push(String::new());
                }
                out.push(name.to_string());
            }
            (i, hunk) = (i + 1, 0);
        } else if l.starts_with("@@") {
            // (between two places in a file: what is left out)
            if hunk > 0 {
                out.push("⋯".into());
            }
            hunk += 1;
        } else if !["\\ No newline", "diff --git ", "index ", "new file mode ", "deleted file mode ", "old mode ", "new mode ", "similarity index ", "rename "].iter().any(|h| l.starts_with(h)) {
            out.push(if fresh { l.strip_prefix('+').unwrap_or(l) } else { l }.to_string());
        }
    }
    (out.join("\n"), fresh)
}

/// A diff of many files as Markdown: each under its name, with how much came and went.
pub fn told(diff: &str) -> String {
    let mut files: Vec<Vec<&str>> = Vec::new();
    for l in diff.lines() {
        if l.starts_with("diff --git ") || files.is_empty() {
            files.push(Vec::new());
        }
        files.last_mut().expect("one was just made").push(l);
    }
    files.iter().map(|f| {
        let named = |s: &str| f.iter().find_map(|l| l.strip_prefix(s)).map(|n| n.trim_start_matches(['a', 'b']).trim_start_matches('/'));
        let name = named("+++ ").filter(|n| *n != "dev/null").or_else(|| named("--- "))
            .or_else(|| f[0].rsplit_once(" b/").map(|x| x.1)).unwrap_or("a file");
        let count = |c: char, head: &str| f.iter().filter(|l| l.starts_with(c) && !l.starts_with(head)).count();
        let (came, went) = (count('+', "+++ "), count('-', "--- "));
        let what = if f.iter().any(|l| l.starts_with("+++ /dev/null")) { "removed".to_string() } else {
            [(came, '+'), (went, '−')].iter().filter(|x| x.0 > 0).map(|x| format!("{}{}", x.1, x.0)).collect::<Vec<_>>().join(" ") };
        let (text, fresh) = seen(&f.join("\n"));
        // (a fence longer than any inside)
        let fence = "`".repeat(text.split(|c| c != '`').map(str::len).max().unwrap_or(0).max(2) + 1);
        let lang = of_file(name);
        if f.iter().any(|l| l.starts_with("Binary files ")) {
            return format!("**{name}** isn't text");
        }
        format!("**{name}** {what}{}", if text.trim().is_empty() { String::new() } else { format!("\n\n{fence}{}{lang}\n{text}\n{fence}", if fresh { "" } else { "diff-" }) })
    }).collect::<Vec<_>>().join("\n\n")
}

/// The parts of `text` that have a colour, one after the other. ("diff-py": changes in Python.)
pub fn parts(lang: &str, text: &str) -> Vec<(Range<usize>, Kind)> {
    if let Some(of) = lang.strip_prefix("diff-") {
        return within(of, text);
    }
    // (a page of a hundred thousand letters is read for what it says)
    if text.len() > 120_000 {
        return vec![];
    }
    if matches!(lang.trim().to_lowercase().as_str(), "diff" | "patch") {
        return changes(text);
    }
    let Some(s) = of(lang) else { return vec![] };
    let has = |n: &str| s.names.split(' ').any(|x| x == n);
    let (shell, tags, keyed, rust, any_case) = (has("bash"), has("html"), has("yaml"), has("rust"), has("sql"));
    let (keys, dollar) = (has("json"), shell || has("php") || has("powershell"));
    let b = text.as_bytes();
    let mut out: Vec<(Range<usize>, Kind)> = vec![];
    let mut i = 0;
    // (in a shell: a command comes here; in a settings file: a key)
    let mut first = true;
    let mut in_tag = false;
    while i < b.len() {
        let rest = &text[i..];
        let c = b[i];
        if let Some((open, close)) = s.block.iter().find(|(o, _)| rest.starts_with(o)) {
            let n = rest[open.len()..].find(close).map_or(rest.len(), |n| n + open.len() + close.len());
            out.push((i..i + n, if open.starts_with(['"', '\'', '[']) { Kind::Text } else { Kind::Remark }));
            i += n;
            first = false;
            continue;
        }
        // (`#` begins a remark only where a word could begin: not in `$#` or `a#b`)
        let apart = i == 0 || b[i - 1].is_ascii_whitespace() || !(c == b'#' || c == b';');
        if apart && s.line.iter().any(|l| rest.starts_with(l)) && !(c == b'/' && i > 0 && b[i - 1] == b':') && !(keyed && c == b';' && !first) {
            let n = rest.find('\n').unwrap_or(rest.len());
            out.push((i..i + n, Kind::Remark));
            i += n;
            continue;
        }
        if s.quotes.as_bytes().contains(&c) && (!tags || in_tag) {
            let n = quoted(rest, c, c == b'`' || shell);
            // (a key: `"name": …`)
            let key = keys && rest[n..].trim_start().starts_with(':');
            out.push((i..i + n, if key { Kind::Name } else { Kind::Text }));
            i += n;
            first = false;
            continue;
        }
        if rust && c == b'\'' {
            // a letter, or a lifetime
            let n = letter(rest);
            out.push((i..i + n, if rest[1..n].ends_with('\'') { Kind::Text } else { Kind::Name }));
            i += n;
            continue;
        }
        if dollar && c == b'$' {
            let n = if rest[1..].starts_with('{') { rest.find('}').map_or(rest.len(), |n| n + 1) } else { 1 + word(&rest[1..]).max(rest[1..].starts_with(['?', '@', '#', '!', '*']) as usize) };
            if n > 1 {
                out.push((i..i + n, Kind::Name));
            }
            i += n;
            first = false;
            continue;
        }
        if tags {
            if let Some(t) = rest.strip_prefix("</").or(rest.strip_prefix('<')).filter(|t| t.starts_with(|c: char| c.is_ascii_alphabetic() || c == '!' || c == '?')) {
                let from = i + rest.len() - t.len();
                let n = t.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '!' | '?'))).unwrap_or(t.len());
                out.push((from..from + n, Kind::Word));
                (i, in_tag) = (from + n, true);
                continue;
            }
            if c == b'>' {
                in_tag = false;
            }
        }
        let n = word(rest);
        if n == 0 {
            let ch = rest.chars().next().map_or(1, char::len_utf8);
            // a new command begins, or a new line
            first = match c { b'\n' => true, b'|' | b'&' | b';' | b'(' if shell => true, b' ' | b'\t' | b'-' if !shell => first, b' ' | b'\t' => first, _ => false };
            i += ch;
            continue;
        }
        let w = &rest[..n];
        let after = &rest[n..];
        let next = after.trim_start_matches([' ', '\t']);
        let number = w.as_bytes()[0].is_ascii_digit();
        let (n, kind) = if number {
            // (1.5, 1e-3, 0xff; in a shell only by itself: not in a name or an address)
            let more = if after.starts_with('.') && after[1..].starts_with(|c: char| c.is_ascii_digit()) { 1 + word(&after[1..]) } else { 0 };
            (n + more, (!shell || (i == 0 || b[i - 1] == b' ') && !after[more..].starts_with(|c: char| !c.is_whitespace() && c != ';' && c != ')')).then_some(Kind::Number))
        } else if tags {
            (n, (in_tag && next.starts_with('=')).then_some(Kind::Name))
        } else if shell {
            // `name=value`, a command, or a word of the shell where a command could stand
            let own = s.words.split(' ').any(|x| x == w);
            let path = after.find(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '&' | ')')).unwrap_or(after.len());
            if first && after.starts_with('=') { (n, Some(Kind::Name)) }
            else if first && own && path == 0 { (n, Some(Kind::Word)) }
            else if first { (n + path, Some(Kind::Name)) }
            else if own && matches!(w, "in" | "do" | "then") { (n, Some(Kind::Word)) }
            else { (n, None) }
        } else if keyed && first && (next.starts_with(':') || next.starts_with('=')) {
            (n, Some(Kind::Name))
        } else if s.words.split(' ').any(|x| if any_case { x.eq_ignore_ascii_case(w) } else { x == w }) && !(i > 0 && b[i - 1] == b'.') {
            (n, Some(Kind::Word))
        } else if after.starts_with('(') || (rust && after.starts_with("!(")) {
            (n, Some(Kind::Name))
        } else {
            (n, None)
        };
        // (after `sudo` or `then` a command comes again)
        first = shell && first && kind == Some(Kind::Word) && !matches!(w, "cd" | "echo" | "export" | "alias" | "for" | "case" | "local" | "read" | "set" | "source" | "unset" | "exit" | "return");
        first = first || (shell && after.starts_with('=') && kind == Some(Kind::Name));
        if let Some(k) = kind {
            out.push((i..i + n, k));
        }
        i += n;
        // (`A=1 command`: its value is passed over)
        if shell && first && b.get(i) == Some(&b'=') {
            i += 1;
            while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'"' | b'\'' | b'$' | b'`') && text.is_char_boundary(i) {
                i += text[i..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }
    out
}

/// How long the word is `t` begins with.
fn word(t: &str) -> usize {
    t.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(t.len())
}

/// How long the text in quotes is `t` begins with. One that isn't closed ends
/// with its line, unless it may go on.
fn quoted(t: &str, quote: u8, goes_on: bool) -> usize {
    let mut skip = false;
    for (i, c) in t.char_indices().skip(1) {
        match c {
            _ if skip => skip = false,
            '\\' => skip = true,
            '\n' if !goes_on => return i,
            c if c as u32 == quote as u32 => return i + 1,
            _ => {}
        }
    }
    t.len()
}

/// `'a'`, `'\n'` — or a lifetime, `'a`.
fn letter(t: &str) -> usize {
    let mut c = t.char_indices().skip(1);
    match (c.next(), c.next()) {
        (Some((_, '\\')), _) => t[2..].find('\'').filter(|n| *n < 12).map_or(1, |n| n + 3).min(t.len()),
        (Some(_), Some((i, '\''))) => i + 1,
        _ => 1 + word(&t[1..]),
    }
}

/// A diff: what came, what went, and where.
/// The code in a diff, in its own language's colours: each line begins with what became of it.
fn within(lang: &str, text: &str) -> Vec<(Range<usize>, Kind)> {
    let (mut code, mut starts, mut out, mut at) = (String::with_capacity(text.len()), Vec::new(), Vec::new(), 0);
    for l in text.split_inclusive('\n') {
        let mark = l.starts_with(['+', '-', ' ']) as usize;
        match l.as_bytes().first() {
            Some(b'+') => out.push((at..at + 1, Kind::Came)),
            Some(b'-') => out.push((at..at + 1, Kind::Went)),
            Some(b' ' | b'\n') | None => {}
            Some(_) => out.push((at..at + l.trim_end().len(), Kind::Remark)),
        }
        // (where this line begins in the code, and in the diff)
        starts.push((code.len(), at + mark));
        code.push_str(&l[mark..]);
        at += l.len();
    }
    for (r, k) in parts(lang, &code) {
        // (what goes over several lines, line by line)
        let mut from = r.start;
        while from < r.end {
            let n = starts.partition_point(|s| s.0 <= from) - 1;
            let to = starts.get(n + 1).map_or(code.len(), |s| s.0).min(r.end);
            let shift = starts[n].1 - starts[n].0;
            out.push((from + shift..to + shift, k));
            from = to;
        }
    }
    out
}

fn changes(text: &str) -> Vec<(Range<usize>, Kind)> {
    let mut at = 0;
    text.split_inclusive('\n').filter_map(|l| {
        let from = at;
        at += l.len();
        let kind = if l.starts_with("+++") || l.starts_with("---") || l.starts_with("diff ") || l.starts_with("index ") { Kind::Remark }
            else if l.starts_with('+') { Kind::Came } else if l.starts_with('-') { Kind::Went } else if l.starts_with("@@") { Kind::Name } else { return None };
        Some((from..from + l.trim_end().len(), kind))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(lang: &str, text: &str) -> Vec<(String, Kind)> {
        parts(lang, text).into_iter().map(|(r, k)| (text[r].to_string(), k)).collect()
    }

    #[test]
    fn a_diff_as_it_is_read() {
        let d = "--- a/src/a.py\n+++ b/src/a.py\n@@ -1,2 +1,3 @@\n def f():\n-    return 1\n+    # two\n+    return 2\n@@ -9 +10 @@\n-x\n+y\n\\ No newline at end of file\n";
        let (t, fresh) = seen(d);
        assert_eq!((t.as_str(), fresh), (" def f():\n-    return 1\n+    # two\n+    return 2\n⋯\n-x\n+y", false));
        assert_eq!(seen("--- /dev/null\n+++ b/n.py\n@@ -0,0 +1,2 @@\n+import re\n+-- x\n"), ("import re\n-- x".into(), true));
        assert_eq!(seen("--- a/one\n+++ b/one\n@@ -1 +1 @@\n-a\n+b\n--- a/two\n+++ /dev/null\n@@ -1 +0,0 @@\n-c\n").0, "one\n-a\n+b\n\ntwo\n-c");
        assert_eq!(told("diff --git a/src/a.py b/src/a.py\nindex 1..2 100644\n--- a/src/a.py\n+++ b/src/a.py\n@@ -1 +1 @@\n-a\n+b\ndiff --git a/n.md b/n.md\nnew file mode 100644\nindex 0..1\n--- /dev/null\n+++ b/n.md\n@@ -0,0 +1 @@\n+```\ndiff --git a/x.png b/x.png\nBinary files a/x.png and b/x.png differ\n"),
                   "**src/a.py** +1 −1\n\n```diff-py\n-a\n+b\n```\n\n**n.md** +1\n\n````md\n```\n````\n\n**x.png** isn't text");
        let got = said("diff-py", &t);
        for want in [("def", Kind::Word), ("return", Kind::Word), ("# two", Kind::Remark), ("⋯", Kind::Remark), ("-", Kind::Went), ("+", Kind::Came)] {
            assert!(got.iter().any(|g| g.0.trim_end() == want.0 && g.1 == want.1), "{want:?} in {got:?}");
        }
        assert_eq!((of_file("src/a.py"), of_file("Dockerfile"), of_file("/x.y/Makefile")), ("py", "Dockerfile", "Makefile"));
    }

    #[test]
    fn what_has_a_colour() {
        use Kind::*;
        for (lang, text, want) in [
            ("rust", "fn a<'b>(x: &'b str) -> char { '\\n' } // \"no\"", &[("fn", Word), ("'b", Name), ("'b", Name), ("'\\n'", Text), ("// \"no\"", Remark)][..]),
            ("py", "def f(n):\n    return \"it's\" # 5\n", &[("def", Word), ("f", Name), ("return", Word), ("\"it's\"", Text), ("# 5", Remark)]),
            ("bash", "sudo apt-get install -y foo && X=1 ls \"$HOME/a b\" | grep 5 # so", &[("sudo", Word), ("apt-get", Name), ("X", Name), ("ls", Name), ("\"$HOME/a b\"", Text), ("grep", Name), ("5", Number), ("# so", Remark)]),
            ("sh", "/usr/bin/x.sh $A ${B:-c}; cd /tmp", &[("$A", Name), ("${B:-c}", Name), ("cd", Word)]),
            ("json", "{\"a\": \"b\", \"n\": 1.5, \"t\": true}", &[("\"a\"", Name), ("\"b\"", Text), ("\"n\"", Name), ("1.5", Number), ("\"t\"", Name), ("true", Word)]),
            ("sql", "select a FROM b -- so", &[("select", Word), ("FROM", Word), ("-- so", Remark)]),
            ("yaml", "name: x # so\n- on: 5", &[("name", Name), ("# so", Remark), ("on", Name), ("5", Number)]),
            ("html", "<a href=\"x\">it's</a>", &[("a", Word), ("href", Name), ("\"x\"", Text), ("a", Word)]),
            ("diff", "@@ -1 +1 @@\n-a\n+b\n c", &[("@@ -1 +1 @@", Name), ("-a", Went), ("+b", Came)]),
            ("js", "const u = `a\nb`; f(\"https://x.y\")", &[("const", Word), ("`a\nb`", Text), ("f", Name), ("\"https://x.y\"", Text)]),
            ("text", "if 5 \"x\"", &[]), ("", "if 5", &[]),
        ] {
            assert_eq!(said(lang, text), want.iter().map(|(t, k)| (t.to_string(), *k)).collect::<Vec<_>>(), "{lang}: {text}");
        }
    }

    #[test]
    fn whatever_the_code_is_its_parts_are_in_it() {
        let bits = ["\"", "'", "`", "\\", "/*", "*/", "//", "#", "$", "${", "}", "é", "漢", "😀", "\n", " ", "a", "1.", "0x", "<", "</b", ">", "=", "--", "[[", "'''", "fn", "if", ":", ";", "|"];
        let mut seed = 7u64;
        for n in 0..6000 {
            let mut t = String::new();
            for _ in 0..n % 14 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                t.push_str(bits[(seed >> 33) as usize % bits.len()]);
            }
            for s in SPEECHES {
                let mut end = 0;
                for (r, _) in parts(s.names.split(' ').next().unwrap(), &t) {
                    assert!(r.start >= end && r.end > r.start && t.get(r.clone()).is_some(), "{} {t:?} {r:?}", s.names);
                    end = r.end;
                }
            }
        }
    }
}
