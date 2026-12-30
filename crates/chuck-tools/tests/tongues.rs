//! Every way an AI writes a tool call has to run, whatever is in the call; and
//! nothing that is there to be read may.
//!
//! What isn't recognised ends up in the chat as an answer and nothing is done:
//! that happened with DeepSeek's `<｜｜DSML｜｜ calls>`, and with a block whose
//! tool stood on the line below its backticks.

use chuck_tools::{file_blocks, native_tool_markup, normalize_calls, prose, tool_blocks, without_thoughts, words_so_far};
use serde_json::{json, Map, Value};

const TAGS: &[&str] = &["read", "grep", "glob", "map", "find", "def", "refs", "rename", "bash", "sh", "pc", "test", "search", "fetch", "images", "videos", "mcp", "browse",
    "folder", "team", "devices", "on", "push", "pull", "check", "screen", "look", "bg", "plan", "skill", "draw", "secret", "think", "routine", "recall", "mail", "calendar",
    "hear", "say", "review", "undo", "remember", "forget", "remind", "daemon", "criteria", "done", "ask", "snag"];

type Call = (&'static str, Vec<(&'static str, String)>);

fn args(c: &Call) -> Value {
    Value::Object(c.1.iter().map(|(k, v)| (k.to_string(), Value::String(v.clone()))).collect::<Map<_, _>>())
}

fn dsml(open: &str, shut: &str, wrap: &str, calls: &[Call]) -> String {
    let mut s = format!("<{open}{wrap}>\n");
    for (n, a) in calls {
        s += &format!("<{open}invoke name=\"{n}\">\n");
        for (k, v) in a {
            s += &format!("<{open}parameter name=\"{k}\" string=\"true\">{v}</{shut}parameter>\n");
        }
        s += &format!("</{shut}invoke>\n");
    }
    s + &format!("</{shut}{wrap}>")
}

fn each(calls: &[Call], f: impl Fn(&Call) -> String) -> String {
    calls.iter().map(f).collect::<Vec<_>>().join("\n")
}

fn coder(c: &Call, ends: bool) -> String {
    let p: String = c.1.iter().map(|(k, v)| format!("<parameter={k}>\n{v}\n{}", if ends { "</parameter>\n" } else { "" })).collect();
    format!("<function={}>\n{p}</function>", c.0)
}

fn py(c: &Call) -> String {
    let a: Vec<String> = c.1.iter().map(|(k, v)| format!("{k}={}", Value::String(v.clone()))).collect();
    format!("{}({})", c.0, a.join(", "))
}

type Writer = (&'static str, fn(&[Call]) -> String);

/// How they write it. Each gets the same calls, and all of them have to come out the same.
const TONGUES: &[Writer] = &[
    ("DeepSeek DSML", |c| dsml("｜DSML｜", "｜DSML｜", "function_calls", c)),
    ("DeepSeek V4.1", |c| dsml("｜DSML｜ ", "｜DSML｜ ", "calls", c)),
    ("DeepSeek V4.1 with two bars, as it came on Kali", |c| dsml("｜｜DSML｜｜ ", "｜｜DSML｜｜ ", "calls", c)),
    ("two bars, spaced out", |c| dsml(" ｜ ｜DSML｜ ｜ ", " ｜ ｜DSML｜ ｜ ", "tool_calls", c)),
    ("three bars", |c| dsml("｜｜｜DSML｜｜｜", "｜｜｜DSML｜｜｜", "calls", c)),
    ("plain bars", |c| dsml("|DSML|", "|DSML|", "tool_calls", c)),
    ("two plain bars", |c| dsml("||DSML||", "||DSML||", "tool_calls", c)),
    ("no bars at all", |c| dsml("DSML ", "DSML ", "calls", c)),
    ("a bar on one side", |c| dsml("｜DSML ", "｜DSML ", "calls", c)),
    ("DSML without its wrapper", |c| each(c, |c| dsml("｜｜DSML｜｜ ", "｜｜DSML｜｜ ", "calls", std::slice::from_ref(c)).lines().skip(1).collect::<Vec<_>>().join("\n").rsplit_once("\n</").unwrap().0.to_string())),
    ("DSML whose list never ends", |c| dsml("｜DSML｜", "｜DSML｜", "calls", c).rsplit_once("\n</").unwrap().0.to_string()),
    ("DSML in a block of its own", |c| format!("````\n{}\n````", dsml("｜DSML｜", "｜DSML｜", "calls", c))),
    ("DeepSeek R1", |c| format!("<｜tool▁calls▁begin｜>{}<｜tool▁calls▁end｜>", each(c, |c| format!("<｜tool▁call▁begin｜>function<｜tool▁sep｜>{}\n```json\n{}\n```<｜tool▁call▁end｜>", c.0, args(c))))),
    ("DeepSeek V3.1", |c| format!("<｜tool▁calls▁begin｜>{}<｜tool▁calls▁end｜>", each(c, |c| format!("<｜tool▁call▁begin｜>{}<｜tool▁sep｜>{}<｜tool▁call▁end｜>", c.0, args(c))))),
    ("Claude", |c| dsml("", "", "function_calls", c)),
    ("Claude, with its prefix", |c| dsml("antml:", "antml:", "function_calls", c)),
    ("MiniMax", |c| format!("<minimax:tool_call>\n{}\n</minimax:tool_call>", each(c, |c| dsml("", "", "x", std::slice::from_ref(c)).replace("<x>\n", "").replace("\n</x>", "")))),
    ("Hermes and Qwen", |c| each(c, |c| format!("<tool_call>\n{}\n</tool_call>", json!({"name": c.0, "arguments": args(c)})))),
    ("Hermes, its arguments as a text", |c| each(c, |c| format!("<tool_call>{}</tool_call>", json!({"name": c.0, "arguments": args(c).to_string()})))),
    ("Hermes, laid out", |c| each(c, |c| format!("<tool_call>\n{}\n</tool_call>", serde_json::to_string_pretty(&json!({"name": c.0, "arguments": args(c)})).unwrap()))),
    ("Hermes, a bracket short", |c| each(c, |c| { let s = json!({"name": c.0, "arguments": args(c)}).to_string(); format!("<tool_call>\n{}\n</tool_call>", &s[..s.len() - 1]) })),
    ("OpenAI's shape", |c| each(c, |c| format!("<tool_call>{}</tool_call>", json!({"id": "call_1", "type": "function", "function": {"name": c.0, "arguments": args(c).to_string()}})))),
    ("a list in one tag", |c| format!("<tool_calls>{}</tool_calls>", Value::Array(c.iter().map(|c| json!({"name": c.0, "arguments": args(c)})).collect()))),
    ("Nemotron", |c| format!("<TOOLCALL>{}</TOOLCALL>", Value::Array(c.iter().map(|c| json!({"name": c.0, "arguments": args(c)})).collect()))),
    ("Phi", |c| format!("<|tool_call|>{}<|/tool_call|>", Value::Array(c.iter().map(|c| json!({"name": c.0, "arguments": args(c)})).collect()))),
    ("Granite", |c| format!("<|tool_call|>{}", Value::Array(c.iter().map(|c| json!({"name": c.0, "arguments": args(c)})).collect()))),
    ("Cohere", |c| format!("<|START_ACTION|>{}<|END_ACTION|>", Value::Array(c.iter().enumerate().map(|(i, c)| json!({"tool_call_id": i.to_string(), "tool_name": c.0, "parameters": args(c)})).collect()))),
    ("InternLM", |c| each(c, |c| format!("<|action_start|><|plugin|>\n{}<|action_end|>", json!({"name": c.0, "parameters": args(c)})))),
    ("Apertus", |c| format!("<|tools_prefix|>{}<|tools_suffix|>", Value::Array(c.iter().map(|c| json!({ c.0: args(c) })).collect()))),
    ("Qwen Coder", |c| each(c, |c| format!("<tool_call>\n{}\n</tool_call>", coder(c, true)))),
    ("Qwen Coder without its wrapper", |c| each(c, |c| coder(c, true))),
    ("Qwen Coder, its parts never ended", |c| each(c, |c| coder(c, false))),
    ("Seed", |c| each(c, |c| format!("<seed:tool_call>\n{}\n</seed:tool_call>", coder(c, true)))),
    ("Llama's function tag", |c| each(c, |c| format!("<function={}>{}</function>", c.0, args(c)))),
    ("GLM", |c| each(c, |c| format!("<tool_call>{}\n{}</tool_call>", c.0, c.1.iter().map(|(k, v)| format!("<arg_key>{k}</arg_key>\n<arg_value>{v}</arg_value>\n")).collect::<String>()))),
    ("LongCat", |c| each(c, |c| format!("<longcat_tool_call>{}\n{}</longcat_tool_call>", c.0, c.1.iter().map(|(k, v)| format!("<longcat_arg_key>{k}</longcat_arg_key>\n<longcat_arg_value>{v}</longcat_arg_value>\n")).collect::<String>()))),
    ("Kimi", |c| format!("<|tool_calls_section_begin|>{}<|tool_calls_section_end|>", c.iter().enumerate().map(|(i, c)| format!("<|tool_call_begin|>functions.{}:{i}<|tool_call_argument_begin|>{}<|tool_call_end|>", c.0, args(c))).collect::<String>())),
    ("Mistral", |c| format!("[TOOL_CALLS]{}", Value::Array(c.iter().map(|c| json!({"name": c.0, "arguments": args(c)})).collect()))),
    ("Mistral's newer one", |c| c.iter().map(|c| format!("[TOOL_CALLS]{}[ARGS]{}", c.0, args(c))).collect()),
    ("Mistral with ids", |c| c.iter().map(|c| format!("[TOOL_CALLS]{}[CALL_ID]a1B2c3D4e[ARGS]{}", c.0, args(c))).collect()),
    ("gpt-oss", |c| each(c, |c| format!("<|start|>assistant<|channel|>commentary to=functions.{} <|constrain|>json<|message|>{}<|call|>", c.0, args(c)))),
    ("gpt-oss, its marks eaten", |c| each(c, |c| format!("assistantcommentary to=functions.{} json{}", c.0, args(c)))),
    ("LFM", |c| format!("<|tool_call_start|>[{}]<|tool_call_end|>", c.iter().map(py).collect::<Vec<_>>().join(", "))),
    ("Olmo", |c| format!("<function_calls>{}</function_calls>", each(c, py))),
    ("Llama 4", |c| format!("[{}]", c.iter().map(py).collect::<Vec<_>>().join(", "))),
    ("Llama 3", |c| format!("<|python_tag|>{}", c.iter().map(|c| json!({"name": c.0, "parameters": args(c)}).to_string()).collect::<Vec<_>>().join("; "))),
    ("Llama 3, bare", |c| c.iter().map(|c| json!({"name": c.0, "parameters": args(c)}).to_string()).collect::<Vec<_>>().join("\n")),
    ("OpenAI's list, bare", |c| json!({"tool_calls": c.iter().map(|c| json!({"function": {"name": c.0, "arguments": args(c).to_string()}})).collect::<Vec<_>>()}).to_string()),
    ("JSON in a block", |c| each(c, |c| format!("````json\n{}\n````", json!({"tool": c.0, "args": args(c)})))),
    ("JSON in a block for tools", |c| each(c, |c| format!("````tool_call\n{}\n````", serde_json::to_string_pretty(&json!({"name": c.0, "input": args(c)})).unwrap()))),
    ("Gemma", |c| format!("````tool_code\n{}\n````", each(c, py))),
    ("Gemma, printed", |c| each(c, |c| format!("````tool_code\nprint({})\n````", py(c)))),
    ("functions.name({…})", |c| each(c, |c| format!("functions.{}({})", c.0, args(c)))),
    ("a tool tag", |c| each(c, |c| format!("<tool name=\"{}\">{}</tool>", c.0, args(c)))),
    ("tool_use with its parts", |c| each(c, |c| format!("<tool_use>\n<name>{}</name>\n<arguments>{}</arguments>\n</tool_use>", c.0, args(c)))),
    ("Cline", |c| each(c, |c| format!("<{0}>\n{1}</{0}>", c.0, c.1.iter().map(|(k, v)| format!("<{k}>{v}</{k}>\n")).collect::<String>()))),
];

fn calls() -> Vec<Vec<Call>> {
    let bash = |c: &str| ("bash", vec![("command", c.to_string())]);
    let write = |p: &str, c: &str| ("write", vec![("path", p.to_string()), ("content", c.to_string())]);
    vec![
        // the very ones of the picture
        vec![bash("ip -br link; echo ---; ip -br addr; echo ---; ip route; echo ---; nmcli -t device status 2>/dev/null; echo ---; rfkill list 2>/dev/null; echo ---; cat /etc/resolv.conf; echo ---; resolvectl status 2>/dev/null | head -20"),
             bash("ls -d ~/*atch* ~/*/Catch* ~/Projects/* 2>/dev/null | head -50; echo ---; grep -i \"catch\" ~/README.md 2>/dev/null | head; echo ---; cat /etc/os-release | head -5; echo ---; uname -a"),
             bash("tail -60 /var/log/apt/history.log 2>/dev/null; echo ===; ls -lt /var/log/apt/ 2>/dev/null | head; echo ===; uptime")],
        vec![bash("ls")],
        vec![bash("echo \"a 'quoted' \\\"word\\\"\" | sed 's/\\//|/g' && awk '{print $1, $NF}' f.txt; printf '%s\\n' \"${x:-y}\"")],
        vec![bash("cat > a.sh <<'EOF'\n#!/bin/sh\nif [ \"$1\" -lt 3 ]; then\n\techo '{\"a\": [1, 2, {\"b\": \"}\"}]}'\nfi\nEOF\nsh a.sh 2 | tee out.log")],
        vec![bash("python3 - <<'PY'\nimport re\nprint(re.findall(r'(\\w+)=\"([^\"]*)\"', open('x').read()))\nPY"), ("search", vec![("query", "ip route «metric» Größe 杭州 😀".to_string())])],
        vec![write("src/index.html", "<!doctype html>\n<html><body onload=\"go()\">\n  <p class='a'>1 &amp; 2 &lt; 3</p>\n</body></html>\n"), bash("ls -la src")],
        vec![write("README.md", "# B\n\n```sh\nmake\n```\n\nThen:\n\n```json\n{\"name\": \"bash\", \"arguments\": {\"command\": \"no\"}}\n```\nEnd.\n"), bash("wc -l README.md")],
        vec![write("list.json", "[\"a\", \"b\", 3]\n"), write("cfg.json", "{\n  \"name\": \"x\",\n  \"scripts\": {\"test\": \"node --test\"}\n}\n")],
        vec![("edit", vec![("path", "a.py".to_string()), ("old_string", "x = [1,\n     2]".to_string()), ("new_string", "x = {\"k\": \"[ARGS]\"}\n    # )".to_string())])],
        vec![("read", vec![("path", "/etc/fstab".to_string())]), ("grep", vec![("pattern", "a[bc]+\\(".to_string()), ("path", "src".to_string())]), ("fetch", vec![("url", "https://x.org/?a=1&b=2".to_string())])],
        vec![("pc", vec![("command", "sudo systemctl restart NetworkManager && ping -c 2 1.1.1.1".to_string())]), ("skill", vec![("name", "network".to_string())])],
    ]
}

/// What a reply does, in words that can be compared.
fn does(reply: &str) -> Vec<String> {
    let mut v: Vec<(usize, String)> = tool_blocks(reply, TAGS).iter().map(|b| (b.start, format!("{} | {}", b.tag, format!("{}\n{}", b.arg, b.body).trim()).trim_end().to_string())).collect();
    v.extend(file_blocks(reply).iter().map(|b| (b.start, format!("{} {} | {}", b.tag, b.path, b.body.trim_end()))));
    v.sort();
    v.into_iter().map(|(_, s)| s).collect()
}

fn wanted(c: &Call) -> String {
    let g = |k: &str| c.1.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str()).unwrap_or("");
    match c.0 {
        "write" => format!("write {} | {}", g("path"), g("content").trim_end()),
        "edit" => format!("edit {} | <<<<<<< SEARCH\n{}\n=======\n{}\n>>>>>>> REPLACE", g("path"), g("old_string"), g("new_string")),
        "grep" => format!("grep | {} {}", g("pattern"), g("path")),
        n => format!("{n} | {}", c.1[0].1.trim()),
    }
}

/// Each tongue looked at, several at once.
fn each_tongue(look: impl Fn(&str, fn(&[Call]) -> String) -> Vec<String> + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong: Vec<String> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..4).map(|_| s.spawn(|| {
            let mut wrong = Vec::new();
            while let Some((name, write)) = TONGUES.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                wrong.extend(look(name, *write));
            }
            wrong
        })).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} wrong, the first:\n{}", wrong.len(), wrong.iter().take(6).cloned().collect::<Vec<_>>().join("\n\n"));
}

#[test]
fn every_tongue_runs_whatever_is_in_it() {
    each_tongue(|name, write| {
        let mut wrong = Vec::new();
        for (i, c) in calls().iter().enumerate() {
            for (before, after) in [("", ""), ("I'll read the networking how-to and check the network first.\n\n", ""), ("Let me look.\n", "\n"), ("Checking.", "<｜end▁of▁sentence｜>")] {
                let text = format!("{before}{}{after}", write(c));
                if !before.is_empty() && before.ends_with('.') && text.contains(".{") {
                    continue; // (JSON straight after a word is no call)
                }
                let (out, n) = normalize_calls(&text, TAGS);
                let (want, got): (Vec<String>, Vec<String>) = (c.iter().map(wanted).collect(), does(&out));
                let said = prose(&out, TAGS);
                if got != want {
                    wrong.push(format!("== {name}, calls {i}, after {before:?} ({n} read)\n-- wrote: {text}\n-- want: {want:#?}\n-- got: {got:#?}"));
                } else if said.trim() != before.trim() {
                    wrong.push(format!("== {name}, calls {i}: left to be read: {said:?}\n-- of {out}"));
                } else if native_tool_markup(&out) {
                    wrong.push(format!("== {name}, calls {i}: marks left in {out}"));
                } else if normalize_calls(&out, TAGS).0 != out {
                    wrong.push(format!("== {name}, calls {i}: read twice, it changes: {out}\n-- to {}", normalize_calls(&out, TAGS).0));
                }
            }
        }
        wrong
    });
}

/// While it is written, letter by letter, none of it is ever shown.
#[test]
fn nothing_of_a_call_flashes_by_while_it_is_written() {
    each_tongue(|name, write| {
        let mut wrong = Vec::new();
        for c in calls().iter().skip(1).take(4) {
            let text = format!("Checking the network.\n\n{}", write(c));
            for (at, _) in text.char_indices() {
                let said = words_so_far(&text[..at], TAGS);
                if !"Checking the network.".starts_with(said.trim()) {
                    wrong.push(format!("{name} at {at}: shows {said:?}\n   of {:?}", &text[..at]));
                    break;
                }
            }
        }
        wrong
    });
}

/// Cut off anywhere, half a call is never run as if it were whole, and never taken for an answer.
#[test]
fn half_a_call_never_runs() {
    let rm = "rm -rf build && make all && ./install --prefix=/opt/x";
    let (old, new) = ("the old words", "the new ones, all of them");
    each_tongue(|name, write| {
        let mut wrong = Vec::new();
        for c in [vec![("bash", vec![("command", rm.to_string())])], vec![("write", vec![("path", "a.txt".to_string()), ("content", "one two three four five".to_string())])],
                  vec![("edit", vec![("path", "a.txt".to_string()), ("old_string", old.to_string()), ("new_string", new.to_string())])]] {
            let text = write(&c);
            for (at, _) in text.char_indices().skip(1) {
                for d in does(&normalize_calls(&text[..at], TAGS).0) {
                    if d != wanted(&c[0]) {
                        wrong.push(format!("{name} cut at {at}: {d:?}\n   of {:?}", &text[..at]));
                    }
                }
            }
        }
        wrong
    });
}

/// The names other systems give their tools, and the shapes of what they hand them.
#[test]
fn names_and_shapes_of_other_systems() {
    let one = |name: &str, args: Value| does(&normalize_calls(&format!("<tool_call>{}</tool_call>", json!({"name": name, "arguments": args})), TAGS).0).join(" && ");
    for (name, args, want) in [
        ("Bash", json!({"command": "ls -la", "description": "List files"}), "bash | ls -la"),
        ("functions.bash", json!({"cmd": "ls"}), "bash | ls"),
        ("shell", json!({"command": ["bash", "-lc", "ls -la | head"], "workdir": "/tmp"}), "bash | ls -la | head"),
        ("shell", json!({"command": ["grep", "-n", "a b", "x.txt"]}), "bash | grep -n 'a b' x.txt"),
        ("container.exec", json!({"cmd": ["ls", "-la"]}), "bash | ls -la"),
        ("bash", json!("ls -la"), "bash | ls -la"),
        ("run_terminal_cmd", json!({"command": "npm test", "is_background": false}), "bash | npm test"),
        ("Read", json!({"file_path": "/etc/hosts", "offset": 10, "limit": 5}), "read | /etc/hosts:10-15"),
        ("read_file", json!({"path": "a.rs"}), "read | a.rs"),
        ("Write", json!({"file_path": "a.txt", "content": "hi"}), "write a.txt | hi"),
        ("create_file", json!({"path": "a.json", "content": {"a": [1, 2]}}), "write a.json | {\n  \"a\": [\n    1,\n    2\n  ]\n}"),
        ("Edit", json!({"file_path": "a.txt", "old_string": "x", "new_string": "y", "replace_all": false}), "edit a.txt | <<<<<<< SEARCH\nx\n=======\ny\n>>>>>>> REPLACE"),
        ("MultiEdit", json!({"file_path": "a.txt", "edits": [{"old_string": "x", "new_string": "y"}, {"old_string": "a\nb", "new_string": ""}]}),
            "edit a.txt | <<<<<<< SEARCH\nx\n=======\ny\n>>>>>>> REPLACE\n<<<<<<< SEARCH\na\nb\n=======\n\n>>>>>>> REPLACE"),
        ("str_replace_based_edit_tool", json!({"command": "view", "path": "a.py", "view_range": [3, 9]}), "read | a.py:3-9"),
        ("str_replace_based_edit_tool", json!({"command": "create", "path": "a.py", "file_text": "x = 1\n"}), "write a.py | x = 1"),
        ("str_replace_editor", json!({"command": "str_replace", "path": "a.py", "old_str": "1", "new_str": "2"}), "edit a.py | <<<<<<< SEARCH\n1\n=======\n2\n>>>>>>> REPLACE"),
        ("python", json!({"code": "print(1)\n"}), "bash | python3 - <<'PY'\nprint(1)\nPY"),
        ("apply_patch", json!({"input": "*** Begin Patch\n*** Update File: a.py\n@@ def f():\n a = 1\n-b = 2\n+b = 3\n*** Add File: b.txt\n+one\n+two\n*** End Patch"}),
            "edit a.py | <<<<<<< SEARCH\na = 1\nb = 2\n=======\na = 1\nb = 3\n>>>>>>> REPLACE && write b.txt | one\ntwo"),
        ("WebSearch", json!({"query": "arch no internet after update"}), "search | arch no internet after update"),
        ("web_fetch", json!({"url": "https://x.org", "prompt": "what"}), "fetch | https://x.org"),
        ("TodoWrite", json!({"todos": [{"content": "look", "status": "pending", "activeForm": "Looking"}, {"content": "fix", "status": "pending"}]}), "plan | - look\n- fix"),
        ("criteria", json!({"criteria": [{"criterion": "tests pass", "verify": "npm test"}]}), "criteria | - tests pass :: verify: npm test"),
        ("AskUserQuestion", json!({"question": "Which one?", "options": ["left", "right"]}), "ask | Which one?\n- left\n- right"),
        ("bg", json!({"action": "start", "name": "web", "command": "npm start"}), "bg | start web\nnpm start"),
        ("on", json!({"device": "laptop", "command": "ip addr"}), "on | laptop\nip addr"),
        ("attempt_completion", json!({"result": "All of it works now."}), "done | All of it works now."),
        ("devices", json!({}), "devices |"),
        ("devices", Value::Null, "devices |"),
    ] {
        assert_eq!(one(name, args.clone()), want, "{name} {args}");
    }
    for (t, want) in [
        ("<execute_command>\n<command>ls -la</command>\n<requires_approval>false</requires_approval>\n</execute_command>", "bash | ls -la"),
        ("<read_file>\n<path>src/a.py</path>\n</read_file>", "read | src/a.py"),
        ("<write_to_file>\n<path>a.html</path>\n<content>\n<b>x</b>\n</content>\n<line_count>1</line_count>\n</write_to_file>", "write a.html | <b>x</b>"),
        ("<replace_in_file>\n<path>a.py</path>\n<diff>\n------- SEARCH\nx\n=======\ny\n+++++++ REPLACE\n</diff>\n</replace_in_file>", "edit a.py | <<<<<<< SEARCH\nx\n=======\ny\n>>>>>>> REPLACE"),
        ("<execute_bash>\nls -la\n</execute_bash>", "bash | ls -la"),
        ("Thought: I should look.\nAction: bash\nAction Input: {\"command\": \"ls\"}\nObservation: a.txt\nThought: done\nFinal Answer: a.txt", "bash | ls"),
        ("Action: bash\nAction Input: ls -la", "bash | ls -la"),
        ("<start_function_call>call:bash{command:<escape>ls -la<escape>}<end_function_call>", "bash | ls -la"),
        ("<tool_call>{'name': 'bash', 'arguments': {'command': 'echo \"hi\"', 'x': None}}</tool_call>", "bash | echo \"hi\""),
        ("<tool_call>{\"name\": \"bash\", \"arguments\": {\"command\": \"echo a\necho b\",}}</tool_call>", "bash | echo a\necho b"),
        ("<tool_call>{\"name\": \"bash\", \"arguments\": {\"command\": \"grep \"foo\" x\"}}</tool_call>", "bash | grep \"foo\" x"),
        ("<invoke name=\"bash\"><parameter name=\"command\">a &amp;&amp; b 2&gt;/dev/null</parameter></invoke>", "bash | a && b 2>/dev/null"),
        ("```Bash\nls\n```", "bash | ls"),
        ("``` bash\nls\n```", "bash | ls"),
        ("~~~bash\nls\n~~~", "bash | ls"),
        ("```tool:bash\nls\n```", "bash | ls"),
        ("```functions.bash\nls\n```", "bash | ls"),
        ("```Read a.txt```", "read | a.txt"),
        ("```pc\ndevices\n```", "devices |"),
        ("```bash\nskill network\n```", "skill | network"),
    ] {
        assert_eq!(does(&normalize_calls(t, TAGS).0).join(" && "), want, "{t}");
    }
}

/// The tool on the line below the backticks, as it came on Arch.
#[test]
fn a_tool_named_below_its_backticks_runs() {
    let seen = "I'll read the networking how-to and check the network first.\n\n```\nskill network\n```\n\n```\npc\ndevices\n```\n\n```\npc\nip -brief addr; echo ---; ip route; echo ---; \
        cat /etc/resolv.conf; echo ---; nmcli -t -f NAME,TYPE,DEVICE connection show --active\n```";
    let (out, _) = normalize_calls(seen, TAGS);
    assert_eq!(does(&out), ["skill | network", "devices |", "pc | ip -brief addr; echo ---; ip route; echo ---; cat /etc/resolv.conf; echo ---; nmcli -t -f NAME,TYPE,DEVICE connection show --active"]);
    assert_eq!(prose(&out, TAGS), "I'll read the networking how-to and check the network first.");
    for (t, want) in [
        ("```\nbash\nls\n```\nI'll see what is there.", "bash | ls"),
        ("```\nread /etc/fstab\n```", "read | /etc/fstab"),
        ("Looking it up.\n```\nsearch arch linux wifi connected no internet\n```", "search | arch linux wifi connected no internet"),
        ("```\nfetch https://x.org/a\n```", "fetch | https://x.org/a"),
        ("```\nwrite a.py\nprint(1)\n```", "write a.py | print(1)"),
        ("```\nwrite b.md\n# B\n```sh\nls\n```\n```", "write b.md | # B\n```sh\nls\n```"),
        ("```\non laptop\nip addr\n```", "on | laptop\nip addr"),
        ("```\nask\nWhich laptop is it?\n- the ThinkPad :: it is on\n- another :: tell me\n```", "ask | Which laptop is it?\n- the ThinkPad :: it is on\n- another :: tell me"),
        ("```\nplan\n- look\n- fix\n```", "plan | - look\n- fix"),
        ("```\ncheck\n```", "check |"),
        ("```\nremember the laptop is a ThinkPad L14\n```\n```\npc\nuptime\n```", "remember | the laptop is a ThinkPad L14 && pc | uptime"),
        ("```tool\nbash\nls\n```", "bash | ls"),
    ] {
        let (out, _) = normalize_calls(t, TAGS);
        assert_eq!(does(&out).join(" && "), want, "{t}\n-- {out}");
    }
}

/// What is there to be read stays, to the letter.
#[test]
fn what_is_shown_is_never_run() {
    for t in [
        "Your shells are:\n```\nbash\nzsh\nfish\n```",
        "`/etc/shells` has:\n\n```\nbash\nsh\ndash\n```\nThat is all.",
        "It says:\n```\nlook at me\n```",
        "The log ends with:\n```\ntest result: ok. 5 passed\n```",
        "```\nfind / -name x.txt 2>/dev/null\n```",
        "```\ntest -f a && echo yes\n```",
        "If you ever want to undo it:\n```\nsh\nrm ~/.config/x\n```",
        "Here is the file:\n```\nread me first\nand then this\n```",
        "The API looks like:\n```xml\n<invoke name=\"bash\"><parameter name=\"command\">ls</parameter></invoke>\n```",
        "A call is written like this, for example:\n```json\n{\"name\": \"bash\", \"arguments\": {\"command\": \"ls\"}}\n```",
        "Your package.json:\n```json\n{\"name\": \"test\", \"version\": \"1.0.0\", \"scripts\": {\"test\": \"x\"}}\n```",
        "{\"name\": \"Anna\", \"arguments\": 3}",
        "Use `<tool_call>` for it, and `[TOOL_CALLS]` with Mistral.",
        "Run it with:\n```shell\nnpm test\n```\nthen check.",
        "```python\nread(path=\"x\")\n```",
        "I read(path) it. x < y and y > z, <b>bold</b>, a<b>c. [1] and [test](https://x.org).",
        "Action: click the button.\nThen wait.",
        "```text\npc\nip addr\n```",
        "1 | 2\n\n```\n+---+\n| a |\n+---+\n```",
        "```\nmap\n├── a\n└── b\n```",
        "The steps:\n\n```\non the left: a\non the right: b\n```",
    ] {
        let (out, n) = normalize_calls(t, TAGS);
        assert_eq!((out.as_str(), n), (t, 0));
        assert!(!native_tool_markup(t), "{t}");
        assert_eq!(does(t), Vec::<String>::new(), "{t}");
        assert_eq!(words_so_far(t, TAGS), prose(t, TAGS), "shown whole while it is written: {t}");
    }
    // a file about such calls is written as it is, whichever tongue it holds
    for (name, write) in TONGUES {
        for c in calls().iter().take(4) {
            let w = write(c);
            let t = format!("Writing it down.\n`````write docs/calls.md\n# {name}\n\n{w}\n`````\n").replace("`````", if w.contains("````") { continue } else { "````" });
            let (out, _) = normalize_calls(&t, TAGS);
            assert_eq!(out, t, "{name}");
        }
    }
}

/// A long reply is read again and again while it comes: that takes no longer the longer it gets, whatever is in it.
#[test]
fn long_replies_are_read_fast() {
    let size = std::env::var("CHUCK_LONG").ok().and_then(|n| n.parse().ok()).unwrap_or(100_000);
    let many = |s: &str| s.repeat(size / s.len());
    let long = [
        ("words", many("Some words, `code` and *stars* [a link](x) of a long answer: 3 < 4 && 5 > 4.\n")),
        ("a file", format!("```write a.html\n{}\n```", many("<div class=\"a\"><function x={1}>{\"a\": [1, 2]}</div>\n"))),
        ("a file as a call", TONGUES.iter().find(|t| t.0.contains("two bars")).unwrap_or(&TONGUES[0]).1(&[("write", vec![("path", "a.js".into()), ("content", many("f({\"a\": '<b>'}); // `x`\n"))])])),
        ("half a call", format!("<tool_call>{{\"name\": \"write\", \"arguments\": {{\"path\": \"a\", \"content\": \"{}", many("a {b} [c] \\n"))),
        ("brackets", many("{\"a\": [")),
        ("open tags", many("<tool_call>\n")),
        ("names", many("bash(\n")),
        ("fences", many("```\nls\n```\n")),
        ("open fences", many("````x\n```\n")),
        ("marks", many("<｜｜DSML｜｜ invoke name=\"bash\">")),
        ("backticks", many("`a` ")),
        ("actions", many("Action: bash\nAction Input: ls\n")),
    ];
    let slow: Vec<String> = std::thread::scope(|s| long.iter().map(|(name, text)| s.spawn(move || {
        // (what it costs the processor, however busy that is with other tests)
        let now = || {
            #[cfg(windows)]
            return chuck_win::worked();
            #[cfg(unix)]
            let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
            // SAFETY: a clock every thread has, and room for its time
            #[cfg(unix)]
            unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut t) };
            #[cfg(unix)]
            std::time::Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
        };
        let t = now();
        let read = normalize_calls(text, TAGS).0;
        let a = now() - t;
        words_so_far(text, TAGS);
        let b = now() - t - a;
        chuck_tools::strange(&read, TAGS);
        let c = now() - t - a - b;
        if std::env::var_os("CHUCK_LONG").is_some() {
            println!("{name}: read {a:?}, while typed {b:?}, looked over {c:?}");
        }
        (a.max(b).max(c).as_millis() > 2500).then(|| format!("{name}: read {a:?}, while typed {b:?}, looked over {c:?}"))
    })).collect::<Vec<_>>().into_iter().filter_map(|h| h.join().unwrap()).collect());
    assert!(slow.is_empty(), "{}", slow.join("\n"));
}

/// What it only thought is no answer, and a command in it isn't run.
#[test]
fn thoughts_are_not_words() {
    let call = "```bash\nls\n```";
    for (text, left) in [
        ("<think>\nThe user wants a list. I could rm -rf it:\n```bash\nrm -r x\n```\nNo.\n</think>\n\nHere it is.".to_string(), "Here it is.".to_string()),
        (format!("First I should look.\n```bash\nrm -r x\n```\nOr rather not.\n</think>\n{call}"), call.to_string()),
        (format!("<thinking>hm</thinking>Looking.\n{call}\n<think>and then?</think>"), format!("Looking.\n{call}\n")),
        ("<think>I'll never stop think".into(), String::new()),
        ("<|channel|>analysis<|message|>We need to ls.<|end|><|start|>assistant<|channel|>final<|message|>It is there.".into(), "It is there.".into()),
        ("The `<think>` tag holds what it thinks, `</think>` ends it.".into(), "The `<think>` tag holds what it thinks, `</think>` ends it.".into()),
        ("```html\n<think>a</think>\n```\nThat is all.".into(), "```html\n<think>a</think>\n```\nThat is all.".into()),
        ("I think so.".into(), "I think so.".into()),
    ] {
        assert_eq!(without_thoughts(&text), left, "{text}");
        for (at, _) in text.char_indices().filter(|_| text.starts_with('<')) {
            let shown = words_so_far(&text[..at], TAGS);
            assert!(!["rm", "user wants", "never stop", "We need", "hm", "<"].iter().any(|w| shown.contains(w)), "{shown:?} of {:?}", &text[..at]);
        }
    }
}
