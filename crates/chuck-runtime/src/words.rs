//! What Chuck did, in words a person reads: every action becomes a verb, the
//! thing it was done to and how it went — the same in the window and in a
//! terminal — and what a job still lacks is said without the tools' names.

/// One thing done.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Did {
    /// Which picture goes with it (a name of the window's icons).
    pub icon: &'static str,
    pub verb: String,
    pub what: String,
    /// "+2 −0", "exit 1", "3 results": what came of it, when that says something.
    pub result: String,
}

impl Did {
    /// It wasn't tried and didn't fail: its time hasn't come.
    pub fn held(&self) -> bool {
        self.icon == "pause"
    }
}

/// A refusal's reason, without what is only for the AI: the brackets, and what it could do instead.
fn reason(s: &str) -> &str {
    let Some(inner) = s.strip_prefix('[').and_then(|s| s.strip_prefix("refused: ").or_else(|| s.strip_prefix("not run: "))) else { return s };
    let inner = inner.trim_end_matches(']');
    inner.split(" — ").next().unwrap_or(inner)
}

fn line(s: &str, n: usize) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= n { flat } else { format!("{}…", flat.chars().take(n.saturating_sub(1)).collect::<String>()) }
}

/// "created a.rs (+3 −0)" -> ("a.rs", "+3 −0")
fn change(summary: &str) -> Option<(String, String)> {
    let rest = ["created ", "changed ", "appended to ", "wrote "].iter().find_map(|p| summary.strip_prefix(p))?;
    let (path, count) = rest.rsplit_once(" (").unwrap_or((rest, ""));
    let count = count.trim_end_matches(')').replace(" -", " −");
    // (a document has no lines to count, and a file written again as it was has none new)
    let count = if matches!(count.as_str(), "+0 −0" | "+0") { "" } else { count.trim_end_matches(" −0") };
    Some((path.trim().to_string(), count.to_string()))
}

/// What is at work now: what it does, with what, and whether that is a command.
/// ("Running report.docx" is what no person would say.)
pub fn doing(tool: &str, what: &str) -> (&'static str, String, bool) {
    let last = |s: &str| s.rsplit('/').next().unwrap_or(s).to_string();
    match tool {
        "test" => ("Checking", command(what).into(), true),
        "hear" => ("Listening to", last(what), false),
        "browse" => match what.strip_prefix("on: ") {
            Some(page) => ("Working on the page", page.into(), false),
            None => ("In the browser:", what.into(), false),
        },
        "write" => ("Making", what.into(), false),
        "edit" => ("Changing", what.into(), false),
        "mcp" => ("Using", what.into(), false),
        "search" => {
            let q = chuck_web::Query::parse(what);
            (if q.news && what.get(..5).is_some_and(|w| w.eq_ignore_ascii_case("news:")) { "Searching the news for" } else { "Searching the web for" }, q.words, false)
        }
        "fetch" => ("Reading", chuck_web::domain(what.split_whitespace().next().unwrap_or("")), false),
        "images" => ("Looking for pictures of", what.into(), false),
        "videos" => ("Looking for videos of", what.into(), false),
        "draw" => ("Drawing", if what.is_empty() { "a picture".into() } else { what.into() }, false),
        "look" => ("Looking at", last(what), false),
        "check" => ("Checking the health of", if what.is_empty() { "this computer".into() } else { what.into() }, false),
        "think" => ("Thinking it over", String::new(), false),
        "mail" => ("Looking in your mail", String::new(), false),
        "undo" => ("Putting back", what.into(), false),
        _ if tool.starts_with("on ") => ("Running", command(what).into(), true),
        _ => match chuck_tools::sql::about(command(what)) {
            Some((db, q)) => ("Asking the database:", format!("{db}: {q}"), true),
            None => ("Running", command(what).into(), true),
        },
    }
}

/// What a command is about: where it goes to first, its settings and its
/// remarks aside (`cd x && make` -> `make`).
pub fn command(cmd: &str) -> &str {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(concat!(r#"^\s*(?:#[^\n]*(?:\n|$)|cd\s+(?:"[^"\n]*"|'[^'\n]*'|[^\s;&|]+)\s*(?:&&|;|\n)|set\s+[-+][^\n;]*(?:;|\n)|"#,
        r#"(?:export\s+)?\w+=(?:"[^"\n]*"|'[^'\n]*'|\$\([^\n]*\)|[^\s;&|()]*)\s*(?:;|\n))"#)).expect("valid regex"));
    let mut at = cmd;
    while let Some(m) = r.find(at) {
        at = &at[m.end()..];
    }
    if at.trim().is_empty() { cmd } else { at.trim_start() }
}

/// (a locked file's open copy goes by the file's own name)
fn opened(s: &str) -> std::borrow::Cow<'_, str> {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"(?:/[^/\n]+)+/output/opened/").expect("a fixed pattern")).replace_all(s, "")
}

/// What went wrong, without the system's number for it.
pub fn unnumbered(s: &str) -> String {
    let s = s.replace("the disk is full: No space left on device", "the disk is full");
    match s.split_once(" (os error ") {
        Some((a, b)) => format!("{a}{}", b.trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix(')').unwrap_or(b)),
        None => s,
    }
}

/// Why something wasn't done while a job is only planned.
pub(crate) const ONLY_PLANNED: &str = "only planned";

/// An action (as [`crate::Event::Action`] tells it) in words.
pub fn did(tool: &str, arg: &str, ok: bool, summary: &str) -> Did {
    // (the system's number for an error means nothing to anybody)
    let said = unnumbered(if ok { summary.trim() } else { reason(summary.trim()) });
    let (arg, summary) = (arg.trim(), said.as_str());
    let first = arg.split_whitespace().next().unwrap_or("");
    let rest = arg[first.len()..].trim();
    // (home is said as ~, as everybody does)
    let home = std::env::var("HOME").ok().filter(|h| h.len() > 5).map(|h| format!("{}/", h.trim_end_matches('/')));
    let near = |s: &str| home.as_ref().map_or_else(|| opened(s).into_owned(), |h| opened(s).replace(h.as_str(), "~/"));
    let d = |icon, verb: &str, what: &str, result: &str| Did { icon, verb: verb.into(), what: line(&near(what), 160), result: line(&near(result), 70) };
    // a plain success says nothing more
    let exit = |s: &str| match s {
        // (numbers a shell gives for what has a name)
        "exit 130" | "exit 143" => "stopped".to_string(),
        "exit 137" => "killed".into(),
        "exit 127" => "there is no such command".into(),
        s if ok && (s.is_empty() || s.starts_with("exit 0") || s == "ok") => String::new(),
        s => s.to_string(),
    };
    let either = |a: &'static str, b: &'static str| if ok { a } else { b };
    if !ok && summary == "first the cause" {
        return d("pause", "Held back until the cause is known:", arg, "");
    }
    if !ok && summary == ONLY_PLANNED {
        let what = match tool {
            "bash" | "sh" | "pc" | "test" => command(arg),
            "mail" => "a mail",
            "calendar" => "an appointment",
            _ => arg,
        };
        return d("pause", "Waits for your yes:", what, "");
    }
    match tool {
        "bash" | "sh" | "pc" => match crate::apps::opened(arg).filter(|_| ok) {
            Some(app) => d("computer", "Opened", ["xdg-open ", "gio open ", "gtk-launch "].iter().find_map(|t| app.strip_prefix(t)).unwrap_or(&app), &exit(summary)),
            None => match chuck_tools::sql::about(command(arg)) {
                Some((db, q)) => d("terminal", &format!("{} {db}:", if chuck_tools::sql::changes(arg) { "In" } else { "Asked" }), &q, &exit(summary)),
                None => d("terminal", "Ran", command(arg), &exit(summary)),
            },
        },
        "test" => d(either("check", "warn"), either("Checked", "Check failed:"), command(arg), &exit(summary)),
        "on" => d("computer", &format!("Ran on {first}"), rest, &exit(summary)),
        t if t.starts_with("on ") => d("computer", &format!("Ran on {}", &t[3..]), arg, &exit(summary)),
        "write" | "append" | "edit" | "patch" => match change(summary) {
            Some((path, count)) => d("pencil", if summary.starts_with("created") { "Wrote" } else { "Edited" }, &path, &count),
            None => {
                let (no, why) = if tool == "write" { ("Couldn't write", summary.strip_prefix(&format!("couldn't write {arg}: ")).unwrap_or(summary)) } else { ("Couldn't edit", summary) };
                d("pencil", either("Edited", no), if arg.is_empty() { summary } else { arg }, if arg.is_empty() { "" } else { why })
            }
        },
        "rename" => d("pencil", "Renamed", arg, summary),
        "lock" => d("key", "Put a password on", arg, summary),
        // (what went wrong, not its name once more, nor what the AI could do about it)
        "read" if !ok => {
            let why = summary.strip_prefix("read failed: ").unwrap_or(summary);
            let name = arg.rsplit('/').next().unwrap_or(arg);
            let why = why.strip_prefix(name).or_else(|| why.strip_prefix(arg)).and_then(|w| w.strip_prefix(": ")).unwrap_or(why);
            d("page", "Couldn't read", arg, why.split(". ```").next().unwrap_or(why))
        }
        "read" => d("page", "Read", arg, ""),
        "grep" | "find" | "glob" => d("search", "Looked for", arg, summary),
        "map" => d("list", "Looked over the code", "", ""),
        "def" => d("code", "Looked up", arg, summary),
        "refs" => d("code", "Found the uses of", arg, summary),
        "search" => {
            let q = chuck_web::Query::parse(arg);
            let since = match q.days { None => "", Some(..=1) => ", past day", Some(2..=7) => ", past week", Some(8..=31) => ", past month", Some(_) => ", past year" };
            // ("the news for news about X" says it twice)
            let news = q.news && arg.get(..5).is_some_and(|w| w.eq_ignore_ascii_case("news:"));
            d("globe", if news { "Searched the news for" } else { "Searched the web for" }, &format!("{}{since}", q.words), summary)
        }
        "fetch" if ok => d("globe", "Read", if summary.is_empty() { arg } else { summary }, &chuck_web::domain(first)),
        "fetch" => d("globe", "Couldn't open", arg, summary),
        "images" => d("image", "Looked for pictures of", arg, summary),
        "videos" => d("video", "Looked for videos of", arg, summary),
        "browse" if arg.starts_with("on: ") => d("globe", "On the page", &arg[4..], summary),
        "browse" => d("globe", "Opened in the browser:", if arg.is_empty() { summary } else { arg }, if arg.is_empty() { "" } else { summary }),
        "bg" => {
            let (verb, name) = (first, rest.split_whitespace().next().unwrap_or(""));
            let more = rest[name.len()..].trim();
            match verb {
                "start" if ok && summary == "open" => d("computer", "Opened", if more.is_empty() { name } else { more }, ""),
                "start" => d("terminal", "Started", &if more.is_empty() { name.to_string() } else { format!("{name}: {more}") }, &exit(summary)),
                "stop" => d("terminal", "Stopped", name, ""),
                "send" => d("terminal", &format!("Typed into {name}:"), more, ""),
                "key" => d("terminal", &format!("Pressed in {name}:"), more, ""),
                // (`wait web for 5s`: the time alone isn't what was waited for)
                "wait" => d("clock", "Waited for", if more.is_empty() || more.starts_with("for ") { name } else { more }, summary),
                "log" => d("terminal", "Read what it says:", name, ""),
                _ => d("terminal", "Looked at what runs", "", ""),
            }
        }
        "criteria" => {
            let named = if summary.is_empty() { arg } else { summary };
            let plain: Vec<&str> = named.split(" · ").map(|c| c.split_once(": ").filter(|(id, _)| id.len() < 5 && id.starts_with('c')).map_or(c, |x| x.1)).collect();
            d("flag", if plain.len() == 1 { "Set the goal:" } else { "Set the goals:" }, &plain.join("; "), "")
        }
        "plan" => d("list", if arg.starts_with("done") { "Ticked off a step" } else { "Planned the steps" }, "", summary),
        "folder" => d("folder", "Went to", if arg.is_empty() { summary } else { arg }, ""),
        "team" => d("people", "Sent helpers to look into", if arg.is_empty() { summary } else { arg }, if arg.is_empty() { "" } else { summary }),
        "devices" => d("phone", "Looked which devices there are", "", summary),
        "push" => d("phone", "Copied to", arg, &exit(summary)),
        "pull" => d("phone", "Copied from", arg, &exit(summary)),
        "check" => d("pulse", "Checked the health of", if arg.is_empty() { "this computer" } else { arg }, summary),
        "look" => d("eye", either("Looked at", "Couldn't look at"), arg, summary.trim_end_matches(", twelve moments of it in order")),
        "screen" if !ok => d("eye", "Couldn't use the screen", arg, summary),
        "screen" if matches!(summary, "" | "seen") => d("eye", "Looked at the screen", arg, ""),
        "screen" => d("computer", "Used the screen:", summary, ""),
        "skill" if first == "save" => d("book", either("Wrote down how to", "Couldn't write down how to"), rest, ""),
        "skill" if matches!(first, "find" | "list") => d("book", "Looked for a skill", rest, ""),
        "skill" => d("book", either("Read the skill", "Found no skill"), first, rest),
        "draw" => d("brush", "Drew", if ok && !summary.is_empty() { summary.trim_start_matches("made ") } else { arg }, if ok { "" } else { summary }),
        "secret" => d("key", either("Got", "Wasn't given"), arg, ""),
        "think" => d("spark", "Thought it over", "", ""),
        "recall" => d("history", "Looked back for", if arg.is_empty() { "recent conversations" } else { arg }, summary),
        "mail" => match first {
            _ if !ok => d("mail", if first == "write" { "Couldn't open the draft" } else { "Couldn't read the mail" }, "", summary),
            "write" | "reply" | "answer" | "compose" | "draft" | "send" => d("mail", "Wrote a mail for you to send, to", summary, ""),
            "save" => d("mail", "Saved from the mail:", summary, ""),
            "" => d("mail", "Looked at your latest mail", "", ""),
            f if f.starts_with('#') || f.ends_with(".eml") => d("mail", "Read the mail", if summary == "read" { arg } else { summary }, ""),
            _ => d("mail", "Looked in your mail for", arg, summary),
        },
        "calendar" if !ok => d("calendar", if first == "add" { "Couldn't open the appointment" } else { "Couldn't read the calendar" }, "", summary),
        "calendar" if first == "add" => d("calendar", "Made an appointment for you to keep:", summary, ""),
        "calendar" if summary.ends_with(" free") => d("calendar", "Checked times in your calendar", "", summary),
        "calendar" => d("calendar", "Looked at your calendar", arg, summary),
        "hear" => d("mic", either("Listened to", "Couldn't listen to"), arg, summary),
        "review" => d("eye", "Had it reviewed", "", summary),
        "undo" => d("undo", "Put back", if arg.is_empty() { "(looked what it could)" } else { arg }, summary),
        "remember" => d("bookmark", "Remembered", if arg.is_empty() { summary } else { arg }, ""),
        "forget" => d("bookmark", "Forgot", if arg.is_empty() { summary } else { arg }, ""),
        "remind" => d("bell", "Set a reminder:", if arg.is_empty() { summary } else { arg }, ""),
        "daemon" | "routine" => d("bell", "Scheduled", if arg.is_empty() { summary } else { arg }, ""),
        "mcp" => d("plug", "Used", arg, summary),
        "done" => d("flag", either("Finished", "Not finished yet:"), if ok { "" } else { summary }, ""),
        "ask" => d("question", "Asked you", arg, ""),
        _ => d("spark", tool, if arg.is_empty() { summary } else { arg }, if arg.is_empty() { "" } else { summary }),
    }
}

/// What was found where, in a few words: `src/a.rs:12`, `9 places in 3 files`.
/// `more`: how many weren't listed.
pub fn spots<'a>(at: impl Iterator<Item = (&'a str, usize)>, more: usize) -> String {
    let all: Vec<(&str, usize)> = at.collect();
    let files: std::collections::BTreeSet<&str> = all.iter().map(|a| a.0).collect();
    match (all.as_slice(), files.len(), more) {
        ([], ..) => "nothing".into(),
        ([(f, 0)], _, 0) => f.to_string(),
        ([(f, l)], _, 0) => format!("{f}:{l}"),
        (_, 1, 0) => format!("{} places in {}", all.len(), all[0].0),
        // (how many files the rest is in isn't known)
        (_, _, m) if m > 0 => format!("{} places", all.len() + m),
        (_, n, _) => format!("{} places in {n} files", all.len()),
    }
}

/// The same from what a search printed: `path:12: the line`, or a path a line.
pub fn tally(tool: &str, printed: &str) -> String {
    let more = printed.lines().filter_map(|l| l.strip_prefix("… ")?.split_once(" more").and_then(|(n, _)| n.trim().parse::<usize>().ok())).sum::<usize>();
    let rows = printed.lines().filter(|l| !l.is_empty() && !l.starts_with(['…', '[']));
    if tool == "glob" {
        let files: Vec<&str> = rows.filter(|l| !l.starts_with("no files match")).collect();
        return match (files.as_slice(), more) {
            ([], _) => "nothing".into(),
            ([one], 0) => one.to_string(),
            (_, m) => format!("{} files", files.len() + m),
        };
    }
    spots(rows.filter_map(|l| {
        let (path, rest) = l.split_once(':')?;
        Some((path, rest.split(':').next()?.trim().parse::<usize>().ok()?))
    }), more)
}

/// How a goal nothing has shown to be reached is spoken of.
pub const NOT_YET: &str = "not there yet";

/// 50005 as it is read: 50,005.
pub fn thousands(digits: &str) -> String {
    let n = digits.len();
    digits.chars().enumerate().flat_map(|(i, c)| (i > 0 && (n - i).is_multiple_of(3)).then_some(',').into_iter().chain([c])).collect()
}

/// One thing a job still lacks.
#[derive(Clone, Debug, PartialEq)]
pub enum Left {
    /// The goal of this number: nothing has shown it to be reached.
    NotYet(String, String),
    /// This command passed, or is to pass, for the goal of this number: it has to once more, as something changed.
    Again(String, String),
    /// Something changed since anything was checked.
    Unchecked,
    /// This command fails.
    Fails(String),
    Other(String),
}

/// What a job still lacks: once each.
pub fn left(gaps: &[String]) -> Vec<Left> {
    let mut out: Vec<Left> = Vec::new();
    let mut unshown: Vec<&str> = Vec::new();
    for g in gaps {
        let id = g.split([' ', '\'']).next().unwrap_or("");
        let is_id = id.len() > 1 && id.starts_with('c') && id[1..].chars().all(|c| c.is_ascii_digit());
        let one = if g.contains("reviewed and accepted") || g.contains("acceptance criteria were written") {
            continue
        } else if let Some((_, text)) = g.split_once(" has no evidence: ").filter(|_| is_id) {
            unshown.push(id);
            Left::NotYet(id.into(), text.trim().trim_end_matches('.').into())
        } else if is_id && g.contains("'s verification ") {
            if unshown.contains(&id) {
                continue; // the same thing, said once
            }
            Left::Again(id.into(), g.split('`').nth(1).unwrap_or("its check").into())
        } else if g.starts_with("nothing was verified after the last change") {
            Left::Unchecked
        } else if let Some(cmd) = g.strip_prefix("verification is failing: ") {
            // (of the same command it was said already, or is about to be)
            let known = |x: &String| x.split('`').nth(1).is_some_and(|c| c.trim_end_matches('…') == cmd.trim_end_matches('…') || c.ends_with('…') && cmd.starts_with(c.trim_end_matches('…')));
            if gaps.iter().filter(|x| x.contains("'s verification ")).any(known) {
                continue;
            }
            Left::Fails(cmd.into())
        } else if let Some((file, _)) = g.split_once(" is only half written") {
            Left::Other(format!("{file} is still being written"))
        } else {
            Left::Other(g.clone())
        };
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

/// The same for a person, without how the tools call it.
pub fn still_open(gaps: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in left(gaps) {
        let said = match l {
            Left::NotYet(_, text) => format!("{text}: {NOT_YET}"),
            Left::Again(_, cmd) => format!("`{cmd}` hasn't passed since the last change"),
            Left::Unchecked => "It hasn't been checked again since the last change".into(),
            Left::Fails(cmd) => format!("`{cmd}` fails"),
            Left::Other(g) => g,
        };
        if !out.contains(&said) {
            out.push(said);
        }
    }
    out
}

/// Tokens of Markdown and code marks left out: for a line that isn't rendered.
pub fn plain(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_told_by_what_it_does() {
        for (c, what) in [("cd \"Videos/My Holiday\" && for f in *; do ls; done", "for f in *; do ls; done"), ("cd ~/x\nF=$(fc-match -f '%{file}' Sans)\nfit=\"a:b,c d\"\nffmpeg -y", "ffmpeg -y"),
                          ("set -euo pipefail\n# get it\nexport A=1; make", "make"), ("make && cd x", "make && cd x"), ("cd x", "cd x"), ("A=1 make", "A=1 make"), ("cd 'a b'; ls", "ls"), ("X=1", "X=1"), ("", "")] {
            assert_eq!(command(c), what, "{c}");
        }
        assert_eq!(did("look", "a.mp4", true, "a film of 0:25, twelve moments of it in order").result, "a film of 0:25");
    }

    #[test]
    fn a_shells_numbers_have_names() {
        let r = |ok, s: &str| did("bash", "make", ok, s).result;
        assert_eq!((r(false, "exit 143"), r(false, "exit 127"), r(false, "exit 2"), r(true, "exit 0")), ("stopped".into(), "there is no such command".into(), "exit 2".into(), String::new()));
        // (what is not done has its reason, and not what the AI hears)
        let no = |s: &str| { let d = did("edit", "a.py", false, s); (d.verb.clone(), d.what.clone(), d.result.clone(), d.held()) };
        assert_eq!(no("[refused: this folder is read-only — say what you would do]"), ("Couldn't edit".into(), "a.py".into(), "this folder is read-only".into(), false));
        assert_eq!(no(ONLY_PLANNED), ("Waits for your yes:".into(), "a.py".into(), String::new(), true));
        assert!(did("bash", "make", false, "first the cause").held() && !did("bash", "make", false, "exit 1").held());
        // (what is said while it lasts)
        assert_eq!(doing("search", "news: storms, week").0, "Searching the news for");
        assert_eq!(doing("fetch", "https://www.example.org/a/b 2").1, "example.org");
        assert_eq!(doing("on laptop", "cd x && df -h"), ("Running", "df -h".to_string(), true));
    }

    #[test]
    fn what_is_at_work_is_said_as_people_say_it() {
        let f = |t: &str, w: &str| { let d = doing(t, w); format!("{} {}", d.0, d.1) };
        assert_eq!(f("hear", "/home/a/My talk.m4a"), "Listening to My talk.m4a");
        assert_eq!(f("write", "report.docx"), "Making report.docx");
        assert_eq!(f("bash", "cd x && make"), "Running make");
        assert_eq!(f("on pixel", "ls"), "Running ls");
        let q = chuck_tools::sql::asked("```sql postgresql://a:b@h/shop\nselect 1\n```").trim_matches('`').trim_start_matches("bash\n").trim().to_string();
        assert_eq!(f("bash", &q), "Asking the database: shop: select 1");
        let d = did("bash", &q, true, "exit 0");
        assert_eq!((d.verb.as_str(), d.what.as_str()), ("Asked shop:", "select 1"));
    }

    #[test]
    fn a_search_says_how_much_it_found_and_where() {
        assert_eq!(tally("grep", "no matches for /x/\n[hidden folders weren't searched]"), "nothing");
        assert_eq!(tally("grep", "src/a.rs:12: let x = 1: 2;"), "src/a.rs:12");
        assert_eq!(tally("grep", "src/a.rs:12: x\nsrc/a.rs:14: x"), "2 places in src/a.rs");
        assert_eq!(tally("grep", "src/a.rs:12: x\nb.rs:4: x\n[`\\|` was read as \"or\"]"), "2 places in 2 files");
        assert_eq!(tally("grep", "src/a.rs:12: x\nb.rs:4: x\n… 40 more matches (narrow the pattern or the path)"), "42 places");
        assert_eq!(tally("glob", "a.rs"), "a.rs");
        assert_eq!(tally("glob", "a.rs\nb.rs\n[capitals differ from the pattern]"), "2 files");
        assert_eq!(tally("glob", "no files match *.zig"), "nothing");
    }

    #[test]
    fn an_action_reads_like_a_sentence() {
        let say = |tool: &str, arg: &str, ok: bool, sum: &str| {
            let d = did(tool, arg, ok, sum);
            [d.verb, d.what, d.result].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ")
        };
        assert_eq!(say("bash", "cargo build", true, "exit 0"), "Ran cargo build");
        assert_eq!(say("pc", "xdg-open ~/a.pdf &", true, "exit 0"), "Opened ~/a.pdf");
        assert_eq!(say("bg", "start pad mousepad a.txt", true, "open"), "Opened mousepad a.txt");
        assert_eq!(say("pc", "systemctl restart cups", false, "exit 5"), "Ran systemctl restart cups exit 5");
        assert_eq!(say("edit", "src/a.rs", true, "changed src/a.rs (+2 -0)"), "Edited src/a.rs +2");
        assert_eq!(say("write", "b.py", true, "created b.py (+10 −3)"), "Wrote b.py +10 −3");
        assert_eq!(say("on", "pixel ls /sdcard", true, "exit 0"), "Ran on pixel ls /sdcard");
        assert_eq!(say("search", "cups blank pages", true, "8 results"), "Searched the web for cups blank pages 8 results");
        assert_eq!(say("search", "news: node.js | past month", true, "8 results"), "Searched the news for node.js, past month 8 results");
        assert_eq!(say("fetch", "https://www.cups.org/doc", true, "CUPS help"), "Read CUPS help cups.org");
        assert_eq!(say("bg", "send py print(1)", true, "sent"), "Typed into py: print(1)");
        assert_eq!(say("bg", "start web npm run dev", true, ""), "Started web: npm run dev");
        assert_eq!(say("criteria", "", true, "c1: it opens · c2: note: it saves"), "Set the goals: it opens; note: it saves");
        assert_eq!(say("test", "pytest -q", false, "exit 1"), "Check failed: pytest -q exit 1");
        // whatever comes, it says something and never panics
        for t in crate::exec::LEAD_TAGS.iter().chain(&["write", "append", "edit", "patch", "nosuch"]) {
            for (a, s) in [("", ""), ("ä", "ö"), ("start", ""), ("a b c", "x (")] {
                for ok in [true, false] {
                    assert!(!did(t, a, ok, s).verb.is_empty(), "{t}");
                }
            }
        }
    }

    #[test]
    fn an_error_is_said_without_its_number() {
        let d = did("write", "a.txt", false, "couldn't write a.txt: the disk is full: No space left on device (os error 28)");
        assert_eq!((d.verb.as_str(), d.what.as_str(), d.result.as_str()), ("Couldn't write", "a.txt", "the disk is full"));
        let p = did("browse", "on: Club (filled in 3 fields, clicked once)", true, "no JS errors · 90 ms");
        assert_eq!((p.verb.as_str(), p.what.as_str()), ("On the page", "Club (filled in 3 fields, clicked once)"));
        assert_eq!(doing("browse", "on: Club (had a look)").1, "Club (had a look)");
        assert_eq!(did("read", "b", false, "Permission denied (os error 13), it is root's").result, "Permission denied, it is root's");
    }

    #[test]
    fn long_numbers_are_read_easily() {
        assert_eq!(["", "7", "999", "1000", "50005", "1234567"].map(thousands), ["", "7", "999", "1,000", "50,005", "1,234,567"]);
    }

    #[test]
    fn what_is_open_is_said_once_and_plainly() {
        let g = ["c1 has no evidence: the disk has room again".to_string(),
                 "c1's verification `df -h /` hasn't passed since the last change".into(),
                 "c2's verification `pytest -q` hasn't passed since the last change".into(),
                 "nothing was verified after the last change: run the tests again".into(), "the current version hasn't been reviewed and accepted".into(),
                 "verification is failing: pytest -q".into(), "verification is failing: cargo test".into(),
                 chuck_core::Unmet::HalfAFile("src/game.js".into()).describe()];
        assert_eq!(still_open(&g), ["the disk has room again: not there yet", "`pytest -q` hasn't passed since the last change",
                                    "It hasn't been checked again since the last change", "`cargo test` fails", "src/game.js is still being written"]);
        // (a long one is cut shorter there than here)
        let long = "x".repeat(200);
        let g = [format!("c1's verification `{}…` hasn't passed since the last change", &long[..69]), format!("verification is failing: {}…", &long[..79])];
        assert_eq!(still_open(&g).len(), 1);
    }
}
