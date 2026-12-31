//! `chuck` — Chuck from a terminal (see HELP).

#![allow(clippy::type_complexity)]

#[macro_use]
use chuck_win::names::Real;
mod out;
mod connect;
mod cost;
mod devices;
mod edit;
mod job;
mod json;
mod look;
mod mcp;
mod moving;
mod md;
#[cfg(all(unix, feature = "window"))]
mod menus;
#[cfg(all(unix, feature = "window"))]
mod settle;
mod skills;
mod term;
mod tty;
mod watch;

use chuck_store::{Ledger, Settings};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use tty::fail;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
Chuck does what you want on your computer: tell it what, and it does it, checks it, and keeps going until it's done.

  chuck                        the window (where there is no screen: chuck chat)
  chuck \"what to do\"           do it (the same as chuck run)
  chuck chat [\"what to do\"]    a conversation in the terminal: one thing after another
  chuck open FILE… | DIR       the same as chuck, about these files or in this folder (chuck . works, too)
  chuck setup                  connect it to an AI (OpenRouter with its free models, DeepSeek, Claude, GPT, Gemini, Ollama…)

YOUR MACHINES
  chuck check [NAME]           what is wrong with a computer or phone, and what is fine (no AI, no cost)
  chuck fix [NAME] [\"what\"]    check it, then fix it
  chuck devices                every machine Chuck can reach: this one, saved ones, phones on USB
  chuck connect user@address [--name NAME] [--trust same|look|ask|full]    add a PC over SSH (alone: how to)
  chuck on NAME \"what to do\"   do it there
  chuck kit DIR                the checker on a USB stick, for a PC with no network; chuck check --read FILE reads what it found

JOBS
  chuck run [options] \"what to do\"
    -C, --dir DIR              the folder to work in (else where you are; your home is the whole computer)
    --full, --ask, --look, --no-limits    this time, whatever chuck access says
    --plan                     say how it would do it first, and change nothing until you say yes
    -i, --image FILE           show it a picture (again for more)
    --effort LEVEL             how hard it thinks this time: auto, off, low, medium, high, max
    --max-usd N                the most this job may spend
    -v, --verbose              show every command's output
    --json                     every step as a line of JSON, for a program that reads along; the last is the result
  chuck ask \"a question\"       an answer; nothing is changed
  chuck continue [\"and now…\"]  go on with the last conversation in this folder, or with a job that stopped
  chuck diff [-C DIR] [N]      what the last job changed in a folder, line by line
  chuck rewind [-C DIR] [--list | N]    put a folder back as it was before the last job
  chuck kept [N | drop N]      what it deleted or wrote over elsewhere, kept for a month: bring it back
  While it works: type to tell it more, Ctrl-C to stop it (twice: at once).

SKILLS (how-tos Chuck reads when a job needs one; many are built in)
  chuck skills [NAME]          those there are, or what one says; /NAME in a chat starts one
  chuck skills add owner/project [NAME]    let some in from GitHub (or an address, or a folder); --look only lists them
  chuck skills [remove | on | off] NAME    chuck skills update looks for newer ones
  chuck skills auto on|off     the one that fits a job is read by itself, or not

TOOL SERVERS (MCP: more tools for Chuck, such as your calendar, issues or databases)
  chuck mcp [NAME]             those there are and how they do, or the tools of one
  chuck mcp services           well-known ones (Notion, Todoist, Canva, GitLab …): chuck mcp add NAME puts one in
  chuck mcp add [NAME] ADDRESS [--key]    any other on the web; it says when you have to sign in, --key asks for its key
  chuck mcp add [NAME] [--env KEY=VALUE] COMMAND…    one that is a program on this computer
  chuck mcp import [NAME | all]    take over what Claude, Cursor, VS Code and others have set up
  chuck mcp [login | logout | remove | on | off] NAME
  chuck mcp [trust | ask] NAME    it may change things without asking, or not

SETTINGS (the window has the same ones)
  chuck models [NAME | auto]   the models on your account, or choose one
  chuck effort [LEVEL]         how hard the AI thinks: auto, off, low, medium, high, max (alone: what each means)
  chuck personality [conservative | off]
                               whether Chuck has views of his own when you ask for them
  chuck second [SERVICE [MODEL] | off]    another AI that takes over while the first can't answer, and is asked when it is stuck
  chuck second for [advice | outages | both]    only one of these, or both
  chuck key [SERVICE]          save an API key
  chuck access [-C DIR]        what Chuck may do without asking; and then one of these to change it:
    full                       everything; it asks only before what nothing brings back (how it starts)
    no-limits                  everything, never asking: a mistake can wipe a disk
    ask                        it shows you each change to the computer first
    look                       nothing is changed
  chuck access mail [on|off]   whether jobs may read your mail and calendar without asking
  chuck voice [install|say …]  speaking and listening
  chuck doctor                 check everything Chuck itself depends on
  chuck bench [--max-usd N]    try your AI out: twelve small jobs with one right end each (costs a few cents)
  chuck cost                   what was spent, day by day
    chuck cost day 2           stop at $2 a day (or job, or month); chuck cost day off takes that away
  chuck export [FILE] [--keys]    settings, memory, conversations, how-tos in one file, for another computer or to be safe
  chuck import FILE            take in what chuck export packed; what is here already stays
  chuck update                 get the newest version
  chuck version                which one this is

LATER, BY ITSELF
  chuck remind 'friday at 9: call the bank'    a reminder; needs no AI
  chuck job 'every sunday at 19: tidy my Downloads' [-C DIR]    a job done by itself then
  chuck daemons [rm N | pause N | resume N]    those there are
  chuck inbox [read]           what they reported
  chuck watch [on | off]       reminders, watchers and scheduled jobs with the window closed, from login on
  chuck ledger [N]             the last commands jobs ran, and whether the record is whole

EXIT STATUS
  0                            done or answered (check: nothing broken)
  1                            failed (check: something is broken)
  2                            not finished, with what is missing";

/// Which of the builds this is, for the installer and whoever asks for the version.
fn kind() -> &'static str {
    #[cfg(feature = "window")]
    return if chuck_ui::own_gtk().is_some() { " (portable)" } else { "" };
    #[cfg(not(feature = "window"))]
    " (terminal)"
}

/// What HELP says about one command: its lines, and those that go on about it.
fn help_for(verb: &str) -> Option<String> {
    let verb = match verb { "model" => "models", "device" | "disconnect" => "devices", "skill" => "skills", "think" | "thinking" => "effort", "version" => return None, v => v };
    let about = |l: &str| l.split("chuck ").skip(1).any(|r| r.split(|c: char| !c.is_ascii_lowercase()).next() == Some(verb));
    let mut o = String::new();
    let mut on = false;
    for l in HELP.lines().skip(1) {
        let deeper = l.starts_with("    ");
        on = if deeper { on } else { l.starts_with("  chuck ") && about(l) };
        if on {
            o.push_str(l);
            o.push('\n');
        }
    }
    (!o.is_empty()).then(|| format!("{o}\nchuck help says what else there is."))
}

/// A page of help, as it looks best here.
fn page(text: &str) -> String {
    look::help(text, 31, look::wide(), &look::style())
}

/// `chuck update --help` asks about it; it doesn't update.
fn asks_for_help(args: &[String]) -> Option<String> {
    let verb = args.first().filter(|v| !v.contains(' '))?;
    args[1..].iter().take_while(|a| *a != "--").any(|a| a == "--help" || a == "-h").then(|| help_for(verb).unwrap_or_else(|| HELP.into()))
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

fn ago(at: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let s = (now - at).max(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        86_400..=172_799 => "yesterday".into(),
        _ => format!("{} days ago", s / 86_400),
    }
}

/// "2026-12-23T13:26:19+0000", as a person says it. (A year other than this one is told.)
fn when(ts: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let part = |a: usize, b: usize| ts.get(a..b).and_then(|p| p.parse::<usize>().ok());
    let (Some(d), Some(m), Some(t)) = (part(8, 10), part(5, 7).and_then(|m| MONTHS.get(m.wrapping_sub(1))), ts.get(11..19)) else { return ts.to_string() };
    let year = if ts.starts_with(&chuck_store::ledger::local_stamp("%Y")) { String::new() } else { format!(" {}", &ts[..4]) };
    format!("{d:>2} {m}{year} {t}")
}

/// `chuck diff [-C DIR] [N | <sha>]`: what is different in the folder since before the last job. None: that isn't what
/// was meant (`chuck diff the two reports`).
fn cmd_diff(args: &[String]) -> Option<i32> {
    let (mut dir, mut target) = (PathBuf::from("."), None);
    let mut l = args.iter();
    while let Some(a) = l.next() {
        match a.as_str() {
            "-C" | "--dir" => dir = PathBuf::from(l.next().unwrap_or_else(|| fail("-C needs a folder"))),
            t if target.is_none() && (t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()) || t.len() >= 7 && t.chars().all(|c| c.is_ascii_hexdigit())) => target = Some(t),
            _ => return None,
        }
    }
    let sh = chuck_store::Shadow::new(&dir, &chuck_store::checkpoint::default_store()).unwrap_or_else(|e| fail(&e.to_string()));
    let pts = sh.points(40);
    let changed = |p: &chuck_store::checkpoint::Point| sh.diff_since(&p.sha, 2_000_000).unwrap_or_else(|e| fail(&e.to_string()));
    // (the last job that changed something: one after it may only have answered a question)
    let last = || pts.iter().filter(|p| target.is_none() && p.is_before_a_job()).take(12).map(|p| (p, changed(p))).find(|(_, d)| !d.trim().is_empty());
    let Some((p, d)) = last().or_else(|| point(&pts, target).map(|p| (p, changed(p)))) else {
        look::say(&if pts.is_empty() { format!("No job has changed anything in {} yet.", sh.work.display()) } else { fail("no such point: `chuck rewind --list` shows them") });
        return Some(0);
    };
    if d.trim().is_empty() {
        eprintln!("Nothing is different in {} since {} ({}).", look::tilde(&sh.work), ago(p.at), p.said());
        return Some(0);
    }
    look::say_diff(&d);
    if std::io::stdout().is_terminal() {
        println!("\n{}", look::style().dim(&format!("Since {} ({}). To put it back:  chuck rewind -C {} {}", ago(p.at), p.said(), look::typed(&sh.work), &p.sha[..10])));
    }
    Some(0)
}

/// The point that is meant: by its number in the list, by its name, or the one before the last job.
fn point<'a>(pts: &'a [chuck_store::checkpoint::Point], target: Option<&str>) -> Option<&'a chuck_store::checkpoint::Point> {
    match target {
        None => pts.iter().find(|p| p.is_before_a_job()),
        Some(t) if t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()) => t.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| pts.get(n)),
        Some(t) => pts.iter().find(|p| p.sha.starts_with(t)),
    }
}

/// `chuck rewind [-C DIR] [--list | N | <sha>]`: the folder back to before
/// the last job (or to checkpoint N, newest = 1). Undoable: it says how.
fn cmd_rewind(args: &[String]) -> i32 {
    let mut dir = PathBuf::from(".");
    let mut target: Option<String> = None;
    let mut list = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-C" | "--dir" => {
                i += 1;
                dir = PathBuf::from(args.get(i).unwrap_or_else(|| fail("-C needs a folder")));
            }
            "--list" | "-l" => list = true,
            w => target = Some(w.to_string()),
        }
        i += 1;
    }
    let sh = chuck_store::Shadow::new(&dir, &chuck_store::checkpoint::default_store())
        .unwrap_or_else(|e| fail(&e.to_string()));
    let pts = sh.points(40);
    if pts.is_empty() {
        look::say(&format!("There is nothing to go back to for {} yet: Chuck keeps a point before every step that changes it.", sh.work.display()));
        return 0;
    }
    if list {
        let st = look::style();
        for (n, p) in pts.iter().enumerate().take(20) {
            let differ = match sh.changed_since(&p.sha).len() { 0 if sh.is_as_it_was(&p.sha) => "as it is now".to_string(), 0 => "only what git ignores is different now".into(), 1 => "1 file is different now".into(), k => format!("{k} files are different now") };
            println!("{}", look::row(&format!("{:>3}  {:<13}", n + 1, ago(p.at)), &format!("{}  {}", p.said(), st.dim(&format!("{differ} · {}", &p.sha[..10]))), 20, look::wide()));
        }
        println!("\n{}", st.dim("chuck rewind N puts the folder back to one of them"));
        return 0;
    }
    let Some(p) = point(&pts, target.as_deref()) else { fail("no such checkpoint: `chuck rewind --list` shows them") };
    match sh.restore(&p.sha) {
        Ok((undo, changed)) => {
            look::say(&format!("{} is as it was {} ({}): {} put back.", sh.work.display(), match ago(p.at) { a if a == "just now" => "a moment ago".into(), a => a }, p.said(),
                               match changed.len() { 1 => "1 file".into(), n => format!("{n} files") }));
            if let Some(l) = sh.lost_said(&p.sha) {
                look::say(&l.replace('`', ""));
            }
            println!("To undo that:  chuck rewind -C {} {}", look::typed(&sh.work), &undo[..10]);
            0
        }
        Err(e) => fail(&e.to_string()),
    }
}

/// `chuck kept [N | drop N]`: what jobs deleted or wrote over outside a project; back to where it was, or gone for good.
fn cmd_kept(args: &[String]) -> i32 {
    use chuck_store::kept;
    let all = kept::list();
    let pick = |n: Option<&String>| n.and_then(|n| n.trim_start_matches('#').parse::<usize>().ok()).and_then(|n| n.checked_sub(1)).and_then(|n| all.get(n))
        .unwrap_or_else(|| fail(if all.is_empty() { "nothing is kept" } else { "chuck kept [N | drop N], with N as `chuck kept` numbers them" }));
    match args.first().map(String::as_str) {
        None | Some("--list" | "-l" | "list") => {}
        Some("drop") => {
            let k = pick(args.get(1));
            let said = k.said();
            let bytes = kept::let_go(&k.id).unwrap_or_else(|e| fail(&e));
            look::say(&format!("Gone for good: {said}. {} of disk free again.", kept::room(bytes)));
            return 0;
        }
        Some(_) => {
            let (done, not) = kept::back(&pick(args.first()).id).unwrap_or_else(|e| fail(&e));
            if !done.is_empty() {
                look::say(&format!("Back where it was: {}", done.iter().map(|p| kept::short(p)).collect::<Vec<_>>().join(", ")));
            }
            not.iter().for_each(|n| look::say(&format!("Not brought back: {n}")));
            return i32::from(!not.is_empty());
        }
    }
    if all.is_empty() {
        look::say("Nothing is kept. What Chuck deletes or writes over outside a project is, for a month; in a project there is `chuck rewind`.");
        return 0;
    }
    let st = look::style();
    for (n, k) in all.iter().enumerate() {
        println!("{}", look::row(&format!("{:>3}  {:<13}", n + 1, ago(k.at)), &format!("{}  {}", k.said(), st.dim(&format!("until {}", k.until()))), 20, look::wide()));
    }
    println!("\n{}", st.dim("chuck kept N brings one back; chuck kept drop N deletes it for good"));
    0
}

/// `chuck remind <when>: <what>` · `chuck job <when>: <what>`: kept as it is, no AI asked now
fn cmd_later(kind: &str, args: &[String]) -> i32 {
    let mut args = args.to_vec();
    let mut folder = String::new();
    if let Some(i) = args.iter().position(|a| a == "-C" || a == "--dir").filter(|_| kind == "job") {
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| fail("-C needs a folder"));
        folder = chuck_win::names::real(&dir).unwrap_or_else(|e| fail(&format!("{dir}: {e}"))).display().to_string();
        args.drain(i..=i + 1);
    } else if kind == "job" {
        folder = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
    }
    let (when, what) = chuck_daemon::split_spec(&args.join(" "), chuck_daemon::now()).unwrap_or_else(|e| fail(&e));
    let mut reg = chuck_daemon::Registry::load(&chuck_daemon::Registry::default_path());
    let d = reg.add("", when, &what, &folder, kind, 150_000);
    look::say(&format!("{} {} is set, {}: {what}", if kind == "job" { "Job" } else { "Reminder" }, d.id(), chuck_daemon::describe(d.when())));
    if !chuck_daemon::always::is_on() {
        look::say(&format!("It {} while the Chuck window is open; `chuck watch on` makes that always.", if kind == "job" { "runs" } else { "comes" }));
    }
    0
}

/// `chuck daemons [rm N | pause N | resume N]`
fn cmd_daemons(args: &[String]) -> i32 {
    let mut reg = chuck_daemon::Registry::load(&chuck_daemon::Registry::default_path());
    if let Some(verb) = args.first() {
        let id = args.get(1).and_then(|n| n.trim_start_matches('#').parse::<i64>().ok())
            .unwrap_or_else(|| fail("chuck daemons [rm N | pause N | resume N], with N as `chuck daemons` numbers them"));
        let ok = match verb.as_str() {
            "rm" | "remove" => reg.remove(id),
            "pause" | "resume" => reg.enable(id, verb == "resume"),
            _ => fail("chuck daemons [rm N | pause N | resume N]"),
        };
        if !ok {
            fail(&format!("there is no {id} here"));
        }
    }
    if reg.items.is_empty() {
        look::say("No reminders, watchers or scheduled jobs. Ask for one: chuck \"remind me at 17:30 to call the bank\", \
                  \"every morning at 8, sort my Downloads folder\".");
        return 0;
    }
    let st = look::style();
    let all: Vec<(String, String)> = reg.items.iter().map(|d| (format!("{:>3}  {:<9}", d.id(), d.sort()),
        format!("{}{}  {}", d.name(), if d.enabled() { "" } else { " (paused)" }, st.dim(&chuck_daemon::describe(d.when()))))).collect();
    println!("{}\n", look::rows(&all, look::wide()));
    look::say(&st.dim(&format!("Reports go to `chuck inbox`. {}", if chuck_daemon::always::is_on() { "They run in the background, from login on." } else {
        "They run while the Chuck window is open; `chuck watch on` runs them always." })));
    0
}

/// `chuck inbox [read]`
fn cmd_inbox(arg: Option<&str>) -> i32 {
    let mut ib = chuck_daemon::Inbox::load(&chuck_daemon::Inbox::default_path(), 200);
    if arg == Some("read") {
        ib.mark_read();
        println!("Marked read.");
        return 0;
    }
    if ib.items.is_empty() {
        println!("The inbox is empty.");
        return 0;
    }
    let st = look::style();
    for it in ib.items.iter().rev().take(20) {
        let s = |k: &str| it.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let t = it.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
        let new = if it.get("unread").and_then(|v| v.as_bool()) == Some(true) { st.accent("●") } else { " ".into() };
        look::say(&format!("{new} {}  {}\n{}\n", st.bold(&s("daemon")), st.dim(&[chuck_store::ledger::stamp_at(t, "%a %-d %b, %H:%M"), s("why")].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ")),
                           (if st.color { md::whole(s("report").trim(), look::wide().saturating_sub(2).max(22)) } else { s("report").trim().to_string() }).trim_end().lines().map(|l| format!("  {l}").trim_end().to_string()).collect::<Vec<_>>().join("\n")));
    }
    println!("{}", st.dim(&if ib.unread() > 0 { format!("{} unread · `chuck inbox read` marks them read", ib.unread()) } else { "All read.".into() }));
    0
}

fn cmd_ledger(n: usize) -> i32 {
    let l = Ledger::at(&Ledger::default_path());
    let v = l.verify();
    let st = look::style();
    if v.ok && v.count == 0 {
        look::say(&format!("Nothing is recorded yet.  {}", st.dim(&look::tilde(&l.path))));
        return 0;
    }
    look::say(&format!("{} {}  {}", if v.ok { st.good("✓") } else { st.bad("✗") }, match v.count { 1 => "1 command on record".into(), n => format!("{n} commands on record") },
                       st.dim(&format!("{} · {}", v.message, look::tilde(&l.path)))));
    println!();
    let all = l.read_all();
    for e in all.iter().skip(all.len().saturating_sub(n)) {
        let rc = e.get("rc").and_then(|x| x.as_i64()).unwrap_or(-1);
        let mark = if rc == 0 { st.good("✓") } else { st.bad("✗") };
        let cmd: String = e.get("command").and_then(|x| x.as_str()).unwrap_or("").chars().take(200).collect();
        let when = when(e.get("ts").and_then(|x| x.as_str()).unwrap_or("?"));
        println!("{}", look::row(&format!("{mark} {}", st.dim(&when)), &format!("{}{}", cmd.trim().replace('\n', " ⏎ "), if rc == 0 { String::new() } else { st.bad(&format!("  (ended with {rc})")) }),
                                 edit::width(&when) + 4, look::wide()));
    }
    if v.ok { 0 } else { 1 }
}

/// How the voice stands, or (`install`) set it up.
fn cmd_voice(arg: Option<&str>, rest: &[String]) -> i32 {
    let s = Settings::load();
    let status = |s: &Settings| {
        let (voice, ear, prefs) = (chuck_voice::Voice::new(), chuck_voice::Ear::from(s), chuck_voice::Prefs::from(s));
        println!("{}", look::rows(&[("Speaking".into(), voice.status(&prefs)), ("Listening".into(), ear.status(s.str("mic_command").unwrap_or("")))], look::wide()));
        if !ear.ready() || !matches!(voice.engine_for(&prefs), Some("veteran" | "kokoro" | "piper")) {
            look::say("\nWhat is missing is set up with: chuck voice install");
        }
    };
    match arg {
        None | Some("status") => {
            status(&s);
            0
        }
        // (for the installer: is there anything left to set up?)
        Some("ready") => {
            let (voice, ear) = (chuck_voice::Voice::new(), chuck_voice::Ear::from(&s));
            let ready = ear.ready() && matches!(voice.engine_for(&chuck_voice::Prefs::from(&s)), Some("veteran" | "kokoro" | "piper"));
            println!("{}", if ready { "The voice is set up." } else { "The voice isn't set up yet: chuck voice install" });
            i32::from(!ready)
        }
        Some("install") => {
            let tty = std::io::stdout().is_terminal();
            let say = |m: &str| {
                if tty && m.starts_with("Downloading") {
                    print!("\r\x1b[K  {m}");
                } else {
                    println!("{}  {m}", if tty { "\r\x1b[K" } else { "" });
                }
            };
            // (`chuck voice install german croatian`: those voices too, or just those)
            let said = if rest.is_empty() { chuck_voice::install::all(&chuck_voice::Ear::from(&s), &say) } else {
                rest.iter().map(|l| chuck_voice::install::a_language(l, &say)).collect()
            };
            for r in &said {
                match r {
                    Ok(m) => say(&format!("✓ {m}")),
                    Err(e) => say(&format!("✗ {e}")),
                }
            }
            status(&s);
            i32::from(said.iter().any(|r| r.is_err()))
        }
        Some("say") => {
            let p = chuck_voice::Prefs::from(&s);
            let voice = chuck_voice::Voice::new();
            let text = if rest.is_empty() { std::io::read_to_string(std::io::stdin()).unwrap_or_default() } else { rest.join(" ") };
            if text.trim().is_empty() { fail("say what, in quotes: chuck voice say \"good morning\"") }
            let n = voice.speak(&text, &p);
            let mut said = String::new();
            while voice.speaking(n) {
                std::thread::sleep(std::time::Duration::from_millis(50));
                if let Some(d) = voice.doing().filter(|d| *d != said && std::io::stderr().is_terminal()) {
                    eprint!("\r\x1b[K{d}");
                    said = d;
                }
            }
            if !said.is_empty() {
                eprint!("\r\x1b[K");
            }
            let trouble = voice.trouble(n);
            voice.shutdown();
            match trouble {
                Some(why) => fail(&format!("can't read that aloud: {why}")),
                None => 0,
            }
        }
        Some(other) => fail(&format!("chuck voice: unknown `{other}` (status, install, install <language>, install veteran, say <words>)")),
    }
}

/// glibc keeps a pool of memory for every thread that asks, eight per core,
/// and gives little of it back: with a thread per job and per model call that
/// adds up. Two are plenty for a program that mostly waits.
fn thrifty() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: called before any other thread exists; it only sets a number
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
    }
}

/// `chuck open FILE… | DIR`, `chuck .`: Chuck where they are, with the files in the message box.
fn open(args: &[String]) -> i32 {
    let all: Vec<PathBuf> = args.iter().map(|a| Path::new(a).real().unwrap_or_else(|_| fail(&format!("there is no {a}")))).collect();
    let home = home();
    let (folder, files) = if all.is_empty() { (None, vec![]) } else { let o = chuck_tools::named::opened(&all, &home.real().unwrap_or(home)); (Some(o.0), o.1) };
    #[cfg(feature = "window")]
    if on_a_screen() {
        return chuck_ui::run(chuck_ui::Options { folder, files, ..chuck_ui::Options::default() });
    }
    #[cfg(all(windows, not(feature = "window")))]
    if the_window(args) {
        return 0;
    }
    let typed = folder.as_ref().filter(|_| !files.is_empty()).map(|d| files.iter().map(|f| chuck_tools::named::called(d, f)).collect::<Vec<_>>().join(" ") + " ");
    job::chat_about(&folder.map_or(vec![], |d| vec!["-C".into(), d.display().to_string()]), typed)
}

/// Is there a screen a window can open on? (On Windows there always is, but for one who came in through SSH.)
#[cfg(feature = "window")]
fn on_a_screen() -> bool {
    if cfg!(windows) {
        return std::env::var_os("SSH_CONNECTION").is_none();
    }
    std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// The window, about these. False: there is none here (or nobody who could see it).
#[cfg(all(windows, not(feature = "window")))]
fn the_window(about: &[String]) -> bool {
    let Some(w) = chuck_win::with_a_window().filter(|_| std::env::var_os("SSH_CONNECTION").is_none()) else { return false };
    let mut c = std::process::Command::new(w);
    c.args(about.first().map(|_| "open")).args(about);
    chuck_win::process::CommandExt::start_to_stay(&mut c).is_ok()
}

fn main() {
    // (on Windows he is his own loudspeaker and microphone, and makes the terminal a program asks for)
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
        if let Some(code) = chuck_win::audio::called(&args).or_else(|| chuck_win::pty::called(&args)) {
            std::process::exit(code);
        }
    }
    thrifty();
    chuck_tools::path::complete();
    chuck_runtime::keep_private();
    chuck_store::crashlog::install();
    chuck_store::whole::only_files();
    chuck_runtime::setup::migrate();
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let verb = args.first().filter(|a| a.len() < 12 && a.chars().all(|c| c.is_ascii_lowercase()));
    chuck_tools::call_myself(&verb.map_or("chuck".into(), |v| format!("chuck\0{v}")));
    let word = |i: usize| args.get(i).map(String::as_str);
    if let Some(h) = asks_for_help(&args) {
        println!("{}", page(&h));
        out::end(0);
    }
    #[cfg(feature = "window")]
    let screen = on_a_screen();
    let code = match word(0) {
        Some("run") => job::run_cmd(&args[1..], false),
        Some("continue") => job::run_cmd(&args[1..], true),
        Some("chat") => job::chat_cmd(&args[1..]),
        Some("ask") => {
            let mut a = job::parse_run(&args[1..], true).unwrap_or_else(|e| fail(&e));
            if a.task.is_empty() { fail("say what to ask, in quotes: chuck ask \"which of my folders are the biggest?\"") }
            a.access = Some(chuck_sandbox::Access::ReadOnly);
            job::run(a, false)
        }
        Some("open") => open(&args[1..]),
        Some("setup") => i32::from(!connect::setup_cmd(word(1))),
        Some("key") => {
            connect::key_cmd(word(1));
            0
        }
        Some("models" | "model") => {
            connect::models_cmd(word(1));
            0
        }
        Some("effort" | "think" | "thinking") if args.len() <= 2 => {
            connect::effort_cmd(args.get(1).map(String::as_str));
            0
        }
        Some("personality") if args.len() <= 2 => connect::personality_cmd(word(1)).map_or_else(|e| fail(&e), |()| 0),
        Some("second") if connect::is_second(&args[1..]) => {
            connect::second_cmd(&args[1..]);
            0
        }
        Some("access") => {
            let dir = args.iter().position(|a| a == "-C" || a == "--dir").map(|i| {
                let d = PathBuf::from(args.get(i + 1).unwrap_or_else(|| fail("-C needs a folder")));
                d.real().unwrap_or_else(|e| fail(&format!("{}: {e}", d.display())))
            });
            connect::access_cmd(word(1).filter(|w| !w.starts_with('-')), word(2).filter(|w| !w.starts_with('-') && word(1) == Some("mail")), dir.as_deref());
            0
        }
        Some("check") => devices::check_cmd(&args[1..]),
        Some("devices" | "device") => devices::devices_cmd(&args[1..]),
        Some("connect") => devices::connect_cmd(&args[1..]),
        Some("disconnect") => devices::devices_cmd(&[vec!["remove".to_string()], args[1..].to_vec()].concat()),
        Some("kit") => devices::kit_cmd(word(1)),
        Some("fix") => {
            let mut a = job::parse_run(&args[1..], true).unwrap_or_else(|e| fail(&e));
            if !args.iter().any(|x| x == "-C" || x == "--dir") {
                a.dir = home();
            }
            match devices::fix_task(&a.task.split_whitespace().map(String::from).collect::<Vec<_>>()) {
                Some(t) => job::run(job::RunArgs { task: t, ..a }, false),
                None => 0,
            }
        }
        Some("on") => {
            let d = devices::find(Some(word(1).unwrap_or_else(|| fail("chuck on NAME \"what to do\""))));
            let mut a = job::parse_run(&args[2..], false).unwrap_or_else(|e| fail(&e));
            if !args.iter().any(|x| x == "-C" || x == "--dir") {
                a.dir = home();
            }
            a.task = d.ask(&a.task);
            job::run(a, false)
        }
        Some("diff") => cmd_diff(&args[1..]).unwrap_or_else(|| job::run_cmd(&args, false)),
        Some("rewind") => cmd_rewind(&args[1..]),
        Some("kept") => cmd_kept(&args[1..]),
        Some("skills" | "skill") => skills::cmd(&args[1..]),
        Some("mcp") => mcp::cmd(&args[1..]),
        Some("bench") => job::bench(&args[1..]),
        Some("cost") if args.get(1).is_none_or(|a| args.len() < 4 && cost::limit(a).is_some()) => cost::cmd(&args[1..]).map_or_else(|e| fail(&e), |()| 0),
        Some("export") if moving::export_args(&args[1..]).is_some() => moving::export_args(&args[1..]).map_or(1, |(f, keys)| moving::export(f.as_deref(), keys)),
        Some("import") if moving::import_args(&args[1..]).is_some() => moving::import_args(&args[1..]).map_or(1, |(f, yes)| moving::import(f, yes)),
        Some("doctor") => {
            let folder = std::env::current_dir().ok();
            let mcp = chuck_mcp::Manager::new(chuck_mcp::config_path());
            if mcp.configured() {
                mcp.start_all();
            }
            let checks = chuck_runtime::doctor::run(folder.as_deref(), Some(&mcp));
            println!("{}", term::health(&chuck_runtime::doctor::health(&checks), &look::style()));
            mcp.stop_all();
            chuck_tools::close();
            i32::from(checks.iter().any(|k| k.state == chuck_runtime::doctor::State::Fail))
        }
        Some("update") => match chuck_runtime::update::check() {
            Err(e) => fail(&format!("couldn't ask GitHub: {e}")),
            Ok(chuck_runtime::update::Found::UpToDate(_)) => {
                println!("This is the newest Chuck that is ready ({VERSION}).{}", chuck_runtime::update::coming().map_or(String::new(), |c| format!("\n{}. Run this again then.", c.said())));
                0
            }
            Ok(chuck_runtime::update::Found::Newer { latest, .. } | chuck_runtime::update::Found::Unknown { latest }) => {
                println!("{} is out. This one is {VERSION}.", latest.name());
                match chuck_runtime::update::run(&mut |l| println!("  {l}")) {
                    Ok(()) => {
                        println!("Updated. Open Chuck again to use the new version.");
                        0
                    }
                    Err(e) => fail(&e),
                }
            }
        },
        Some("voice") => cmd_voice(args.get(1).map(String::as_str), args.get(2..).unwrap_or(&[])),
        Some(k @ ("remind" | "job")) => cmd_later(k, &args[1..]),
        Some("daemons") => cmd_daemons(&args[1..]),
        Some("watch") => watch::cmd(args.get(1).map(String::as_str)),
        Some("inbox") => cmd_inbox(args.get(1).map(String::as_str)),
        Some("ledger") => cmd_ledger(args.get(1).and_then(|n| n.parse().ok()).unwrap_or(15)),
        Some("version" | "--version" | "-V") => {
            println!("chuck {VERSION}{}", kind());
            0
        }
        // (the installer's: see settle.rs)
        #[cfg(all(unix, feature = "window"))]
        Some("settle") => settle::cmd(&args[1..]),
        #[cfg(feature = "window")]
        None if screen => chuck_ui::run(chuck_ui::Options::default()),
        #[cfg(all(windows, not(feature = "window")))]
        None if tty::is_tty() && the_window(&[]) => 0,
        None if tty::is_tty() => job::chat_cmd(&[]),
        None | Some("help" | "--help" | "-h") => {
            println!("{}", page(HELP));
            0
        }
        // files or folders: about those
        Some(w) if args.iter().all(|a| Path::new(a).exists()) && (args.len() == 1 || w.contains(['/', '.'])) => open(&args),
        // no command, but words: that's the task
        Some(w) if w.contains(' ') || (args.len() > 1 && !w.starts_with('-')) => job::run_cmd(&args, false),
        Some(w) if w.trim().is_empty() => fail("say what to do, in quotes: chuck \"find out why my wifi keeps dropping\""),
        Some(other) => {
            eprintln!("{}", md::fold(&format!("chuck: there is no command `{other}`. `chuck help` lists them; to have it do something, put it in quotes: chuck \"clean up my Downloads\""), look::wide()));
            1
        }
    };
    out::end(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_as_people_say_it() {
        let year = chuck_store::ledger::local_stamp("%Y");
        assert_eq!(when(&format!("{year}-03-04T09:06:19+0100")), " 4 Mar 09:06:19");
        assert_eq!(when("2019-12-23T13:26:19+0000"), "23 Dec 2019 13:26:19");
        assert_eq!((when("?"), when("2019-13-01T00:00:00")), ("?".into(), "2019-13-01T00:00:00".into()));
    }

    #[test]
    fn every_command_says_what_it_is_for() {
        let ask = |l: &str| asks_for_help(&l.split(' ').map(String::from).collect::<Vec<_>>());
        for v in ["run", "chat", "ask", "setup", "key", "models", "effort", "personality", "second", "access", "check", "devices", "disconnect", "connect", "kit", "fix", "on", "diff", "rewind", "kept", "skills", "mcp", "doctor", "bench", "cost", "export", "import", "update",
                  "voice", "remind", "job", "daemons", "watch", "inbox", "ledger", "continue"] {
            let h = ask(&format!("{v} --help")).unwrap();
            assert!(h.lines().count() < 14 && h.contains("chuck "), "{v}: {h}");
        }
        assert!(ask("run -h").unwrap().contains("--max-usd N") && ask("access --help").unwrap().contains("  look                       nothing is changed"));
        assert!(ask("run what does -- --help do").is_none() && ask("--help").is_none() && ask("fix my wifi").is_none());
    }
}
