//! Reading what an agent asked for. Agents act through fenced blocks:
//!
//! ````text
//! ```write path/to/file        a whole file (nested ``` fences tracked)
//! ```edit path                 SEARCH/REPLACE blocks
//! ```patch                     a unified diff
//! ```bash  ```test  ```read …  one-line or multi-line tool calls
//! ````
//!
//! The file-block parser is fence-aware: a README's own ```bash examples are
//! part of the file, never run; a 4-backtick block ends only at ````; and a
//! block whose end is genuinely ambiguous writes nothing.

use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq)]
pub struct FileBlock {
    pub tag: String,
    pub path: String,
    pub body: String,
    pub ambiguous: bool,
    pub start: usize,
    pub end: usize,
}

/// A non-file tool block: ```tag arg\nbody```.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolBlock {
    pub tag: String,
    pub arg: String,
    pub body: String,
    pub start: usize,
    pub end: usize,
}

fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("valid regex")
}

/// `[ \t]*(```|````)(write|append|edit|patch)` not followed by a letter.
fn file_fence(line: &str) -> Option<(String, String, String)> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| re(r"^[ \t]*(`{3,4})(write|append|edit|patch)(.*)$"));
    let c = r.captures(line)?;
    let rest = c.get(3).map_or("", |m| m.as_str());
    if rest.chars().next().is_some_and(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    Some((c[1].to_string(), c[2].to_string(), rest.trim().to_string()))
}

/// Files whose text may hold ``` fences of their own.
fn doc_ext(path: &str) -> bool {
    let p = path.to_lowercase();
    [".md", ".markdown", ".mdx", ".rst", ".txt", ".adoc", ".ipynb", ".org"].iter().any(|e| p.ends_with(e))
}

const HEAD_LANGS: &[&str] = &["html", "htm", "css", "js", "javascript", "ts", "typescript", "tsx", "jsx",
    "python", "py", "json", "yaml", "yml", "toml", "md", "markdown", "sh", "bash", "text", "txt", "rust",
    "go", "c", "cpp", "java", "ruby", "php", "lua", "sql", "xml", "svg"];

/// The path a model meant: `: app.py`, "app.py", `app.py`, path=app.py,
/// ./app.py and `app.py python` all mean app.py.
pub fn clean_head(head: &str) -> String {
    static PFX: OnceLock<regex::Regex> = OnceLock::new();
    let mut h = head.trim().trim_start_matches(':').trim().to_string();
    let pfx = PFX.get_or_init(|| re(r"(?i)^(?:path|file|filename)\s*[:=]\s*"));
    h = pfx.replace(&h, "").to_string();
    let b = h.as_bytes();
    if b.len() >= 2 && b[0] == b[b.len() - 1] && matches!(b[0], b'"' | b'\'' | b'`') {
        h = h[1..h.len() - 1].trim().to_string();
    }
    if let Some((first, last)) = h.rsplit_once(char::is_whitespace) {
        if HEAD_LANGS.contains(&last.to_lowercase().as_str()) && first.contains('.') {
            h = first.trim().trim_matches(|c| matches!(c, '"' | '\'' | '`')).to_string();
        }
    }
    while let Some(rest) = h.strip_prefix("./") {
        h = rest.to_string();
    }
    h
}

fn is_sr_open(st: &str) -> bool {
    let t = st.trim_end();
    let n = t.chars().take_while(|&c| c == '<').count();
    (5..=9).contains(&n) && t[n..].trim_start_matches(' ') == "SEARCH"
}

fn is_sr_close(st: &str) -> bool {
    let t = st.trim_end();
    let n = t.chars().take_while(|&c| c == '>').count();
    (5..=9).contains(&n) && t[n..].trim_start_matches(' ') == "REPLACE"
}

/// "report.xlsx from rows.txt" -> (what is written, the file its content is in).
pub fn written_from(head: &str) -> Option<(&str, &str)> {
    let (to, from) = head.rsplit_once(" from ")?;
    let clean = |p: &str| !p.trim().is_empty() && !p.trim().starts_with('-');
    (clean(to) && clean(from)).then(|| (to.trim(), from.trim().trim_matches(|c| matches!(c, '"' | '\'' | '`'))))
}

/// "discounts.xlsx password: sommer26" -> (the rest, the password): a file that is opened, or locked, with it.
pub fn with_password(head: &str) -> Option<(&str, &str)> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| re(r#"(?i)^(.*?\S)[\s,;(]+(?:with\s+)?(?:the\s+)?password(?:\s*[:=]\s*(?:"([^"]+)"|'([^']+)'|`([^`]+)`|(\S.*?))|\s+(?:"([^"]+)"|'([^']+)'|`([^`]+)`))\)?\s*$"#));
    let c = r.captures(head)?;
    let bare = |p: &'static str| move |c: char| p.contains(c);
    Some((c.get(1)?.as_str().trim_end_matches(bare(",;( ")).trim_matches(bare("\"'`")), (2..=8).find_map(|i| c.get(i))?.as_str()))
}

/// "contract-en.docx like Vertrag.docx" -> (what is written, the document whose look it takes).
pub fn written_like(head: &str) -> Option<(&str, &str)> {
    const PAPERS: &[&str] = &["docx", "docm", "dotx", "pptx", "pptm", "ppsx", "odt", "odp"];
    fn bare(p: &str) -> &str {
        p.trim().trim_matches(|c| matches!(c, '"' | '\'' | '`'))
    }
    let end = |p: &str| p.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    let (to, like) = head.rsplit_once(" like ")?;
    let (to, like) = (bare(to), bare(like));
    let (a, b) = (end(to), end(like));
    (PAPERS.contains(&b.as_str()) && (a == "pdf" || PAPERS.contains(&a.as_str()) && a[..2] == b[..2])).then_some((to, like))
}

/// The line that closes a file's block (and where in it, when text stands before the mark), and the first bare fence in it.
fn closing(lines: &[&str], from: usize, tag: &str, fence: &str) -> (Option<usize>, Option<usize>, Option<usize>) {
    let (mut depth, mut first_bare, mut in_sr) = (0i32, None, false);
    for (k, l) in lines.iter().enumerate().skip(from) {
        let st = l.trim();
        if tag == "edit" {
            if is_sr_open(st) {
                in_sr = true;
                continue;
            }
            if is_sr_close(st) {
                in_sr = false;
                continue;
            }
            if in_sr {
                continue;
            }
        }
        if fence.len() == 4 {
            if st == "````" {
                return (Some(k), None, first_bare);
            }
        } else if st == "```" {
            first_bare.get_or_insert(k);
            if depth == 0 {
                return (Some(k), None, first_bare);
            }
            depth -= 1;
        } else if st.starts_with("```") && !st.starts_with("````") {
            depth += 1;
        } else if l.trim_end().ends_with(fence) && depth == 0 {
            return (Some(k), l.trim_end().rfind(fence), first_bare);
        }
    }
    (None, None, first_bare)
}

/// The file whose block hasn't ended at the end of the text: where it begins, its first line without the backticks, and
/// where its text begins (None: that line isn't whole).
pub(crate) fn open_file(text: &str) -> Option<(usize, String, Option<usize>)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let (mut i, mut at) = (0, 0);
    while i < lines.len() {
        let next = at + lines[i].len() + 1;
        if let Some((fence, tag, head)) = file_fence(lines[i]).filter(|(f, _, h)| !h.ends_with(f.as_str())) {
            let end = if tag == "patch" { (i + 1..lines.len()).find(|k| lines[*k].trim_end() == fence) } else { closing(&lines, i + 1, &tag, &fence).0 };
            let Some(k) = end else { return Some((at, format!("{tag} {head}"), (i + 1 < lines.len()).then_some(next))) };
            at += lines[i..=k].iter().map(|l| l.len() + 1).sum::<usize>();
            i = k + 1;
            continue;
        }
        (i, at) = (i + 1, next);
    }
    None
}

/// ```write / ```edit / ```patch blocks, nested-fence aware.
pub fn file_blocks(text: &str) -> Vec<FileBlock> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut offs = Vec::with_capacity(lines.len());
    let mut pos = 0;
    for l in &lines {
        offs.push(pos);
        pos += l.len() + 1;
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some((fence, tag, mut head)) = file_fence(lines[i]) else {
            i += 1;
            continue;
        };
        let mut j = i + 1;
        if head.ends_with(&fence) {
            // ```write report.xlsx from rows.txt```: what a command made is its content; ```write a.py``` is empty
            let h = clean_head(head.trim_end_matches('`'));
            if tag == "write" && written_from(&h).is_some() {
                out.push(FileBlock { tag, path: h, body: String::new(), ambiguous: false, start: offs[i], end: (offs[i] + lines[i].len()).min(text.len()) });
            }
            i += 1;
            continue;
        }
        if tag == "patch" {
            // every diff body line starts with ' ', '+' or '-': only the
            // closing fence can be exactly the fence
            let mut k = j;
            while k < lines.len() && lines[k].trim_end() != fence {
                k += 1;
            }
            if k >= lines.len() {
                i += 1;
                continue;
            }
            let mut body: Vec<&str> = Vec::new();
            if !head.is_empty() {
                body.push(&head);
            }
            body.extend(&lines[j..k]);
            out.push(FileBlock { tag, path: String::new(), body: body.join("\n") + "\n", ambiguous: false,
                                 start: offs[i], end: (offs[k] + lines[k].len()).min(text.len()) });
            i = k + 1;
            continue;
        }
        if head.is_empty() {
            if j >= lines.len() {
                break;
            }
            head = lines[j].trim().to_string();
            j += 1;
        }
        let head = clean_head(&head);
        let body_start = j;
        let (mut end_line, end_col, first_bare) = closing(&lines, j, &tag, &fence);
        if end_line.is_none() {
            end_line = first_bare; // unbalanced: the first bare fence
        }
        let Some(el) = end_line else {
            i += 1; // never closed (cut off)
            continue;
        };
        let mut body = match end_col {
            Some(c) => {
                let mut v: Vec<&str> = lines[body_start..el].to_vec();
                v.push(&lines[el][..c]);
                v.join("\n")
            }
            None => {
                let mut b = lines[body_start..el].join("\n");
                if el > body_start {
                    b.push('\n');
                }
                b
            }
        };
        let mut end = offs[el] + lines[el].len();
        // A bare ``` inside a 3-backtick block is undecidable for a document
        // (or after an empty body): a later fence that closes nothing means
        // we may have closed too early. Write nothing; hide it all.
        let mut ambiguous = false;
        if fence.len() == 3 && tag == "write" && written_from(&head).is_none() && (doc_ext(&head) || body.trim().is_empty()) {
            let mut depth_after = 0;
            for (n, ln) in lines.iter().enumerate().skip(el + 1) {
                if file_fence(ln).is_some() {
                    break;
                }
                let st = ln.trim();
                if st == "```" {
                    if depth_after > 0 {
                        depth_after -= 1;
                        continue;
                    }
                    ambiguous = true;
                    end = offs[n] + ln.len();
                    continue;
                }
                if st.starts_with("```") && !st.starts_with("````") && !(st.len() > 6 && st.ends_with("```")) {
                    depth_after += 1;
                }
            }
        }
        if body.contains('\r') {
            body = body.replace("\r\n", "\n");
        }
        out.push(FileBlock { tag, path: head, body, ambiguous, start: offs[i], end: end.min(text.len()) });
        i = el + 1;
    }
    out
}

/// SEARCH/REPLACE pairs in an edit body. Every marker is a whole line and the
/// divider is exactly seven '='.
pub fn edit_pairs(text: &str) -> Vec<(String, String)> {
    edits(text).iter().map(|e| halves(e, &|_| false)).collect()
}

/// What stands between SEARCH and REPLACE in each block of an edit body.
pub(crate) fn edits(text: &str) -> Vec<String> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| re(r"(?ms)^<{5,9} ?SEARCH[ \t]*\n(.*?^={7}[ \t]*\n.*?)\n?^>{5,9} ?REPLACE[ \t]*$"));
    r.captures_iter(&text.replace("\r\n", "\n")).map(|c| c[1].to_string()).collect()
}

/// One block, old and new. The text itself can have lines of seven '=': a merge
/// conflict being put right has, and so has a heading underlined. The divider is
/// the last one with a text before it that is `there` in the file; else the
/// first that cuts no conflict in two.
pub(crate) fn halves(block: &str, there: &dyn Fn(&str) -> bool) -> (String, String) {
    let mut cuts = vec![];
    let mut at = 0;
    for l in block.split_inclusive('\n') {
        if l.trim_end() == "=======" {
            cuts.push((block[..at].strip_suffix('\n').unwrap_or(&block[..at]), &block[at + l.len()..]));
        }
        at += l.len();
    }
    let whole = |s: &str| {
        let marks = |m: &str| s.lines().filter(|l| l.starts_with(m)).count();
        marks("<<<<<<< ") == marks(">>>>>>> ")
    };
    let hit = if cuts.len() < 2 { None } else {
        cuts.iter().rev().find(|c| there(c.0)).or_else(|| cuts.iter().find(|c| whole(c.0) && whole(c.1)))
    };
    let (old, new) = hit.or(cuts.first()).copied().unwrap_or((block, ""));
    (old.to_string(), new.to_string())
}

/// Is what stands before a command said to the user, for them to run: "If you
/// ever want to undo it:", "Run this in a terminal and paste what it prints:"?
/// Only who the sentence itself speaks to counts: "Checking if you have Docker:",
/// "Starting it so you can try it:" and "The packages you need:" speak of its own work.
pub(crate) fn to_the_user(before: &str) -> bool {
    static R: OnceLock<[regex::Regex; 5]> = OnceLock::new();
    let [me, lead, main, wish, looks] = R.get_or_init(|| [
        re(r"\b(?:I|(?i:my|we|let me|let['’]s|let us|ich|yo))\b"),
        // (what a sentence may begin with before it begins)
        re(r"(?i)^[\W\d_]*(?:(?:and|or|but|then|also|later|now|finally|done|ok|okay|afterwards?|after that|from now on|for later|of course|instead|alternatively|otherwise|if so|here|und|oder|später|i|ili|et|ou|y|también|o|e)\b[\s,:]+)*"),
        re(concat!(r"(?i)^(?:if|when|whenever|once|in case|should|unless|as soon as|(?:the )?next time) you(?:['’](?:d|re|ll|ve))?\b|^next time,",
            r"|(?:^|[,;:–—]\s(?:(?:and|but|then|now|later|so)\s)?|\b(?:and|but|or)\s)you(?:['’]ll)?(?: (?:always|still|only|just|also|then))* (?:can|could|may|might|(?:need|have) to)\b",
            r"|^(?:run|type|paste|enter|execute|copy|use|try|do) (?:this|these|it|the following|that)\b[^.]{0,80}(?:\bin(?:to)? (?:a|your|the) (?:terminal|shell|console)\b|\bon (?:your (?:own|other|phone|server|computer|machine|laptop|pc|mac|tablet|side|end|router|desktop|pi|nas)|the other|(?:it|that)[, ]+and)\b|\band (?:paste|send|tell|show|copy|say)\b|\blater(?:\W*$|\W+(?:if|when|on|to)\b))",
            r"|\byourself\b|\bfor you to (?:run|type|paste|do)\b|^by hand\b.*\byou\b|^to\b.*\bby hand\b",
            r"|^(?:how )?to (?:undo|revert|roll back|go back|uninstall|put (?:it|them|everything|that) back|bring (?:it|them) back)\b",
            r"|^(?:wenn|falls|sobald) (?:du|sie)\b|^(?:\w+ )?(?:du kannst|kannst du|sie können|können sie)\b",
            r"|^(?:ako|kad|kada) (?:želiš|zelis|hoćeš|hoces|želite|zelite|hoćete|budeš|budes|ti|vam)\b|^(?:(?:kasnije|to|uvijek|poslije) )?(?:možeš|mozes|možete|mozete)\b",
            r"|^si (?:tu|vous)\b|^(?:tu peux|vous pouvez)\b|^si (?:quieres|deseas|necesitas|quiere|desea)\b|^(?:puedes|puede)\b|^se (?:vuoi|vuole|quiser|quiseres)\b|^(?:puoi|può|podes|você pode)\b")),
        // "…, if you ever want it back:"
        re(concat!(r"(?i)\b(?:if|when|whenever|once|in case) you(?:['’](?:re|d))?(?: ever)? (?:want|need|like|prefer|wish|ready|rather|change|feel|decide|care)\b",
            r"|\b(?:wenn|falls) (?:du|sie)\b[^,;:]*\b(?:willst|wollen|möchtest|möchten|brauchst|brauchen)\b|\bako (?:želiš|zelis|hoćeš|hoces|želite|zelite|hoćete|zatreba)\b")),
        re(r"(?i)\b(?:check|see|look|find|test|verif|mak|ensur|know|determin|learn|confirm|detect|depend|decid|ask|tell|show|say|prüf|schau|provjer|vid)\w*\b[^,;:]{0,40}$"),
    ]);
    let line = before.trim_end().lines().last().unwrap_or("").trim();
    // (its last sentence: what comes before it may be about anything)
    let from = line.char_indices().filter(|(i, c)| matches!(c, '.' | '!' | '?') && line[i + c.len_utf8()..].starts_with(' ')).map(|(i, c)| i + c.len_utf8()).next_back().unwrap_or(0);
    let said = line[from..].replace("let me know", "say").replace("tell me", "tell").replace("send me", "send");
    if me.is_match(&said) {
        return false;
    }
    let said = &said[lead.find(&said).map_or(0, |m| m.end())..];
    main.is_match(said) || wish.find_iter(said).any(|m| !looks.is_match(&said[..m.start()]))
}

/// A command with a blank to fill in: a word of it is `<your-name>` or begins with `YOUR_KEY`, `/path/to/`. What looks for
/// such a word, or puts another in its place (`sed -i s#/path/to/app#/srv/app# app.ini`), is work like any other.
fn to_fill_in(cmd: &str) -> bool {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| re(r"(?:^|[\s=:@,(])(?:(?i:<your[\w .-]*>)|/path/to/|YOUR_[A-Z])"));
    if cmd.contains("<<") || !r.is_match(&cmd.replace(['"', '\''], " ")) {
        return false;
    }
    // (each command by itself; what is between quotes parts nothing)
    let mut quote = None;
    let each = cmd.split(|c: char| match quote {
        Some(q) => { if c == q { quote = None } false }
        None if matches!(c, '"' | '\'') => { quote = Some(c); false }
        None => matches!(c, '\n' | ';' | '|' | '&'),
    });
    each.into_iter().any(|p| {
        let ws: Vec<&str> = p.split_whitespace().skip_while(|w| matches!(*w, "sudo" | "env" | "time" | "if" | "then" | "else" | "do" | "while" | "!" | "{" | "(")).collect();
        let prog = ws.first().map_or("", |w| w.trim_start_matches(['(', '$']).rsplit('/').next().unwrap_or(w));
        let looks = matches!(prog, "grep" | "egrep" | "fgrep" | "zgrep" | "rg" | "ag" | "ack" | "sed" | "awk" | "gawk" | "perl" | "python" | "python3" | "node" | "ruby" | "jq" | "tr" | "echo" | "printf" | "test" | "[" | "[[")
            || prog == "git" && ws.contains(&"grep");
        !looks && r.is_match(&p.replace(['"', '\''], " "))
    })
}

/// Commands an answer shows the user, to run themselves some day, are no calls:
/// their blocks become ones to read (```shell).
pub fn for_the_user(text: &str, tags: &[&str]) -> String {
    let mut out = text.to_string();
    if !text.contains("```") {
        return out;
    }
    for b in tool_blocks(text, tags).iter().rev().filter(|b| matches!(b.tag.as_str(), "bash" | "sh" | "pc") && b.arg.trim().is_empty() && !b.body.trim().is_empty()) {
        let Some(at) = text[b.start..b.end].find(&b.tag).map(|i| b.start + i) else { continue };
        if to_fill_in(&b.body) || to_the_user(&text[..b.start]) {
            out.replace_range(at..at + b.tag.len(), "shell");
        }
    }
    out
}

/// Tools whose whole call is the opening line (a query, a URL, a name).
const ONE_LINE: &[&str] = &["search", "fetch", "folder", "devices", "check", "push", "pull", "images", "videos", "remember", "forget", "def", "refs", "find", "page"];

/// Some models end a call the way their native tool format does
/// (`</parameter>`, `</invoke>`, `<parameter name="query">` before it).
/// -> the text without those tags, and whether there were any.
fn strip_xml(s: &str) -> (String, bool) {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| re(r#"</?(?:parameter|invoke|tool_call|function_calls?|antml:[a-z_]+|arg_value|arg_key)\b[^>]*>"#));
    if !r.is_match(s) {
        return (s.to_string(), false);
    }
    (r.replace_all(s, " ").split_whitespace().collect::<Vec<_>>().join(" "), true)
}

/// Tool blocks with any of `tags`, outside file blocks: ```tag arg\nbody```
/// or the one-line ```tag arg```.
pub fn tool_blocks(text: &str, tags: &[&str]) -> Vec<ToolBlock> {
    walk(text, tags).0
}

/// What a fence says when what is in it is there to be read: languages, and the usual words for output.
const SHOWN: &[&str] = &["text", "txt", "plain", "plaintext", "output", "stdout", "stderr", "log", "logs", "console", "terminal", "shell", "shellscript",
    "zsh", "fish", "csh", "ksh", "powershell", "pwsh", "cmd", "bat", "batch", "dos", "shellsession", "session", "python", "python3", "pycon", "ipython", "rust", "ruby",
    "perl", "php", "java", "kotlin", "scala", "groovy", "gradle", "swift", "objc", "objective-c", "golang", "cpp", "csharp", "fsharp", "vbnet", "dart", "lua",
    "julia", "haskell", "elm", "erlang", "elixir", "clojure", "lisp", "scheme", "racket", "ocaml", "nim", "zig", "crystal", "fortran", "pascal", "delphi",
    "ada", "cobol", "matlab", "octave", "solidity", "assembly", "asm", "nasm", "wasm", "wat", "verilog", "vhdl", "javascript", "typescript", "jsx", "tsx",
    "json", "json5", "jsonc", "jsonl", "ndjson", "yaml", "yml", "toml", "ini", "conf", "config", "cfg", "properties", "env", "dotenv", "xml", "html", "xhtml",
    "svg", "css", "scss", "sass", "less", "stylus", "vue", "svelte", "astro", "angular", "handlebars", "jinja", "jinja2", "liquid", "twig", "erb", "ejs", "pug",
    "markdown", "mdx", "rst", "adoc", "asciidoc", "latex", "tex", "math", "katex", "bibtex", "typst", "diff", "sql", "mysql", "postgresql", "postgres", "psql",
    "sqlite", "plsql", "tsql", "cypher", "graphql", "gql", "proto", "protobuf", "thrift", "csv", "tsv", "mermaid", "plantuml", "puml", "dot", "graphviz", "dbml",
    "dockerfile", "docker", "docker-compose", "compose", "containerfile", "makefile", "make", "cmake", "ninja", "bazel", "starlark", "nix", "terraform", "hcl",
    "puppet", "ansible", "nginx", "apache", "apacheconf", "systemd", "desktop", "crontab", "cron", "http", "https", "url", "uri", "curl", "regex", "regexp", "ebnf", "bnf",
    "vim", "viml", "emacs", "elisp", "gitignore", "gitconfig", "git", "ssh", "sshconfig", "tcl", "awk", "sed", "jq", "qml", "gdscript", "glsl", "hlsl", "wgsl",
    "ascii", "art", "tree", "example", "quote", "note", "warning", "tip", "info", "poem", "lyrics", "recipe", "table", "excel", "email", "letter", "message", "prompt",
    "applescript", "autohotkey", "ahk", "vba", "abap", "apex", "arduino", "ino", "gcode", "postscript", "smalltalk", "prolog", "coq", "lean", "agda", "sas", "stata",
    "spss", "pseudocode", "pseudo", "diagram", "ruby-repl", "irb", "node", "deno", "bun", "npm", "pip", "hex", "hexdump", "binary", "code", "snippet", "file"];

/// Blocks made like a call to a tool there is none of (```health this
/// computer```): a name that is no language, with what to do it to. Ones with
/// something in them count beside calls only; alone, they may well be meant to be read.
pub fn unknown_calls(text: &str, tags: &[&str]) -> Vec<ToolBlock> {
    let (calls, others) = walk(text, tags);
    let beside = !calls.is_empty();
    others.into_iter().filter(|b| {
        let name = b.tag.len() > 2 && b.tag.starts_with(|c: char| c.is_ascii_lowercase()) && !SHOWN.contains(&b.tag.to_ascii_lowercase().as_str());
        let (empty, first) = (b.body.trim().is_empty(), b.arg.split_whitespace().next().unwrap_or(""));
        // (`title="x"`, `{1,3}` and `Cargo.toml` say more about what is shown)
        let about = first.contains('=') || first.starts_with(['{', '[', '(', ':', ',', '#', '%', '.', '/', '+', '*']);
        name && !about && if b.arg.is_empty() { empty && text[b.start..b.end].contains('\n') } else { empty || beside }
    }).collect()
}

/// The calls, and the fenced blocks that are none.
fn walk(text: &str, tags: &[&str]) -> (Vec<ToolBlock>, Vec<ToolBlock>) {
    let mut others = Vec::new();
    let skip: Vec<(usize, usize)> = file_blocks(text).iter().map(|b| (b.start, b.end)).collect();
    let mut out = Vec::new();
    let lines: Vec<&str> = text.split('\n').collect();
    let mut offs = Vec::new();
    let mut pos = 0;
    for l in &lines {
        offs.push(pos);
        pos += l.len() + 1;
    }
    let mut i = 0;
    // (so many backticks are never closed from here on: looked for once)
    let mut never = usize::MAX;
    while i < lines.len() {
        let line = lines[i].trim_start();
        let inside = crate::foreign::inside(&skip, offs[i]);
        let ticks = line.len() - line.trim_start_matches('`').len();
        if ticks < 3 || inside {
            i += 1;
            continue;
        }
        let rest = &line[ticks..];
        let tag_end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(rest.len());
        let tag = &rest[..tag_end];
        if !tags.contains(&tag) {
            // some other fenced block (an example for the user): skip past it
            let after = rest[tag_end..].trim();
            if ticks > 3 {
                // (made with more of them so that it can hold others: nothing in it is a call)
                let end = if ticks >= never { None } else { (i + 1..lines.len()).find(|k| closes(lines[*k], ticks)) };
                if end.is_none() {
                    never = never.min(ticks);
                }
                i = end.map_or(i + 1, |k| k + 1);
                continue;
            }
            if let Some(one) = after.strip_suffix("```") {
                others.push(ToolBlock { tag: tag.into(), arg: one.trim().into(), body: String::new(), start: offs[i], end: offs[i] + lines[i].len() });
                i += 1;
                continue;
            }
            let mut k = i + 1;
            while k < lines.len() && lines[k].trim() != "```" {
                k += 1;
            }
            if k < lines.len() {
                others.push(ToolBlock { tag: tag.into(), arg: after.into(), body: lines[i + 1..k].join("\n"), start: offs[i], end: offs[k] + lines[k].len() });
            }
            i = k + 1;
            continue;
        }
        let (after, xml) = strip_xml(rest[tag_end..].trim());
        if let Some(one) = after.strip_suffix(&line[..ticks]) {
            out.push(ToolBlock { tag: tag.into(), arg: strip_xml(one).0.trim().into(), body: String::new(),
                                 start: offs[i], end: offs[i] + lines[i].len() });
            i += 1;
            continue;
        }
        let k = end_of(&lines, i, ticks, WORDS.contains(&tag));
        // a one-line call written without its closing fence: ended by a
        // tool-call tag (```search q</parameter>) or followed straight by
        // the next call. The line is the whole call; nothing after it is.
        let next_opens = lines[i + 1..].iter().find(|l| !l.trim().is_empty())
            .is_none_or(|l| l.trim_start().starts_with("```") && l.trim() != "```");
        if ONE_LINE.contains(&tag) && !after.is_empty() && (xml || next_opens || k >= lines.len()) {
            // its fence, if it comes right after, belongs to it
            let close = (i + 1..lines.len()).find(|&j| !lines[j].trim().is_empty()).filter(|&j| lines[j].trim() == "```");
            let last = close.unwrap_or(i);
            out.push(ToolBlock { tag: tag.into(), arg: after.trim().into(), body: String::new(),
                                 start: offs[i], end: offs[last] + lines[last].len() });
            i = last + 1;
            continue;
        }
        if k >= lines.len() {
            break; // still open (cut off): not a call
        }
        out.push(ToolBlock { tag: tag.into(), arg: after, body: lines[i + 1..k].join("\n"),
                             start: offs[i], end: offs[k] + lines[k].len() });
        i = k + 1;
    }
    (out, others)
}

/// Tools that are handed text for a person, which can hold blocks of its own.
const WORDS: &[&str] = &["done", "submit", "ask", "team", "assign", "review"];

/// Is this line the end of a block that began with so many backticks?
fn closes(line: &str, ticks: usize) -> bool {
    let t = line.trim();
    t.len() >= ticks && t.bytes().all(|b| b == b'`') && (ticks > 3 || t.len() == 3)
}

/// The line that ends the block begun in line `i` (the number of lines: none
/// does). In `words`, a block that is opened is closed before.
fn end_of(lines: &[&str], i: usize, ticks: usize, words: bool) -> usize {
    let first = (i + 1..lines.len()).find(|k| closes(lines[*k], ticks)).unwrap_or(lines.len());
    if words && ticks == 3 {
        let mut open = false;
        for (k, l) in lines.iter().enumerate().skip(i + 1) {
            let t = l.trim();
            if closes(l, 3) {
                if !open { return k }
                open = false;
            } else if t.starts_with("```") && !(t.len() > 6 && t.ends_with("```")) {
                open = true;
            }
        }
    }
    first
}

/// A fenced block named after what a tool is called elsewhere (```read_file x```,
/// ```web_search y```) gets the name it has here. How many there were.
pub(crate) fn rename_calls(text: &str, tags: &[&str], name: impl Fn(&str) -> Option<String>) -> (String, usize) {
    let (mut out, mut n) = (text.to_string(), 0);
    for b in walk(text, tags).1.iter().rev() {
        if SHOWN.contains(&b.tag.as_str()) || !(b.tag.contains('_') || PLAIN.contains(&b.tag.as_str())) {
            continue;
        }
        if let Some(t) = name(&b.tag).filter(|t| *t != b.tag) {
            let at = b.start + text[b.start..].find("```").unwrap_or(0) + 3;
            out.replace_range(at..at + b.tag.len(), &t);
            n += 1;
        }
    }
    (out, n)
}

/// Names of one word that mean a tool and nothing else.
const PLAIN: &[&str] = &["health", "healthcheck", "websearch", "ripgrep", "rg", "screenshot", "transcribe", "reminder"];

/// Blocks that open but never close (or otherwise weren't read as calls):
/// each as its opening line. Nothing in them ran, and the agent must hear so.
pub fn unclosed(text: &str, tags: &[&str]) -> Vec<String> {
    unclosed_at(text, tags).into_iter().map(|(_, l)| l).collect()
}

/// Where each block that never closes starts (byte offset), with its line.
fn unclosed_at(text: &str, tags: &[&str]) -> Vec<(usize, String)> {
    let mut spans: Vec<(usize, usize)> = file_blocks(text).iter().map(|b| (b.start, b.end)).collect();
    spans.extend(tool_blocks(text, tags).iter().map(|b| (b.start, b.end)));
    // fenced examples in prose (```python … ```) are skipped the way tool_blocks skips them
    let mut out = Vec::new();
    let lines: Vec<&str> = text.split('\n').collect();
    let mut pos = 0;
    let mut other = None;
    for l in &lines {
        let off = pos;
        pos += l.len() + 1;
        if spans.iter().any(|(a, b)| off >= *a && off <= *b) {
            continue;
        }
        let t = l.trim_start();
        let rest = t.trim_start_matches('`');
        let ticks = t.len() - rest.len();
        if ticks < 3 {
            continue;
        }
        let tag_end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(rest.len());
        let tag = &rest[..tag_end];
        if let Some(n) = other {
            if closes(t, n) {
                other = None;
            }
            continue;
        }
        if file_fence(l).is_some() || tags.contains(&tag) {
            out.push((off, l.trim().chars().take(80).collect()));
        } else if !tag.is_empty() || rest.trim().is_empty() {
            other = (!(rest.len() > 3 && rest.trim_end().ends_with("```"))).then_some(ticks);
        }
    }
    out
}

/// A reply cut where the model started writing the conversation's next
/// turns itself: a transcript marker ("NOW:", "EARLIER IN THIS CHAT:", a
/// chat-template token), or an exchange — a "user: …" line answered later
/// by a "lead: …" / "assistant: …" line. A lone "user: postgres" is just
/// text. Lines inside fenced blocks never count.
pub fn without_made_up_turns(text: &str) -> &str {
    static MARK: OnceLock<regex::Regex> = OnceLock::new();
    static USER: OnceLock<regex::Regex> = OnceLock::new();
    static BOT: OnceLock<regex::Regex> = OnceLock::new();
    let mark = MARK.get_or_init(|| re(r"^(?:(?:NOW|EARLIER IN THIS CHAT):\s*$|<\|(?:user|im_start|im_end)\|?>)"));
    let user = USER.get_or_init(|| re(r"^(?i:user|human|you)\s*:\s"));
    let bot = BOT.get_or_init(|| re(r"^(?i:lead|assistant|chuck|ai)\s*:\s"));
    let mut pos = 0;
    let mut fenced = false;
    let mut prev_blank = true;
    let mut first_user = None;
    for l in text.split('\n') {
        let t = l.trim_start();
        if t.starts_with("```") {
            // a one-line block (```search q```) opens and closes on its line
            if !(t.trim_end().len() > 6 && t.trim_end().ends_with("```")) {
                fenced = !fenced;
            }
        } else if !fenced && prev_blank && pos > 0 {
            if mark.is_match(l) {
                return text[..first_user.unwrap_or(pos)].trim_end();
            }
            if user.is_match(l) && first_user.is_none() {
                first_user = Some(pos);
            } else if bot.is_match(l) {
                if let Some(u) = first_user {
                    return text[..u].trim_end();
                }
            }
        }
        prev_blank = l.trim().is_empty();
        pos += l.len() + 1;
    }
    text
}

/// The reply tried to call a tool in its own native format.
pub fn native_tool_markup(text: &str) -> bool {
    !crate::foreign::regions(text).is_empty()
}

/// The reply with every tool and file block removed: what the user reads.
pub fn prose(text: &str, tags: &[&str]) -> String {
    let text = &*crate::torn::without_lost(text);
    let mut spans: Vec<(usize, usize)> = file_blocks(text).iter().map(|b| (b.start, b.end)).collect();
    spans.extend(tool_blocks(text, tags).iter().map(|b| (b.start, b.end)));
    spans.extend(unknown_calls(text, tags).iter().map(|b| (b.start, b.end)));
    spans.extend(crate::foreign::regions(text));
    // a block that never closed is a call that didn't run, not words for the user: it and what follows
    if let Some((at, _)) = unclosed_at(text, tags).first() {
        spans.push((*at, text.len()));
    }
    spans.sort();
    let mut out = String::new();
    let mut pos = 0;
    for (a, b) in spans {
        if a >= pos {
            out.push_str(&text[pos..a]);
            pos = b.min(text.len());
        } else if b > pos {
            pos = b.min(text.len());
        }
    }
    if pos < text.len() {
        out.push_str(&text[pos..]);
    }
    // a turn's own end mark, written out by a server that should have kept it
    static MARK: OnceLock<regex::Regex> = OnceLock::new();
    let out = MARK.get_or_init(|| re(r"<｜(?:begin▁of▁sentence|end▁of▁sentence|Assistant)｜>|</?think>")).replace_all(&out, "");
    close_up(&out)
}

/// Nothing to see in it: spaces, characters without a shape, a web page's
/// own empty lines (`&nbsp;`, `<br>`).
fn blank(line: &str) -> bool {
    let unseen = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180e}'
        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}');
    if line.chars().all(unseen) {
        return true;
    }
    static HTML: OnceLock<regex::Regex> = OnceLock::new();
    line.len() < 400 && line.contains(['&', '<']) && HTML.get_or_init(|| re(r"(?i)&nbsp;|&#160;|&#8203;|&#x200b;|&zwnj;|&ZeroWidthSpace;|</?(?:br|p|div|span)\s*/?>"))
        .replace_all(line, "").chars().all(unseen)
}

/// Words without holes: never more than one empty line in a row (whatever
/// it is made of), none at the ends, and no endless run of spaces. What is
/// in a code fence stays as it is.
pub fn close_up(text: &str) -> String {
    // (the other characters that begin a line)
    let text = text.replace("\r\n", "\n").replace(['\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'], "\n");
    let mut out = String::with_capacity(text.len());
    let (mut empty, mut fence) = (false, None::<usize>);
    for l in text.lines() {
        let ticks = l.trim_start().chars().take_while(|c| *c == '`').count();
        match fence {
            Some(n) => if ticks >= n && l.trim().len() == ticks { fence = None },
            None if ticks >= 3 && !l.trim_start()[ticks..].contains('`') => {
                if empty && !out.is_empty() {
                    out.push('\n');
                }
                fence = Some(ticks);
            }
            None => {
                if blank(l) {
                    empty = true;
                    continue;
                }
                if empty && !out.is_empty() {
                    out.push('\n');
                }
                empty = false;
                static WIDE: OnceLock<regex::Regex> = OnceLock::new();
                out.push_str(&WIDE.get_or_init(|| re(r"(\S)[\s\u{200b}\u{2800}\u{3164}]{9,}")).replace_all(l.trim_end(), "$1    "));
                out.push('\n');
                continue;
            }
        }
        empty = false;
        out.push_str(l);
        out.push('\n');
    }
    out.truncate(out.trim_end().len());
    // (a fence with nothing after it is what was left of a block taken out)
    if fence.is_some() && out.lines().last().is_some_and(|l| closes(l, 3)) {
        out.truncate(out.rfind('\n').unwrap_or(0));
        out.truncate(out.trim_end().len());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_is_no_part_of_a_files_name() {
        for (s, f, p) in [("a b.xlsx password: sommer 26", "a b.xlsx", "sommer 26"), ("a.pdf:3-9 password=\"x y\"", "a.pdf:3-9", "x y"), ("'a.xlsx' with the password 'q)'", "a.xlsx", "q)"),
                          ("a.docx (password: geheim)", "a.docx", "geheim"), ("b.xlsx from a.xlsx password: ü1", "b.xlsx from a.xlsx", "ü1"), ("a.xlsx, Password: A", "a.xlsx", "A")] {
            assert_eq!(with_password(s), Some((f, p)), "{s}");
        }
        for s in ["password list.txt", "my password notes.txt", "a.txt", "password: x", "reset password.md"] {
            assert_eq!(with_password(s), None, "{s}");
        }
    }

    #[test]
    fn a_file_can_be_written_from_one_a_command_made() {
        let b = file_blocks("```write ~/Spending.xlsx from /tmp/plan.txt```\n```write a.py```\n```write b.docx from `notes.md`\n```\n```write c.txt\nfrom here\n```\n");
        let v: Vec<_> = b.iter().map(|b| (b.path.as_str(), b.body.as_str(), b.ambiguous)).collect();
        assert_eq!(v, [("~/Spending.xlsx from /tmp/plan.txt", "", false), ("b.docx from `notes.md`", "", false), ("c.txt", "from here\n", false)]);
        assert_eq!(written_from(v[0].0), Some(("~/Spending.xlsx", "/tmp/plan.txt")));
        assert_eq!(written_from(v[1].0), Some(("b.docx", "notes.md")));
        assert_eq!(written_like("\"Rental contract.docx\" like Mietvertrag.docx"), Some(("Rental contract.docx", "Mietvertrag.docx")));
        assert_eq!(written_like("en.pdf like de.docx"), Some(("en.pdf", "de.docx")));
        assert!(written_like("what I like most.docx").is_none() && written_like("a.docx like b.pptx").is_none());
        assert_eq!(written_from("letters from home.txt"), Some(("letters", "home.txt"))); // (only when it has no body of its own)
    }

    #[test]
    fn words_have_no_holes_in_them() {
        for (t, s) in [("a\n\n\n\n\nb\n\n\n", "a\n\nb"), ("a\n \n\t\n \u{a0}\nb", "a\n\nb"), ("\n\n a\nb", " a\nb"), ("a\u{2028}\u{2028}\u{2028}b\r\r\rc", "a\n\nb\n\nc"),
                       ("a\n&nbsp;\n<br>\n<br/>\n<p>&nbsp;</p>\nb\n\u{200b}\n\u{2800}\n\u{feff}", "a\n\nb"), ("a\n```\nx\n\n\n\ny\n```\n\n\n\nb", "a\n```\nx\n\n\n\ny\n```\n\nb"),
                       ("- a\n- b\n\n\n1. c", "- a\n- b\n\n1. c"), ("ü&nbsp;ü <br> `<br>`", "ü&nbsp;ü <br> `<br>`"), ("", ""), ("\u{200b}", ""), ("👨\u{200d}👩", "👨\u{200d}👩")] {
            assert_eq!(close_up(t), s, "{t:?}");
        }
        assert_eq!(close_up(&format!("a{}b", " ".repeat(900))), "a    b");
        assert_eq!(prose("Looking.\n \n```search x```\n \n \n```search y```\n \n \nHere it is.\n\u{200b}\n\u{200b}", &["search"]), "Looking.\n\nHere it is.");
    }

    #[test]
    fn a_readme_with_its_own_fences_is_one_file() {
        let t = "```write README.md\n# Demo\n\n```bash\ntouch PWNED\n```\n\nDone.\n```";
        let b = file_blocks(t);
        assert_eq!(b.len(), 1);
        assert!(b[0].body.contains("touch PWNED") && b[0].body.trim_end().ends_with("Done."));
        assert!(tool_blocks(t, &["bash"]).is_empty(), "the example inside the file never runs");
    }

    #[test]
    fn four_backticks_keep_bare_inner_fences() {
        let b = file_blocks("````write G.md\n# G\n```\nplain\n```\nend\n````");
        assert_eq!(b[0].body, "# G\n```\nplain\n```\nend\n");
    }

    #[test]
    fn an_ambiguous_doc_writes_nothing_and_hides_everything() {
        let t = "```write DOC.md\n# Doc\n```\nrm -rf x\n```\nmore\n```";
        let b = file_blocks(t);
        assert!(b[0].ambiguous && b[0].end == t.len());
    }

    #[test]
    fn a_page_with_a_stray_fence_after_it_is_written() {
        let t = "```write t.html\n<p>hi</p>\n```\n\nWritten.\n```";
        let b = file_blocks(t);
        assert!(!b[0].ambiguous && b[0].body == "<p>hi</p>\n");
        let e = file_blocks("```write t.html\n```\n<p>hi</p>\n```\nok\n```");
        assert!(e[0].ambiguous, "an empty body with more fenced text after it is never an empty file");
    }

    #[test]
    fn paths_as_meant() {
        for (h, want) in [(": a.html", "a.html"), ("\"a.html\"", "a.html"), ("`a.html`", "a.html"),
                          ("path=a.html", "a.html"), ("a.html html", "a.html"), ("./src/a.py", "src/a.py"),
                          ("my notes.txt", "my notes.txt")] {
            assert_eq!(clean_head(h), want, "{h}");
        }
    }

    #[test]
    fn calls_in_a_native_tool_format_still_run() {
        // what a model wrote in Chat mode: two searches ended XML-style, no fences closed,
        // then a made-up next turn
        let t = "Let me search.\n\n```search \"Rathkeale\" toddler killed jeep 2026</parameter>\n\n\
                 ```search Peter Rathkeale two-year-old died</parameter>\n\nuser: your not even trying\n\nlead: sorry";
        let b = tool_blocks(t, &["search", "fetch"]);
        assert_eq!(b.iter().map(|b| b.arg.as_str()).collect::<Vec<_>>(),
                   vec!["\"Rathkeale\" toddler killed jeep 2026", "Peter Rathkeale two-year-old died"]);
        assert!(unclosed(t, &["search", "fetch"]).is_empty());
        let t = without_made_up_turns(t);
        assert!(t.ends_with("died</parameter>"), "{t}");
        let p = prose(t, &["search", "fetch"]);
        assert!(!p.contains("```") && !p.contains("parameter"), "{p}");
        // the parameter-tag style, and a one-liner followed by its own stray fence
        let b = tool_blocks("```fetch <parameter name=\"url\">https://a.org/x</parameter>\n```\n\nok", &["fetch"]);
        assert_eq!((b.len(), b[0].arg.as_str()), (1, "https://a.org/x"));
        // one search after another, no fences closed
        let b = tool_blocks("```search a b\n```search c d\n```fetch https://x.org```", &["search", "fetch"]);
        assert_eq!(b.iter().map(|b| b.arg.as_str()).collect::<Vec<_>>(), vec!["a b", "c d", "https://x.org"]);
        // a command that never closes still never runs: it may be cut off
        assert!(tool_blocks("```bash\nrm -rf build && make", &["bash"]).is_empty());
        assert!(tool_blocks("```bash make clean</parameter>", &["bash"]).is_empty());
        // a well-formed search with a body is as before
        let b = tool_blocks("```search rust gtk4\n```\nthen", &["search"]);
        assert_eq!((b.len(), b[0].arg.as_str(), b[0].body.as_str()), (1, "rust gtk4", ""));
    }

    /// Who a sentence before a command speaks to: a command of its own that is only shown is work that never happens.
    #[test]
    fn who_a_command_is_for() {
        let its_own = [
            "Checking if you have Docker installed:", "First, check if you have Python:", "Checking whether you are root:",
            "Starting the server so you can open it:", "Starting it now so that you can try it:", "Verify that you can open it:",
            "Making sure you can run it:", "Building it by hand:", "Fixing the file by hand, then the test:",
            "Enabling it so it starts by itself next time:", "Now copy it there:", "Copy it there and set the rights:", "Run it on your data:",
            "Run that on it:", "Let me see when you last updated:", "Finding out when you last updated:",
            "Looking for the service you have to restart:", "See what you can open it with:", "Next, install what you need to build it:",
            "Now the packages you need to have:", "The log says what you need to do. Doing it:", "Now that you have the key, the upload:",
            "Since you use Arch, pacman:", "As you may have changed it, a look first:", "Restoring the file you deleted:",
            "Undo the last change first:", "Now use this to find the port:", "Type check it:", "Run the tests, then enter it in the list:",
            "Then run it later in the background:", "Next I check when you installed it:", "Test if you can reach the server:",
            "To know if you need to update:", "To see what you can use here:", "Next time stamps:", "Vérifions si tu as Docker :",
            "Pokrećem ga da možeš vidjeti:", "Provjera imaš li Docker:", "Ich starte es, damit du es öffnen kannst:", "Prüfen, ob du es brauchst:",
            "Compruebo si puedes entrar:", "Hay que ver si quieres la nueva:", "Checking the disk before you use it:", "Check for updates once more:",
            "Now what you asked for:", "Here's what you wanted:", "Making the script you can run later:",
            "The command you need to run is wrong, so the right one:", "Wait until you can reach it:", "Stopping what you started by hand:",
            "Setting it up for you to use:", "Use the file you gave me:", "You were right. The other file:", "If you're right, I see it here:",
            "To undo my change:", "To find what is slow:", "The error means you have to restart it. Restarting:",
            "Removing the lines you don't need:", "Killing it so you can start again:", "Reading what you wrote:",
            "Now the part you wanted, once more:", "Show which one you can use:", "Installing it for you:", "Restarting it for you:",
            "Opening it on your screen:", "Building on your computer:", "Copying it to your phone:",
        ];
        let yours = [
            "If you ever want to undo it:", "If you want the old one back:", "When you're ready to publish, run:", "Once you have the key, run this:",
            "To undo it:", "You can start it with:", "You can always go back with:", "You need to run this yourself:", "Run this in your terminal:",
            "Run this on your phone:", "Run this on the other computer:", "Paste this into a terminal and tell me what it says:",
            "Next time, this does it:", "Should you need it again:", "In case you want it back:", "How to uninstall:", "You'll have to log in once:",
            "To start it yourself:", "By hand you can do it with:", "If you'd rather do it by hand:", "Wenn du es rückgängig machen willst:",
            "Du kannst es so starten:", "Ako želiš vratiti staro:", "Možeš ga pokrenuti ovako:", "Si tu veux revenir en arrière :",
            "Tu peux le lancer avec :", "Puedes iniciarlo con:", "Si quieres volver atrás:", "Whenever you want to update:", "You can check it with:",
            "Execute this later:", "For later, you can use:", "It's easy to undo, if you ever want to:", "The command, if you need it again:",
            "It's installed, and you can start it with:", "Done: you can start it with:", "Here is the command for you to run:",
            "Later you can stop it with:", "Now you can open it with:", "- When you're ready to publish, run:", "### How to uninstall",
            "Or run this on it and paste what it prints:", "Type this in a terminal, and tell me what it says:", "You’ll need to run this yourself:",
            "Falls du es rückgängig machen willst:", "Možeš to vratiti ovako:", "You only need to log in once:",
            "Du kannst es rückgängig machen, wenn du willst:", "I changed the config. To put it back:", "As soon as you have it:",
        ];
        let wrong: Vec<&str> = its_own.into_iter().filter(|s| to_the_user(s)).chain(yours.into_iter().filter(|s| !to_the_user(s))).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_command_for_the_user_is_shown_and_one_of_its_own_runs() {
        let tags = &["bash", "sh", "pc", "done", "write"][..];
        let runs = |before: &str| tool_blocks(&for_the_user(&format!("{before}\n\n```bash\nmv a.bak a\n```\n"), tags), tags).len();
        for shown in ["Done. If you ever want to undo it:", "It's in `a`. You can always go back with:", "Or run this on it and paste what it prints:", "To undo it:", "### How to uninstall",
                      "- When you're ready to publish, run:", "Next time, this does it:", "I changed the config. To put it back:", "Type this in a terminal, and tell me what it says:", "You’ll need to run this yourself:",
                      "Falls du es rückgängig machen willst:", "Ako želiš vratiti staro:", "Možeš to vratiti ovako:", "Si quieres deshacerlo:", "You only need to log in once:"] {
            assert_eq!(runs(shown), 0, "{shown}");
            assert!(prose(&for_the_user(&format!("{shown}\n```bash\nmv a.bak a\n```"), tags), tags).contains("```shell\nmv a.bak a"), "{shown}");
        }
        for own in ["", "Let me look at the log first:", "I'll put it back, so you can use it:", "To undo my change:", "Now the service:", "If this works, the cause is the driver:", "Cause: the port is taken (ss shows it). Free it, then start it again:",
                    "You were right. The other file:", "If you're right, I see it here:", "To find what is slow:", "Ich schaue nach, ob du es brauchst:"] {
            assert_eq!(runs(own), 1, "{own}");
        }
        // what a file it writes says to whoever reads it stays as it is
        let readme = "````write README.md\n# App\n\nIf you want to run it:\n\n```bash\nnpm start\n```\n````\n";
        assert_eq!(for_the_user(readme, tags), readme);
        // one to be filled in is nothing to run
        assert!(tool_blocks(&for_the_user("The upload:\n```bash\nscp a.zip <your-name>@host:/path/to/www\n```", tags), tags).is_empty());
        assert_eq!(for_the_user("You can run:\n```bash", tags), "You can run:\n```bash");
        // (a word that is only looked for or replaced is no blank, and an address may have a "path" and a "to" in it)
        for (cmd, shown) in [("curl -H 'Authorization: Bearer YOUR_API_KEY' https://a.b", true), ("export KEY=YOUR_KEY", true), ("cp \"/path/to/your file\" .", true), ("cd x && cp /path/to/a .", true),
                             ("ssh <YOUR-NAME>@host", true), ("sed -i 's|/path/to/app|/srv/app|; s/YOUR_KEY/k/' app.ini", false), ("grep -rn YOUR_API_KEY . | head", false),
                             ("curl -fsSL https://a.b/a/path/to/x.sh -o x.sh", false), ("git grep -n '/path/to/'", false), ("ls src/path/to/", false), ("[ \"$K\" = \"YOUR_KEY\" ] && echo unset", false),
                             ("cat .env | grep -v YOUR_", false), ("echo 'KEY=YOUR_KEY' > .env.example", false), ("cat > a <<'E'\nYOUR_KEY\nE", false), ("python3 -c \"print(open('/path/to/x'))\"", false)] {
            assert_eq!(tool_blocks(&for_the_user(&format!("This does it.\n```bash\n{cmd}\n```"), tags), tags).is_empty(), shown, "{cmd}");
        }
    }

    #[test]
    fn a_closing_message_can_hold_blocks_of_its_own() {
        let tags = &["bash", "done", "read"][..];
        let said = "It listens on 9090. If you ever want to go back:\n\n```bash\nmv a.bak a\n```\n\nThat's all.";
        for whole in [format!("Ready.\n```done\n{said}\n```"), format!("Ready.\n````done\n{said}\n````"), format!("Ready.\n```done\n{said}\n```\n")] {
            let b = tool_blocks(&whole, tags);
            assert_eq!((b.len(), b[0].tag.as_str(), b[0].body.as_str()), (1, "done", said), "{whole}");
            assert_eq!(prose(&whole, tags), "Ready.");
            assert!(unclosed(&whole, tags).is_empty());
        }
        // one that ends before the next call, and one that was never closed
        let b = tool_blocks("```done\nIt works.\n```\n```bash\nls\n```", tags);
        assert_eq!(b.iter().map(|b| b.tag.as_str()).collect::<Vec<_>>(), ["done", "bash"]);
        assert_eq!(tool_blocks("```done\nIt works.\n```bash\nls\n```", tags).len(), 1);
        // an example shown whole is no call, whatever stands in it
        let shown = "Put this in the README:\n````markdown\n# App\n```bash\nrm -r build\n```\n````\nThen:\n```read a.txt```";
        assert_eq!(tool_blocks(shown, tags).iter().map(|b| b.tag.as_str()).collect::<Vec<_>>(), ["read"]);
        assert!(prose(shown, tags).contains("rm -r build\n```\n````") && unclosed(shown, tags).is_empty());
        assert_eq!(close_up("Hello.\n\n```\n"), "Hello.");
        assert_eq!(close_up("Hello.\n\n```\na\n```\n"), "Hello.\n\n```\na\n```");
    }

    #[test]
    fn a_call_to_a_tool_there_is_none_of_is_seen() {
        let tags = &["bash", "check", "read", "search"];
        let names = |t: &str| unknown_calls(t, tags).iter().map(|b| b.tag.clone()).collect::<Vec<_>>();
        assert_eq!(names("```hardware this computer\n```"), ["hardware"]);
        assert_eq!(names("Looking.\n```hardware this computer```\n```bash\nls\n```"), ["hardware"]);
        assert_eq!(names("```weather\n```"), ["weather"]);
        assert_eq!(names("```bash\nls\n```\n```weather Zagreb\ntomorrow\n```"), ["weather"]);
        // what is there to be read stays: languages, what a file is called, words of an answer on its own
        for t in ["```python\nprint(1)\n```", "```rust,ignore\nfn a() {}\n```", "```ts title=\"a.ts\"\nlet a\n```", "```Dockerfile app\nFROM x\n```\n```bash\nls\n```",
                  "```\nplain\n```", "```weather Zagreb\nsunny\n```", "```src/main.rs\nx\n```", "say ```npm``` or\n```npm```", "```haiku\nsnow\n```"] {
            assert_eq!(names(t), Vec::<String>::new(), "{t}");
        }
        // a call after a one-line block still runs, and the user never sees the made-up one
        assert_eq!(tool_blocks("```hardware this computer```\n```bash\nls\n```", tags).len(), 1);
        assert_eq!(prose("Looking.\n```hardware this computer\n```\nMore.", tags), "Looking.\n\nMore.");
    }

    #[test]
    fn invented_turns_are_cut_but_nothing_else() {
        assert_eq!(without_made_up_turns("Answer.\n\nNOW:\nwell find it\n\nHmm"), "Answer.");
        assert_eq!(without_made_up_turns("Done.\n\nUser: thanks!\n\nAssistant: welcome"), "Done.");
        assert_eq!(without_made_up_turns("A.\n\nuser: your not even trying\n\nlead: You're right"), "A.");
        for keep in ["The user: who runs it.", "Set it:\n\nuser: postgres\n\nport: 5432", "```text\n\nuser: x\n\nlead: y\n```\nok",
                     "Now: the fix.", "user: at the very start is the text", "Fields:\n\nuser: name\n\nhost: db"] {
            assert_eq!(without_made_up_turns(keep), keep, "{keep}");
        }
    }

    #[test]
    fn native_tool_calls_are_seen_and_never_shown() {
        let t = "Let me check.\n<function_calls>\n<invoke name=\"search\">\n<parameter name=\"query\">rathkeale</parameter>\n</invoke>\n</function_calls>";
        assert!(native_tool_markup(t));
        assert_eq!(prose(t, &["search"]), "Let me check.");
        let dsml = "Looking.\n<｜DSML｜invoke name=\"unknown_tool\">\n<｜DSML｜parameter name=\"x\" string=\"true\">1</｜DSML｜parameter>\n</｜DSML｜invoke>";
        assert!(native_tool_markup(dsml));
        assert_eq!(prose(dsml, &["search"]), "Looking.");
        let d = "On it.<｜tool▁calls▁begin｜><｜tool▁call▁begin｜>function<｜tool▁sep｜>search\n{\"q\":\"x\"}<｜tool▁call▁end｜><｜tool▁calls▁end｜>";
        assert!(native_tool_markup(d));
        assert_eq!(prose(d, &["search"]), "On it.");
        // explaining the format in a code block is just an answer
        let e = "The API looks like:\n```xml\n<invoke name=\"x\"><parameter name=\"a\">1</parameter></invoke>\n```";
        assert!(!native_tool_markup(e));
        assert!(prose(e, &["search"]).contains("<invoke"));
    }

    #[test]
    fn edits_and_tools() {
        let t = "Fixing.\n```edit a.py\n<<<<<<< SEARCH\nx = 1\n=======\nx = 2\n>>>>>>> REPLACE\n```\n```test pytest -q```\n```bash\nls\n```";
        let f = file_blocks(t);
        assert_eq!(edit_pairs(&f[0].body), vec![("x = 1".into(), "x = 2".into())]);
        let tb = tool_blocks(t, &["test", "bash"]);
        assert_eq!(tb.len(), 2);
        assert_eq!((tb[0].tag.as_str(), tb[0].arg.as_str()), ("test", "pytest -q"));
        assert_eq!(tb[1].body, "ls");
        assert_eq!(prose(t, &["test", "bash"]), "Fixing.");
    }

    #[test]
    fn blocks_that_never_close_are_reported() {
        let t = "Fixing it.\n```edit app.py\n<<<<<<< SEARCH\nx\n=======\ny\n>>>>>>> REPLACE\n";
        assert!(file_blocks(t).is_empty());
        assert_eq!(unclosed(t, &["bash"]), vec!["```edit app.py"]);
        let ok = "```bash\nls\n```\nAn example:\n```python\nprint(1)\n```\n```write a.txt\nhi\n```";
        assert!(unclosed(ok, &["bash"]).is_empty(), "{:?}", unclosed(ok, &["bash"]));
        assert_eq!(unclosed("```bash\nmake\n", &["bash"]), vec!["```bash"]);
    }

    #[test]
    fn a_patch_with_readme_fences_is_one_block() {
        let t = "```patch\n--- a/R.md\n+++ b/R.md\n@@ -1 +1,3 @@\n-x\n+```bash\n+y\n+```\n```";
        let b = file_blocks(t);
        assert_eq!(b.len(), 1);
        assert!(b[0].body.contains("+```bash"));
    }
}
