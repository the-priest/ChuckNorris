//! An AI that writes its calls every way but the right one. Whatever it writes, one of two things happens:
//! it runs, or the AI hears that it didn't. It is never handed to the user as an answer, not even for a moment.

use chuck_model::{ChatRequest, Scripted};
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::Arc;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-tongues-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn text(m: &serde_json::Value) -> String {
    m["content"].as_str().unwrap_or("").to_string()
}

fn last_user(req: &ChatRequest) -> String {
    req.messages.iter().rev().find(|m| m["role"] == "user").map(text).unwrap_or_default()
}

/// All that a person could have seen or heard of the AI's words while the job ran.
struct Ran {
    outcome: Outcome,
    seen: Vec<ChatRequest>,
    shown: Vec<String>,
    dir: PathBuf,
}

fn run_with(name: &str, ask: &str, history: Vec<(&str, String)>, native: bool, model: Scripted) -> Ran {
    let dir = tmp(name);
    let model = Arc::new(model.chunk(3));
    let (tx, rx) = channel();
    let cfg = RuntimeConfig { store: dir.join("store"), access: chuck_sandbox::Access::Full, native_tools: native, check_facts: name == "deed", reasoning: chuck_model::Reasoning { budget: if name == "thinks" { 2048 } else { 0 }, ..Default::default() }, ..RuntimeConfig::default() };
    let rt = Runtime::new(model.clone(), cfg, Events(Some(tx)));
    let work = dir.join("Downloads");
    std::fs::create_dir_all(&work).unwrap();
    let mut job = Job::new(ask, &work);
    job.history = history.into_iter().map(|(w, t)| (w.to_string(), t)).collect();
    let r = rt.run(job);
    let shown = rx.try_iter().filter_map(|e| match e { Event::Said { text, .. } | Event::Typing { text, .. } => Some(text), _ => None }).collect();
    let seen = model.seen.lock().unwrap().clone();
    Ran { outcome: r.outcome, seen, shown, dir }
}

fn run(name: &str, ask: &str, replies: &[&str]) -> Ran {
    run_with(name, ask, Vec::new(), false, Scripted::new().replies(replies.iter().map(|r| r.to_string())))
}

impl Ran {
    fn answer(&self) -> &str {
        match &self.outcome {
            Outcome::Answered { text } => text,
            o => panic!("no answer: {o:?}"),
        }
    }

    /// What the AI was told after its reply number `n`.
    fn told(&self, n: usize) -> String {
        last_user(&self.seen[n + 1])
    }

    fn clean(&self, never: &[&str]) {
        for s in self.shown.iter().map(String::as_str).chain([self.answer()]) {
            for n in never {
                assert!(!s.contains(n), "shown: {s:?}\nholds {n:?}");
            }
        }
    }
}

impl Drop for Ran {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Kali, word for word: DeepSeek V4.1 Flash with two bars on either side of the mark.
#[test]
fn two_bars_as_seen_on_kali() {
    let first = "I'll check what's going on with your network.\n\n<｜｜DSML｜｜ calls>\n<｜｜DSML｜｜ invoke name=\"bash\">\n\
        <｜｜DSML｜｜ parameter name=\"command\" string=\"true\">echo KALI; echo NET-$((40+2))</｜｜DSML｜｜ parameter>\n</｜｜DSML｜｜ invoke>\n\
        <｜｜DSML｜｜ invoke name=\"bash\">\n<｜｜DSML｜｜ parameter name=\"command\" string=\"true\">echo SECOND-$((1+1))</｜｜DSML｜｜ parameter>\n\
        </｜｜DSML｜｜ invoke>\n</｜｜DSML｜｜ calls>";
    let r = run("kali", "why is my internet slow", &[first, "Your network is fine: it answered 42."]);
    assert!(r.told(0).contains("NET-42") && r.told(0).contains("SECOND-2"), "{}", r.told(0));
    assert_eq!(r.answer(), "Your network is fine: it answered 42.");
    r.clean(&["DSML", "invoke", "parameter", "echo KALI", "｜"]);
}

/// Arch, word for word: the tool's name on the line below the backticks, three blocks in a row.
#[test]
fn names_below_the_backticks_as_seen_on_arch() {
    let first = "I'll read the networking how-to and check the network first.\n\n```\nskill network\n```\n\n```\npc\ndevices\n```\n\n\
        ```\npc\nip -brief addr; echo \"---\"; echo ROUTE-$((40+2))\n```";
    let r = run("arch", "is my network okay", &[first, "Yes: everything is connected."]);
    let told = r.told(0);
    assert!(told.contains("ROUTE-42") && told.to_lowercase().contains("network"), "{told}");
    assert_eq!(r.answer(), "Yes: everything is connected.");
    r.clean(&["```", "skill network", "ip -brief", "echo ROUTE"]);
}

/// "what", said to an old conversation in which the calls were shown as the answer: the AI doesn't see them again as
/// its own good example.
#[test]
fn an_old_answer_full_of_dead_calls_is_no_example() {
    let old = "I'll check the network first.\n\n<｜｜DSML｜｜ calls>\n<｜｜DSML｜｜ invoke name=\"bash\">\n<｜｜DSML｜｜ parameter name=\"command\" \
        string=\"true\">ip addr</｜｜DSML｜｜ parameter>\n</｜｜DSML｜｜ invoke>\n</｜｜DSML｜｜ calls>";
    let arch = "I'll read the how-to first.\n\n```\nskill network\n```\n\n```\npc\ndevices\n```";
    for (n, old) in [old, arch].into_iter().enumerate() {
        let r = run_with(&format!("history{n}"), "what", vec![("user", "is my network okay".into()), ("assistant", old.into())], false,
                         Scripted::new().replies(["```bash\necho LINK-$((40+2))\n```", "The link is up."]));
        let first: String = r.seen[0].messages.iter().skip(1).map(text).collect();
        assert!(!first.contains("DSML") && !first.contains("\npc\ndevices"), "{first}");
        assert!(first.contains("first."), "its words are kept: {first}");
        assert!(r.told(0).contains("LINK-42"));
        assert_eq!(r.answer(), "The link is up.");
    }
}

/// Formats nobody has seen: none of them is an answer, and the AI hears that nothing ran.
#[test]
fn a_format_nobody_knows_is_never_an_answer() {
    for (n, odd) in [
        "Let me look.\n\n<|do|>bash: ls -la<|od|>",
        "Checking.\n<run_command>ls -la</run_command>",
        "<action>bash</action>\n<action_input>ls -la</action_input>",
        "Checking the network.\n\n[bash] ls -la",
        "⟦bash⟧ ls -la",
        "Let me look.\n@bash ls -la",
        "bash>> ls -la",
        "bash::ls -la",
        "Looking.\n{{call bash \"ls -la\"}}",
        "<exec lang=\"sh\">ls -la</exec>",
        "[TOOL_REQUEST] bash ls -la [END_TOOL_REQUEST]",
        "Let me check.\n<｜tool▁request｜>bash\nls -la<｜tool▁request▁end｜>",
        "<my:tool_run id=\"3\">ls -la</my:tool_run>",
    ].iter().enumerate() {
        let r = run(&format!("odd{n}"), "is my network okay", &[odd, "```bash\necho IT-$((40+2))\n```", "All fine."]);
        assert!(r.seen.len() > 1, "taken for the answer: {odd}");
        assert!(r.told(0).contains("NOTHING RAN") || r.told(0).contains("NOT run") || r.told(0).contains("exit 0"), "{odd}\n-- told: {}", r.told(0));
        assert_eq!(r.answer(), "All fine.", "{odd}");
        r.clean(&["ls -la", "<|", "⟦", "{{"]);
    }
}

/// Nothing but commands in a block that has no name: they were meant to run. Not where commands were asked for.
#[test]
fn bare_commands_are_no_answer() {
    for (n, odd) in ["```\nls -la /etc | head -3\n```", "I'll check the network first.\n\n```\nuname -a\n```\n\n```\ndf -h\n```", "```console\n$ uname -a\n```"].iter().enumerate() {
        let r = run(&format!("bare{n}"), "is my network okay", &[odd, "```bash\necho IT-$((40+2))\n```", "All fine."]);
        assert_eq!(r.answer(), "All fine.", "{odd}");
        let said: String = r.told(0);
        assert!(said.contains("NOTHING RAN"), "{said}");
    }
    let list = "```\nls -la\n```";
    assert_eq!(run("asked", "which command lists all files?", &[list]).answer(), list);
    let shells = "Your shells:\n\n```\nbash\nzsh\n```\n\nBoth are up to date.";
    assert_eq!(run("shells", "what shells do I have installed", &["```bash\necho x\n```", shells]).answer(), shells);
}

/// It really was an answer, about such things: it comes through, whole, and the job doesn't argue forever.
#[test]
fn an_answer_about_such_formats_comes_through() {
    let about = "DeepSeek marks a call like this:\n\n```text\n<｜｜DSML｜｜ calls>\n<｜｜DSML｜｜ invoke name=\"bash\">\n```\n\nThe mark `<|python_tag|>` is Llama's, and `<invoke>` is Claude's.";
    let r = run("about", "how do models mark tool calls?", &[about]);
    assert_eq!(r.answer(), about);
    // unquoted: asked once or twice, then believed
    let loose = "Maven's plugin reads its settings from the <exec> element of the pom, and <arguments> holds the list.";
    let r = run("loose", "how do I pass arguments to exec-maven-plugin?", &[loose, loose, loose]);
    assert_eq!(r.answer(), loose);
    assert!(r.seen.len() <= 3, "{} calls", r.seen.len());
}

/// Wrong again and again: it is stopped, its broken replies are thrown out of the conversation, it hears how it is
/// done in plain words, and is offered the other way of calling. Then it goes on where it was.
#[test]
fn an_ai_that_keeps_getting_it_wrong_is_set_straight() {
    let bad = |n: u32| format!("Trying {n}.\n<|do_it|>bash: ls{n} -la<|end_it|>");
    let r = run("straight", "is there a file called x", &[
        "```bash\necho BEFORE-$((40+2))\n```", &bad(1), &bad(2), &bad(3), &bad(4), "```bash\necho NOW-$((40+2))\n```", "It is there."]);
    assert_eq!(r.answer(), "It is there.");
    assert!(r.told(5).contains("NOW-42"));
    let all: String = r.seen.last().unwrap().messages.iter().skip(1).map(text).collect();
    assert!(!all.contains("do_it") && !all.contains("Trying 2"), "its broken replies are gone: {all}");
    assert!(all.contains("BEFORE-42"), "what it had done is kept: {all}");
    assert!(r.told(2).contains("STOP. 2 replies in a row"), "{}", r.told(2));
    assert!(r.told(4).contains("STOP. 4 replies in a row"), "{}", r.told(4));
    assert!(r.seen[2].tools.is_none() && r.seen[4].tools.is_some(), "the other way of calling is offered");
    r.clean(&["do_it", "Trying"]);
}

/// Never right at all: the job ends, and says why; it doesn't go on forever, and none of it is taken for the answer.
#[test]
fn an_ai_that_never_gets_it_right_ends_the_job_with_words() {
    let r = run_with("never", "make a file called x", Vec::new(), false, Scripted::new().respond(|_| "Sure!\n<|do_it|>bash: touch x<|end_it|>".into()));
    let Outcome::Paused { gaps } = &r.outcome else { panic!("{:?}", r.outcome) };
    assert!(gaps.iter().any(|g| g.contains("can't run")), "{gaps:?}");
    assert!(r.seen.len() < 60, "{} calls", r.seen.len());
    assert!(r.shown.iter().all(|s| !s.contains("do_it")), "{:?}", r.shown);
}

/// "I'll do it now." and nothing done, over and over: it isn't let go with that.
#[test]
fn announcing_is_not_doing() {
    let r = run("announce", "is there a file called x", &["I'll look for the file now.", "Sure, let me check the folder now.", "Let me look into it now.",
        "```bash\necho LOOKED-$((40+2))\n```", "It's there."]);
    assert_eq!(r.answer(), "It's there.");
    assert!(r.told(3).contains("LOOKED-42"));
}

/// The same with functions on: what comes as text is read all the same.
#[test]
fn functions_on_and_text_all_the_same() {
    let r = run_with("native", "why is my internet slow", Vec::new(), true, Scripted::new().replies([
        "Checking.\n<｜｜DSML｜｜ calls>\n<｜｜DSML｜｜ invoke name=\"bash\">\n<｜｜DSML｜｜ parameter name=\"command\" string=\"true\">echo NET-$((40+2))</｜｜DSML｜｜ parameter>\n</｜｜DSML｜｜ invoke>\n</｜｜DSML｜｜ calls>",
        "```\npc\necho BELOW-$((40+2))\n```", "Fine."]));
    assert!(r.told(0).contains("NET-42"), "{}", r.told(0));
    assert!(r.told(1).contains("BELOW-42"), "{}", r.told(1));
    assert_eq!(r.answer(), "Fine.");
    r.clean(&["DSML", "```"]);
}

/// Inside ```done```, beside an answer, and as the summary.
#[test]
fn no_mark_gets_into_the_summary() {
    let r = run("beside", "is my network okay", &[
        "Your network is fine.\n\n<｜｜DSML｜｜ calls>\n<｜｜DSML｜｜ invoke name=\"bash\">\n<｜｜DSML｜｜ parameter name=\"command\" string=\"true\">echo NET-$((40+2))</｜｜DSML｜｜ parameter>\n</｜｜DSML｜｜ invoke>\n</｜｜DSML｜｜ calls>",
        "It is fine, and answered.<｜end▁of▁sentence｜>"]);
    assert!(r.told(0).contains("NET-42"));
    assert_eq!(r.answer(), "It is fine, and answered.");
}

/// Thoughts that a server hands out with the reply are neither shown nor run, and a reply that is nothing else is asked for again.
#[test]
fn thoughts_are_neither_shown_nor_run() {
    let r = run("thoughts", "is my network okay", &["<think>\nMaybe:\n```bash\necho NEVER-$((40+2))\n```\nNo, simpler.\n</think>\n```bash\necho NET-$((40+2))\n```",
        "<think>All good then.</think>", "It is fine."]);
    assert!(r.told(0).contains("NET-42") && !r.told(0).contains("NEVER-42"), "{}", r.told(0));
    assert!(r.told(1).contains("your reply was empty"), "{}", r.told(1));
    assert_eq!(r.answer(), "It is fine.");
    r.clean(&["think", "NEVER", "All good then"]);
}

/// It only looked, and says it did something: it hears that nothing was done.
#[test]
fn a_deed_that_never_happened_is_no_answer() {
    let r = run("deed", "restart my network service", &["```bash\necho LOOKED-$((40+2))\n```", "Done! I've restarted NetworkManager.", "I couldn't restart it: this account may not."]);
    assert!(r.told(1).contains("nothing you ran in this job changed anything"), "{}", r.told(1));
    assert_eq!(r.answer(), "I couldn't restart it: this account may not.");
    r.clean(&["I've restarted"]);
}

/// A server that files the reply under "thoughts" (its reader of thoughts is on, the thinking is off): that is the reply.
#[test]
fn a_reply_filed_under_thoughts_is_still_the_reply() {
    let r = run("filed", "is my disk full?", &["@thought\nI'll look.\n```bash\necho FREE-$((40+2))\n```",
        "@thought\n<｜｜DSML｜｜ calls>\n<｜｜DSML｜｜ invoke name=\"bash\">\n<｜｜DSML｜｜ parameter name=\"command\" string=\"true\">echo AGAIN-$((40+2))</｜｜DSML｜｜ parameter>\n</｜｜DSML｜｜ invoke>\n</｜｜DSML｜｜ calls>",
        "@thought\nYour disk is half empty.", "@thought\nYour disk is half empty."]);
    assert!(r.told(0).contains("FREE-42") && r.told(1).contains("AGAIN-42"), "{}\n{}", r.told(0), r.told(1));
    assert_eq!(r.answer(), "Your disk is half empty.");
    r.clean(&["DSML", "```"]);
}

/// With thinking on, thoughts are thoughts: a block in them is a plan. Only a call in the AI's own format, with nothing said besides, is one.
#[test]
fn what_it_only_thinks_of_doing_isnt_done() {
    // (it thinks at the start of a job, so each stands at the start of one)
    let r = run("thinks", "look around", &["@thought\nShould I run this?\n```bash\necho PLANNED-$((40+2))\n```\nHm.", "All quiet."]);
    assert!(!r.told(0).contains("PLANNED-42"), "{}", r.told(0));
    r.clean(&["```", "Should I"]);
    let r = run("thinks", "look around", &["@thought\nI will run it now.\n<｜｜DSML｜｜ calls>\n<｜｜DSML｜｜ invoke name=\"bash\">\n<｜｜DSML｜｜ parameter name=\"command\" string=\"true\">echo CALLED-$((40+2))</｜｜DSML｜｜ parameter>\n</｜｜DSML｜｜ invoke>\n</｜｜DSML｜｜ calls>",
        "All quiet."]);
    assert!(r.told(0).contains("CALLED-42"), "{}", r.told(0));
    assert_eq!(r.answer(), "All quiet.");
    r.clean(&["DSML", "```", "I will run"]);
}
