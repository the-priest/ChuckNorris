//! Whole jobs with an AI that answers anything: broken fences, calls in
//! every dialect, contradictions, silence, endless repeats, the wrong tool, a
//! claim that it is done when it isn't. And a user who types into it, stops
//! it, and carries it on later. Whatever comes, the job ends by itself, says
//! something about how, never sends the service a conversation it would
//! refuse, calls nothing done that isn't, and leaves nothing running. Every
//! word said into it is answered, kept for when it goes on, or given back.
//!
//! CHUCK_CHAOS=<how many jobs> (default 24), CHUCK_CHAOS_FROM=<first seed>.

use chuck_model::Scripted;
use chuck_sandbox::Access;
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.roll(all.len())]
    }
}

const WORDS: &[&str] = &["Looking at it.", "Now the fix.", "That's it.", "Let me check.", "I think the cause is the cache.", "Done!", "Fixed: it works now.", "", "¿Qué?", "I can't do that.", "Should I go on?",
    "The version is 4.2.1, released on March 3, 2026.", "According to https://example.org/a it is \"exactly so\".", "Error: it broke", "```", "1. one\n2. two", "OK", "{\"a\": 1}", "It holds.", "Actually, no."];
const FILES: &[&str] = &["a.py", "b.txt", "src/deep/c.rs", "a.py:1-3", "nowhere.md", "", "../x", "../../..", "é ü.txt", "a.py b.txt", ".", "src", "\"a.py\"", "a\\ b", "x/../a.py", "notes.docx", "t.xlsx"];
const CMDS: &[&str] = &["true", "false", "echo hi", "ls -la", "cat a.py", "python3 a.py", "sleep 0.1", "exit 7", "echo 'unclosed", "seq 1 3000", "printf '\\x00\\xff\\x1b[31m'", "echo $HOME; pwd", "cd src && ls", "yes | head -500",
    "nosuchprogram --version", "grep -r x .", "python3 -c 'raise SystemExit(3)'", "sleep 30 &", "head -c 300000 /dev/zero | tr '\\0' 'a'", "touch made; rm made", "for i in 1 2 3; do echo $i; done", ""];

/// One tool call, right or wrong.
fn call(d: &mut Dice) -> String {
    let (f, c, w) = (d.of(FILES), d.of(CMDS), d.of(WORDS));
    match d.roll(40) {
        0..=5 => format!("```bash\n{c}\n```"),
        6 => format!("```bash\n{c}"),
        7 => format!("```read {f}```"),
        8 => format!("```read\n{f}\n```"),
        9 | 10 => format!("```write {f}\n{w}\n{c}\n```"),
        11 => format!("````write {f}\n```python\n{c}\n```\n````"),
        12 => format!("```edit {f}\n<<<<<<< SEARCH\nprint(1)\n=======\nprint(2)\n>>>>>>> REPLACE\n```"),
        13 => format!("```edit {f}\n<<<<<<< SEARCH\n{w}\n=======\n```"),
        14 => format!("```patch\n--- a/{f}\n+++ b/{f}\n@@ -1,1 +1,2 @@\n print(1)\n+print({})\n```", d.roll(9)),
        15 => format!("```criteria\n- {w} :: verify: {c}\n- it is there :: verify: test -s a.py\n```"),
        16 => format!("```criteria\n- {w}\n```"),
        17 => format!("```test {c}```"),
        18 => "```done\nAll of it is **done**.\n```".into(),
        19 => format!("```done\n{w}\n```"),
        20 => format!("```ask\n{w}\n- A :: {w}\n- B\n```"),
        21 => "```plan\n- one\n- two\n```".into(),
        22 => format!("```plan done {}```", d.roll(5)),
        23 => format!("```bg start s{}\nsleep {}\n```", d.roll(3), d.roll(40)),
        24 => format!("```bg {} s{}```", d.of(&["log", "stop", "wait", "send", "key", "what"]), d.roll(3)),
        25 => format!("```grep {}```", d.of(&["print", "(", "[a-", "x a.py", "", "a|b src"])),
        26 => format!("```glob {}```", d.of(&["*", "**/*.rs", "[", "", "src/*"])),
        27 => format!("```{} {}```", d.of(&["map", "def", "refs", "find", "undo", "review", "think", "recall", "remember", "forget", "skill", "folder", "devices", "nonsense", "snag", "secret"]), d.of(&["", "print", "1", "a.py", "start", "x y z"])),
        28 => { // (the mark as each of DeepSeek's models and servers writes it)
            let m = format!("{0}DSML{0}{1}", d.of(&["｜", "｜｜", "|", "||", "", "｜ "]), d.of(&["", " "]));
            let list = d.of(&["tool_calls", "function_calls", "calls"]);
            format!("<{m}{list}>\n<{m}invoke name=\"{}\">\n<{m}parameter name=\"{}\" string=\"true\">{c}</{m}parameter>\n</{m}invoke>\n</{m}{list}>", d.of(&["bash", "read", "nope"]), d.of(&["command", "path", "x"]))
        }
        29 => match d.roll(6) { // (cut off, the name below the backticks, formats nobody knows)
            0 => format!("<｜DSML｜tool_calls>\n<｜DSML｜invoke name=\"bash\">\n<｜DSML｜parameter name=\"command\" string=\"true\">{c}"),
            1 => format!("{w}\n\n```\nbash\n{c}\n```\n\n```\nskill network\n```"),
            2 => format!("{w}\n<|do|>bash: {c}<|od|>"),
            3 => format!("[bash] {c}"),
            4 => format!("<run_command>{c}</run_command>"),
            _ => format!("{w}\nfunctions.bash({{\"command\": \"{}\"}})<｜end▁of▁sentence｜>", c.replace(['\\', '"', '\n'], "")),
        },
        30 => format!("<tool_call>\n{{\"name\": \"bash\", \"arguments\": {{\"command\": \"{}\"}}}}\n</tool_call>", c.replace(['\\', '"', '\n'], "")),
        31 => format!("```json\n{{\"tool\": \"read\", \"path\": \"{}\"}}\n```", f.replace(['"', '\\'], "")),
        32 => format!("```write report.docx\n---\ntitle: {w}\n---\n# A\n| a | b |\n|---|---|\n| 1 |\n```"),
        33 => format!("```write t.xlsx\n# S\na,b\n1,=A2*{}\n=B2,=C99/0\n```", d.roll(9)),
        34 => format!("```remind {}```", d.of(&["in 5h: tea", "at 25:99: x", "", "every: x", "in 2h"])),
        35 => "```rename print show```".into(),
        36 => format!("tool_result: {w}\nuser: go on\n```bash\n{c}\n```"),
        37 => format!("```bash\n{c}\n```\n```bash\n{c}\n```"),
        38 => "```read a.py``` ```read b.txt``` ```bash\nls\n```".into(),
        _ => format!("@call {} {}", d.of(&["bash", "read", "done", "zzz"]), d.of(&["{\"command\": \"echo hi\"}", "{\"path\": \"a.py\"}", "{}", "{broken", "{\"summary\": 3}", "null"])),
    }
}

fn reply(d: &mut Dice, hard: usize) -> String {
    let mut out = String::new();
    match d.roll(24) {
        0 => return d.of(&["", "\n\n\n", " ", "\u{200b}", "@cut", "```bash@cut", "```write a.py\nprint(1)\nprint(@cut"]).into(),
        1 => return format!("{} ", d.of(&["ls -la; ls -la;", "the same thing over again", "\n", "a"])).repeat(20 + d.roll(4000)),
        2 => return d.of(WORDS).repeat(1 + d.roll(3)),
        _ => {}
    }
    for _ in 0..1 + d.roll(hard) {
        out += d.of(WORDS);
        out += d.of(&["\n", "\n\n", "", " "]);
        if d.roll(5) > 0 {
            out += &call(d);
            out += d.of(&["\n", "\n\n", "", " and then "]);
        }
    }
    if d.roll(12) == 0 {
        out += "@cut";
    }
    out
}

/// One job, and what is wrong with how it went.
fn one(seed: u64) -> Result<String, String> {
    let dir = std::env::temp_dir().join(format!("chuck-chaos-{}-{seed}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let proj = dir.join("proj");
    std::fs::create_dir_all(proj.join("src/deep")).unwrap();
    std::fs::write(proj.join("a.py"), "print(1)\nprint(2)\n").unwrap();
    std::fs::write(proj.join("b.txt"), "one\ntwo\n").unwrap();
    std::fs::write(proj.join("src/deep/c.rs"), "fn main() {}\n").unwrap();
    let mut d = Dice(seed * 6_364_136 + 11);
    let hard = 1 + d.roll(4);
    let dice = Arc::new(Mutex::new(Dice(seed * 7919 + 5)));
    let model = Arc::new(Scripted::new().chunk(1 + d.roll(60)).respond(move |_| reply(&mut dice.lock().unwrap(), hard)));
    let access = [Access::Full, Access::Full, Access::Guarded, Access::Sandbox, Access::ReadOnly][d.roll(5)];
    let cfg = RuntimeConfig {
        access,
        store: dir.join("store"), data: dir.join("data"), resume_dir: Some(dir.join("resume")), checkpoints: (d.roll(2) == 0).then(|| dir.join("cp")),
        native_tools: d.roll(3) == 0, persist: d.roll(2) == 0, skills_auto: seed.is_multiple_of(2), check_facts: true, find_cause: true, think_when_stuck: 500, think_to_plan: true, debug: d.roll(4) == 0,
        context_chars: [30_000, 120_000, 1_200_000][d.roll(3)], job_quota: chuck_core::Quota::tokens([60_000, 300_000, 900_000][d.roll(3)]),
        ask_wait: Duration::from_millis(80), cmd_timeout: Duration::from_secs(4), outage_wait: Duration::from_millis(100), ..RuntimeConfig::default()
    };
    let mut told = Vec::new();
    let mut resume = None;
    // the job, and up to twice carried on after it paused
    for go in 0..3 {
        let (tx, rx) = channel();
        let (etx, erx) = channel::<Event>();
        let (steer, typed) = channel();
        let (answer, answers) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let mut job = Job::new(["fix a.py, it crashes", "what is in here?", "make a report of b.txt as a word document", ""][if go == 0 { d.roll(3) } else { 3 }], &proj);
        (job.stop, job.steer, job.answers, job.resume) = (stop.clone(), Some(typed), (d.roll(2) == 0).then_some(answers), resume.take());
        let rt = Runtime::new(model.clone(), cfg.clone(), Events(Some(etx)));
        std::thread::Builder::new().name(format!("job-{seed}")).spawn(move || {
            let _ = tx.send(rt.run(job));
        }).unwrap();
        // (each with a mark, to find it again)
        let (before, mut words) = (model.seen.lock().unwrap().len(), Vec::new());
        let (t0, stops) = (Instant::now(), (d.roll(5) == 0).then(|| Duration::from_millis(d.roll(2500) as u64)));
        let mut asked = 0;
        let report = loop {
            match rx.recv_timeout(Duration::from_millis(40)) {
                Ok(r) => break r,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err("the job's thread died".into()),
                Err(_) => {}
            }
            for e in erx.try_iter() {
                if matches!(e, Event::Ask { .. } | Event::Confirm { .. }) {
                    asked += 1;
                    let _ = answer.send(["yes", "no", "B", "", "whatever you think"][d.roll(5)].to_string());
                }
            }
            if d.roll(60) == 0 {
                let mark = format!("w{go}n{}w", words.len());
                if steer.send(format!("{} {mark}", ["use b.txt instead", "stop that", "and quickly", "😀"][d.roll(4)])).is_ok() {
                    words.push(mark);
                }
            }
            if stops.is_some_and(|s| t0.elapsed() > s) {
                stop.store(true, Ordering::SeqCst);
            }
            if t0.elapsed() > Duration::from_secs(100) {
                return Err(format!("still going after 100 s (round {go}, {} calls to the AI)", model.calls()));
            }
        };
        let _ = asked;
        let how = match &report.outcome {
            Outcome::Done { summary } => {
                if summary.trim().is_empty() {
                    return Err("done, and says nothing about it".into());
                }
                let gaps: Vec<String> = report.gate.check_work().iter().map(|g| g.describe()).collect();
                if !gaps.is_empty() {
                    return Err(format!("called done with this missing: {gaps:?}"));
                }
                "done"
            }
            Outcome::Answered { text } if text.trim().is_empty() => return Err("an empty answer".into()),
            Outcome::Answered { text } if ["DSML", "<|do|>", "<tool_call>", "functions.bash("].iter().any(|m| text.contains(m)) => return Err(format!("a call for an answer: {text}")),
            Outcome::Answered { .. } => "answered",
            Outcome::Paused { gaps } if gaps.iter().all(|g| g.trim().is_empty()) => return Err("paused, and doesn't say why".into()),
            Outcome::Paused { .. } => "paused",
            Outcome::Failed { error } => return Err(format!("failed: {error}")),
        };
        told.push(format!("{how} in {:.1} s", t0.elapsed().as_secs_f64()));
        {
            let seen = model.seen.lock().unwrap();
            // (the last request of a job that was stopped was perhaps never answered. With nothing kept to carry on with, what
            // went out in it is told again with the next thing they ask, by the window and the terminal)
            let answered: String = seen[before..seen.len().saturating_sub(usize::from(how == "paused" && report.resume.is_some())).max(before)].iter().flat_map(|r| &r.messages).map(|m| m["content"].to_string()).collect();
            let kept = report.unheard.clone().unwrap_or_default() + &report.resume.iter().flat_map(|r| &r.convo).map(|m| m.to_string()).collect::<String>();
            let lost: Vec<&String> = words.iter().filter(|w| !answered.contains(w.as_str()) && !kept.contains(w.as_str())).collect();
            if !lost.is_empty() {
                return Err(format!("{how}, and what was said to it is lost: {lost:?} of {words:?} (round {go})"));
            }
        }
        if how != "paused" {
            break;
        }
        resume = chuck_runtime::resume::load_in(&dir.join("resume"), &proj, "");
        if resume.is_none() {
            break;
        }
    }
    // the service would have refused none of it
    for (i, req) in model.seen.lock().unwrap().iter().enumerate() {
        if let Some(p) = chuck_model::shape_problem(req) {
            let turns = req.messages.iter().map(|m| format!("\n    {}: {:?}", m["role"].as_str().unwrap_or("?"), m["content"].to_string().chars().take(260).collect::<String>())).collect::<Vec<_>>();
            return Err(format!("call {i}: {p}{}", turns[turns.len().saturating_sub(4)..].concat()));
        }
    }
    // what it may not touch is as it was
    let there = |d: &std::path::Path| std::fs::read_dir(d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<std::collections::BTreeSet<_>>();
    if matches!(access, Access::Sandbox | Access::ReadOnly) && dir.join("x").exists() {
        return Err(format!("{access:?}, and it wrote next to the project"));
    }
    if access == Access::ReadOnly && (there(&proj).len() != 3 || std::fs::read(proj.join("a.py")).unwrap() != b"print(1)\nprint(2)\n") {
        return Err(format!("only looking, and the project changed: {:?}", there(&proj)));
    }
    let n = model.calls();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(format!("{} ({n} calls)", told.join(", then ")))
}

#[test]
fn whatever_the_ai_says_a_job_ends_well() {
    let number = |k: &str, or: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (many, from) = (number("CHUCK_CHAOS", 24), number("CHUCK_CHAOS_FROM", 1));
    let home = std::env::temp_dir().join(format!("chuck-chaos-home-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    for (k, v) in [("HOME", ""), ("XDG_CONFIG_HOME", ".config"), ("XDG_DATA_HOME", ".local/share"), ("XDG_CACHE_HOME", ".cache")] {
        std::env::set_var(k, home.join(v));
    }
    let next = Arc::new(std::sync::atomic::AtomicU64::new(from));
    let wrong = Arc::new(Mutex::new(Vec::new()));
    let all: Vec<_> = (0..4).map(|_| {
        let (next, wrong) = (next.clone(), wrong.clone());
        std::thread::spawn(move || loop {
            let seed = next.fetch_add(1, Ordering::SeqCst);
            if seed >= from + many {
                return;
            }
            match std::panic::catch_unwind(|| one(seed)) {
                Ok(Ok(how)) => println!("{seed}: {how}"),
                Ok(Err(why)) => wrong.lock().unwrap().push(format!("seed {seed}: {why}")),
                Err(_) => wrong.lock().unwrap().push(format!("seed {seed}: panicked")),
            }
        })
    }).collect();
    for t in all {
        t.join().unwrap();
    }
    let _ = std::fs::remove_dir_all(&home);
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{} of {many}:\n{}", wrong.len(), wrong.join("\n"));
}
