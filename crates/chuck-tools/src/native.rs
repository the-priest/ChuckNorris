//! Tool calls written in a model's own format, made into Chuck's blocks.
//!
//! Models are trained on function calling, and some reach for it even when
//! told tools are fenced blocks: DeepSeek writes DSML
//! (`<｜DSML｜invoke name="bash"><｜DSML｜parameter name="command" …>`), or its
//! tool-call tokens; others `<invoke name=…><parameter …>` or
//! `<tool_call>{"name": …, "arguments": …}</tool_call>`. Refusing those
//! leaves an agent repeating calls that never run. Instead each one is
//! rewritten as the block it means (```bash … ```, ```read path``` …) when
//! its name maps to a tool the agent has, and the reply then reads as if it
//! had been written that way, history included, so the model sees the
//! format that works. Anything that maps to no tool is left as it is.
//!
//! The same pass puts a block that is opened in the middle of a line, after
//! some words, on a line of its own.

use crate::foreign::code_ranges;
use serde_json::Value;
use std::sync::OnceLock;

fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("valid regex")
}

/// Which of `tags` a function name means.
pub(crate) fn tag_for(name: &str, tags: &[&str]) -> Option<String> {
    let n = crate::foreign::bare(name);
    // files are written by any agent that can act (they are blocks of their own, not tags)
    let has = |t: &str| tags.contains(&t) || (matches!(t, "write" | "append" | "edit" | "patch") && tags.contains(&"bash"));
    if has(&n) {
        return Some(n);
    }
    let alias: &[(&str, &[&str])] = &[
        ("bash", &["shell", "run", "execute", "exec", "terminal", "run_command", "run_shell", "command", "cmd",
                   "bash_tool", "execute_command", "shell_command", "run_terminal_cmd", "execute_bash", "run_bash", "bash_command", "local_shell",
                   "run_in_terminal", "shell_exec", "exec_command", "run_shell_command", "terminal_command", "execute_shell", "sh", "zsh", "console"]),
        ("test", &["run_tests", "run_test", "test_runner"]),
        ("read", &["read_file", "open", "view", "cat", "open_file", "view_file", "list_dir", "ls", "list_directory",
                   "list_files", "read_files", "readfile", "read_text_file", "file_read", "get_file", "get_file_contents", "fs_read", "view_source", "open_document"]),
        ("write", &["write_file", "create_file", "save_file", "create", "write_to_file", "writefile", "file_write", "fs_write", "create_new_file",
                    "new_file", "save"]),
        ("append", &["append_file", "append_to_file", "file_append"]),
        ("patch", &["apply_diff"]),
        ("edit", &["edit_file", "str_replace", "replace", "str_replace_editor", "apply_edit", "replace_in_file",
                   "search_replace", "multi_edit", "multiedit", "file_edit", "strreplace", "replace_string_in_file", "fs_edit", "edit_block", "update_file"]),
        ("grep", &["grep_search", "search_code", "ripgrep", "rg", "code_search", "search_files", "search_file_content", "search_in_files", "find_in_files"]),
        ("glob", &["find_files", "file_search", "list_glob", "find_file"]),
        ("find", &["codebase_search", "semantic_search"]),
        ("map", &["repo_map", "project_map", "list_symbols"]),
        ("browse", &["browser", "navigate", "browser_navigate", "open_browser", "browser_open", "goto"]),
        ("plan", &["todo_write", "todowrite", "update_plan", "write_todos", "update_todo_list", "todo", "todos", "set_plan"]),
        ("skill", &["use_skill", "load_skill", "read_skill", "get_skill", "open_skill", "invoke_skill"]),
        ("devices", &["list_devices", "get_devices"]),
        ("search", &["web_search", "search_web", "websearch", "google", "search_internet", "internet_search", "web", "google_search", "browser_search",
                     "brave_web_search", "tavily_search", "online_search"]),
        ("fetch", &["fetch_url", "open_url", "browse_url", "get_url", "read_url", "web_fetch", "url_fetch", "webfetch", "fetch_webpage", "fetch_web_page", "read_webpage",
                    "read_web_page", "open_page", "visit", "visit_page", "visit_webpage", "scrape", "scrape_url", "url_content"]),
        ("submit", &["submit_task", "finish", "complete", "task_complete", "submit_work"]),
        ("done", &["finish", "complete", "task_complete", "job_done", "finish_job", "attempt_completion", "final_answer", "submit"]),
        ("pc", &["system", "host", "computer_shell", "run_on_pc"]),
        ("screen", &["screenshot", "take_screenshot", "computer", "computer_use", "desktop"]),
        ("try", &["try_out", "playtest", "play_test", "run_game", "test_game", "debug_run"]),
        ("mail", &["email", "emails", "read_mail", "read_email", "gmail", "inbox", "search_email", "search_emails"]),
        ("calendar", &["events", "agenda", "get_calendar", "calendar_events", "schedule_events"]),
        ("hear", &["transcribe", "transcribe_audio", "transcription", "speech_to_text", "listen", "whisper", "subtitles", "stt"]),
        ("say", &["text_to_speech", "tts", "speak", "read_aloud", "voice_over", "voiceover", "narrate", "speech", "synthesize_speech", "generate_speech", "generate_audio", "create_audiobook"]),
        ("check", &["health", "healthcheck", "health_check", "check_health", "system_check", "check_system", "check_computer"]),
        ("remind", &["reminder", "set_reminder", "create_reminder", "add_reminder"]),
        ("remember", &["save_memory", "add_memory", "store_memory"]),
        ("images", &["image_search", "search_images", "find_images"]),
        ("draw", &["generate_image", "create_image", "image_generation"]),
        ("look", &["view_image", "look_at", "see_image", "read_image"]),
        ("ask", &["ask_user", "ask_question", "ask_user_question", "askuserquestion", "ask_followup_question", "request_user_input", "clarify"]),
        ("team", &["helpers", "spawn_agents", "subagents", "agents", "parallel_research", "task", "agent", "delegate", "spawn_agent"]),
    ];
    alias.iter().filter(|(t, names)| has(t) && names.contains(&n.as_str())).map(|(t, _)| t.to_string()).next()
}

/// A value as the text a block holds: strings as they are, lists as lines.
pub(crate) fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(text_of).collect::<Vec<_>>().join("\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub(crate) struct Params(pub(crate) Vec<(String, String)>);

impl Params {
    pub(crate) fn get(&self, names: &[&str]) -> Option<String> {
        names.iter().find_map(|n| self.0.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.clone()))
            .filter(|v| !v.trim().is_empty())
    }

    /// The one value there is, when there's only one.
    pub(crate) fn only(&self) -> Option<String> {
        (self.0.len() == 1).then(|| self.0[0].1.clone()).filter(|v| !v.trim().is_empty())
    }
}

/// Fences long enough for `body` (a body holding ``` needs ````).
fn fence_for(body: &str) -> &'static str {
    if body.contains("```") { "````" } else { "```" }
}

/// ` password: "…"`, as the head of a block has it (nothing, when none was given).
fn password(p: &Params) -> String {
    let Some(w) = p.get(&["password", "passwd", "passphrase"]).map(|w| w.trim().to_string()).filter(|w| !w.contains(['\n', '\r'])) else { return String::new() };
    match ['"', '\'', '`'].into_iter().find(|q| !w.contains(*q)) {
        Some(q) => format!(" password: {q}{w}{q}"),
        None => format!(" password: {w}"),
    }
}

/// A list written as JSON, as its lines (criteria, plan steps, questions).
fn as_lines(tag: &str, body: &str, list: bool) -> String {
    let dash = |s: &str| if matches!(tag, "criteria" | "plan" | "team" | "ask") && !s.trim_start().starts_with(['-', '*']) { format!("- {}", s.trim()) } else { s.to_string() };
    let one = |v: &Value| match v {
        // {"content": "write the tests", "status": "pending"}, {"criterion": …, "verify": …}
        Value::Object(_) => {
            let q = crate::foreign::params_of(v);
            let what = q.get(&["content", "criterion", "step", "question", "title", "label", "text", "task", "description", "name"])?;
            Some(match q.get(&["verify", "check", "command", "test"]).filter(|_| tag == "criteria") {
                Some(c) => format!("- {} :: verify: {}", what.trim(), c.trim()),
                None => dash(&what),
            })
        }
        v => Some(dash(&text_of(v))),
    };
    if let Some((Value::Array(a), _)) = crate::foreign::json_at(body, true) {
        return a.iter().filter_map(one).collect::<Vec<_>>().join("\n");
    }
    // (objects that were a list before: one on each line)
    let objects: Option<Vec<Value>> = body.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str::<Value>(l).ok().filter(Value::is_object)).collect();
    match objects.filter(|o| !o.is_empty()) {
        Some(o) if tag != "mcp" => o.iter().filter_map(one).collect::<Vec<_>>().join("\n"),
        _ if list => body.lines().map(|l| if l.trim().is_empty() { String::new() } else { dash(l) }).collect::<Vec<_>>().join("\n"),
        _ => body.to_string(),
    }
}

/// The block a call means, or None when it can't be made into one.
pub(crate) fn block(tag: &str, p: &Params) -> Option<String> {
    let one = |arg: &str| format!("```{tag} {}```", arg.trim());
    let with_body = |arg: &str, body: &str| {
        let f = fence_for(body);
        let arg = arg.trim();
        format!("{f}{tag}{}{}\n{}\n{f}", if arg.is_empty() { "" } else { " " }, arg, body.trim_end_matches('\n'))
    };
    match tag {
        "bash" | "sh" | "pc" | "test" => {
            let cmd = p.get(&["command", "cmd", "script", "code", "commands", "bash", "shell", "input", "args", "arguments"])
                .or_else(|| p.only())?;
            // `for c1,c3`: the criteria a check proves (as a test block names them)
            let ids: Vec<String> = if tag == "test" {
                p.get(&["criteria", "for", "proves", "criterion"]).map(|c| c.split(|ch: char| !ch.is_ascii_alphanumeric())
                    .filter(|x| !x.is_empty()).map(|x| if x.starts_with(['c', 'C']) { x.to_lowercase() } else { format!("c{x}") })
                    .collect()).unwrap_or_default()
            } else { Vec::new() };
            let link = if ids.is_empty() { String::new() } else { format!("for {}", ids.join(",")) };
            Some(if cmd.contains('\n') || tag != "test" { with_body(&link, &cmd) }
                 else if link.is_empty() { one(&cmd) } else { one(&format!("{cmd} {link}")) })
        }
        "read" => {
            let path = p.get(&["path", "file", "file_path", "filepath", "filename", "target", "dir", "directory", "target_file"])
                .or_else(|| p.only()).unwrap_or_else(|| ".".into());
            let start = p.get(&["start_line", "start", "offset", "from", "line"]);
            let end = p.get(&["end_line", "end", "to"]).or_else(|| {
                // offset + limit
                let (s, l) = (start.as_ref()?.trim().parse::<u64>().ok()?, p.get(&["limit", "lines"])?.trim().parse::<u64>().ok()?);
                Some((s + l).to_string())
            });
            let shut = password(p);
            Some(match (start, end) {
                (Some(s), Some(e)) => one(&format!("{}:{}-{}{shut}", path.trim(), s.trim(), e.trim())),
                (Some(s), None) => one(&format!("{}:{}{shut}", path.trim(), s.trim())),
                _ => one(&format!("{path}{shut}")),
            })
        }
        "write" | "append" => {
            let path = p.get(&["path", "file", "file_path", "filepath", "filename", "target_file"])?;
            if let Some(from) = p.get(&["from", "from_file", "source"]).filter(|f| tag == "write" && !f.trim().is_empty()) {
                return Some(one(&format!("{} from {}{}", path.trim(), from.trim(), password(p))));
            }
            // no content given: not an empty file by accident (the agent hears the call didn't run)
            let content = p.get(&["content", "contents", "text", "body", "data", "file_content", "code", "file_text"])?;
            let f = fence_for(&content);
            Some(format!("{f}{tag} {}{}\n{}{}{f}", path.trim(), password(p), content, if content.ends_with('\n') { "" } else { "\n" }))
        }
        "edit" => {
            let path = p.get(&["path", "file", "file_path", "filepath", "filename", "target_file"])?;
            let pair = |o: &str, n: &str| format!("<<<<<<< SEARCH\n{}\n=======\n{}\n>>>>>>> REPLACE", o.trim_end_matches('\n'), n.trim_end_matches('\n'));
            // SEARCH/REPLACE already (`------- SEARCH`, `+++++++ REPLACE` too), or a list of changes
            let many = p.get(&["diff", "edits", "changes", "blocks", "content", "body", "replacements"]).and_then(|d| {
                if d.contains("SEARCH") && d.contains("REPLACE") {
                    return Some(d.trim_matches('\n').lines().map(|l| {
                        let w = l.trim_matches(|c| "<>-+ ".contains(c));
                        match w {
                            "SEARCH" if l.starts_with(['<', '-']) => "<<<<<<< SEARCH",
                            "REPLACE" if l.starts_with(['>', '+']) => ">>>>>>> REPLACE",
                            _ => l,
                        }
                    }).collect::<Vec<_>>().join("\n"));
                }
                let all: Option<Vec<String>> = d.lines().filter(|l| !l.trim().is_empty()).map(|l| {
                    let q = crate::foreign::params_of(&serde_json::from_str::<Value>(l).ok()?);
                    Some(pair(&q.get(&["old_string", "old_str", "old", "search", "old_text", "oldText"])?, &q.get(&["new_string", "new_str", "new", "replace", "new_text", "newText"]).unwrap_or_default()))
                }).collect();
                all.filter(|a| !a.is_empty()).map(|a| a.join("\n"))
            });
            if let Some(body) = many {
                let f = fence_for(&body);
                return Some(format!("{f}edit {}{}\n{body}\n{f}", path.trim(), password(p)));
            }
            let old = p.get(&["old_string", "old_str", "old", "search", "find", "old_text", "original"])?;
            let new = p.get(&["new_string", "new_str", "new", "replace", "replacement", "new_text", "updated"]).unwrap_or_default();
            let body = pair(&old, &new);
            let f = fence_for(&body);
            Some(format!("{f}edit {}{}\n{body}\n{f}", path.trim(), password(p)))
        }
        "grep" => {
            let pat = p.get(&["pattern", "regex", "query", "search", "text"]).or_else(|| p.only())?;
            let path = p.get(&["path", "dir", "directory", "file", "include"]).unwrap_or_default();
            Some(one(&format!("{} {}", pat.trim(), path.trim())))
        }
        "glob" => p.get(&["pattern", "glob", "query", "path"]).or_else(|| p.only()).map(|g| one(&g)),
        "search" => p.get(&["query", "q", "search", "text", "term"]).or_else(|| p.only()).map(|q| one(&q)),
        "fetch" => {
            let url = p.get(&["url", "link", "href", "uri", "address"]).or_else(|| p.only())?;
            let part = p.get(&["part", "page"]).unwrap_or_default();
            Some(one(&format!("{} {}", url.trim(), part.trim())))
        }
        "submit" | "done" => {
            let text = p.get(&["report", "summary", "message", "text", "content", "result", "body"]).or_else(|| p.only())?;
            Some(with_body("", &text))
        }
        _ => {
            // the lead's tools and the rest: an argument line and a body
            let arg = p.get(&["arg", "args", "argument", "target", "device", "id", "task", "name", "query", "path", "url", "who"])
                .unwrap_or_default();
            let body = p.get(&["content", "body", "text", "lines", "criteria", "plan", "items", "steps", "message", "todos", "tasks", "prompt",
                               "details", "brief", "summary", "question", "questions", "actions", "commands", "command", "description", "options"]).unwrap_or_default();
            // bg: {"action": "start", "name": "web", "command": "npm start"}
            let arg = match p.get(&["action"]).filter(|a| tag == "bg" && !arg.trim().starts_with(a.trim())) { Some(a) => format!("{} {arg}", a.trim()), None => arg };
            let list = ["criteria", "plan", "items", "steps", "questions", "todos", "tasks", "options"].iter().any(|k| p.get(&[k]).is_some_and(|v| v == body));
            let body = as_lines(tag, &body, list);
            let body = match p.get(&["options"]).filter(|_| tag == "ask" && !list) { Some(o) => format!("{}\n{}", body.trim_end(), as_lines(tag, &o, true)), None => body };
            if arg.trim().is_empty() && body.trim().is_empty() {
                if matches!(tag, "map" | "devices" | "check" | "screen" | "try" | "mail" | "calendar") {
                    return Some(format!("```{tag}```")); // those that need nothing
                }
                return p.only().map(|v| with_body("", &v));
            }
            Some(if body.trim().is_empty() { one(&arg) } else { with_body(&arg, &body) })
        }
    }
}

/// A function call the API returned (its name, its arguments as JSON
/// text) as the block it means, when `tags` has the tool and the arguments
/// are enough to run it.
pub fn call_block(name: &str, args: &str, tags: &[&str]) -> Option<String> {
    // not JSON (a truncated call, or a bare string): the one value it gives
    let v = match crate::foreign::json_at(args, false) {
        Some((v, _)) => v,
        None if args.trim().is_empty() => Value::Null,
        None => Value::String(args.to_string()),
    };
    crate::foreign::make(name, &crate::foreign::params_of(&v), tags)
}

/// A JSON string value read up to where the text stops: (the value so far,
/// whether it was closed).
fn json_str_until(s: &str) -> (String, bool) {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => return (out, true),
            '\\' => match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some('u') => {
                    let hex: String = it.by_ref().take(4).collect();
                    if hex.len() < 4 {
                        break; // cut inside the escape
                    }
                    let Ok(n) = u32::from_str_radix(&hex, 16) else { break };
                    if (0xD800..0xDC00).contains(&n) {
                        // a surrogate pair: the low half follows as \uXXXX
                        let rest: String = it.by_ref().take(6).collect();
                        let low = rest.strip_prefix("\\u").and_then(|h| u32::from_str_radix(h, 16).ok());
                        match low {
                            Some(l) => out.extend(char::from_u32(0x10000 + ((n - 0xD800) << 10) + (l - 0xDC00))),
                            None => break,
                        }
                    } else {
                        out.extend(char::from_u32(n));
                    }
                }
                Some(o) => out.push(o),
                None => break,
            },
            c => out.push(c),
        }
    }
    (out, false)
}

/// The string value of `key` in JSON that may be cut short.
fn partial_field(args: &str, keys: &[&str]) -> Option<(String, bool)> {
    keys.iter().find_map(|k| {
        let rx = re(&format!(r#""{}"\s*:\s*""#, regex::escape(k)));
        rx.find(args).map(|m| json_str_until(&args[m.end()..]))
    })
}

/// The command itself, where it came with its wrapping: `{"command": "ls -la"}` as the text of a block, or with the fences of
/// other blocks in the middle of it. -> (the command, what stood in it that is no part of it)
pub fn bare_command(cmd: &str) -> (String, Vec<String>) {
    let t = cmd.trim();
    let mut out = cmd.to_string();
    if t.starts_with('{') && re(r#"^\{\s*"(?:command|cmd|script)"\s*:\s*""#).is_match(t) {
        let whole = serde_json::from_str::<serde_json::Value>(t).ok().and_then(|v| ["command", "cmd", "script"].iter().find_map(|k| v[*k].as_str().map(String::from)));
        if let Some(c) = whole.or_else(|| partial_field(t, &["command", "cmd", "script"]).map(|p| p.0)).filter(|c| !c.trim().is_empty()) {
            out = c;
        }
    }
    if !out.contains("```") {
        return (out, Vec::new());
    }
    // (in a file that is written there it is text)
    let opens = re(r#"<<-?\s*(?:'([^']+)'|"([^"]+)"|\\?([A-Za-z_]\w*))"#);
    let (mut here, mut kept, mut left): (Option<String>, Vec<&str>, Vec<String>) = (None, Vec::new(), Vec::new());
    for l in out.lines() {
        match &here {
            Some(end) => { if l.trim() == end { here = None } }
            None if l.trim_start().starts_with("```") => { left.push(l.trim().to_string()); continue }
            None => here = opens.captures(l).and_then(|c| c.get(1).or(c.get(2)).or(c.get(3)).map(|m| m.as_str().to_string())),
        }
        kept.push(l);
    }
    if left.is_empty() { return (out, left) }
    let kept = kept.join("\n");
    left.retain(|l| l.trim_matches('`').split_whitespace().count() > 1);
    (kept, left)
}

/// A call the length limit cut off (its arguments end mid-way), as the
/// block it was becoming, left open so the model can continue it as text:
/// a big file's write keeps every character that arrived. None: nothing
/// usable arrived (or the tool takes no long body).
pub fn partial_block(name: &str, args: &str, tags: &[&str]) -> Option<String> {
    let tag = tag_for(name, tags)?;
    let (key, keys): (&str, &[&str]) = match tag.as_str() {
        "write" | "append" => ("path", &["content", "contents", "text", "body", "file_content", "code"]),
        "bash" | "sh" | "pc" => ("", &["command", "cmd", "script"]),
        _ => return None,
    };
    let path = if key.is_empty() { String::new() } else {
        let (p, closed) = partial_field(args, &["path", "file_path", "file", "filename"])?;
        if !closed || p.trim().is_empty() {
            return None; // not even the file's name arrived
        }
        p
    };
    let (body, _) = partial_field(args, keys).unwrap_or_default();
    let f = fence_for(&body);
    Some(format!("{f}{tag}{}{}\n{body}", if path.is_empty() { "" } else { " " }, path.trim()))
}

/// The tool meant by a name there is none of, by what it is called elsewhere or how it is spelled.
pub fn meant(name: &str, tags: &[&str]) -> Option<String> {
    let n = name.trim().to_ascii_lowercase();
    tag_for(&n, tags).or_else(|| {
        let near = |t: &&&str| t.len() > 3 && n.len() > 3 && (n.starts_with(**t) || t.starts_with(n.as_str()) || one_off(&n, t));
        tags.iter().find(near).map(|t| t.to_string())
    })
}

/// One letter more, less or different, or two that changed places.
fn one_off(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    ra.len() <= 1 && rb.len() <= 1 || ra.len() == 2 && rb.len() == 2 && ra[0] == rb[1] && ra[1] == rb[0]
}

/// Rewrite every native call `tags` has a tool for as its fenced block;
/// returns the new text and how many calls were rewritten.
pub fn normalize_calls(text: &str, tags: &[&str]) -> (String, usize) {
    let (out, n) = crate::foreign::made_ours(text, tags);
    let (out, m) = tag_calls(&out, tags);
    let (out, k) = crate::blocks::rename_calls(&split_glued_openers(&out, tags), tags, |name| tag_for(name, tags));
    let there = |p: &str| std::env::var_os("PATH").is_some_and(|d| std::env::split_paths(&d).any(|d| d.join(p).is_file()));
    let (out, t) = crate::foreign::tools_as_commands(&out, tags, &there);
    (out, n + m + k + t)
}

fn tag_open_rx() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| re(r"<([A-Za-z_][\w\-]*)((?:\s[^<>]*?)?)\s*(/?)>"))
}

fn attr_rx() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| re(r#"([A-Za-z_][\w\-]*)\s*=\s*(?:"([^"]*)"|'([^']*)')"#))
}

/// A body as a block holds it: blank edges off, one fence around it removed.
fn unwrap_body(body: &str) -> String {
    let b = body.trim_matches('\n').trim_end();
    let lines: Vec<&str> = b.lines().collect();
    if lines.len() >= 2 && lines[0].trim_start().starts_with("```") && lines[lines.len() - 1].trim() == "```" {
        return lines[1..lines.len() - 1].join("\n");
    }
    b.to_string()
}

/// What the parts of a call are named, where each is a tag of its own.
const PARTS: &[&str] = &["path", "file", "file_path", "file_text", "filename", "command", "cmd", "content", "diff", "query", "pattern", "regex", "url", "requires_approval", "start_line", "end_line",
    "old_string", "new_string", "old_str", "new_str", "search", "replace", "result", "question", "options", "text", "recursive", "description", "timeout", "code", "file_pattern", "args",
    "action", "explanation", "cwd", "follow_up", "line_count", "name", "arg", "body", "device", "task", "summary", "steps", "items", "criteria", "questions", "part"];

/// `<read INTERFACES.md>`, `<read path="a.js"/>`, `<bash>npm test</bash>`,
/// `<write path="a.js">…</write>`: a tag named for a tool the agent has,
/// written outside code, made into its block. Text inside code (a file being
/// written, `<search>` in an example) is never touched.
fn tag_calls(text: &str, tags: &[&str]) -> (String, usize) {
    if !text.contains('<') {
        return (text.to_string(), 0);
    }
    let code = code_ranges(text);
    let in_code = |i: usize| crate::foreign::inside(&code, i);
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut n = 0;
    let mut from = 0;
    while let Some(c) = tag_open_rx().captures_at(text, from) {
        let whole = c.get(0).unwrap();
        from = whole.end();
        if whole.start() < last || in_code(whole.start()) {
            continue;
        }
        let name = &c[1];
        let Some(tag) = tag_for(name, tags) else { continue };
        let attrs = c[2].trim();
        let self_closed = &c[3] == "/";
        // its body, up to the closing tag (when there is one)
        let close = format!("</{name}>");
        let (body, end) = if self_closed {
            (String::new(), whole.end())
        } else {
            match text[whole.end()..].find(&close) {
                Some(i) => (unwrap_body(&text[whole.end()..whole.end() + i]), whole.end() + i + close.len()),
                None => (String::new(), whole.end()),
            }
        };
        let mut params: Vec<(String, String)> = attr_rx().captures_iter(attrs)
            .map(|a| (a[1].to_string(), a.get(2).or(a.get(3)).map_or("", |m| m.as_str()).to_string())).collect();
        // <read_file><path>a.py</path></read_file>, as coding tools have them
        let parts = if attrs.is_empty() { crate::foreign::children(&body).filter(|p| p.iter().all(|(k, _)| PARTS.contains(&k.as_str()))) } else { None };
        let body = if let Some(p) = parts { params.extend(p); String::new() } else { body };
        let bare = if params.is_empty() { attrs.to_string() } else { String::new() };
        if bare.is_empty() && params.is_empty() && body.trim().is_empty() && !matches!(tag.as_str(), "map" | "devices" | "check" | "screen" | "try" | "mail" | "calendar") {
            continue; // `<read>` alone says nothing to run
        }
        let b = if params.is_empty() {
            // `<tag arg>body</tag>`: the argument line and the body, as a block has them
            let (arg, body) = if bare.is_empty() && !body.contains('\n')
                && !matches!(tag.as_str(), "bash" | "sh" | "pc" | "write" | "append" | "edit" | "patch" | "submit" | "done" | "team" | "on" | "screen" | "try" | "plan" | "calendar") {
                (body.trim().to_string(), String::new())
            } else {
                (bare, body)
            };
            let f = fence_for(&body);
            Some(if body.trim().is_empty() && !matches!(tag.as_str(), "bash" | "sh" | "pc") {
                format!("```{tag} {}```", arg.trim())
            } else if body.trim().is_empty() {
                format!("```{tag}\n{}\n```", arg.trim())
            } else {
                format!("{f}{tag}{}{}\n{}\n{f}", if arg.trim().is_empty() { "" } else { " " }, arg.trim(), body)
            })
        } else {
            if !body.trim().is_empty() {
                let key = match tag.as_str() {
                    "bash" | "sh" | "pc" | "test" => "command",
                    "write" => "content",
                    "submit" | "done" => "report",
                    "grep" => "pattern",
                    "search" => "query",
                    _ => "body",
                };
                params.push((key.into(), body.clone()));
            }
            block(&tag, &Params(params))
        };
        let Some(b) = b else { continue };
        out.push_str(&text[last..whole.start()]);
        out.push_str(&format!("\n{b}\n"));
        last = end;
        from = end;
        n += 1;
    }
    out.push_str(&text[last..]);
    (out, n)
}

/// "Here they are: ```criteria" → the text, then the opener on its own line.
/// Only an opener that starts a block (nothing closes it on that line).
fn split_glued_openers(text: &str, tags: &[&str]) -> String {
    if !text.contains("```") {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let t = line.trim_start();
        if t.starts_with("```") {
            out.push_str(line);
            continue;
        }
        let split = line.match_indices("```").find_map(|(at, _)| {
            let rest = &line[at..].trim_start_matches('`');
            let tag_end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(rest.len());
            let tag = &rest[..tag_end];
            let known = tags.contains(&tag) || matches!(tag, "write" | "append" | "edit" | "patch");
            // an opener: a known tag, and no closing fence after it on this line
            (known && !tag.is_empty() && !rest[tag_end..].contains("```")).then_some(at)
        });
        match split {
            Some(at) => {
                out.push_str(line[..at].trim_end());
                out.push('\n');
                out.push_str(&line[at..]);
            }
            None => out.push_str(line),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{file_blocks, tool_blocks};

    const LEAD: &[&str] = &["read", "grep", "glob", "bash", "test", "search", "fetch", "criteria", "plan", "assign",
        "review", "done", "team", "cancel"];
    const WORKER: &[&str] = &["read", "grep", "glob", "bash", "test", "search", "fetch", "submit", "team"];

    #[test]
    fn a_command_is_taken_out_of_its_wrapping() {
        assert_eq!(bare_command(r#"{"command": "cat > a.py <<'X'\nprint(\"hi\")\nX\npython3 a.py"}"#).0, "cat > a.py <<'X'\nprint(\"hi\")\nX\npython3 a.py");
        assert_eq!(bare_command("{\"command\": \"echo one\necho two\"}").0, "echo one\necho two", "a real line break in it is no JSON, and meant all the same");
        let (c, left) = bare_command("python3 a.py\n```\n```bash\npython3 b.py\n```look x.png```");
        assert_eq!((c.as_str(), left), ("python3 a.py\npython3 b.py", vec!["```look x.png```".to_string()]));
        for plain in ["ls -la", "cat > README.md <<'EOF'\n```bash\nls\n```\nEOF\nls", "echo '{\"command\": 1}'", "{ echo a; echo b; }"] {
            assert_eq!(bare_command(plain), (plain.to_string(), vec![]), "{plain}");
        }
    }

    #[test]
    fn tags_named_for_tools_run_and_code_is_never_touched() {
        // as DeepSeek-V4-Flash wrote it in a real job
        let t = "Let me look at key files. <read INTERFACES.md> <read tests/oracle-modules.test.js>";
        let (out, n) = normalize_calls(t, WORKER);
        assert_eq!(n, 2, "{out}");
        let b = tool_blocks(&out, WORKER);
        assert_eq!(b.iter().map(|b| (b.tag.as_str(), b.arg.as_str())).collect::<Vec<_>>(),
                   vec![("read", "INTERFACES.md"), ("read", "tests/oracle-modules.test.js")]);
        assert_eq!(crate::prose(&out, WORKER).trim(), "Let me look at key files.");
        // a password goes to the file's name, whole
        let (out, _) = normalize_calls("<read path=\"pay.xlsx\" password=\"sommer 26\"/>\n<write path=\"b.docx\" password=\"it's\">\nHi\n</write>", WORKER);
        assert_eq!(crate::with_password(&tool_blocks(&out, WORKER)[0].arg), Some(("pay.xlsx", "sommer 26")), "{out}");
        assert_eq!(crate::with_password(&crate::file_blocks(&out)[0].path), Some(("b.docx", "it's")), "{out}");
        // the other shapes of it
        let t = "<bash>npm test -- --run</bash>\n<read path=\"js/game.js\" start_line=\"10\" end_line=\"40\"/>\n\
                 <write path=\"js/a.js\">\nexport const a = 1;\n</write>\n<grep>createGame js/</grep>\n\
                 <team @ds-2>engine.js exports create(seed)</team>\n<submit>\nDone: tests pass.\n</submit>";
        let (out, n) = normalize_calls(t, WORKER);
        assert_eq!(n, 6, "{out}");
        let b = tool_blocks(&out, WORKER);
        assert_eq!((b[0].tag.as_str(), b[0].body.as_str()), ("bash", "npm test -- --run"));
        assert_eq!((b[1].tag.as_str(), b[1].arg.as_str()), ("read", "js/game.js:10-40"));
        assert_eq!((b[2].tag.as_str(), b[2].arg.as_str()), ("grep", "createGame js/"));
        assert_eq!((b[3].tag.as_str(), b[3].arg.as_str(), b[3].body.as_str()), ("team", "@ds-2", "engine.js exports create(seed)"));
        assert_eq!((b[4].tag.as_str(), b[4].body.as_str()), ("submit", "Done: tests pass."));
        let f = file_blocks(&out);
        assert_eq!((f[0].path.as_str(), f[0].body.as_str()), ("js/a.js", "export const a = 1;\n"));
        // a file's own markup, an example in backticks, and HTML that names no tool stay as they are
        let html = "```write index.html\n<search><map name=\"m\"></map></search>\n<read me>\n```\nUse `<read x>` then <div>ok</div>.";
        assert_eq!(normalize_calls(html, LEAD), (html.to_string(), 0));
        let (out, n) = normalize_calls("<read>", WORKER);
        assert_eq!((out.as_str(), n), ("<read>", 0), "a bare tag says nothing to run");
    }

    #[test]
    fn a_call_cut_off_mid_file_keeps_what_arrived_as_an_open_block() {
        let args = r#"{"path": "js/big.js", "content": "const a = \"x\";\nfunction f() {\n  return '\u00e9\ud83d\ude00';\n  // and so o"#;
        let b = partial_block("write", args, WORKER).unwrap();
        assert_eq!(b, "```write js/big.js\nconst a = \"x\";\nfunction f() {\n  return 'é😀';\n  // and so o");
        // cut inside an escape: up to the escape
        assert!(partial_block("write", r#"{"path": "a", "content": "ab\u00"#, WORKER).unwrap().ends_with("\nab"));
        // the name not complete yet: nothing to continue
        assert!(partial_block("write", r#"{"path": "js/bi"#, WORKER).is_none());
        // a body holding a fence gets a longer one
        assert!(partial_block("write", r#"{"path": "R.md", "content": "```sh\nls"#, WORKER).unwrap().starts_with("````write R.md\n"));
        assert_eq!(partial_block("bash", r#"{"command": "for i in 1 2; do ech"#, WORKER).unwrap(), "```bash\nfor i in 1 2; do ech");
        assert!(partial_block("read", r#"{"path": "a"#, WORKER).is_none());
    }

    #[test]
    fn deepseek_dsml_runs_as_blocks() {
        // as a DeepSeek worker wrote it (full-width bars, and the ASCII spelling)
        let t = "Checking the layout.\n<｜DSML｜function_calls>\n<｜DSML｜invoke name=\"bash\">\n\
                 <｜DSML｜parameter name=\"command\" string=\"true\">ls -la js/ tests/ 2>&1; echo \"---\"; wc -l js/engine.js</｜DSML｜parameter>\n\
                 </｜DSML｜invoke>\n<｜DSML｜invoke name=\"read_file\">\n<｜DSML｜parameter name=\"path\" string=\"true\">js/game.js</｜DSML｜parameter>\n\
                 <｜DSML｜parameter name=\"start_line\" string=\"false\">10</｜DSML｜parameter>\n<｜DSML｜parameter name=\"end_line\" string=\"false\">40</｜DSML｜parameter>\n\
                 </｜DSML｜invoke>\n</｜DSML｜function_calls>";
        let (out, n) = normalize_calls(t, WORKER);
        assert_eq!(n, 2, "{out}");
        let b = tool_blocks(&out, WORKER);
        assert_eq!((b[0].tag.as_str(), b[0].body.as_str()), ("bash", "ls -la js/ tests/ 2>&1; echo \"---\"; wc -l js/engine.js"));
        assert_eq!((b[1].tag.as_str(), b[1].arg.as_str()), ("read", "js/game.js:10-40"));
        assert!(!out.contains("DSML"), "{out}");
        let ascii = "< |DSML| invoke name=\"bash\"> < |DSML| parameter name=\"command\" string=\"true\">node --test</ |DSML| parameter> </ |DSML| invoke>";
        let (out, n) = normalize_calls(ascii, WORKER);
        assert_eq!((n, tool_blocks(&out, WORKER)[0].body.as_str()), (1, "node --test"), "{out}");
    }

    #[test]
    fn v41_calls_run_in_its_own_spelling() {
        // DeepSeek's reference encoder for V4.1 writes the tags with a space, and calls the wrapper `calls`
        for wrap in ["calls", "tool_calls"] {
            let t = format!("Checking.\n\n<｜DSML｜ {wrap}>\n<｜DSML｜ invoke name=\"bash\">\n\
                 <｜DSML｜ parameter name=\"command\" string=\"true\">pytest -q\necho \"杭州\"</｜DSML｜ parameter>\n\
                 </｜DSML｜ invoke>\n<｜DSML｜ invoke name=\"read\">\n<｜DSML｜ parameter name=\"path\" string=\"true\">src/a.py</｜DSML｜ parameter>\n\
                 </｜DSML｜ invoke>\n<｜DSML｜ invoke name=\"write\">\n<｜DSML｜ parameter name=\"path\" string=\"true\">b.md</｜DSML｜ parameter>\n\
                 <｜DSML｜ parameter name=\"content\" string=\"true\"># B\n```sh\nls\n```\n</｜DSML｜ parameter>\n</｜DSML｜ invoke>\n</｜DSML｜ {wrap}><｜end▁of▁sentence｜>");
            let (out, n) = normalize_calls(&t, WORKER);
            assert_eq!(n, 3, "{out}");
            let b = tool_blocks(&out, WORKER);
            assert_eq!((b[0].tag.as_str(), b[0].body.as_str()), ("bash", "pytest -q\necho \"杭州\""), "{out}");
            assert_eq!((b[1].tag.as_str(), b[1].arg.as_str()), ("read", "src/a.py"), "{out}");
            assert_eq!((file_blocks(&out)[0].path.as_str(), file_blocks(&out)[0].body.as_str()), ("b.md", "# B\n```sh\nls\n```\n"), "{out}");
            let said = crate::prose(&out, WORKER);
            assert_eq!(said.trim(), "Checking.", "nothing of the format is left to be read: {said:?}");
        }
    }

    #[test]
    fn other_native_formats_run_too() {
        let anth = "<function_calls>\n<invoke name=\"write_file\">\n<parameter name=\"path\">src/a.js</parameter>\n\
                    <parameter name=\"content\">const x = 1;\n```js\nexample\n```\n</parameter>\n</invoke>\n</function_calls>";
        let (out, n) = normalize_calls(anth, WORKER);
        assert_eq!(n, 1);
        let f = file_blocks(&out);
        assert_eq!((f[0].path.as_str(), f[0].body.as_str()), ("src/a.js", "const x = 1;\n```js\nexample\n```\n"), "{out}");
        let json = "<tool_call>{\"name\": \"web_search\", \"arguments\": \"{\\\"query\\\": \\\"rathkeale news\\\"}\"}</tool_call>";
        let (out, _) = normalize_calls(json, WORKER);
        assert_eq!(tool_blocks(&out, WORKER)[0].arg, "rathkeale news", "{out}");
        let ds = "<｜tool▁calls▁begin｜><｜tool▁call▁begin｜>function<｜tool▁sep｜>str_replace\n```json\n\
                  {\"path\": \"a.py\", \"old_string\": \"x = 1\", \"new_string\": \"x = 2\"}\n```<｜tool▁call▁end｜><｜tool▁calls▁end｜>";
        let (out, n) = normalize_calls(ds, &["edit", "read"]);
        assert_eq!(n, 1, "{out}");
        let f = file_blocks(&out);
        assert_eq!(crate::edit_pairs(&f[0].body), vec![("x = 1".into(), "x = 2".into())]);
        // the lead's own: criteria as a list, and calls of the newer tools
        let crit = "<invoke name=\"criteria\"><parameter name=\"criteria\">[\"- tests pass :: verify: npm test\", \"- it builds :: verify: npm run build\"]</parameter></invoke>";
        let (out, _) = normalize_calls(crit, LEAD);
        let b = tool_blocks(&out, LEAD);
        assert_eq!(b[0].tag, "criteria");
        assert!(b[0].body.contains("verify: npm test") && b[0].body.contains("npm run build"), "{out}");
        let hands: &[&str] = &["pc", "on", "screen", "team"];
        let calls = "<invoke name=\"run_on_pc\"><parameter name=\"command\">systemctl --failed</parameter></invoke>\n\
            <invoke name=\"on\"><parameter name=\"device\">laptop</parameter><parameter name=\"command\">df -h</parameter></invoke>\n\
            <invoke name=\"take_screenshot\"></invoke>\n<invoke name=\"team\"><parameter name=\"questions\">[\"- a?\", \"- b?\"]</parameter></invoke>";
        let (out, n) = normalize_calls(calls, hands);
        let b = tool_blocks(&out, hands);
        assert_eq!(n, 4, "{out}");
        assert_eq!((b[0].tag.as_str(), b[0].body.as_str()), ("pc", "systemctl --failed"));
        assert_eq!((b[1].tag.as_str(), b[1].arg.as_str(), b[1].body.as_str()), ("on", "laptop", "df -h"));
        assert_eq!((b[2].tag.as_str(), b[3].body.as_str()), ("screen", "- a?\n- b?"));
    }

    #[test]
    fn what_maps_to_no_tool_is_left_alone() {
        let t = "<invoke name=\"launch_missiles\"><parameter name=\"target\">x</parameter></invoke>";
        assert_eq!(normalize_calls(t, WORKER), (t.to_string(), 0));
        // a worker has no `done`; finish means submit for it
        let (out, _) = normalize_calls("<invoke name=\"finish\"><parameter name=\"summary\">all green</parameter></invoke>", WORKER);
        assert_eq!(tool_blocks(&out, WORKER)[0].tag, "submit");
        // plain prose with code is untouched
        let prose = "Run it with:\n```bash\nnpm test\n```\nthen check.";
        assert_eq!(normalize_calls(prose, WORKER).0, prose);
    }

    #[test]
    fn a_block_opened_mid_line_gets_its_own_line() {
        let t = "The criteria didn't register. Re-issuing them: ```criteria\n- a :: verify: npm test\n```";
        let (out, _) = normalize_calls(t, LEAD);
        let b = tool_blocks(&out, LEAD);
        assert_eq!((b.len(), b[0].tag.as_str(), b[0].body.as_str()), (1, "criteria", "- a :: verify: npm test"), "{out}");
        // an inline one-liner and an unknown tag stay as they are
        let inline = "Use ```search rust``` to look it up, or ```python``` code.";
        assert_eq!(normalize_calls(inline, LEAD).0, inline);
    }
}
