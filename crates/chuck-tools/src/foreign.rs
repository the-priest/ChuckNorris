//! Tool calls the way other systems taught them to their models.
//!
//! Every maker of a model has its own way to write a call, and a model that was
//! told to use fenced blocks still falls back into it now and then. What isn't
//! read here ends up in the chat as an answer, and nothing is done. So all of
//! them are read: DeepSeek (DSML with any bars, and its tokens), Qwen, Hermes,
//! GLM, Kimi, MiniMax, Mistral, Llama, gpt-oss, Claude, Cohere, Granite, Phi,
//! Gemma, Nemotron, InternLM, Seed; calls as JSON, as Python, as `Action:`
//! lines, as the tags of coding tools; and a block whose tool stands on the
//! line below the backticks.
//!
//! What a file being written holds is never touched, and an example in a code
//! block that is there to be read stays one.

use crate::native::{block, tag_for, text_of, Params};
use serde_json::Value;
use std::sync::OnceLock;

/// DeepSeek's own mark, whichever bars, and however many: `｜DSML｜`, `｜｜DSML｜｜`, `|DSML|`.
const DS: &str = r"(?:[|｜][\s▁]*)*DSML[\s▁]*(?:[|｜][\s▁]*)*";

/// (`(?-u:\b)`: the edge of a word made of plain letters. With the other kind one `é` in a long text has all of it searched in the
/// slowest way there is.)
fn rx(cell: &'static OnceLock<regex::Regex>, p: impl FnOnce() -> String) -> &'static regex::Regex {
    cell.get_or_init(|| regex::Regex::new(&p()).expect("valid regex"))
}

/// Where a call, or a list of them, begins.
fn open_rx() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    rx(&R, || [
        // <invoke name="bash">, <｜DSML｜invoke name="bash">, <tool_call name="bash">
        &format!(r#"(?i)(?P<named><\s*(?:(?:{DS})(?:[a-z_]+:)?(?P<w0>[a-z_]+)|(?:[a-z_]+:)?(?P<w1>invoke|function_call|tool_call))\s+(?:name|tool|function|tool_name)\s*=\s*["'“]?(?P<n0>[\w.:/\-]+)["'”]?(?P<a0>[^>]*)>)"#),
        // <function=bash>
        r#"(?P<eq><\s*(?:[a-z_]+:)?(?P<w2>function|tool|invoke)\s*=\s*["']?(?P<n1>[\w.:\-]+)["']?\s*>)"#,
        // <tool name="bash">: only when there is such a tool
        r#"(?P<soft><\s*(?P<w3>function|tool|tool_use|use_tool|call|action)\s+(?:name|tool|function|tool_name)\s*=\s*["'](?P<n2>[\w.:\-]+)["'](?P<a2>[^>]*)>)"#,
        // <tool_call>, <minimax:tool_call>, <｜DSML｜calls>, <TOOLCALL>
        &format!(r"(?P<wrap><\s*(?:(?:{DS})(?P<w4>[a-z_]+)|(?:[a-z_]+:)?(?P<w5>(?:longcat_)?(?:tool_?calls?|function_?calls?|tool_use|use_mcp_tool)|start_function_call))\s*>)"),
        // <|tool_calls_section_begin|>, <｜tool▁call▁begin｜>, <|tool_call|>, <|START_ACTION|>, <|python_tag|>
        r"(?P<token><[|｜]\s*(?:tool[\s_▁]*calls?(?:[\s_▁]*section)?(?:[\s_▁]*(?:begin|start))?|function_calls?|start_action|action_start|tools_prefix|python_tag)\s*[|｜]>(?:\s*<\|plugin\|>)?)",
        r"(?P<list>\[TOOL_CALLS?\])",
        // <|channel|>commentary to=functions.bash <|constrain|>json<|message|>
        r"(?P<to>(?:<\|start\|>)?(?:assistant)?(?:<\|channel\|>)?(?:commentary|analysis)?\s*(?-u:\b)to=(?:functions?|tools?)\.(?P<n3>\w+)[^{\n]{0,80})",
    ].join("|"))
}

/// What is left over of such formats: the ends, and what stands between.
fn rest_rx() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    rx(&R, || format!(r"(?i)<\s*/?\s*(?:{DS})[^<>]*>|</?(?:antml:)?parameter(?-u:\b)[^>]*>|<\s*/\s*(?:[a-z_]+:)?(?:longcat_)?(?:tool_?calls?|function_?calls?|invoke|tool_use|use_mcp_tool)\s*>|</?(?:antml:)?function_calls>|<end_function_call>|<[|｜]\s*/?(?:tool[\s_▁]*calls?(?:[\s_▁]*(?:section|argument))?(?:[\s_▁]*(?:begin|start|end))?|tool[\s_▁]*sep|end_action|action_end|tools_suffix|eom_id|eot_id|call|end|return)\s*[|｜]>"))
}

/// The text inside code: blocks (a file being written with all that is in it), and `inline code`.
pub(crate) fn code_ranges(text: &str) -> Vec<(usize, usize)> {
    if !text.contains('`') && !text.contains("~~~") {
        return Vec::new();
    }
    let files: Vec<(usize, usize)> = crate::file_blocks(text).iter().map(|b| (b.start, b.end)).collect();
    let mut out = files.clone();
    let mut open: Option<(usize, usize)> = None; // (start, fence length)
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        if open.is_none() && inside(&files, start) {
            continue;
        }
        let t = line.trim_start();
        let ticks = t.bytes().take_while(|c| *c == b'`').count();
        match open {
            Some((from, len)) => if ticks >= len && t.trim_end().len() == ticks {
                out.push((from, at));
                open = None;
            },
            // (a one-line block, ```read x```, closes on its own line)
            None if ticks >= 3 && t[ticks..].contains(&t[..ticks]) => out.push((start, at)),
            None if ticks >= 3 => open = Some((start, ticks)),
            None => {
                let mut i = 0;
                while let Some(a) = line[i..].find('`').map(|a| i + a) {
                    let Some(b) = line[a + 1..].find('`').map(|b| a + 1 + b) else { break };
                    out.push((start + a, start + b + 1));
                    i = b + 1;
                }
            }
        }
    }
    if let Some((from, _)) = open {
        out.push((from, text.len()));
    }
    merged(out)
}

/// Stretches of a text in their order, those that overlap made one.
fn merged(mut all: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    all.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(all.len());
    for (a, b) in all {
        match out.last_mut() {
            Some(l) if a < l.1 => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// Is this place in one of them? (They come in order, and don't overlap.)
pub(crate) fn inside(all: &[(usize, usize)], i: usize) -> bool {
    all[..all.partition_point(|r| r.0 <= i)].last().is_some_and(|r| i < r.1)
}

/// One place where the text calls a tool in a foreign way.
struct Place {
    start: usize,
    /// Where what it holds begins and ends.
    inner: (usize, usize),
    end: usize,
    /// Its end was written (else it may be cut off).
    closed: bool,
    name: Option<String>,
    attrs: String,
    /// A mark around others: nothing of its own.
    bare: bool,
}

/// All of them, outside code. `tags`: the tools there are (None: any name counts, and only what can be nothing else).
fn places(text: &str, tags: Option<&[&str]>) -> Vec<Place> {
    let mut out = Vec::new();
    if !text.contains(['<', '[']) && !text.contains("to=") {
        return out;
    }
    let mut from = 0;
    let mut code = code_ranges(text);
    // (every end there is, once: a call that never ends doesn't have all the rest searched for it)
    let ends: Vec<End> = end_rx().captures_iter(text).filter_map(|c| Some((c.get(0)?.range(), c.get(1).or(c.get(2))?.as_str().to_lowercase()))).collect();
    while let Some(c) = open_rx().captures_at(text, from) {
        let m = c.get(0).expect("the match");
        if let Some((_, b)) = code[..code.partition_point(|r| r.0 <= m.start())].last().filter(|r| m.start() < r.1) {
            from = (*b).max(m.start() + 1);
            while !text.is_char_boundary(from) {
                from += 1;
            }
            continue;
        }
        let g = |n: &str| c.name(n).map(|m| m.as_str().to_string());
        let name = ["n0", "n1", "n2", "n3"].iter().find_map(|n| g(n));
        let known = |n: &str| tags.is_some_and(|t| meant(n, t));
        if c.name("soft").is_some() && !name.as_deref().is_some_and(known) {
            from = m.end();
            continue;
        }
        let attrs = g("a0").or_else(|| g("a2")).unwrap_or_default();
        let word = ["w0", "w1", "w2", "w3", "w4", "w5"].iter().find_map(|n| g(n)).unwrap_or_default().to_lowercase();
        if word == "parameter" {
            from = m.end(); // (one that belongs to no call)
            continue;
        }
        let here = text[m.end()..].trim_start();
        let next = open_rx().find(here).is_some_and(|n| n.start() == 0);
        if name.is_none() && next {
            out.push(Place { start: m.start(), inner: (m.end(), m.end()), end: m.end(), closed: true, name: None, attrs, bare: true });
            from = m.end();
            continue;
        }
        let (stop, end, closed) = if attrs.trim_end().ends_with('/') { (m.end(), m.end(), true) } else {
            match close(text, m.end(), &word, c.name("token").is_some(), c.name("to").is_some(), &ends) {
                Some((a, b)) => (a, b, true),
                None => {
                    let to = open_rx().captures_iter(&text[m.end()..])
                        .filter(|c| !["w0", "w1", "w2", "w3", "w4", "w5"].iter().any(|n| c.name(n).is_some_and(|w| w.as_str().eq_ignore_ascii_case("parameter")))) // (its own)
                        .filter_map(|c| c.get(0)).map(|n| m.end() + n.start()).find(|n| !in_json(&text[m.end()..*n])).unwrap_or(text.len());
                    // (the next one begun: this one was over)
                    (to, to, to < text.len())
                }
            }
        };
        out.push(Place { start: m.start(), inner: (m.end(), stop), end, closed, name, attrs, bare: false });
        from = end.max(m.end());
        // (what was in the call is no code of the reply's: a file with half a fence in it doesn't hide the next one)
        if code.iter().any(|(a, b)| *a < from && *b > from || *a >= m.start() && *a < from) {
            code = code_ranges(&text[from..]).into_iter().map(|(a, b)| (a + from, b + from)).collect();
        }
    }
    out
}

/// Is this the beginning of a JSON text that goes on?
fn in_json(s: &str) -> bool {
    s.trim_start().starts_with(['{', '[']) && json_at(s, false).is_none()
}

/// Where the end of an element stands, and its name.
type End = (std::ops::Range<usize>, String);

/// The end of a call that began with this word: where its mark starts and stops.
fn close(text: &str, from: usize, word: &str, token: bool, to: bool, ends: &[End]) -> Option<(usize, usize)> {
    static TOKENS: OnceLock<regex::Regex> = OnceLock::new();
    static TO: OnceLock<regex::Regex> = OnceLock::new();
    let rest = &text[from..];
    let at = |m: regex::Match| (from + m.start(), from + m.end());
    if token {
        return rx(&TOKENS, || r"(?i)<[|｜]\s*(?:/\s*tool_calls?|tool[\s_▁]*calls?(?:[\s_▁]*section)?[\s_▁]*end|end_action|action_end|tools_suffix|eom_id|eot_id)\s*[|｜]>".into()).find(rest).map(at);
    }
    if to {
        return rx(&TO, || r"<\|(?:call|end|return)\|>".into()).find(rest).map(at);
    }
    if word.is_empty() {
        return None;
    }
    // what it holds may itself have such an end in it (a file about them): the right one comes after the end of a part
    let word = if word == "start_function_call" { "end_function_call".to_string() } else { word.to_string() };
    let same = |w: &str| w == word || (w.ends_with("calls") && word.ends_with("calls"));
    let first = ends.partition_point(|e| e.0.start < from);
    let mut any = None;
    for (k, (r, _)) in ends.iter().enumerate().skip(first).filter(|(_, (_, w))| same(w)) {
        let held = text[from..r.start].trim_end();
        if held.is_empty() || held.ends_with(['}', ']']) || k > first && ends[k - 1].0.end == from + held.len() {
            return Some((r.start, r.end));
        }
        any = any.or(Some((r.start, r.end)));
    }
    any
}

/// The end of any element: `</parameter>`, `</｜DSML｜invoke>`, `<end_function_call>`.
fn end_rx() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    rx(&R, || format!(r"(?i)<\s*/\s*(?:{DS})?(?:[a-z_]+:)?([a-z_]+)\s*>|<(end_function_call)>"))
}

/// Does a name mean a tool there is?
fn meant(name: &str, tags: &[&str]) -> bool {
    tag_for(name, tags).is_some() || tags.contains(&"bash") && (python(name) || EDITORS.contains(&bare(name).as_str()) || bare(name) == "apply_patch")
}

/// `functions.bash:0` -> `bash`.
pub(crate) fn bare(name: &str) -> String {
    let n = name.trim().to_ascii_lowercase();
    let n = match n.rsplit_once(':') {
        Some((a, b)) if b.bytes().all(|c| c.is_ascii_digit()) => a.to_string(),
        _ => n,
    };
    n.rsplit(['.', ':', '/']).next().unwrap_or(&n).replace('-', "_")
}

fn python(name: &str) -> bool {
    matches!(bare(name).as_str(), "python" | "python3" | "run_python" | "execute_python" | "python_interpreter" | "code_interpreter" | "ipython" | "execute_ipython_cell"
        | "execute_code" | "run_code" | "run_python_code" | "code_execution" | "python_repl")
}

/// One tool for all that is done to a file, told by its `command`.
const EDITORS: &[&str] = &["str_replace_editor", "str_replace_based_edit_tool", "text_editor", "file_editor", "edit_tool"];

/// The block (or blocks) a call means.
pub(crate) fn make(name: &str, p: &Params, tags: &[&str]) -> Option<String> {
    let n = bare(name);
    let acts = tags.contains(&"bash");
    if EDITORS.contains(&n.as_str()) && acts {
        let as_tag = match p.get(&["command", "action", "mode"]).unwrap_or_default().trim() {
            "view" | "read" | "open" => "read",
            "create" | "write" => "write",
            "append" => "append",
            _ => "edit",
        };
        let rest = Params(p.0.iter().filter(|(k, _)| !matches!(k.as_str(), "command" | "action" | "mode")).map(|(k, v)| {
            // view_range: [10, 40]
            (k.clone(), v.clone())
        }).collect());
        if let Some((a, b)) = rest.get(&["view_range"]).and_then(|r| r.split_once(['\n', ',']).map(|(a, b)| (num(a), num(b)))) {
            let path = rest.get(&["path", "file", "file_path"])?;
            return Some(format!("```read {}:{a}-{b}```", path.trim()));
        }
        return block(as_tag, &rest);
    }
    if n == "apply_patch" || p.0.iter().any(|(_, v)| v.trim_start().starts_with("*** Begin Patch")) {
        if let Some(b) = p.0.iter().find(|(_, v)| v.contains("*** Begin Patch")).filter(|_| acts).and_then(|(_, v)| begin_patch(v)) {
            return Some(b);
        }
        let diff = p.get(&["patch", "diff", "input", "content"]).or_else(|| p.only())?;
        return acts.then(|| format!("````patch\n{}\n````", diff.trim_matches('\n')));
    }
    if let Some(t) = tag_for(&n, tags) {
        return block(&t, p);
    }
    if python(&n) && acts {
        let code = p.get(&["code", "script", "source", "input", "content", "command", "python"]).or_else(|| p.only())?;
        let mut end = "PY".to_string();
        while code.lines().any(|l| l.trim() == end) {
            end.push('_');
        }
        return block("bash", &Params(vec![("command".into(), format!("python3 - <<'{end}'\n{}\n{end}", code.trim_matches('\n')))]));
    }
    None
}

fn num(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// `*** Begin Patch` with its files, as the blocks that do the same.
fn begin_patch(text: &str) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    let mut file: Option<(&str, String)> = None; // (what happens to it, its name)
    let mut lines: Vec<&str> = Vec::new();
    let fence = |b: &str| if b.contains("```") { "````" } else { "```" };
    let flush = |file: &Option<(&str, String)>, lines: &mut Vec<&str>, out: &mut Vec<String>| -> Option<()> {
        let Some((what, name)) = file else { return Some(()) };
        let l = std::mem::take(lines);
        match *what {
            "Add" => {
                let body = l.iter().map(|l| l.strip_prefix('+').unwrap_or(l)).collect::<Vec<_>>().join("\n");
                out.push(format!("{0}write {name}\n{body}\n{0}", fence(&body)));
            }
            "Update" => {
                let mut pairs = String::new();
                for hunk in l.split(|l| l.starts_with("@@")).filter(|h| h.iter().any(|l| l.starts_with(['+', '-']))) {
                    let side = |skip: char| hunk.iter().filter(|l| !l.starts_with(skip) && **l != "*** End of File").map(|l| l.get(1..).unwrap_or("")).collect::<Vec<_>>().join("\n");
                    let (old, new) = (side('+'), side('-'));
                    if old.trim().is_empty() {
                        return None; // (where it goes isn't said)
                    }
                    pairs.push_str(&format!("<<<<<<< SEARCH\n{old}\n=======\n{new}\n>>>>>>> REPLACE\n"));
                }
                if pairs.is_empty() {
                    return None;
                }
                out.push(format!("{0}edit {name}\n{pairs}{0}", fence(&pairs)));
            }
            _ => return None, // (deleting is a command of its own)
        }
        Some(())
    };
    for l in text.lines() {
        let head = ["Add", "Update", "Delete"].iter().find_map(|w| l.strip_prefix(&format!("*** {w} File: ")).map(|f| (*w, f.trim().to_string())));
        if head.is_some() || l.starts_with("*** End Patch") {
            flush(&file, &mut lines, &mut out)?;
            file = head;
        } else if l.starts_with("*** Move to: ") {
            return None;
        } else if file.is_some() {
            lines.push(l);
        }
    }
    flush(&file, &mut lines, &mut out)?;
    (!out.is_empty()).then(|| out.join("\n"))
}

const COMMANDS: &[&str] = &["command", "cmd", "argv"];
const CONTENTS: &[&str] = &["content", "contents", "text", "file_content", "file_text", "data", "code"];

/// A command given as a list: `["bash", "-lc", "ls -la"]`, `["ls", "-la"]`; or as the lines of a script.
fn argv(a: &[Value]) -> String {
    let w: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
    if let [sh, flags, script] = w.as_slice() {
        if matches!(sh.rsplit('/').next(), Some("bash" | "sh" | "zsh")) && flags.starts_with('-') && flags.contains('c') {
            return script.to_string();
        }
    }
    if w.len() < 2 || w[0].contains(char::is_whitespace) {
        return w.join("\n");
    }
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "-_./=:,+@%~*?".contains(c)) || matches!(s, "|" | "&&" | "||" | ";" | ">" | ">>" | "<" | "2>&1");
    w.iter().map(|s| if plain(s) { s.to_string() } else { format!("'{}'", s.replace('\'', r"'\''")) }).collect::<Vec<_>>().join(" ")
}

/// A value out of JSON, as the text a block holds.
fn of_json(key: &str, v: &Value) -> String {
    let k = key.to_ascii_lowercase();
    match v {
        Value::Array(a) if COMMANDS.contains(&k.as_str()) => argv(a),
        Value::Array(_) | Value::Object(_) if CONTENTS.contains(&k.as_str()) => serde_json::to_string_pretty(v).unwrap_or_default(),
        _ => text_of(v),
    }
}

/// Arguments as they stand in JSON (or in a string that holds JSON).
pub(crate) fn params_of(v: &Value) -> Params {
    match v {
        Value::Object(m) => Params(m.iter().map(|(k, v)| (k.clone(), of_json(k, v))).collect()),
        Value::Null => Params(Vec::new()),
        Value::String(s) => match json_at(s, true) {
            Some((o @ Value::Object(_), _)) => params_of(&o),
            _ => Params(vec![("input".into(), s.clone())]),
        },
        other => Params(vec![("input".into(), text_of(other))]),
    }
}

/// A value out of a tag. (`plain`: it was said to be text as it stands)
fn of_tag(key: &str, raw: &str) -> String {
    let k = key.to_ascii_lowercase();
    let mut t = raw;
    if t.starts_with('\n') && !t.trim_start_matches('\n').is_empty() {
        // (set on lines of its own)
        t = &t[1..];
        t = t.strip_suffix('\n').unwrap_or(t);
    }
    if COMMANDS.contains(&k.as_str()) {
        if t.trim_start().starts_with('[') {
            if let Some((Value::Array(a), n)) = json_at(t, false) {
                if t[n..].trim().is_empty() && a.iter().all(Value::is_string) {
                    return argv(&a);
                }
            }
        }
        // `ls &amp;&amp; pwd 2&gt;/dev/null`
        if ["&amp;&amp;", "&gt;", "&lt;"].iter().any(|e| t.contains(e)) && !t.contains(['<', '>']) && !t.contains("&&") {
            return t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
        }
    }
    t.to_string()
}

/// The JSON value at the start of `s`, and where it ends. What models get wrong in it is put right: line breaks
/// inside a text, a quote that wasn't escaped, single quotes, Python's words, a comma too many; and when the call
/// was `closed`, brackets that are missing at its end.
pub(crate) fn json_at(s: &str, closed: bool) -> Option<(Value, usize)> {
    let lead = s.len() - s.trim_start().len();
    let t = &s[lead..];
    if !t.starts_with(['{', '[']) {
        return None;
    }
    let mut it = serde_json::Deserializer::from_str(t).into_iter::<Value>();
    if let Some(Ok(v)) = it.next() {
        return Some((v, lead + it.byte_offset()));
    }
    let (mut out, mut depth) = (String::with_capacity(t.len() + 8), Vec::new());
    let mut quote: Option<char> = None;
    let cs: Vec<(usize, char)> = t.char_indices().collect();
    let mut i = 0;
    let mut end = None;
    while i < cs.len() {
        let (at, c) = cs[i];
        i += 1;
        if let Some(q) = quote {
            match c {
                '\\' => {
                    let Some(&(_, n)) = cs.get(i) else { break };
                    i += 1;
                    match n {
                        '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' | 'u' => out.extend(['\\', n]),
                        '\'' => out.push('\''),
                        '\n' => {}
                        _ => out.extend(['\\', '\\', n]),
                    }
                }
                _ if c == q => {
                    let next = t[at + 1..].trim_start().chars().next();
                    if next.is_none_or(|n| matches!(n, ',' | '}' | ']' | ':')) {
                        out.push('"');
                        quote = None;
                    } else {
                        out.push_str(if c == '"' { "\\\"" } else { "'" });
                    }
                }
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                c if c.is_control() => {}
                c => out.push(c),
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                out.push('"');
            }
            '{' | '[' => {
                depth.push(if c == '{' { '}' } else { ']' });
                out.push(c);
            }
            '}' | ']' => {
                if depth.pop() != Some(c) {
                    return None;
                }
                drop_comma(&mut out);
                out.push(c);
                if depth.is_empty() {
                    end = Some(at + 1);
                    break;
                }
            }
            c if c.is_ascii_alphabetic() => {
                let from = at;
                while i < cs.len() && cs[i].1.is_ascii_alphanumeric() {
                    i += 1;
                }
                let w = &t[from..cs.get(i).map_or(t.len(), |c| c.0)];
                match w {
                    "True" | "true" => out.push_str("true"),
                    "False" | "false" => out.push_str("false"),
                    "None" | "null" | "undefined" => out.push_str("null"),
                    // {name: "bash"}
                    w if t[from + w.len()..].trim_start().starts_with(':') => out.push_str(&format!("\"{w}\"")),
                    w => out.push_str(w),
                }
            }
            c => out.push(c),
        }
    }
    let end = match end {
        Some(e) => e,
        None if closed && quote.is_none() && !depth.is_empty() => {
            drop_comma(&mut out);
            out.extend(depth.iter().rev());
            t.len()
        }
        None => return None,
    };
    serde_json::from_str(&out).ok().map(|v| (v, lead + end))
}

fn drop_comma(out: &mut String) {
    let n = out.trim_end().len();
    if out[..n].ends_with(',') {
        out.truncate(n - 1);
    }
}

const NAMES: &[&str] = &["name", "tool", "tool_name", "function_name", "recipient_name", "action", "function", "type"];
const ARGS: &[&str] = &["arguments", "parameters", "args", "input", "params", "action_input", "tool_input", "kwargs", "tool_args", "function_args", "tool_parameters"];

/// The calls a JSON value is: (name, arguments). `sure`: it stands where only calls do.
fn named(v: &Value, tags: &[&str], sure: bool) -> Vec<(String, Params)> {
    let Value::Object(m) = v else {
        return v.as_array().map(|a| a.iter().flat_map(|v| named(v, tags, sure)).collect()).unwrap_or_default();
    };
    for list in ["tool_calls", "calls", "tool_uses", "function_calls"] {
        if let Some(a @ Value::Array(_)) = m.get(list) {
            return named(a, tags, sure);
        }
    }
    for one in ["function", "function_call", "tool_call", "tool_use"] {
        if let Some(f @ Value::Object(_)) = m.get(one) {
            return named(f, tags, true);
        }
    }
    let args = ARGS.iter().find_map(|k| m.get(*k));
    if let Some((key, n)) = NAMES.iter().find_map(|k| Some((*k, m.get(*k)?.as_str().filter(|n| meant(n, tags))?))) {
        return match args {
            Some(a) => vec![(n.to_string(), params_of(a))],
            // {"tool": "bash", "command": "ls"}
            None if m.len() > 1 || sure => vec![(n.to_string(), Params(m.iter().filter(|(k, _)| *k != key && !matches!(k.as_str(), "id" | "type")).map(|(k, v)| (k.clone(), of_json(k, v))).collect()))],
            None => Vec::new(),
        };
    }
    // {"bash": {"command": "ls"}}
    match m.iter().next() {
        Some((k, a)) if m.len() == 1 && meant(k, tags) && (a.is_object() || sure) => vec![(k.clone(), params_of(a))],
        _ => Vec::new(),
    }
}

/// Reads `bash(command="ls", timeout=5)`; more of them after a comma or on the next line.
fn python_calls(s: &str, tags: &[&str]) -> Option<(Vec<(String, Params)>, usize)> {
    static NAME: OnceLock<regex::Regex> = OnceLock::new();
    let name = rx(&NAME, || r"^(?:(?:await|print)\s*\(?\s*)?([A-Za-z_][\w.]*)\s*\(".into());
    let mut out = Vec::new();
    let mut at = s.len() - s.trim_start().len();
    let list = s[at..].starts_with('[');
    at += usize::from(list);
    loop {
        at += s[at..].len() - s[at..].trim_start_matches(|c: char| c.is_whitespace() || c == ',' || c == ';').len();
        let Some(c) = name.captures(&s[at..]).filter(|c| meant(&c[1], tags)) else { break };
        let (p, n) = python_args(&s[at + c[0].len()..])?;
        out.push((c[1].to_string(), p));
        at += c[0].len() + n;
    }
    if list {
        at += s[at..].find(']').filter(|i| s[at..at + i].trim().is_empty())? + 1;
    }
    (!out.is_empty()).then_some((out, at))
}

/// What stands between the brackets of a call in Python, and where it ends (after the bracket).
fn python_args(s: &str) -> Option<(Params, usize)> {
    static KEY: OnceLock<regex::Regex> = OnceLock::new();
    let key = rx(&KEY, || r"^([A-Za-z_]\w*)\s*=\s*".into());
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        at += s[at..].len() - s[at..].trim_start_matches(|c: char| c.is_whitespace() || c == ',').len();
        if s[at..].starts_with(')') {
            return Some((Params(out), at + 1));
        }
        let k = key.captures(&s[at..]).map(|c| (c[1].to_string(), c[0].len()));
        at += k.as_ref().map_or(0, |k| k.1);
        let rest = &s[at..];
        let (v, n) = python_text(rest).or_else(|| json_at(rest, false).map(|(v, n)| match (&k, &v) {
            // bash({"command": "ls"})
            (None, Value::Object(_)) => {
                out.extend(params_of(&v).0);
                (String::new(), n)
            }
            (k, v) => (of_json(k.as_ref().map_or("", |k| &k.0), v), n),
        })).or_else(|| {
            let n = rest.find([',', ')'])?;
            Some((rest[..n].trim().to_string(), n)).filter(|(w, _)| !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)))
        })?;
        at += n;
        match k {
            Some((k, _)) => out.push((k, v)),
            None if v.is_empty() => {}
            None => out.push((if out.is_empty() { "input".into() } else { format!("input{}", out.len()) }, v)),
        }
    }
}

/// A text in Python's quotes, and where it ends.
fn python_text(s: &str) -> Option<(String, usize)> {
    let raw = s.starts_with(['r', 'R']);
    let skip = usize::from(s.starts_with(['r', 'R', 'f', 'b']) && s[1..].starts_with(['"', '\'']));
    let t = &s[skip..];
    let q = ["\"\"\"", "'''", "\"", "'"].into_iter().find(|q| t.starts_with(q))?;
    let mut out = String::new();
    let mut it = t[q.len()..].char_indices();
    while let Some((i, c)) = it.next() {
        if t[q.len() + i..].starts_with(q) {
            return Some((out, skip + q.len() + i + q.len()));
        }
        if c != '\\' || raw && skip > 0 {
            out.push(c);
            continue;
        }
        match it.next()?.1 {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '\n' => {}
            c @ ('\\' | '"' | '\'') => out.push(c),
            c => out.extend(['\\', c]),
        }
    }
    None
}

/// `<parameter name="command">ls</parameter>`, `<parameter=command>`, `<｜DSML｜parameter name="x" string="true">`.
/// None: one of them was cut off.
fn parameters(inner: &str, closed: bool) -> Option<Vec<(String, String)>> {
    static OPEN: OnceLock<regex::Regex> = OnceLock::new();
    static SHUT: OnceLock<regex::Regex> = OnceLock::new();
    let open = rx(&OPEN, || format!(r#"(?i)<\s*(?:{DS})?(?:[a-z_]+:)?(?:parameter|param|argument|arg)(?:\s+(?:name|key)\s*=\s*["'“]?([\w.\-]+)["'”]?[^>]*|\s*=\s*["']?([\w.\-]+)["']?\s*)>"#));
    let shut = rx(&SHUT, || format!(r"(?i)<\s*/\s*(?:{DS})?(?:[a-z_]+:)?(?:parameter|param|argument|arg)\s*>"));
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(c) = open.captures_at(inner, at) {
        let m = c.get(0).expect("the match");
        let key = c.get(1).or(c.get(2)).map_or("", |k| k.as_str()).to_string();
        let begins = |s: &str| open.find(s).is_some_and(|n| n.start() == 0);
        // (a text can have such an end in it: the right one is followed by the next part, or by nothing)
        let ends: Vec<regex::Match> = shut.find_iter(&inner[m.end()..]).collect();
        let right = ends.iter().find(|e| {
            let after = inner[m.end() + e.end()..].trim_start();
            after.is_empty() || begins(after)
        }).or(ends.first());
        let (stop, next) = match right {
            Some(e) => (m.end() + e.start(), m.end() + e.end()),
            None => {
                // never ended: up to the next part, or the call's own end
                let to = open.find_at(inner, m.end()).map_or(inner.len(), |n| n.start());
                if to == inner.len() && !closed {
                    return None;
                }
                (to, to)
            }
        };
        out.push((key.clone(), of_tag(&key, if right.is_some() { &inner[m.end()..stop] } else { inner[m.end()..stop].trim_end() })));
        at = next.max(m.end());
    }
    Some(out)
}

/// `<path>a.py</path><content>…</content>`, when that is all there is.
pub(crate) fn children(inner: &str) -> Option<Vec<(String, String)>> {
    static OPEN: OnceLock<regex::Regex> = OnceLock::new();
    let open = rx(&OPEN, || r"^<([A-Za-z_][\w\-]*)>".into());
    let mut out: Vec<(String, String)> = Vec::new();
    let mut rest = inner.trim();
    while !rest.is_empty() {
        let c = open.captures(rest)?;
        let end = format!("</{}>", &c[1]);
        let body = &rest[c[0].len()..];
        // (a file's own text may hold such an end: the right one has the next part after it, or nothing)
        let stops: Vec<usize> = body.match_indices(&end).map(|(i, _)| i).collect();
        let stop = *stops.iter().find(|i| {
            let after = body[**i + end.len()..].trim_start();
            after.is_empty() || open.is_match(after)
        })?;
        out.push((c[1].to_string(), of_tag(&c[1], &body[..stop])));
        rest = body[stop + end.len()..].trim_start();
    }
    (!out.is_empty()).then_some(out)
}

/// `<arg_key>command</arg_key><arg_value>ls</arg_value>`, and what stands before them.
fn keys_and_values(inner: &str) -> Option<(String, Vec<(String, String)>)> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = rx(&R, || r"(?s)<(?:longcat_)?arg_key>\s*(.*?)\s*</(?:longcat_)?arg_key>\s*<(?:longcat_)?arg_value>(.*?)(?:</(?:longcat_)?arg_value>|\z)".into());
    let first = r.find(inner)?;
    Some((inner[..first.start()].trim().to_string(), r.captures_iter(inner).map(|c| (c[1].to_string(), of_tag(&c[1], &c[2]))).collect()))
}

fn json_calls(s: &str, tags: &[&str], sure: bool, closed: bool) -> (Vec<(String, Params)>, usize) {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some((v, n)) = json_at(&s[at..], closed) {
        let c = named(&v, tags, sure);
        if c.is_empty() {
            break;
        }
        out.extend(c);
        at += n;
        at += s[at..].len() - s[at..].trim_start_matches(|c: char| c.is_whitespace() || c == ',' || c == ';').len();
    }
    (out, at)
}

/// What a place calls: the calls, and how much of what it holds they took up.
fn calls_of(name: Option<&str>, attrs: &str, inner: &str, closed: bool, tags: &[&str]) -> Option<(Vec<(String, Params)>, usize)> {
    static WITH: OnceLock<regex::Regex> = OnceLock::new();
    let all = inner.len();
    if let Some(name) = name {
        let one = |p: Vec<(String, String)>| Some((vec![(name.to_string(), Params(p))], all));
        let p = parameters(inner, closed)?;
        if !p.is_empty() {
            // cut off after a part of what it says: a file's name without its text, the old words without the new
            let whole = closed || !matches!(tag_for(name, tags).as_deref(), Some("write" | "append" | "edit" | "patch"));
            return whole.then(|| one(p)).flatten();
        }
        if let Some((v, n)) = json_at(inner, closed) {
            return Some((vec![(name.to_string(), params_of(&v))], n));
        }
        if let Some((_, p)) = keys_and_values(inner).filter(|_| closed) {
            return one(p);
        }
        if let Some(p) = children(inner) {
            // <invoke name="x"><arguments>{…}</arguments></invoke>
            if let [(k, v)] = p.as_slice() {
                if ARGS.contains(&k.as_str()) {
                    if let Some((v, _)) = json_at(v, true) {
                        return Some((vec![(name.to_string(), params_of(&v))], all));
                    }
                }
            }
            return one(p);
        }
        // <tool name="bash" command="ls"/>, <tool name="bash" arguments='{…}'/>
        let a = attributes(attrs);
        if let Some((v, _)) = a.iter().find(|(k, _)| ARGS.contains(&k.as_str())).and_then(|(_, v)| json_at(v, true)) {
            return Some((vec![(name.to_string(), params_of(&v))], all));
        }
        let mut p: Vec<(String, String)> = a.into_iter().filter(|(k, _)| !matches!(k.as_str(), "id" | "string" | "type")).collect();
        let text = inner.trim_matches('\n');
        if !text.trim().is_empty() {
            if !closed {
                return None;
            }
            p.push(("input".into(), of_tag("command", text)));
        }
        return one(p);
    }
    let t = inner.trim_start();
    let lead = all - t.len();
    if t.starts_with(['{', '[']) {
        let (c, n) = json_calls(t, tags, true, closed);
        if !c.is_empty() {
            return Some((c, lead + n));
        }
    }
    if let Some((n, p)) = keys_and_values(inner).filter(|(n, _)| closed && meant(n.trim_start_matches("call:"), tags)) {
        return Some((vec![(n, Params(p))], all));
    }
    if let Some(p) = children(inner) {
        let n = p.iter().find(|(k, _)| matches!(k.as_str(), "name" | "tool_name" | "tool" | "function" | "function_name"))?.1.trim().to_string();
        let rest: Vec<(String, String)> = p.into_iter().filter(|(k, _)| !matches!(k.as_str(), "name" | "tool_name" | "tool" | "function" | "function_name" | "server_name")).collect();
        if let [(k, v)] = rest.as_slice() {
            if ARGS.contains(&k.as_str()) {
                if let Some((v, _)) = json_at(v, true) {
                    return Some((vec![(n, params_of(&v))], all));
                }
                if let Some(p) = children(v) {
                    return Some((vec![(n, Params(p))], all));
                }
            }
        }
        return Some((vec![(n, Params(rest))], all));
    }
    if let Some((c, n)) = python_calls(t, tags) {
        return Some((c, lead + n));
    }
    // functions.bash:0<|tool_call_argument_begin|>{…}, bash[ARGS]{…}, bash<｜tool▁sep｜>{…}, function<｜tool▁sep｜>bash\n```json\n{…}\n```, call:bash{…}
    let with = rx(&WITH, || r"(?s)^(?:function\s*<[|｜]tool▁sep[|｜]>\s*)?(?:call:)?([A-Za-z_][\w.\-]*(?::\d+)?)\s*(?:<[|｜][^>|｜]*[|｜]>|\[(?:ARGS|CALL_ID)\][\w\-]*|\s)*(?:```(?:json)?\s*)?".into());
    let c = with.captures(t).filter(|c| meant(&c[1], tags))?;
    let after = &t[c[0].len()..];
    let gemma;
    let after = if after.contains("<escape>") {
        gemma = after.replace("<escape>", "\"");
        gemma.as_str()
    } else { after };
    let (v, n) = json_at(after, closed)?;
    let end = if after.len() == t.len() - c[0].len() { lead + c[0].len() + n } else { all };
    let end = end + inner.get(end..).and_then(|r| r.trim_start().strip_prefix("```").map(|x| r.len() - x.len())).unwrap_or(0);
    Some((vec![(c[1].to_string(), params_of(&v))], end))
}

fn attributes(s: &str) -> Vec<(String, String)> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    rx(&R, || r#"([A-Za-z_][\w\-]*)\s*=\s*(?:"([^"]*)"|'([^']*)')"#.into()).captures_iter(s)
        .map(|c| (c[1].to_string(), c.get(2).or(c.get(3)).map_or("", |m| m.as_str()).to_string())).collect()
}

/// The blocks a list of calls means; one that can't be made is kept as a call, so that the AI hears of it.
fn blocks_of(calls: &[(String, Params)], tags: &[&str]) -> (String, usize) {
    let (mut out, mut n) = (String::new(), 0);
    for (name, p) in calls {
        match make(name, p, tags) {
            Some(b) => {
                out.push_str(&format!("\n{b}\n"));
                n += 1;
            }
            None => {
                let args: serde_json::Map<String, Value> = p.0.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
                out.push_str(&format!("\n<tool_call>{}</tool_call>\n", serde_json::json!({"name": name, "arguments": args})));
            }
        }
    }
    (out, n)
}

/// Every foreign call `tags` has a tool for, made into its block; and how many there were.
pub(crate) fn made_ours(text: &str, tags: &[&str]) -> (String, usize) {
    let whole = text;
    let text = if text.trim_end().ends_with('>') { without_end(text) } else { text };
    if !text.contains(['<', '[', '`', '~', '{', '(']) && !text.contains("Action") {
        return (whole.to_string(), 0);
    }
    let (mut out, a) = marked(&unwrapped(&openers(&unglued(text, tags), tags)), tags);
    let mut n = a;
    for step in [action_lines, json_and_python, names_below] {
        let (t, k) = step(&out, tags);
        out = t;
        n += k;
    }
    (out, n)
}

/// Those that carry a mark of their own.
fn marked(text: &str, tags: &[&str]) -> (String, usize) {
    let found = places(text, Some(tags));
    if found.is_empty() {
        return (text.to_string(), 0);
    }
    let (mut out, mut last, mut n) = (String::with_capacity(text.len()), 0, 0);
    let mut around: Vec<(usize, usize)> = Vec::new(); // (marks of a list, before its first call)
    for p in &found {
        if p.start < last {
            continue;
        }
        if p.bare {
            around.push((p.start, p.end));
            continue;
        }
        let around = std::mem::take(&mut around);
        let inner = &text[p.inner.0..p.inner.1];
        let Some((calls, took)) = calls_of(p.name.as_deref(), &p.attrs, inner, p.closed, tags) else { continue };
        let (b, k) = blocks_of(&calls, tags);
        if k == 0 {
            continue;
        }
        n += k;
        for (a, b) in around {
            out.push_str(&text[last..a]);
            last = b;
        }
        out.push_str(&text[last..p.start]);
        out.push_str(&b);
        // (one without an end is as long as what it says)
        last = if p.inner.1 == p.end { p.inner.0 + took } else { p.end };
    }
    out.push_str(&text[last..]);
    if n > 0 {
        out = without_rests(&out);
    }
    (out, n)
}

/// The text without the marks that stood around calls.
fn without_rests(text: &str) -> String {
    let code = code_ranges(text);
    let bare: Vec<(usize, usize)> = places(text, None).iter().filter(|p| p.bare).map(|p| (p.start, p.end)).collect();
    let mut cut: Vec<(usize, usize)> = rest_rx().find_iter(text).map(|m| (m.start(), m.end())).chain(bare)
        .filter(|(a, _)| !inside(&code, *a)).collect();
    cut.sort_unstable();
    // (what is still a call nobody could read keeps its marks: it is told about)
    let unread: Vec<(usize, usize)> = places(text, None).iter().filter(|p| !p.bare).map(|p| (p.start, p.end)).collect();
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for (a, b) in cut {
        if a < at || unread.iter().any(|(x, y)| a >= *x && a < *y) {
            continue;
        }
        out.push_str(&text[at..a]);
        at = b;
    }
    out.push_str(&text[at..]);
    out
}

/// Where the text calls something in a foreign way (nothing in it has run): these parts are no words for the user.
pub(crate) fn regions(text: &str) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = places(text, None).iter().map(|p| (p.start, p.end)).collect();
    if text.contains('<') {
        let code = code_ranges(text);
        out.extend(rest_rx().find_iter(text).map(|m| (m.start(), m.end())).filter(|(a, _)| !inside(&code, *a)));
    }
    out
}

/// The call in a format of the model's own that the text ends in the middle of: where it begins, its name, where what it
/// holds begins.
pub(crate) fn open_place(text: &str, tags: &[&str]) -> Option<(usize, Option<String>, usize)> {
    let all = places(text, Some(tags));
    let p = all.last().filter(|p| !p.bare && !p.closed)?;
    Some((p.start, p.name.clone(), p.inner.0))
}

/// The block that is still open at the end: where it begins, what stands after its backticks, and where its text begins
/// (None: its first line isn't whole).
pub(crate) fn open_fence(text: &str) -> Option<(usize, String, Option<usize>)> {
    if let Some((at, head, body)) = crate::blocks::open_file(text) {
        return Some((at, head, body));
    }
    let f = fences(text).pop().filter(|f| !f.closed)?;
    Some((f.start, f.head.clone(), text[f.start..].contains('\n').then_some(f.body.0)))
}

/// Where the last call that is whole ends.
pub(crate) fn last_whole(text: &str, tags: &[&str]) -> usize {
    let ends = places(text, Some(tags)).into_iter().filter(|p| p.closed).map(|p| p.end);
    ends.chain(fences(text).into_iter().filter(|f| f.closed).map(|f| f.end)).chain(crate::file_blocks(text).iter().map(|b| b.end)).max().unwrap_or(0).min(text.len())
}

/// Where a call begins, or what may be becoming one. (A lone word is a word.)
pub(crate) fn may_call(text: &str, tags: &[&str]) -> Option<usize> {
    let i = before_calls(text, tags).len();
    let rest = text[i..].trim_start();
    let marked = rest.starts_with(['<', '`', '~', '{', '[', '⟦', '【', '〔', '«', '‹', '§', '@']) || ["functions.", "tools.", "Action"].iter().any(|w| rest.starts_with(w));
    marked.then_some(i)
}

/// From the first foreign call in it on.
pub fn from_first_call(text: &str) -> Option<&str> {
    regions(text).iter().map(|r| r.0).min().map(|i| &text[i..])
}

/// The reply without what the AI only thought, where a server hands that out as part of it: `<think>…</think>`, all
/// that stands before a lone `</think>`, gpt-oss's own channel. What is called in there was weighed, not called.
pub fn without_thoughts(text: &str) -> std::borrow::Cow<'_, str> {
    static OPEN: OnceLock<regex::Regex> = OnceLock::new();
    static MARKS: OnceLock<regex::Regex> = OnceLock::new();
    if !text.contains("think") && !text.contains("<|") && !text.contains("<thought") && !text.contains("<reasoning") {
        return text.into();
    }
    let open = rx(&OPEN, || r"(?i)<(think|thinking|thought|reasoning)>|</(?:think|thinking)>|<\|channel\|>analysis(?:<\|message\|>)?".into());
    let marks = rx(&MARKS, || r"(?:<\|start\|>)?(?:assistant)?<\|channel\|>(?:final|commentary)(?:<\|message\|>|\s*$)".into());
    let (mut out, mut at, mut found) = (String::new(), 0, false);
    let code = code_ranges(text);
    while let Some(c) = open.captures_at(text, at) {
        let m = c.get(0).expect("the match");
        // (at the beginning of a line, or right after a sentence; in `code` it is what the answer is about)
        if inside(&code, m.start()) && !(out.is_empty() && text[..m.start()].trim().is_empty()) {
            // (thoughts have blocks of code in them too: their end counts even so, when nothing opened them)
            if !m.as_str().starts_with("</") || text[..m.start()].ends_with('`') || found || text[..m.start()].to_ascii_lowercase().contains("<think") {
                out.push_str(&text[at..m.end()]);
                at = m.end();
                continue;
            }
        }
        if m.as_str().starts_with("</") {
            // nothing opened it: all so far was thought
            if !found || !text[at..m.start()].trim().is_empty() {
                out.clear();
            }
        } else {
            out.push_str(&text[at..m.start()]);
            let end = match c.get(1) {
                Some(w) => format!("</{}>", w.as_str()),
                None => "<|end|>".to_string(),
            };
            let rest = &text[m.end()..];
            let Some(i) = rest.to_ascii_lowercase().find(&end.to_ascii_lowercase()) else { return out.into() };
            at = m.end() + i + end.len();
            found = true;
            continue;
        }
        at = m.end();
        found = true;
    }
    out.push_str(&text[at..]);
    if out.contains("<|channel|>") {
        // (a call of its is read by its own marks)
        out = marks.replace_all(&out, "").into_owned();
    }
    if found { out.trim_start().to_string().into() } else { out.into() }
}

/// The words of a reply still being written: no calls, whole or half, in any format, and not the start of one.
pub fn words_so_far(text: &str, tags: &[&str]) -> String {
    let text = without_thoughts(text);
    let text = text.as_ref();
    // (from the first mark of a format of its own on, all of it is the call: nothing behind it is read while it comes)
    let marked = places(text, Some(tags)).iter().map(|p| p.start).min().unwrap_or(text.len());
    let (text, _) = crate::normalize_calls(&text[..marked], tags);
    let mut p = crate::prose(before_calls(&text, tags), tags);
    if let Some(at) = p.rfind('\n').map(|i| i + 1).or(Some(0)).filter(|&i| {
        // (the line of backticks that ends a block is part of it)
        let t = p[i..].trim();
        t.starts_with(['`', '~']) && !t.contains(' ') && !fences(&p).iter().any(|f| f.closed && f.start < i && f.end > i)
    }) {
        p.truncate(at);
    }
    if let Some(s) = strange(&p, tags).filter(|s| s.sure) {
        p.truncate(s.at);
    }
    p
}

/// A reply still being written, up to where a call begins (or may be about to).
fn before_calls<'a>(text: &'a str, tags: &[&str]) -> &'a str {
    static TAIL: OnceLock<regex::Regex> = OnceLock::new();
    static NAMED: OnceLock<regex::Regex> = OnceLock::new();
    static WORD: OnceLock<regex::Regex> = OnceLock::new();
    let mut at = regions(text).iter().map(|r| r.0).min().unwrap_or(text.len());
    let code = code_ranges(text);
    let outside = |i: &usize| !inside(&code, *i);
    // JSON or Python that isn't complete yet
    if let Some(i) = free_rx().find_iter(&text[..at]).map(|m| m.start()).filter(outside).find(|i| {
        let t = text[*i..at].trim_start();
        // (whole, and still here: it is no call, or more of them are coming)
        if json_at(t, false).is_some() { !json_calls(t, tags, false, false).0.is_empty() } else if t.starts_with('{') || t[1..].trim_start().starts_with('{') { true } else { !t.contains(')') || t.lines().count() < 2 || python_calls(t.rsplit_once('\n').map_or(t, |x| x.0), tags).is_some_and(|c| !c.0.is_empty()) }
    }) {
        at = i;
    }
    // <read_file><path>…: a tag named for a tool, not ended yet
    let named = rx(&NAMED, || r"<([A-Za-z_][\w\-]*)(?:\s[^<>]*)?>".into());
    if let Some(i) = named.captures_iter(&text[..at]).filter(|c| tag_for(&c[1], tags).is_some()).filter_map(|c| c.get(0)).map(|m| m.start()).find(outside) {
        at = i;
    }
    // a block without a name whose first line may be becoming a call
    let word = rx(&WORD, || r"^\s*(?:[a-z_]{0,12}|[a-z_]+(?:[ \n].*)?|[\[{(<].*)$".into());
    if let Some(f) = fences(&text[..at]).into_iter().rev().find(|f| match f.head.to_ascii_lowercase().as_str() {
        // (one that is whole, and still here: more of them are coming)
        h if f.closed => h == "json" && json_calls(&text[f.body.0..f.body.1], tags, false, false).0.len() == 1 && text[f.end..at].trim().starts_with(['`', '{', '[']),
        "" => text[f.body.0.min(at)..at].lines().next().is_none_or(|l| word.is_match(l)),
        "tool" | "tools" | "tool_call" | "tool_calls" | "tool_code" | "tool_use" | "function" | "function_call" | "functions" => true,
        // (```json with a call in it, as far as it goes)
        "json" | "xml" | "python" | "py" => {
            let t = text[f.body.0.min(at)..at].trim_start();
            t.len() < 3 || t.trim_start_matches(['[', '{', ' ', '\n', '\t']).trim_matches(['"', '\'']).chars().all(|c| c.is_alphanumeric() || c == '_') || free_rx().find(t).is_some_and(|m| m.start() == 0) && (json_at(t, false).is_none() && t.lines().count() < 3 || !json_calls(t, tags, false, false).0.is_empty()) || t.starts_with('<') && open_rx().find(t).is_some()
        }
        _ => false,
    }) {
        at = f.start;
    }
    // "<｜｜DS", "<tool_c", "[TOOL", "<|chan", "{\"nam", "functions.ba", "Action: ba"
    let tail = rx(&TAIL, || [
        r"(?i)(?:<[\s/]*(?:[|｜]|DSML)[^>\n]{0,80}",
        r"<\|(?:start|channel|end|return|call|message|constrain)\|>[^\n]*",
        r"<\s*/?(?:[a-z_]+:)?(?:tool\w*|function\w*|invoke|para\w*)[\s=][^>\n]{0,120}",
        r"<\s*/?\s*[\w:.\-]{0,40}",
        r"\[[A-Za-z_.]{0,30}(?:\(\s*\w*\s*)?",
        r"(?:^|\n)[ \t]*[\[{][\s\x22'{]*\w{0,20}[\x22']?\s*",
        r"(?-u:\b)(?:functions?|tools?)\.[a-z_]*\(?\s*",
        // (a word alone on its line may be the name in front of a bracket)
        r"(?:^|\n)[ \t]*[A-Za-z_]{1,24}[(>:=|\-]{0,2}\s*",
        r"(?:^|\n)[ \t]*[⟦【〔«‹§@!%]{1,3}/?\s*\w{0,24}[⟧】〕»›§:]{0,2}\s*",
        r"(?-u:\b)assistant(?:comm\w*|anal\w*)?(?:\s+(?:t|to|to=[\w.]*)?)?",
        r"(?:^|\n)[ \t]*Action\s*:\s*`?[\w.]*`?\s*(?:A[\w ]*(?::[\s\S]*)?)?)$",
    ].join("|"));
    let cut = tail.find(&text[..at]).map(|m| m.start() + m.as_str().len() - m.as_str().trim_start().len()).filter(outside).unwrap_or(at);
    &text[..cut]
}

/// What looks like a call in a way nobody here knows yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Strange {
    /// The line it is in.
    pub line: String,
    /// Where that line starts.
    pub at: usize,
    /// It begins its line, as a call does; not one in the middle of a sentence.
    pub sure: bool,
    /// How many words the text has besides.
    pub words: usize,
}

/// Something in a reply (its calls read already) that looks like another way of calling a tool, one nobody here
/// knows yet. It is never an answer before the AI has said that it is one.
pub fn strange(text: &str, tags: &[&str]) -> Option<Strange> {
    // ("```The version is 4.2" that nothing ends is a sentence with backticks before it, no block of code)
    if let Some(f) = fences(text).last().filter(|f| !f.closed && f.head.split_whitespace().count() > 2) {
        let at = f.start + text[f.start..].find(['`', '~']).unwrap_or(0);
        let plain = format!("{}{}{}", &text[..at], " ".repeat(f.ticks), &text[at + f.ticks..]);
        return strange(&plain, tags);
    }
    static SIGNS: OnceLock<regex::Regex> = OnceLock::new();
    static MARKED: OnceLock<regex::Regex> = OnceLock::new();
    let signs = rx(&SIGNS, || [
        // <|anything|>, <｜anything｜>
        r"(?i)<\s*/?\s*[|｜][^<>|｜\n]{1,60}[|｜]\s*[\w:]*\s*>",
        // <run_tool …>, </action_input>, <cmd>
        r"</?(?:[\w.\-]+:)?[\w.\-]*(?:tool|invoke|func|param|exec|cmd|command)[\w.\-]*(?:\s[^<>\n]*)?/?>",
        r"</?(?:[\w.\-]+:)?(?:call|calls|action|action_input|arguments?|args|input|observation)>",
        // [TOOL_USE], [/ACTION], {{call …}}
        r"\[/?[A-Z_]*(?-i:TOOL|CALL|ACTION|FUNCTION|EXEC)[A-Z_]*\]",
        r"\{\{\s*/?(?:tool|call|function|run|exec)(?-u:\b)",
    ].join("|"));
    // [bash] ls, ⟦bash⟧ ls, @bash ls, bash>> ls, bash::ls: a tool's name dressed up, at the start of a line
    let dressed = rx(&MARKED, || r"^\s*(?:[\[{⟦【〔«‹§@!%]{1,3}/?\s*([a-z_]+)\s*[\]}⟧】〕»›§:]{0,3}|([a-z_]+)\s*(?:>>+|=>|->|::|\|>))(?:\s*\S|\s*$)".into());
    let code = code_ranges(text);
    let outside = |i: usize| !inside(&code, i);
    let found = |i: usize| {
        let at = text[..i].rfind('\n').map_or(0, |n| n + 1);
        let line = text[at..].lines().next().unwrap_or("");
        let before = text[at..i].trim();
        Strange { line: line.trim().chars().take(120).collect(), at, sure: before.is_empty() || before.ends_with(':') || before.split_whitespace().count() < 4,
                  words: text[..at].split_whitespace().count() + text[at + line.len()..].split_whitespace().count() }
    };
    // (the first that begins its line; else the first there is)
    let mut any = None;
    for m in signs.find_iter(text).filter(|m| outside(m.start()) && without_end(m.as_str()) == m.as_str()) {
        let before = text[text[..m.start()].rfind('\n').map_or(0, |n| n + 1)..m.start()].trim();
        if before.is_empty() || before.ends_with(':') || before.split_whitespace().count() < 4 {
            any = Some(m.start());
            break;
        }
        any = any.or(Some(m.start()));
    }
    let mut all: Vec<Strange> = any.map(found).into_iter().collect();
    let mut at = 0;
    for l in text.split_inclusive('\n') {
        let start = at;
        at += l.len();
        if let Some(c) = dressed.captures(l).filter(|_| outside(start)) {
            let name = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
            if tags.contains(&name) || matches!(name, "write" | "edit" | "append" | "patch") {
                all.push(found(start));
                break;
            }
        }
    }
    all.sort_by_key(|s| (!s.sure, s.at));
    all.into_iter().next()
}

// ---------------------------------------------------------------- fences

/// A fenced block that is no file being written.
struct Fence {
    start: usize,
    end: usize,
    ticks: usize,
    /// What stands after the backticks.
    head: String,
    body: (usize, usize),
    closed: bool,
}

fn fences(text: &str) -> Vec<Fence> {
    let files: Vec<(usize, usize)> = crate::file_blocks(text).iter().map(|b| (b.start, b.end)).collect();
    let (mut out, mut open, mut at) = (Vec::new(), None::<Fence>, 0);
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let t = line.trim();
        let mark = if t.starts_with("~~~") { b'~' } else { b'`' };
        let ticks = t.bytes().take_while(|c| *c == mark).count();
        if let Some(f) = open.as_mut() {
            let same = text[f.start..].trim_start().as_bytes()[0] == mark;
            if same && ticks >= f.ticks && t.len() == ticks {
                f.body.1 = start;
                f.end = start + line.trim_end().len();
                f.closed = true;
                out.extend(open.take());
            }
            continue;
        }
        if ticks < 3 || inside(&files, start) || t[ticks..].contains(&t[..ticks]) {
            continue;
        }
        open = Some(Fence { start, end: text.len(), ticks, head: t[ticks..].trim().to_string(), body: (at, text.len()), closed: false });
    }
    out.extend(open);
    out
}

/// "```Bash", "``` bash", "```tool:bash", "```functions.bash", "~~~bash": the block they mean.
fn openers(text: &str, tags: &[&str]) -> String {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    if !text.contains("```") && !text.contains("~~~") {
        return text.to_string();
    }
    let head = rx(&R, || r"^(\s*(?:`{3,}|~{3,}))\s*((?i)(?:tools?|functions?|tool_calls?|call|use|invoke|run)\s*[.:=\s]\s*)?([A-Za-z_][\w\-]*)(.*)$".into());
    let mut out = text.to_string();
    let single = one_liners(text);
    for (start, end, ticks, closed) in fences(text).iter().map(|f| (f.start, f.end, f.ticks, f.closed)).chain(single).collect::<std::collections::BTreeSet<_>>().into_iter().rev() {
        let line_end = text[start..].find('\n').map_or(text.len(), |i| start + i);
        let line = text[start..line_end].trim_end();
        let Some(c) = head.captures(line) else { continue };
        let tilde = c[1].trim_start().starts_with('~');
        let word = c[3].to_ascii_lowercase();
        let ours = tags.contains(&word.as_str()) || tags.contains(&"bash") && matches!(word.as_str(), "write" | "append" | "edit" | "patch");
        let spaced = !line[c[1].len()..].starts_with(|ch: char| !ch.is_whitespace());
        if !ours || !(tilde || c.get(2).is_some() || spaced || word != c[3]) || c[4].starts_with('.') {
            continue;
        }
        let bars = c[1].replace('~', "`");
        if tilde && closed && end > line_end {
            // (its last line too)
            let last = text[..end].rfind('\n').map_or(end, |i| i + 1);
            out.replace_range(last..end, &"`".repeat(ticks));
        }
        out.replace_range(start..start + line.len(), &format!("{bars}{word}{}", &c[4]));
    }
    out
}

/// "```Read a.txt```": a block on one line.
fn one_liners(text: &str) -> Vec<(usize, usize, usize, bool)> {
    let code = merged(fences(text).iter().map(|f| (f.start, f.end)).chain(crate::file_blocks(text).iter().map(|f| (f.start, f.end))).collect());
    let mut at = 0;
    text.split_inclusive('\n').filter_map(|l| {
        let start = at;
        at += l.len();
        let t = l.trim();
        let ticks = t.bytes().take_while(|c| *c == b'`').count();
        (ticks >= 3 && t.len() > 2 * ticks && t.ends_with(&t[..ticks]) && !inside(&code, start))
            .then_some((start, start + l.trim_end().len(), ticks, true))
    }).collect()
}

/// "Let me look:```" with a call on the next line: the backticks on a line of their own.
fn unglued(text: &str, tags: &[&str]) -> String {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = rx(&R, || r"^([^`]*[^`\s][^`]*?|[^`]*`[^`]+`[^`]*?)(`{3,})([\w:.\-]*)\s*$".into());
    // (how long the words before the backticks are)
    let glued = |l: &str, next: &str| {
        let c = r.captures(l)?;
        let calls = next.starts_with(['{', '[']) || free_rx().find(next).is_some_and(|m| m.start() == 0);
        let own = match c[3].to_ascii_lowercase().as_str() {
            "" => calls || open_rx().find(next).is_some_and(|m| m.start() == 0) || below(next.split("```").next().unwrap_or(""), tags).is_some(),
            "tool" | "tools" | "tool_call" | "tool_calls" | "tool_code" | "function_call" => true,
            "json" => calls,
            _ => false,
        };
        own.then_some(c[1].len())
    };
    if !text.lines().any(|l| r.is_match(l)) {
        return text.to_string();
    }
    let blocks = merged(fences(text).iter().map(|f| (f.start, f.end)).chain(crate::file_blocks(text).iter().map(|f| (f.start, f.end))).collect());
    let (mut out, mut at) = (String::with_capacity(text.len() + 4), 0);
    for l in text.split_inclusive('\n') {
        let start = at;
        at += l.len();
        let words = glued(l, text[at..].trim_start()).filter(|_| !inside(&blocks, start));
        if let Some(n) = words {
            out.push_str(l[..n].trim_end());
            out.push('\n');
            out.push_str(&l[n..]);
        } else {
            out.push_str(l);
        }
    }
    out
}

/// A block of code that holds nothing but calls with a mark of their own is taken off them.
fn unwrapped(text: &str) -> String {
    let mut out = text.to_string();
    for f in fences(text).iter().rev() {
        let body = text[f.body.0..f.body.1].trim();
        let Some(m) = open_rx().find(body).filter(|m| m.start() == 0) else { continue };
        let own = m.as_str().contains("DSML") || m.as_str().starts_with(['[', 't', 'a', 'c']) || m.as_str().starts_with("<|") || m.as_str().starts_with("<｜");
        let shown = !matches!(f.head.to_ascii_lowercase().as_str(), "" | "xml" | "json" | "tool" | "tools" | "tool_call" | "tool_calls" | "tool_code" | "function_call" | "function_calls" | "bash" | "sh" | "pc");
        if shown || !own && !last_word(text, f) {
            continue;
        }
        out.replace_range(f.start..f.end, body);
    }
    out
}

/// Is a block what the reply comes down to: the last thing in it, with little said before, and none of it about an example?
fn last_word(text: &str, f: &Fence) -> bool {
    text[f.end..].trim().is_empty() && !shows(&text[..f.start])
}

/// Do these words lead up to something that is there to be read?
fn shows(before: &str) -> bool {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = rx(&R, || r"(?i)looks? like|examples?(?-u:\b)|(?-u:\b)e\.g\.|(?-u:\b)format(?-u:\b)|(?-u:\b)syntax(?-u:\b)|for instance|such as|(?-u:\b)prints?(?-u:\b)|(?-u:\b)printed(?-u:\b)|(?-u:\b)outputs?(?-u:\b)|(?-u:\b)says?(?-u:\b)|(?-u:\b)reads:|(?-u:\b)shows?(?-u:\b)|(?-u:\b)return(?:s|ed)(?-u:\b)|(?-u:\b)response(?-u:\b)|(?-u:\b)results?(?-u:\b)|(?-u:\b)contains?(?-u:\b)|here(?:'s| is| are) (?:the|your|a)(?-u:\b)|(?-u:\b)beispiel|sieht so aus|primjer|izgleda|ejemplo|exemple|esempio|exemplo".into());
    let last = before.trim_end().lines().last().unwrap_or("");
    r.is_match(last) || before.trim().chars().count() > 700 || crate::blocks::to_the_user(before)
}

/// The tool on the line below the backticks:
/// ```` ``` ````
/// `pc`
/// `ip addr`
fn names_below(text: &str, tags: &[&str]) -> (String, usize) {
    if !text.contains("```") {
        return (text.to_string(), 0);
    }
    let all = fences(text);
    let mut hits: Vec<(&Fence, (usize, usize, String), bool)> = Vec::new();
    for f in &all {
        if !matches!(f.head.to_ascii_lowercase().as_str(), "" | "tool" | "tools" | "tool_call" | "tool_calls" | "tool_code" | "call" | "function_call") {
            continue;
        }
        let body = &text[f.body.0..f.body.1];
        let Some((head, more, sure)) = below(body, tags) else { continue };
        let bars = "`".repeat(f.ticks);
        // (only its first two lines change: what is in it stays to the letter)
        let first = f.body.0 + body.len() - body.trim_start_matches(|c: char| c.is_whitespace()).len();
        let line_end = text[first..].find('\n').map_or(text.len(), |i| first + i);
        let made = if more || !f.closed { (f.start, line_end, format!("{bars}{head}")) } else { (f.start, f.end, format!("{bars}{head}{bars}")) };
        if crate::blocks::to_the_user(&text[..f.start]) {
            continue;
        }
        hits.push((f, made, sure || !f.head.is_empty()));
    }
    // one that could be meant to be read as well is a call beside others that are, or when the reply comes down to it
    let any = hits.iter().any(|h| h.2);
    let (mut out, mut n) = (text.to_string(), 0);
    let mut end = text.len();
    for (f, made, sure) in hits.iter().rev() {
        let last = text[f.end..end].trim().is_empty();
        if *sure || any && last || last && !shows(&text[..f.start]) {
            out.replace_range(made.0..made.1, &made.2);
            n += 1;
        }
        if last {
            end = f.start;
        }
    }
    (out, n)
}

/// A block without a name whose first line is a call: how the block it means begins, whether there is more in it,
/// and whether it can be nothing else.
fn below(body: &str, tags: &[&str]) -> Option<(String, bool, bool)> {
    static HEAD: OnceLock<regex::Regex> = OnceLock::new();
    let body = body.trim_matches('\n').trim_end();
    let (line, rest) = body.split_once('\n').unwrap_or((body, ""));
    let c = rx(&HEAD, || r"^\s*[`<\[]?([A-Za-z_][\w\-]*)[`>\]]?:?(?:\s+(.*?))?\s*$".into()).captures(line)?;
    let (word, arg) = (c[1].to_string(), c.get(2).map_or("", |m| m.as_str()));
    let files = ["write", "append", "edit", "patch"];
    let has = |t: &str| tags.contains(&t) || tags.contains(&"bash") && files.contains(&t);
    let tag = if has(&word) { word.clone() } else { tag_for(&word, tags).filter(|_| word.contains('_'))? };
    let first = arg.split_whitespace().next().unwrap_or("");
    let words = arg.split_whitespace().count();
    let more = !rest.trim().is_empty();
    let path = |p: &str| p.starts_with(['/', '~']) || p.contains('/') || p.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && b.len() < 12 && b.chars().next().is_some_and(char::is_alphanumeric));
    let listed = rest.lines().filter(|l| !l.trim().is_empty()).all(|l| l.trim_start().starts_with(['-', '*', '•']) || l.trim_start().starts_with(|c: char| c.is_ascii_digit()));
    // names of shells, one a line: a list of them
    let shells = || rest.lines().all(|l| matches!(l.trim().rsplit('/').next(), Some("" | "bash" | "sh" | "zsh" | "fish" | "dash" | "ksh" | "csh" | "tcsh" | "tmux" | "screen" | "rbash")));
    let sure = match tag.as_str() {
        "bash" | "sh" | "pc" if arg.is_empty() => more && !shells(),
        "pc" => first.starts_with(|c: char| c.is_ascii_lowercase() || c == '/' || c == '~'),
        "test" => arg.is_empty() && more,
        "write" | "append" => path(first) && (more || arg.contains(" from ")) && (words == 1 || [" from ", " like ", " password"].iter().any(|w| arg.contains(w))),
        "edit" => path(first) && rest.contains("SEARCH"),
        "patch" => rest.contains("@@") || rest.contains("*** Begin Patch"),
        "skill" => !arg.is_empty() && !more && words <= 6,
        "devices" => arg.is_empty() && !more,
        "criteria" => more && rest.contains(":: verify"),
        "bg" => matches!(first, "start" | "log" | "stop" | "send" | "key" | "wait") && words > 1,
        "on" => words == 1 && more && !listed,
        _ => false,
    };
    let could = sure || match tag.as_str() {
        "read" | "look" | "hear" => path(first) && !more,
        "folder" => arg.starts_with(['/', '~']) && !more,
        "fetch" | "browse" => first.contains("://") || path(first) && words < 4,
        "glob" => !more && (arg.contains(['*', '/']) || path(first)),
        "grep" => !more && words > 1 && !arg.starts_with('-'),
        "search" | "images" | "videos" => !arg.is_empty() && !more,
        "find" => !more && words > 1 && !arg.contains(" -") && !arg.starts_with(['/', '.', '-', '~', '$']),
        "def" | "refs" | "recall" | "remember" | "forget" | "snag" | "undo" | "mcp" | "push" | "pull" | "rename" => !arg.is_empty() && !more,
        "remind" | "routine" | "daemon" => arg.contains(':'),
        "check" | "map" | "screen" | "mail" | "calendar" if arg.is_empty() && !more => true,
        "screen" => more && ["click", "type", "press", "double", "right", "move", "drag", "scroll", "wait", "zoom"].iter().any(|w| rest.trim_start().starts_with(w)),
        "try" => matches!(first, "start" | "log" | "window") && words > 1 || !more && matches!(arg, "again" | "inside" | "report" | "stop")
            || more && ["click", "type", "press", "hold", "down", "look", "until", "watch", "when", "wild", "wait", "drag"].iter().any(|w| rest.trim_start().starts_with(w)),
        "mail" => arg.starts_with('#') || matches!(first, "write" | "save") || arg.contains("from:") || arg.contains("subject:"),
        "calendar" => first == "add" && more || first == "next",
        "plan" | "team" => arg.is_empty() && more && listed || tag == "plan" && first == "done",
        "ask" => more && rest.contains("::") || arg.is_empty() && rest.contains('?'),
        "done" | "review" | "think" => arg.is_empty() && rest.split_whitespace().count() > 3,
        "secret" => words == 1 && arg.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit()),
        "draw" => path(first) && more,
        "say" => path(first) && (more || arg.contains(" from ")),
        _ => false,
    };
    if !could {
        return None;
    }
    Some((if arg.is_empty() { tag } else { format!("{tag} {arg}") }, more, sure))
}

/// Calls as JSON or Python: in a block named for it, in one without a name (or `json`) the reply comes down to,
/// or standing free at its end.
fn json_and_python(text: &str, tags: &[&str]) -> (String, usize) {
    let (mut out, mut n) = (text.to_string(), 0);
    if !text.contains(['{', '(']) {
        return (out, 0);
    }
    let all = fences(text);
    let mut end = text.len();
    for f in all.iter().rev() {
        let last = text[f.end..end].trim().is_empty();
        let kind = f.head.to_ascii_lowercase();
        let (own, may) = (matches!(kind.as_str(), "tool" | "tools" | "tool_call" | "tool_calls" | "tool_code" | "tool_use" | "function" | "function_call" | "function_calls" | "functions" | "call" | "action"),
            matches!(kind.as_str(), "" | "json" | "jsonc" | "json5"));
        let body = &text[f.body.0..f.body.1];
        if f.closed && (own || may && last && !shows(&text[..f.start])) {
            if let Some((b, k)) = free_calls(body, tags, own) {
                out.replace_range(f.start..f.end, b.trim());
                n += k;
                if last {
                    end = f.start;
                }
                continue;
            }
        }
        if last && !tags.contains(&kind.split_whitespace().next().unwrap_or("")) {
            end = f.start;
        }
    }
    // free at the end: {"name": "bash", "arguments": {…}}, functions.bash({…}), [bash(command="ls")]
    let free = free_rx();
    let code = code_ranges(&out);
    let at = free.find_iter(&out).map(|m| m.start()).find(|a| !inside(&code, *a));
    if let Some(at) = at {
        let tail = without_end(&out[at..]).to_string();
        if !shows(&out[..at]) {
            if let Some((b, k)) = free_calls(&tail, tags, false) {
                out.replace_range(at.., &format!("{}\n", b.trim_end()));
                n += k;
            }
        }
    }
    (out, n)
}

/// The text without the mark that ends a turn, written out by a server that should have kept it.
fn without_end(s: &str) -> &str {
    let mut t = s.trim_end();
    while let Some(r) = ["<｜end▁of▁sentence｜>", "<|im_end|>", "<|eot_id|>", "<|endoftext|>", "<|end|>", "<|eom_id|>"].iter().find_map(|e| t.strip_suffix(e)) {
        t = r.trim_end();
    }
    t
}

/// Where a call that carries no mark may begin.
fn free_rx() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    rx(&R, || r#"(?m)^[ \t]*(?:\{\s*["']?\w+["']?\s*:|\[\s*\{\s*["']\w+["']\s*:|\[?\s*(?:functions?\.|tools?\.)?[a-z_]+\((?:\s*\{|\s*[a-z_]+\s*=))|(?-u:\b)(?:functions?|tools?)\.[a-z_]+\(\s*(?:\{|[a-z_]+\s*=)|\[[a-z_]+\([a-z_]+\s*=|[{\[]\s*\{?\s*["'](?:name|tool|tool_name|tool_calls|function)["']\s*:\s*["'\[{]"#.into())
}

/// A text that is calls from its first letter to its last.
fn free_calls(s: &str, tags: &[&str], sure: bool) -> Option<(String, usize)> {
    let t = s.trim();
    // (Gemma: print(bash(command="ls")))
    let t = t.strip_prefix("print(").and_then(|i| i.strip_suffix(')')).filter(|i| i.ends_with(')')).unwrap_or(t);
    let (calls, took) = if t.starts_with('{') || t.starts_with('[') && json_at(t, false).is_some() {
        json_calls(t, tags, sure, false)
    } else {
        python_calls(t, tags)?
    };
    if calls.is_empty() || !t[took.min(t.len())..].trim().is_empty() {
        return None;
    }
    // (a JSON file with a "name" in it is none: a call says with what)
    if !sure && calls.iter().any(|(_, p)| p.0.is_empty()) {
        return None;
    }
    let (b, n) = blocks_of(&calls, tags);
    (n == calls.len()).then_some((b, n))
}

/// `Action: bash` / `Action Input: ls`. What comes after it as `Observation:` was made up.
fn action_lines(text: &str, tags: &[&str]) -> (String, usize) {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    if !text.contains("Action") {
        return (text.to_string(), 0);
    }
    let r = rx(&R, || r"(?m)^[ \t*]*Action\s*:[\s*]*`?([A-Za-z_][\w.\-]*)`?[ \t*]*\n+[ \t*]*Action[ _]Input\s*:[ \t*]*".into());
    let code = code_ranges(text);
    let Some(c) = r.captures_iter(text).find(|c| !c.get(0).is_some_and(|m| inside(&code, m.start())) && meant(&c[1], tags)) else {
        return (text.to_string(), 0);
    };
    let m = c.get(0).expect("the match");
    let rest = &text[m.end()..];
    let rest = &rest[..rest.find("\nObservation").unwrap_or(rest.len())];
    let p = match json_at(rest, false) {
        Some((v @ Value::Object(_), _)) => params_of(&v),
        _ => {
            let t = rest.trim();
            let t = t.strip_prefix("```").and_then(|t| t.strip_suffix("```")).map_or(t, |t| t.split_once('\n').map_or(t, |(_, b)| b)).trim();
            let one = t.split("\n\n").next().unwrap_or(t);
            Params(vec![("input".into(), one.trim_matches(|c| c == '"' || c == '`').to_string())])
        }
    };
    let Some(b) = make(&c[1], &p, tags) else { return (text.to_string(), 0) };
    let thought = regex_thought().replace_all(&text[..m.start()], "").trim_end().to_string();
    (format!("{thought}\n\n{b}\n"), 1)
}

fn regex_thought() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    rx(&R, || r"(?m)^[ \t*]*Thought\s*:[ \t*]*".into())
}

/// A command that is really a tool of Chuck's (```` ```pc ```` / `devices`): the tool.
pub(crate) fn tools_as_commands(text: &str, tags: &[&str], there: &dyn Fn(&str) -> bool) -> (String, usize) {
    let (mut out, mut n) = (text.to_string(), 0);
    for b in crate::tool_blocks(text, tags).iter().rev().filter(|b| matches!(b.tag.as_str(), "bash" | "sh" | "pc")) {
        let cmd = if b.body.trim().is_empty() { b.arg.trim() } else if b.arg.trim().is_empty() { b.body.trim() } else { continue };
        let (word, arg) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let ours = match word {
            "devices" => arg.is_empty(),
            // (there is an old program of that name, which stops others by theirs: nobody means it)
            "skill" => !arg.is_empty() && !arg.starts_with('-'),
            "recall" | "remind" | "remember" | "search" | "images" | "videos" => !arg.is_empty(),
            "fetch" | "browse" => arg.contains("://"),
            _ => false,
        };
        if ours && tags.contains(&word) && !cmd.contains('\n') && !arg.contains(['|', '>', ';', '`']) && (word == "skill" || !there(word)) {
            out.replace_range(b.start..b.end, &if arg.is_empty() { format!("```{word}```") } else { format!("```{word} {}```", arg.trim()) });
            n += 1;
        }
    }
    (out, n)
}
