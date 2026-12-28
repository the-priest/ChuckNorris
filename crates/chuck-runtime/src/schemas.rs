//! The agents' tools as functions the model can call (OpenAI-style
//! `tools`). A model trained on function calling calls them reliably; one
//! left to write calls as text invents formats of its own (DSML, `<read x>`).
//! What it calls comes back parsed by the API and is made into the same
//! fenced block a call written as text would be, so everything after
//! (the gate, the jail, the evidence) is the same either way.
//!
//! Each function takes what its block takes: the common ones named fields,
//! the rest `arg` (the block's first line) and `body` (what's inside it).
//! Descriptions are short: they are sent with every call (and cached).

use serde_json::{json, Value};

fn s(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}

fn f(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({"type": "function", "function": {"name": name, "description": desc,
        "parameters": {"type": "object", "properties": props, "required": required}}})
}

/// A function that takes a block's argument line and body.
fn block(name: &str, desc: &str, arg: &str, body: &str, required: &[&str]) -> Value {
    let mut props = serde_json::Map::new();
    if !arg.is_empty() {
        props.insert("arg".into(), s(arg));
    }
    if !body.is_empty() {
        props.insert("body".into(), s(body));
    }
    f(name, desc, Value::Object(props), required)
}

fn one(tag: &str) -> Option<Value> {
    Some(match tag {
        "bash" => f("bash", "Run shell commands (in a project: in its sandbox).",
                    json!({"command": s("the commands")}), &["command"]),
        "test" => f("test", "Run a verification (the tests, a build, a linter, a criterion's verify command).",
                    json!({"command": s("the command"),
                           "criteria": s("the criteria it proves, e.g. `c1,c3` — needed when the command isn't \
                                          exactly a criterion's verify command")}), &["command"]),
        "read" => f("read", "Read a file (a page at a time) or list a folder.",
                    json!({"path": s("file or folder, relative to the project"), "start_line": json!({"type": "integer"}),
                           "end_line": json!({"type": "integer"}), "password": s("for a locked Office file or PDF: the password the user gave")}), &["path"]),
        "write" => f("write", "Write a whole file (created or replaced).",
                     json!({"path": s("relative path"), "content": s("the complete file"),
                            "from": s("instead of content: a file one of your commands made, whose text it is"),
                            "password": s("locks the Office file or PDF with it")}), &["path"]),
        "append" => f("append", "Add to the end of a file (a very big file: write it, and append what is still missing).",
                      json!({"path": s("relative path"), "content": s("what to add")}), &["path", "content"]),
        "edit" => f("edit", "Replace an exact, unique piece of a file. (A .pdf, or cells of an .xlsx: old_string empty, new_string the lines that say what to do.)",
                    json!({"path": s("relative path"), "old_string": s("the current lines, exactly"),
                           "new_string": s("what replaces them")}), &["path", "old_string", "new_string"]),
        "patch" => block("patch", "Apply a unified diff (all or nothing).", "", "the diff", &["body"]),
        "grep" => f("grep", "Search the code with a regex.",
                    json!({"pattern": s("regex"), "path": s("where (optional)")}), &["pattern"]),
        "glob" => f("glob", "Find files by pattern.", json!({"pattern": s("e.g. src/**/*.rs")}), &["pattern"]),
        "map" => f("map", "The project's files and what each defines.", json!({}), &[]),
        "def" => block("def", "Where a name (or Class.method) is defined.", "the name", "", &["arg"]),
        "refs" => block("refs", "Every use of a name.", "the name", "", &["arg"]),
        "find" => block("find", "Code ranked by meaning, when you don't know its name.", "what the code does", "",
                        &["arg"]),
        "rename" => block("rename", "Rename a symbol and its real uses everywhere.", "old new", "", &["arg"]),
        "search" => f("search", "Search the web.", json!({"query": s("the query; `news: <query>` for the news; `<query> | past week` for what is that new")}), &["query"]),
        "fetch" => f("fetch", "Read a web page (or a PDF on the web) as text, with its date and its links.", json!({"url": s("the address"), "part": s("which part of a long page, or words to find on it (optional)")}),
                     &["url"]),
        "images" => block("images", "Show the user pictures.", "what of", "", &["arg"]),
        "videos" => block("videos", "Show the user videos.", "what of", "", &["arg"]),
        "snag" => block("snag", "Note what slowed you down, limited you or went wrong (it gets fixed); then carry on.",
                        "what, in one line", "", &["arg"]),
        "browse" => block("browse", "A real browser that stays open and keeps its sign-ins: what broke, what can be clicked (numbered), text, a look.",
                          "url or file (empty: the page that's open), optional WxH, optional `for c1`; `<url> show` puts it on the user's screen",
                          "optional action lines: click <number|words|css|x,y>, fill <number|css> <text or $KEY>, check/uncheck <number>, select <number> <option>, \
                           press <keys>, drag <what> to <where>, wait <ms|words|gone words>, scroll <px|bottom|words>, back, hover, upload <number> <file>, pdf <file>, eval <js>, goto <url>, tab <n|url>, close, look", &[]),
        "mcp" => block("mcp", "Call an MCP server's tool (with ? in place of the arguments: what it takes).", "server.tool", "the arguments as JSON", &["arg"]),
        "criteria" => block("criteria", "Set the acceptance criteria.", "",
                            "one per line: `- <criterion> :: verify: <command>`", &["body"]),
        "done" => f("done", "Finish the job (the gate checks every criterion was verified after the last change).",
                    json!({"summary": s("for the user: what changed and how it was verified")}), &["summary"]),
        "ask" => block("ask", "Ask the user a decision that is theirs.", "",
                       "the question, then 2-4 lines `- <option> :: <why pick it>`, your pick first and marked \
                        (recommended)", &["body"]),
        "remember" => block("remember", "Keep a durable fact for later chats (`project:` first for this folder only).",
                            "the fact", "", &["arg"]),
        "forget" => block("forget", "Drop remembered facts that match.", "what", "", &["arg"]),
        "remind" => block("remind", "Remind the user.", "`<when>: <what>`", "", &["arg"]),
        "daemon" => block("daemon", "Keep an eye on something and report.", "`<when>: <what to look at>`", "", &["arg"]),
        "routine" => block("routine", "Schedule a whole job: it's done then by itself, with nobody there.", "`<when>: <the task, in full>`", "", &["arg"]),
        "pc" => f("pc", "Run shell commands on the real computer: software, services, devices, files anywhere; sudo works (the user is asked). \
            A program with a window opens on their screen and stays there for them.",
                  json!({"command": s("the commands")}), &["command"]),
        "folder" => block("folder", "Open a project folder (made if new) and work in it from now on.", "its path", "", &["arg"]),
        "team" => block("team", "Helpers look into several questions at the same time and report.", "", "one per line: `- <question>`", &["body"]),
        "devices" => f("devices", "List this computer, connected phones and other computers.", json!({}), &[]),
        "on" => block("on", "Run commands on a phone or another computer.", "the device's name", "the commands", &["arg", "body"]),
        "push" => block("push", "Copy a file to a device.", "device, path here, path there", "", &["arg"]),
        "pull" => block("pull", "Copy a file from a device.", "device, path there, path here", "", &["arg"]),
        "check" => block("check", "Full health check of this computer or a device.", "the device (optional)", "", &[]),
        "screen" => block("screen", "See the desktop (or a phone's screen) and use it.", "`@<device>` for another one, or `record`, `record mic` (their voice too), `record stop` to film it (optional)",
                          "optional action lines (arg `window <title>`: only that window; `windows`: which there are): click <x,y> or click \"words on it\" (double, right, move likewise), drag <x,y x,y>, type <text>, press <keys>, scroll <n>, \
                          wait <ms>, zoom <x,y x,y> (see that part from near)", &[]),
        "try" => block("try", "Try a program out: it runs on a stage of its own and is played with a real mouse and keyboard; what each thing did, what it said, how fast it draws, what it takes, why it hangs or crashed all comes back.",
                       "`start <command> [1280x720] [hidden] [trace]`, `again` (same command, same inputs), `inside`, `log <words>`, `report`, `stop`, `window <title>`; or nothing, with action lines",
                       "action lines as for screen, and: hold <keys> <time>, down/up <key>, look <dx,dy> <time>, holdclick <x,y> <time>, until change|still|\"words\"|gone \"words\"|says \"text\" <time>, watch <time> [pictures], \
                       when <x,y> dark|bright|changes|#rrggbb <action> for <time> (a reflex), wild <time> [seed]", &[]),
        "look" => block("look", "See a file as a person does: a picture, pages of a PDF, a Word document or slides, moments of a film.",
                        "the file, and optionally its pages: `report.pdf 3-5`", "", &["arg"]),
        "bg" => block("bg", "Keep a program running: a server, a watcher, or (in a terminal) one that asks and answers.", "`start <name> [terminal]`, `send <name>`, \
                       `key <name> <enter|down|ctrl-c…>`, `wait <name> <what it should say> [for 5m]`, `log <name>`, `stop <name>` or `list`",
                      "the command (start), or what to type (send)", &["arg"]),
        "plan" => block("plan", "Show the user the steps of a big job and tick them off.", "`done <n>` (to tick)", "lines `- <step>` (to set)", &[]),
        "draw" => block("draw", "Make a picture from a description.", "the file to make and optionally its size, e.g. `logo.png 1024x1024`", "what's in it, in full", &["arg", "body"]),
        "secret" => block("secret", "Ask the user for a key or token your commands need; they get it as an environment variable, you never see it.",
                          "its name, e.g. `GITHUB_TOKEN`", "what it's for", &["arg", "body"]),
        "think" => block("think", "Think the next turn through (a hard design, a cause that isn't clear).", "", "what about", &["body"]),
        "recall" => block("recall", "Look something up in earlier conversations with the user.", "words to look for, `#id` to open one, or nothing for the latest", "", &[]),
        "mail" => block("mail", "The user's own mail, as their mail program keeps it here: read it, search it, answer with a draft that opens in that program (nothing is ever sent).",
                        "nothing for the latest; words to find (`from:` `to:` `subject:` `in:` `has:file`, `| past month`); `#3` opens one; `save #3 [folder]`; `write`",
                        "for write: lines `To:`, `Cc:`, `Subject:`, `Reply to: #3`, `Attach: <file>`, an empty line, the text", &[]),
        "calendar" => block("calendar", "The user's own calendar: what is in it, whether a time is free, a new appointment (it opens in their calendar program).",
                            "`next week`, `january`, `2027-01-07..2027-01-15`, words to find, or `add`",
                            "times to check, one per line: `2027-01-15 09:00-11:00`; for add: lines `Title:`, `When:`, `Place:`, `Repeat:`, `Remind:`, `Notes:`", &[]),
        "hear" => block("hear", "What is said in a recording or a film, written down on this computer, with its times: a voice message, a meeting, a talk, subtitles.",
                        "the file", "optional lines: `language: japanese` (else found out), `speakers: yes` (who says what; or how many, or their names in the order they speak), \
                         `save: talk.srt` (or .vtt, .txt, .md)", &["arg"]),
        "say" => block("say", "Speak: a sound file in a natural voice, made on this computer (an audiobook with chapters, a voice-over, a talk between two), or aloud on its speakers now.",
                       "the file to make (`talk.mp3`; .m4b for a book, .wav, .ogg, .flac), and where its text comes from if it isn't given: `book.m4b from book.epub 3-5` (chapters; pages of a PDF), \
                        `dub.wav from film.srt` (each line at its time); nothing: aloud",
                       "the text as it is to be heard (headings make chapters); optional first lines `voice: heart`, `voices: Anna = heart, Ben = michael` (who reads the lines beginning `Anna:`), \
                        `language: german` (else found out), `speed: 1.1`, `title: …`", &[]),
        "review" => block("review", "A second pair of eyes on the work before it is done: another agent looks for what is wrong.", "", "what to look at most (optional)", &[]),
        "undo" => block("undo", "Put the project back to an earlier point of this job; or bring back what was deleted or written over anywhere else on the computer (kept for a month).",
                        "nothing (lists the points), `<n>`, `start`, or a file; `kept` (lists what is kept from elsewhere), `kept <n>` (brings it back), `kept drop <n>` (for good)", "", &[]),
        "skill" => block("skill", "Read a how-to, look for one, or save one.", "`<name>`, `<name> <file of it>`, `find <words>` or `save <name>`", "the steps, for save", &["arg"]),
        _ => return None,
    })
}

/// The functions for an agent with `tags` (an alias like `sh` is left out;
/// files are written by any agent that runs commands).
pub fn tools(tags: &[&str]) -> Value {
    let mut names: Vec<&str> = tags.iter().copied().filter(|t| *t != "sh").collect();
    if tags.contains(&"bash") {
        names.extend(["write", "append", "edit", "patch"]);
    }
    Value::Array(names.into_iter().filter_map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::LEAD_TAGS;

    #[test]
    fn every_tool_an_agent_has_is_a_function_and_its_call_runs_as_its_block() {
        for tags in [LEAD_TAGS, crate::scout::TAGS] {
            let t = tools(tags);
            let names: Vec<&str> = t.as_array().unwrap().iter().map(|f| f["function"]["name"].as_str().unwrap()).collect();
            for tag in tags.iter().filter(|t| **t != "sh") {
                assert!(names.contains(tag), "{tag} has no function");
            }
        }
        // what a call of each comes back as
        let w = |name: &str, args: Value| chuck_tools::native::call_block(name, &args.to_string(), LEAD_TAGS);
        assert_eq!(w("bash", json!({"command": "npm test"})).unwrap(), "```bash\nnpm test\n```");
        assert_eq!(w("read", json!({"path": "a.rs", "start_line": 3, "end_line": 9})).unwrap(), "```read a.rs:3-9```");
        assert_eq!(w("map", json!({})).unwrap(), "```map```");
        // the criteria a check proves, in either spelling
        assert_eq!(w("test", json!({"command": "grep -q x a && echo ok", "criteria": "c3, c4"})).unwrap(),
                   "```test grep -q x a && echo ok for c3,c4```");
        assert_eq!(w("test", json!({"command": "npm test", "criteria": "2"})).unwrap(), "```test npm test for c2```");
        let (cmd, ids) = crate::exec::split_for("grep -q x a && echo ok for c3,c4");
        assert_eq!((cmd.as_str(), ids.len()), ("grep -q x a && echo ok", 2));
        assert!(w("launch_rocket", json!({})).is_none());
    }
}
