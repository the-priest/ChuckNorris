//! One model doing the whole job, against a model that behaves the way real
//! ones do: it calls its tools as functions or writes them as blocks, runs
//! past the length limit, loops, asks the user, writes files before its
//! criteria. Every job here ends through the Done gate.

use chuck_model::{ChatRequest, Scripted};
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::Duration;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-solo-{}-{name}", std::process::id()));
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

fn run_within(secs: u64, rt: Runtime, job: Job) -> (chuck_runtime::JobReport, Runtime) {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let r = rt.run(job);
        let _ = tx.send((r, rt));
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("the job hung")
}

fn solo_rt(model: Arc<Scripted>, dir: &std::path::Path) -> Runtime {
    Runtime::new(model, RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events(None))
}

#[test]
fn a_whole_job_done_through_function_calls_alone() {
    // as V4-Flash answers when it is offered tools: no fenced block anywhere, only calls the API parsed
    let dir = tmp("native");
    let call = |name: &str, args: serde_json::Value| format!("@call {name} {args}");
    let model = Arc::new(Scripted::new().respond(move |req| {
        let names: Vec<String> = req.tools.as_ref().expect("Chuck is offered its tools").as_array().unwrap()
            .iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect();
        for gone in ["assign", "submit", "cancel", "justify", "agent"] {
            assert!(!names.contains(&gone.to_string()), "no fleet tools: {names:?}");
        }
        assert!(names.contains(&"done".into()) && names.contains(&"ask".into()), "{names:?}");
        if req.messages.len() == 2 {
            return ["Writing it.".to_string(),
                call("criteria", serde_json::json!({"body": "- game.js exports start :: verify: grep -q start game.js"})),
                call("write", serde_json::json!({"path": "game.js", "content": "export function start() {}\n"})),
                call("test", serde_json::json!({"command": "grep -q start game.js"})),
                call("done", serde_json::json!({"summary": "game.js exports start(); grep -q start game.js passes."}))]
                .join("\n");
        }
        "Hmm.".into()
    }));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), native_tools: true, ..RuntimeConfig::default() },
                          Events::none());
    let (report, _) = run_within(30, rt, Job::new("make the game module", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(dir.join("game.js")).unwrap(), "export function start() {}\n");
    assert_eq!(model.calls(), 1, "one call, start to finish");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn finished_work_said_in_prose_is_done_not_lost() {
    // it builds and checks, then just says it's done (no ```done```): that is its done, the gate still judges it
    let dir = tmp("prose-done");
    let model = Arc::new(Scripted::new().respond(|req| {
        if req.messages.len() == 2 {
            return "```criteria\n- a holds A :: verify: grep -qx A a.txt\n```\n```write a.txt\nA\n```\n\
                ```test grep -qx A a.txt```".into();
        }
        "Everything is in place: a.txt holds A, and grep -qx A a.txt passes in the folder.".into()
    }));
    let (report, _) = run_within(30, solo_rt(model.clone(), &dir), Job::new("write a", &dir));
    assert!(matches!(&report.outcome, Outcome::Done { summary } if summary.contains("a.txt holds A")), "{:?}", report.outcome);
    assert_eq!(model.calls(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_turn_may_write_a_whole_file() {
    // a turn after one that only looked must not be capped small: a file written then would be cut off and
    // written again (the slowness seen in a real run)
    let dir = tmp("budget");
    std::fs::write(dir.join("notes.txt"), "the port is 9090\n").unwrap();
    let model = Arc::new(Scripted::new().respond(|req| {
        match req.messages.iter().filter(|m| m["role"] == "assistant").count() {
            0 => "```read notes.txt```\n```criteria\n- a.txt holds A :: verify: grep -qx A a.txt\n```".into(),
            1 => "```write a.txt\nA\n```\n```test grep -qx A a.txt```\n```done\na.txt holds A.\n```".into(),
            _ => "Hmm.".into(),
        }
    }));
    let cfg = RuntimeConfig { store: dir.join("store"), max_tokens: 32768, ..RuntimeConfig::default() };
    let rt = Runtime::new(model.clone(), cfg, Events(None));
    let (report, _) = run_within(20, rt, Job::new("write a", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    let budgets: Vec<u32> = model.seen.lock().unwrap().iter().map(|r| r.max_tokens).collect();
    assert!(budgets.iter().all(|b| *b == 32768), "{budgets:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_too_big_for_one_reply_is_written_whole() {
    // the length limit cuts a write call mid-file: what arrived is kept, and the model continues it as text
    let dir = tmp("bigfile");
    let model = Arc::new(Scripted::new().respond(|req| {
        let last = last_user(req);
        if last.contains("cut off by the length limit") {
            assert!(req.tools.is_none(), "a continuation is text");
            let so_far = req.messages.iter().rev().find(|m| m["role"] == "assistant").map(text).unwrap_or_default();
            assert!(so_far.ends_with("```write big.js\nline 1\nline 2 \"q\"\n"), "{so_far}");
            return "line 3\n```\n```test grep -q 'line 3' big.js```\n```done\nbig.js has all 3 lines (grep passes).\n```".into();
        }
        if req.messages.len() == 2 {
            return "```criteria\n- big.js is whole :: verify: grep -q 'line 3' big.js\n```\n\
                    @call write {\"path\": \"big.js\", \"content\": \"line 1\\nline 2 \\\"q\\\"\\n@cut".into();
        }
        "```done\nbig.js has all 3 lines (grep passes).\n```".into()
    }));
    let rt = Runtime::new(model, RuntimeConfig { store: dir.join("store"), native_tools: true, ..RuntimeConfig::default() }, Events::none());
    let (report, _) = run_within(30, rt, Job::new("write big.js", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(dir.join("big.js")).unwrap(), "line 1\nline 2 \"q\"\nline 3\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A character is put on only when the user wants one, behind everything about the work, and changes nothing else he is told.
#[test]
fn he_is_a_conservative_only_when_switched_on() {
    let told = |on: bool| {
        let dir = tmp(if on { "right" } else { "plain" }); // (as long as each other: the folder is in what he is told)
        let model = Arc::new(Scripted::new().respond(|_| "Good morning.".into()));
        let cfg = RuntimeConfig { store: dir.join("store"), conservative: on, ..RuntimeConfig::default() };
        let _ = run_within(30, Runtime::new(model.clone(), cfg, Events::none()), Job::new("good morning", &dir));
        let _ = std::fs::remove_dir_all(&dir);
        let seen = model.seen.lock().unwrap();
        text(&seen[0].messages[0]).to_string()
    };
    let (plain, right) = (told(false), told(true));
    assert!(!plain.contains("YOUR CHARACTER") && right.contains("YOUR CHARACTER") && right.contains("Facts stay facts"));
    assert!(right.find("YOUR CHARACTER") > right.find("SAFETY\n"), "the work comes first");
    assert_eq!(right.replacen(&format!("\n\n{}", chuck_runtime::prompts::CONSERVATIVE), "", 1).len(), plain.len(), "nothing else changes");
}

#[test]
fn what_gets_in_an_agents_way_is_written_down() {
    let dir = tmp("snags");
    std::fs::write(dir.join("a.txt"), "old\n").unwrap();
    let log = dir.join("snags.jsonl");
    chuck_store::snags::set_path(Some(log.clone()));
    let model = Arc::new(Scripted::new().respond(|req| {
        assert!(text(&req.messages[0]).contains("DEBUG MODE"), "debug mode asks every agent for snags");
        if req.messages.len() == 2 {
            // an edit that misses, a tool call written wrong, and the agent's own word
            return "```criteria\n- a says new :: verify: grep -qx new a.txt\n```\n\
                    ```edit a.txt\n<<<<<<< SEARCH\nolder\n=======\nnew\n>>>>>>> REPLACE\n```\n\
                    ```snag the edit tool's miss message doesn't show the file's lines\n```".into();
        }
        "```write a.txt\nnew\n```\n```test grep -qx new a.txt```\n```done\na says new (grep passes).\n```".into()
    }));
    let (tx, rx) = channel();
    let cfg = RuntimeConfig { store: dir.join("store"), debug: true, ..RuntimeConfig::default() };
    let rt = Runtime::new(model, cfg, Events(Some(tx)));
    let (report, _) = run_within(30, rt, Job::new("make a say new", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    let kinds: Vec<String> = rx.try_iter().filter_map(|e| match e { Event::Snag { kind, .. } => Some(kind), _ => None }).collect();
    assert!(kinds.contains(&"edit missed".to_string()) && kinds.contains(&"said".to_string()), "{kinds:?}");
    let written = chuck_store::snags::read(&log, 100);
    assert!(written.iter().any(|s| s.kind == "said" && s.who == "lead" && s.text.contains("miss message")), "{written:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_reply_stuck_repeating_itself_is_cut_and_the_job_goes_on() {
    let dir = tmp("runaway");
    let model = Arc::new(Scripted::new().respond(|req| {
        if req.messages.len() == 2 {
            // what a model in a loop writes: the same call, over and over
            return format!("```criteria\n- a says 1 :: verify: grep -qx 1 a.txt\n```\n{}",
                           "```read index.html:70300000```\n".repeat(600));
        }
        let last = last_user(req);
        assert!(req.messages.iter().any(|m| text(m).contains("reply got stuck: it wrote the same thing over and over")), "it is told");
        assert!(!req.messages.iter().any(|m| text(m).matches("70300000").count() > 2), "the loop isn't kept: {last}");
        "```write a.txt\n1\n```\n```test grep -qx 1 a.txt```\n```done\na says 1 (grep passes).\n```".into()
    }));
    let (tx, rx) = channel();
    let rt = Runtime::new(model, RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events(Some(tx)));
    let (report, _) = run_within(30, rt, Job::new("make a say 1", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    let seen: Vec<Event> = rx.try_iter().collect();
    assert!(seen.iter().any(|e| matches!(e, Event::Snag { kind, .. } if kind == "runaway reply")));
    assert!(!seen.iter().any(|e| matches!(e, Event::Said { text, .. } if text.contains("got stuck"))), "what the AI is told, nobody else reads");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_ai_that_never_stops_repeating_itself_ends_the_job_in_plain_words() {
    let dir = tmp("round-and-round");
    let model = Arc::new(Scripted::new().respond(|_| format!("Well. {}", "and round it goes ".repeat(4000))));
    let (tx, rx) = channel();
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), persist: false, ..RuntimeConfig::default() }, Events(Some(tx)));
    let (report, _) = run_within(30, rt, Job::new("why is the sky blue?", &dir));
    let Outcome::Paused { gaps } = &report.outcome else { panic!("{:?}", report.outcome) };
    let why = gaps.join("\n");
    assert!(why.contains("went on repeating itself") && !why.contains("[Your"), "{why}");
    let n = model.seen.lock().unwrap().len();
    assert!(n <= 8, "it isn't asked for ever: {n} times");
    for e in rx.try_iter() {
        assert!(!matches!(&e, Event::Said { text, .. } if text.contains("got stuck")), "{e:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_command_repeated_hundreds_of_times_is_never_run_and_is_asked_for_again() {
    use chuck_model::{ChatModel, ChatRequest, ModelError, Sink};
    use std::sync::atomic::{AtomicUsize, Ordering};
    // a user's own case: a function call whose command is the same `ls` again and again
    struct Stuck { calls: AtomicUsize, sent: AtomicUsize }
    impl ChatModel for Stuck {
        fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<chuck_model::Outcome, ModelError> {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            let done = |t: &str| Ok(chuck_model::Outcome { text: t.into(), finish: Some("stop".into()), model: req.model.clone(), ..Default::default() });
            if n == 0 {
                sink.call(0, "bash", "{\"command\": \"touch ran; ");
                for _ in 0..5000 {
                    if sink.should_stop() {
                        return Err(ModelError::Stopped);
                    }
                    std::thread::sleep(Duration::from_millis(1));
                    self.sent.fetch_add(1, Ordering::SeqCst);
                    sink.call(0, "bash", "ls -la ~/.local/share/launcher/../launcher/../launcher 2>/dev/null; echo ---; ");
                }
                panic!("nobody stopped it");
            }
            assert!(req.unstick || n > 1, "asked again with a penalty on repeating");
            if n == 1 {
                let told = text(req.messages.last().unwrap());
                assert!(told.contains("`bash` call got stuck") && told.contains("ls -la") && told.len() < 900, "{told}");
            } else {
                assert!(!req.messages.iter().any(|m| text(m).contains("got stuck")), "nothing of it stays in the conversation");
            }
            done("```write a.txt\n1\n```\n```criteria\n- a says 1 :: verify: grep -qx 1 a.txt\n```\n```test grep -qx 1 a.txt```\n```done\na says 1 (grep passes).\n```")
        }
    }
    let dir = tmp("circles");
    let model = Arc::new(Stuck { calls: AtomicUsize::new(0), sent: AtomicUsize::new(0) });
    let (tx, rx) = channel();
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events(Some(tx)));
    let (report, _) = run_within(30, rt, Job::new("make a say 1", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    let seen: Vec<Event> = rx.try_iter().collect();
    assert!(seen.iter().any(|e| matches!(e, Event::Step { text, .. } if text.contains("stuck repeating itself"))));
    assert!(!seen.iter().any(|e| matches!(e, Event::Running { cmd, .. } if cmd.contains("launcher"))) && !dir.join("ran").exists(), "never run");
    assert!(model.sent.load(Ordering::SeqCst) < 200, "stopped soon: {}", model.sent.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn alone_one_model_builds_it_in_one_reply() {
    // no workers: criteria, the whole file, its checks and done, all in one reply — no plan required, no review
    // call, nothing else
    let dir = tmp("solo");
    let model = Arc::new(Scripted::new().respond(|req| {
        assert!(!text(&req.messages[0]).contains("independent reviewer"), "no review call alone");
        assert!(text(&req.messages[0]).starts_with("You are Chuck"), "the solo prompt");
        "```criteria\n- tetris.html exists :: verify: test -f tetris.html\n- it has a canvas :: verify: grep -q canvas tetris.html\n\
            - it has the pieces :: verify: grep -q TETROMINOES tetris.html\n```\n\
            ```write tetris.html\n<canvas id=c></canvas><script>const TETROMINOES = [];</script>\n```\n\
            ```test test -f tetris.html```\n```test grep -q canvas tetris.html```\n```test grep -q TETROMINOES tetris.html```\n\
            ```done\ntetris.html: a canvas and the seven pieces; all three checks pass.\n```".into()
    }));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() },
                          Events(None));
    let (report, _) = run_within(20, rt, Job::new("make me a tetris in tetris.html", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert!(dir.join("tetris.html").exists());
    assert_eq!(model.seen.lock().unwrap().len(), 1, "one call, start to finish");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_reasoning_on_it_thinks_to_plan_and_to_debug_not_to_carry_on() {
    let dir = tmp("solo-think");
    let model = Arc::new(Scripted::new().respond(|req| {
        match req.messages.iter().filter(|m| m["role"] == "assistant").count() {
            0 => "```criteria\n- a holds A :: verify: grep -qx A a.txt\n```\n```write a.txt\nB\n```\n```test grep -qx A a.txt```".into(),
            1 => "```write a.txt\nA\n```".into(), // after a failure
            2 => "```read a.txt```".into(),         // after a fine turn
            _ => "```test grep -qx A a.txt```\n```done\na.txt holds A.\n```".into(),
        }
    }));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"),
                                                          reasoning: chuck_model::Reasoning::default(), ..RuntimeConfig::default() },
                          Events(None));
    let (report, _) = run_within(20, rt, Job::new("a holds A", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    let budgets: Vec<u32> = model.seen.lock().unwrap().iter().map(|r| r.reasoning.budget).collect();
    assert!(budgets[0] > 0, "it plans with thinking: {budgets:?}");
    assert!(budgets[1] > 0, "it debugs a failed check with thinking: {budgets:?}");
    assert_eq!(budgets[2], 0, "a fine turn is carried on without: {budgets:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_is_shown_as_it_is_written_by_call_or_by_block() {
    let dir = tmp("live-write");
    let big: String = (0..120).map(|i| format!("const row{i} = {i};\\n")).collect();
    // (a reply's function calls run after its text: the file by call first, the rest next)
    let first = format!("```criteria\n- both exist :: verify: test -f a.js && test -f b.js\n```\n\
        @call write {{\"path\": \"a.js\", \"content\": \"{big}\"}}");
    let second = "```write b.js\nlet b = 1;\nlet c = 2;\n```\n```test test -f a.js && test -f b.js```\n```done\na.js and b.js.\n```";
    let model = Arc::new(Scripted::new().replies([first, second.to_string()]));
    let (tx, rx) = channel();
    let rt = Runtime::new(model, RuntimeConfig { store: dir.join("store"), native_tools: true, ..RuntimeConfig::default() }, Events(Some(tx)));
    let (report, _) = run_within(20, rt, Job::new("write a and b", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(dir.join("a.js")).unwrap().lines().count(), 120);
    let writes: Vec<(String, usize, bool)> = rx.try_iter().filter_map(|e| match e {
        Event::Writing { path, lines, done, .. } => Some((path, lines, done)),
        _ => None,
    }).collect();
    assert!(writes.iter().any(|(p, n, _)| p == "b.js" && *n == 2), "the fenced block is shown: {writes:?}");
    assert!(writes.iter().any(|(p, n, done)| p == "a.js" && *n == 120 && *done), "the call's file, whole, at the end: {writes:?}");
    assert!(writes.iter().filter(|(p, _, d)| p == "a.js" && !d).count() >= 1, "and while it grew: {writes:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn asking_model() -> Arc<Scripted> {
    Arc::new(Scripted::new().respond(|req| {
        let last = last_user(req);
        if req.messages.len() == 2 {
            return "```ask\nHow should the board be drawn?\n- Plain DOM (recommended) :: simplest, easy to style\n\
                - Canvas :: smoother animation for many pieces\n- WebGL :: only worth it for 3D\n```".into();
        }
        let pick = if last.contains("[the user picked: Canvas]") { "canvas" }
            else if last.contains("go with \"Plain DOM\"") { "dom" } else { return "Hmm.".into() };
        format!("```criteria\n- v holds {pick} :: verify: grep -qx {pick} v.txt\n```\n```write v.txt\n{pick}\n```\n\
            ```test grep -qx {pick} v.txt```\n```justify proportion\none word\n```\n```done\nv.txt holds {pick} (grep).\n```")
    }))
}

#[test]
fn the_lead_offers_explained_options_and_a_number_picks_one() {
    let dir = tmp("ask-pick");
    let (atx, arx) = channel::<String>();
    let (etx, erx) = channel();
    let mut job = Job::new("draw the board", &dir);
    job.answers = Some(arx);
    let rt = Runtime::new(asking_model(), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() },
                          Events(Some(etx)));
    let asked = std::thread::spawn(move || {
        for e in erx.iter() {
            if let Event::Ask { question, options, .. } = e {
                let _ = atx.send("2".into()); // the user clicks / types the second option
                return Some((question, options));
            }
        }
        None
    });
    let (report, _) = run_within(30, rt, job);
    let (question, options) = asked.join().unwrap().expect("the Lead asked");
    assert_eq!(question, "How should the board be drawn?");
    let labels: Vec<_> = options.iter().map(|o| (o.label.as_str(), o.recommended)).collect();
    assert_eq!(labels, [("Plain DOM", true), ("Canvas", false), ("WebGL", false)]);
    assert_eq!(options[1].why, "smoother animation for many pieces");
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(dir.join("v.txt")).unwrap().trim(), "canvas");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_nobody_answering_the_lead_goes_with_its_recommended_option() {
    let dir = tmp("ask-default");
    let (_atx, arx) = channel::<String>();
    let mut job = Job::new("draw the board", &dir);
    job.answers = Some(arx);
    let cfg = RuntimeConfig { store: dir.join("store"), ask_wait: Duration::from_millis(300), ..RuntimeConfig::default() };
    let rt = Runtime::new(asking_model(), cfg, Events(None));
    let (report, _) = run_within(30, rt, job);
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(dir.join("v.txt")).unwrap().trim(), "dom");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn criteria_written_below_the_files_still_come_first() {
    // the model writes the file, then remembers its criteria: one reply still finishes the job
    let dir = tmp("criteria-last");
    let model = Arc::new(Scripted::new().respond(|_| {
        "```write app.py\nprint('hi')\n```\n\
            ```criteria\n- app.py prints hi :: verify: grep -q hi app.py\n```\n\
            ```test grep -q hi app.py```\n```done\napp.py prints hi (grep).\n```".into()
    }));
    let (report, _) = run_within(20, solo_rt(model.clone(), &dir), Job::new("app.py that prints hi", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(model.seen.lock().unwrap().len(), 1, "no reply wasted on a refusal");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_written_before_any_criteria_is_written_and_its_criteria_can_follow() {
    // reply 1: the whole file, no criteria: it isn't held back. Reply 2: the criteria and the check, then done
    let dir = tmp("held");
    let model = Arc::new(Scripted::new().respond(|req| {
        let last = last_user(req);
        if req.messages.len() == 2 {
            return "```write big.js\nconst board = [];\n```".into();
        }
        assert!(last.contains("created big.js") && last.contains("no acceptance criteria yet"), "{last}");
        "```criteria\n- big.js has the board :: verify: grep -q board big.js\n```\n\
            ```test grep -q board big.js```\n```done\nbig.js has the board (grep).\n```".into()
    }));
    let (report, _) = run_within(20, solo_rt(model.clone(), &dir), Job::new("a board in big.js", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(dir.join("big.js")).unwrap(), "const board = [];\n");
    assert_eq!(model.seen.lock().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pasted_screenshot_reaches_chuck_as_what_the_eyes_saw() {
    // the main model reads text: the vision model describes the picture, and Chuck gets that and its path
    let dir = tmp("pasted");
    let shot = dir.join("shot.png");
    // the smallest valid PNG: one pixel
    std::fs::write(&shot, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\rIDATx\x9cc\xf8\xff\xff?\0\x05\xfe\x02\xfe\xa7\x35\x81\x84\0\0\0\0IEND\xaeB`\x82").unwrap();
    let models = chuck_core::Models { main: "deepseek-ai/DeepSeek-V4-Pro".into(), ..Default::default() };
    let cfg = RuntimeConfig { store: dir.join("store"), models, ..RuntimeConfig::default() };
    let (main, vision) = (cfg.models.main.clone(), cfg.models.vision.clone());
    let model = Arc::new(Scripted::new()
        .for_model(&vision, ["A browser page: a red error banner reads \"TypeError: board is undefined\"."])
        .for_model(&main, ["That TypeError comes from board being used before it's created."]));
    let mut job = Job::new("why does it break?", &dir);
    job.images = vec![shot.clone()];
    let rt = Runtime::new(model.clone(), cfg, Events::none());
    let (report, _) = run_within(20, rt, job);
    assert!(matches!(report.outcome, Outcome::Answered { .. }), "{:?}", report.outcome);
    let seen = model.seen.lock().unwrap();
    let eyes = seen.iter().find(|r| r.model == vision).expect("the vision model looked");
    assert!(eyes.messages[1]["content"].to_string().contains("data:image/png;base64,"), "it was sent the picture");
    let chuck = seen.iter().find(|r| r.model == main).unwrap();
    let first = last_user(chuck);
    assert!(first.contains("why does it break?") && first.contains("TypeError: board is undefined")
            && first.contains(&shot.display().to_string()), "{first}");
    drop(seen);
    // DeepSeek V4.1 sees: it gets the picture itself, and nobody else is asked
    let model = Arc::new(Scripted::new().replies(["board is used before it's created."]));
    let mut job = Job::new("why does it break?", &dir);
    job.images = vec![shot];
    run_within(20, Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events::none()), job);
    let seen = model.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    let last = seen[0].messages.last().unwrap();
    assert!(last["content"].is_array() && last["content"].to_string().contains("data:image/png;base64,"), "{last}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn by_default_it_never_thinks_writes_calls_as_text_and_knows_the_folder() {
    // as Basilisk runs DeepSeek: no thinking (a tool loop's time goes there), calls as text (a file isn't
    // JSON-escaped), and the folder's files up front (no round trip spent listing them)
    let dir = tmp("defaults");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/game.js"), "let board = [];\n").unwrap();
    let model = Arc::new(Scripted::new().respond(|_| {
        "```criteria\n- game.js has the board :: verify: grep -q board src/game.js\n```\n\
         ```test grep -q board src/game.js```\n```done\nsrc/game.js has the board.\n```".into()
    }));
    let (report, _) = run_within(20, solo_rt(model.clone(), &dir), Job::new("check the board", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    let seen = model.seen.lock().unwrap();
    let r = &seen[0];
    assert_eq!(r.reasoning.budget, 0, "no thinking");
    assert!(r.tools.is_none(), "no function schemas: the calls are written as text");
    assert!(text(&r.messages[0]).contains("THE PROJECT'S FILES NOW") && text(&r.messages[0]).contains("src/game.js"));
    let _ = std::fs::remove_dir_all(&dir);
    // an empty folder says so: there is nothing to look at first
    let empty = tmp("empty");
    assert!(chuck_runtime::prompts::folder_view(&empty).starts_with("THE FOLDER IS EMPTY"));
    let _ = std::fs::remove_dir_all(&empty);
}

#[test]
fn the_answer_is_said_at_the_end_also_when_the_same_was_said_on_the_way() {
    let told = |replies: Vec<&'static str>| {
        let dir = tmp("again");
        let (tx, rx) = channel();
        let rt = Runtime::new(Arc::new(Scripted::new().replies(replies)), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events(Some(tx)));
        let (report, _) = run_within(20, rt, Job::new("is it all right?", &dir));
        assert!(matches!(report.outcome, Outcome::Answered { .. }), "{:?}", report.outcome);
        let _ = std::fs::remove_dir_all(&dir);
        // what is said, what is done, and the words that were seen being written and don't count
        rx.try_iter().filter_map(|e| match e {
            Event::Said { text, .. } => Some(text.trim().to_string()),
            Event::Action { arg, .. } => Some(format!("[{arg}]")),
            Event::Typing { text, .. } if text.is_empty() => Some("[gone]".into()),
            _ => None,
        }).collect::<Vec<_>>()
    };
    // the same words before each command are said once, and whoever saw them being written hears that they are gone
    assert_eq!(told(vec!["Let me check.\n```bash\necho 1\n```", "Let me check.\n```bash\necho 2\n```", "It is all right."]),
               ["Let me check.", "[echo 1]", "[gone]", "[echo 2]", "It is all right."]);
    // but an answer stands at the end of the work, never only somewhere above it
    assert_eq!(told(vec!["It is all right.\n```bash\necho 1\n```", "```bash\necho 2\n```", "It is all right."]),
               ["It is all right.", "[echo 1]", "[echo 2]", "It is all right."]);
}

/// "High" and "Max": it thinks before every step, always as deeply (another depth, and a service reads the whole
/// conversation anew). Lower levels think first and after a setback, and "Off" never does by itself.
#[test]
fn how_hard_it_thinks() {
    for (each, budget) in [(true, 32_768), (true, 16_384), (false, 8_192), (false, 0)] {
        let dir = tmp(&format!("think-{each}-{budget}"));
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        let model = Arc::new(Scripted::new().replies(["```read a.txt```", "```think\nwhat else\n```\n```bash\nwc -l a.txt\n```", "```read a.txt```\n```bash\nls\n```", "One line."]));
        let mut cfg = RuntimeConfig { store: dir.join(".s"), think_each_step: each, think_to_plan: false, think_when_stuck: 0, ..RuntimeConfig::default() };
        cfg.reasoning.budget = budget;
        let r = Runtime::new(model.clone(), cfg, Events::none()).run(Job::new("how many lines has a.txt?", &dir));
        assert!(matches!(r.outcome, Outcome::Answered { .. }), "{:?}", r.outcome);
        let depth: Vec<u32> = model.seen.lock().unwrap().iter().map(|r| r.reasoning.budget).collect();
        assert_eq!(depth.len(), 4, "{depth:?}");
        assert_eq!(depth[0], budget, "{depth:?}");
        if each {
            assert!(depth.iter().all(|d| *d == budget), "{depth:?}");
        } else {
            assert_eq!(depth[3], 0, "{depth:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn what_an_edit_broke_is_told_with_its_result_and_nothing_is_done_with_it() {
    let dir = tmp("broken");
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(dir.join("app/config.json"), "{\n  \"port\": 80,\n  \"name\": \"web\"\n}\n").unwrap();
    std::fs::write(dir.join("app/old.json"), "{ not json, and it never was\n").unwrap();
    let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
    let h = heard.clone();
    let model = Arc::new(Scripted::new().respond(move |req| {
        let last = last_user(req);
        let mut h = h.lock().unwrap();
        h.push(last);
        match h.len() {
            // one edit too few signs, and one in a file that never could be read
            1 => "```criteria\n- the port is 8080 :: verify: grep -q 8080 app/config.json\n```\n```edit app/config.json\n<<<<<<< SEARCH\n  \"port\": 80,\n=======\n  \"port\": 8080\n\
                >>>>>>> REPLACE\n```\n```edit app/old.json\n<<<<<<< SEARCH\nnever was\n=======\nwas never\n>>>>>>> REPLACE\n```\n```test\ngrep -q 8080 app/config.json\n```".into(),
            // (it doesn't listen)
            2 | 4 => "```done\nThe port is 8080 now.\n```".into(),
            3 => "```edit app/config.json\n<<<<<<< SEARCH\n8080\n=======\n8080,\n>>>>>>> REPLACE\n```\n```test\ngrep -q 8080 app/config.json\n```".into(),
            n => panic!("asked {n} times: {:#?}", h.last()),
        }
    }));
    let (r, _) = run_within(60, solo_rt(model, &dir), Job::new("Let it listen on 8080", &dir));
    let h = heard.lock().unwrap();
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}\n{h:#?}", r.outcome);
    assert!(h[1].contains("app/config.json can't be read any more. line 3:") && h[1].contains(">    3|   \"name\": \"web\""), "{}", h[1]);
    assert!(!h[1].contains("old.json can't"), "it never could: {}", h[1]);
    assert!(h[2].contains("done REFUSED: a file you changed can't be read"), "{}", h[2]);
    assert!(!h[3].contains("can't be read"), "{}", h[3]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_they_name_with_an_at_comes_along_with_their_words() {
    let (dir, other) = (tmp("named"), tmp("named-elsewhere"));
    std::fs::create_dir_all(dir.join("src/deep")).unwrap();
    std::fs::write(dir.join("src/main.rs"), "fn main() {\n    greet();\n}\n").unwrap();
    std::fs::write(dir.join("src/greet it.rs"), "pub fn greet() {}\n").unwrap();
    std::fs::write(dir.join("later.txt"), "the later one\n").unwrap();
    std::fs::write(dir.join("shot.png"), [0x89, b'P', b'N', b'G', 13, 10, 26, 10]).unwrap();
    std::fs::write(other.join("long.log.txt"), (1..=9000).map(|i| format!("line {i} of it\n")).collect::<String>()).unwrap();
    let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (h, (say, hears)) = (heard.clone(), channel());
    let model = Arc::new(Scripted::new().respond(move |req| {
        let mut h = h.lock().unwrap();
        // (with a picture in it, a message is a list)
        let m = req.messages.iter().rev().find(|m| m["role"] == "user").unwrap();
        h.push(m["content"].as_array().map_or_else(|| text(m), |parts| parts.iter().map(|p| p["text"].as_str().unwrap_or("<PICTURE>")).collect()));
        match h.len() {
            1 => { say.send("and @later.txt too".to_string()).unwrap(); "```read src/deep```".into() }
            _ => "It greets.".into(),
        }
    }));
    let ask = format!("What do @src/main.rs:2-3, @\"src/greet it.rs\" and @src/ do? See @shot.png and @{}/long.log.txt, says @anna (a@later.txt).", other.display());
    let mut job = Job::new(&ask, &dir);
    job.steer = Some(hears);
    let (r, _) = run_within(60, solo_rt(model, &dir), job);
    let h = heard.lock().unwrap();
    assert!(matches!(r.outcome, Outcome::Answered { .. } | Outcome::Done { .. }), "{:?}", r.outcome);
    let first = &h[0];
    assert!(first.starts_with(&ask) && first.contains("greet();") && !first.contains("fn main()"), "the lines they mean, and only those: {first}");
    assert!(first.contains("pub fn greet() {}") && first.contains("deep/\ngreet it.rs\nmain.rs"), "{first}");
    assert!(first.contains("@shot.png: <PICTURE>"), "{first}");
    assert!(first.contains("line 1 of it") && first.contains(&format!("```read {}/long.log.txt:", other.display())), "how it goes on, with its whole path: {}", &first[first.len() - 900..]);
    assert!(first.len() < 30_000 && !first.contains("the later one") && !first.contains("@anna:"), "{}", first.len());
    assert!(h[1].contains("and @later.txt too") && h[1].contains("the later one"), "said meanwhile: {}", h[1]);
    chuck_win::names::patiently(|| std::fs::remove_dir_all(&dir)).unwrap();
    std::fs::remove_dir_all(&other).unwrap();
}

/// A question answered in the closing note alone was never on the screen; and a note that only says that it was answered
/// was taken for the answer (read aloud, and remembered as what Chuck had said).
#[test]
fn an_answer_in_the_closing_note_is_seen_and_a_note_is_no_answer() {
    let long = "Your disk is 81% full: 412 GB of 512 GB. Most of it is in Downloads (188 GB) and in the caches of the browsers (41 GB).";
    for (n, (reply, seen, answer)) in [
        ("```done\nThere are 42 files in it.\n```".to_string(), vec!["There are 42 files in it."], "There are 42 files in it.".to_string()),
        ("Here is what I found:\n\n```done\nThere are 42 files in it.\n```".to_string(), vec!["Here is what I found:", "There are 42 files in it."], "Here is what I found:\n\nThere are 42 files in it.".to_string()),
        (format!("{long}\n\n```done\nAnswered the question about the disk.\n```"), vec![long], long.to_string()),
        (format!("{long}\n\n```done\nThe disk is 81% full (412 GB of 512 GB), most of it Downloads and browser caches.\n```"), vec![long], long.to_string()),
    ].into_iter().enumerate() {
        let dir = tmp(&format!("closing-{n}"));
        let model = Arc::new(Scripted::new().respond(move |req| if req.messages.len() == 2 { "```bash\nls\n```".to_string() } else { reply.clone() }));
        let (tx, rx) = channel();
        let rt = Runtime::new(model, RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events(Some(tx)));
        let (r, _) = run_within(60, rt, Job::new("how full is my disk?", &dir));
        assert!(matches!(&r.outcome, Outcome::Answered { text } if *text == answer), "{n}: {:?}", r.outcome);
        let said: Vec<String> = rx.try_iter().filter_map(|e| match e { Event::Said { text, .. } => Some(text), _ => None }).collect();
        assert_eq!(said.iter().map(|s| s.trim()).collect::<Vec<_>>(), seen, "{n}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
