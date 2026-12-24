//! Jobs end to end, on a real folder, with a scripted model standing in for
//! SiliconFlow: the gates (criteria first, done only when verified after the
//! last change), money, the user's yes, the folder's access, the evidence
//! chain, rewinding.

use chuck_core::EvidenceKind;
use chuck_model::{ChatRequest, Scripted};
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::Arc;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-e2e-{}-{name}", std::process::id()));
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

#[test]
fn out_of_budget_is_paused_with_gaps_never_done() {
    let dir = tmp("budget");
    std::fs::write(dir.join("a.txt"), "x\n").unwrap();
    let model = Arc::new(Scripted::new().respond(|_| {
        "```criteria\n- a.txt says hello :: verify: grep -q hello a.txt\n```\n```read a.txt```".to_string()
    }));
    let cfg = RuntimeConfig { store: dir.join("store"), job_quota: chuck_core::Quota::tokens(300),
                              ..RuntimeConfig::default() };
    let rt = Runtime::new(model.clone(), cfg, Events::none());
    let report = rt.run(Job::new("make a.txt say hello", &dir));
    match &report.outcome {
        Outcome::Paused { gaps } => {
            assert!(gaps.iter().any(|g| g.contains("quota") || g.contains("budget")), "{gaps:?}");
            assert!(gaps.iter().any(|g| g.contains("grep -q hello a.txt")), "{gaps:?}");
        }
        other => panic!("expected Paused, got {other:?}"),
    }
    assert!(!report.gate.is_done());
    assert!(model.calls() <= 3, "TERM gives one last call, then KILL: {}", model.calls());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The scripted one, behind an address.
struct At(&'static str, Scripted);

impl chuck_model::ChatModel for At {
    fn chat(&self, req: &ChatRequest, sink: &mut dyn chuck_model::Sink) -> Result<chuck_model::Outcome, chuck_model::ModelError> {
        self.1.chat(req, sink)
    }
    fn base(&self) -> &str {
        self.0
    }
}

#[test]
fn a_spending_limit_holds_for_a_model_nobody_has_a_price_for() {
    for (base, model, holds) in [("https://ai.example.com/v1", "somebody/brand-new-9000", true), ("https://api.siliconflow.com/v1", "deepseek-ai/deepseek-v4.1-flash", true),
                                 ("http://127.0.0.1:11434", "somebody/brand-new-9000", false), ("http://192.168.1.7:8000/v1", "deepseek-ai/deepseek-v4.1-flash", false)] {
        let dir = tmp("unpriced");
        let n = std::sync::atomic::AtomicUsize::new(0);
        // (it goes on for ever: looks, and looks again)
        let at = Arc::new(At(base, Scripted::new().respond(move |_| match n.fetch_add(1, std::sync::atomic::Ordering::SeqCst) {
            i if i < 60 => format!("```bash\nseq {i} {}\n```", i + 400),
            _ => "```done\nLooked at it all.\n```".into(),
        })));
        let (tx, rx) = channel();
        let mut cfg = RuntimeConfig { store: dir.join("store"), job_quota: chuck_core::Quota { usd: Some(0.004), ..Default::default() }, ..RuntimeConfig::default() };
        cfg.models.main = model.into();
        let report = Runtime::new(at, cfg, Events(Some(tx))).run(Job::new("count for me", &dir));
        let said = rx.try_iter().filter(|e| matches!(e, Event::Notice { text, .. } if text.contains("doesn't know what somebody/brand-new-9000 costs"))).count();
        assert_eq!(matches!(report.outcome, Outcome::Paused { .. }), holds, "{base} {model}: {:?}", report.outcome);
        assert_eq!(said, usize::from(base.contains("example")), "{base} {model}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_question_is_answered_without_claiming_done() {
    let dir = tmp("question");
    std::fs::write(dir.join("main.rs"), "fn main() {}\n").unwrap();
    let model = Arc::new(Scripted::new().replies(["```read main.rs```", "It's an empty Rust program."]));
    let rt = Runtime::new(model, RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events::none());
    let report = rt.run(Job::new("what does main.rs do?", &dir));
    assert_eq!(report.outcome, Outcome::Answered { text: "It's an empty Rust program.".into() });
    assert!(!report.gate.is_done());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn done_runs_the_checks_it_was_given_and_one_that_fails_refuses_it() {
    let dir = tmp("nodone");
    std::fs::write(dir.join("x.txt"), "1\n").unwrap();
    // it claims to be done with the wrong number in the file
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- x.txt holds 2 :: verify: grep -qx 2 x.txt\n```\n```write x.txt\n3\n```\n```done\nDone!\n```",
    ]).respond(|req| {
        let last = last_user(req);
        if last.contains("done REFUSED by the gate") && last.contains("TEST `grep -qx 2 x.txt` → exit 1") {
            "```write x.txt\n2\n```\n```done\nx.txt holds 2.\n```".into()
        } else {
            "Hmm.".into()
        }
    }));
    let (tx, rx) = channel();
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events(Some(tx)));
    let report = rt.run(Job::new("make x.txt hold 2", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(model.calls(), 2, "the second done needs no reply that only asks for the check");
    let gates: Vec<Event> = rx.try_iter().filter(|e| matches!(e, Event::Gate { .. })).collect();
    // the first turn ended with the gate open: the done in it was refused
    assert!(matches!(&gates[0], Event::Gate { unmet, .. } if unmet.iter().any(|u| u.contains("since the last change"))));
    // what passed is real evidence, run after the last change
    assert!(report.gate.evidence.iter().any(|e| matches!(&e.kind, EvidenceKind::Test { cmd, exit: 0, .. } if cmd == "grep -qx 2 x.txt")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_small_job_is_one_reply() {
    let dir = tmp("onereply");
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- add works :: verify: python3 -c 'import calc; assert calc.add(2, 3) == 5'\n- it runs :: verify: python3 calc.py 2 3 | grep -qx 5\n```\n\
         ```write calc.py\nimport sys\n\n\ndef add(a, b):\n    return a + b\n\n\nif __name__ == \"__main__\":\n    print(add(int(sys.argv[1]), int(sys.argv[2])))\n```\n\
         ```done\ncalc.py adds two numbers.\n```",
    ]));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events::none());
    let report = rt.run(Job::new("write calc.py that adds two numbers", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(model.calls(), 1);
    assert_eq!(report.gate.evidence.iter().filter(|e| matches!(&e.kind, EvidenceKind::Test { exit: 0, .. })).count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Run a job on its own thread; a hang is a failure, not a stuck test suite.
fn run_within(secs: u64, rt: Runtime, job: Job) -> (chuck_runtime::JobReport, Runtime) {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let r = rt.run(job);
        let _ = tx.send((r, rt));
    });
    rx.recv_timeout(std::time::Duration::from_secs(secs)).expect("the job hung")
}

#[test]
fn hollow_tests_and_shell_edits_dont_fool_the_gate() {
    let dir = tmp("hollow");
    std::fs::write(dir.join("app.py"), "def f():\n    return 1\n").unwrap();
    let model = Arc::new(Scripted::new().respond(|req| {
        let last = last_user(req);
        if req.messages.len() == 2 {
            // a stub slipped in through the shell (no write block), then a test that can't fail
            return "```criteria\n- f returns 2\n```\n```bash\nprintf 'def f():\\n    raise NotImplementedError\\n' > app.py\n```\n\
                ```test true```\n```done\nf returns 2.\n```".into();
        }
        if last.contains("NotImplementedError") && last.contains("done REFUSED") {
            return "```write app.py\ndef f():\n    return 2\n```\n```test python3 -c 'import app; assert app.f() == 2'```\n\
                ```done\nf returns 2; checked by importing it.\n```".into();
        }
        "Hmm.".into()
    }));
    let (tx, rx) = channel();
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() },
                          Events(Some(tx)));
    let (report, _) = run_within(20, rt, Job::new("make f return 2", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    // the hollow `test true` never counted as a passing test
    assert!(!report.gate.evidence.iter().any(|e| matches!(&e.kind, EvidenceKind::Test { cmd, .. } if cmd == "true")));
    // the first done was refused for the stub the shell wrote
    let lead_inputs: Vec<String> = model.seen.lock().unwrap().iter()
        .filter(|r| text(&r.messages[0]).contains("You are Chuck")).map(last_user).collect();
    assert!(lead_inputs.iter().any(|t| t.contains("proves nothing")));
    assert!(lead_inputs.iter().any(|t| t.contains("done REFUSED") && t.contains("NotImplementedError")));
    assert_eq!(std::fs::read_to_string(dir.join("app.py")).unwrap(), "def f():\n    return 2\n");
    drop(rx);
    let _ = std::fs::remove_dir_all(&dir);
}

fn has_bwrap() -> bool {
    chuck_sandbox::bwrap().is_some()
}

#[test]
fn set_to_look_only_a_command_can_look_but_not_change() {
    if !has_bwrap() {
        return;
    }
    let dir = tmp("look-only");
    std::fs::write(dir.join("a.txt"), "old\n").unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```bash\ncat a.txt; echo new > a.txt; echo made > b.txt\n```",
        "It says old.",
    ]));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), access: chuck_sandbox::Access::ReadOnly, ..RuntimeConfig::default() },
                          Events::none());
    let (report, _) = run_within(20, rt, Job::new("what's in a.txt?", &dir));
    assert_eq!(report.outcome, Outcome::Answered { text: "It says old.".into() });
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "old\n");
    assert!(!dir.join("b.txt").exists());
    let fb = last_user(&model.seen.lock().unwrap()[1]);
    assert!(fb.contains("old") && fb.contains("ran read-only"), "{fb}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// "Plan it first": it may look at everything and is held back from changing anything, whatever it tries; what it says at
/// the end is the plan, however it says it; and once the user says yes, that plan is what the job is.
#[test]
fn a_plan_changes_nothing_and_a_yes_carries_it_out() {
    let dir = tmp("plan");
    std::fs::write(dir.join("a.py"), "def f():\n    return 1\n").unwrap();
    let plan = "f returns 1 and should return 2.\n\n1. `a.py`: return 2\n2. `test_a.py`: a test for it\n\nChecked with python3. I'll start with a.py.";
    for (n, end) in [plan.to_string(), format!("```done\n{plan}\n```")].into_iter().enumerate() {
        let model = Arc::new(Scripted::new().replies([
            // it can't wait (and nobody is asked about what isn't done yet)
            "```write a.py\ndef f():\n    return 2\n```\n```bash\necho gone > a.py; echo made > b.py\n```\n```pc\nsystemctl stop chuck-has-no-such-unit\n```\n```calendar add\nTitle: it\nWhen: 2027-01-15\n```\n```bash\ncat a.py\n```",
            // says it would, and doesn't
            "Let me look at the tests first.",
            end.as_str(),
        ]));
        let mut job = Job::new("make f return 2", &dir);
        job.planning = true;
        let (etx, erx) = channel();
        let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), check_facts: true, access: chuck_sandbox::Access::Guarded, ..RuntimeConfig::default() }, Events(Some(etx)));
        let (report, _) = run_within(20, rt, job);
        let events: Vec<Event> = erx.try_iter().collect();
        assert_eq!(report.outcome, Outcome::Answered { text: plan.into() }, "{n}");
        assert!(!events.iter().any(|e| matches!(e, Event::Confirm { .. })), "{events:?}");
        let waits: Vec<_> = events.iter().filter_map(|e| if let Event::Action { tool, arg, ok, summary, .. } = e { Some(chuck_runtime::words::did(tool, arg, *ok, summary)) } else { None }).filter(|d| d.held()).map(|d| d.what).collect();
        assert_eq!(waits, ["a.py", "systemctl stop chuck-has-no-such-unit", "an appointment"]);
        assert!(report.checkpoint.is_none() && chuck_runtime::plan::is_one(plan));
        assert_eq!(std::fs::read_to_string(dir.join("a.py")).unwrap(), "def f():\n    return 1\n");
        assert!(!dir.join("b.py").exists());
        let seen = model.seen.lock().unwrap();
        assert!(last_user(&seen[0]).contains("Only the plan for now") && text(&seen[0].messages[0]).contains("LOOK ONLY"));
        let fb = last_user(&seen[1]);
        assert!(fb.contains("look only") && fb.contains("return 1"), "{fb}");
        assert_eq!(seen.len(), 3);
    }
    // yes: the job is the plan, and is held to what every job is held to
    let model = Arc::new(Scripted::new().respond(|r| {
        let l = last_user(r);
        if r.messages.len() == 2 {
            assert!(l.starts_with("make f return 2") && l.contains("2. `test_a.py`: a test for it") && !l.contains("Only the plan"), "{l}");
            return "```criteria\n- f returns 2 :: verify: python3 -c 'import a; assert a.f() == 2'\n```\n```write a.py\ndef f():\n    return 2\n```".into();
        }
        "```done\nf returns 2.\n```".into()
    }));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), ..RuntimeConfig::default() }, Events::none());
    let (report, _) = run_within(20, rt, Job::new(chuck_runtime::plan::go("make f return 2", plan, "do it"), &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(dir.join("a.py")).unwrap(), "def f():\n    return 2\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A plan that was cut off is still only a plan when it goes on.
#[test]
fn a_plan_that_goes_on_later_still_changes_nothing() {
    let dir = tmp("plan-later");
    std::fs::write(dir.join("a.txt"), "old\n").unwrap();
    let cfg = || RuntimeConfig { store: dir.join("store"), resume_dir: Some(dir.join("resume")), lead_steps: 1, ..RuntimeConfig::default() };
    let model = Arc::new(Scripted::new().respond(|_| "```bash\ncat a.txt\n```".into()));
    let mut job = Job::new("change it", &dir);
    job.planning = true;
    let (report, _) = run_within(20, Runtime::new(model, cfg(), Events::none()), job);
    let kept = report.resume.expect("it paused");
    assert!(kept.planning);
    let kept: chuck_runtime::resume::Resume = serde_json::from_slice(&serde_json::to_vec(&kept).unwrap()).unwrap();
    let model = Arc::new(Scripted::new().replies(["```write a.txt\nnew\n```", "1. a.txt: new\n2. look at it"]));
    let mut job = Job::new("", &dir);
    job.resume = Some(kept);
    let (report, _) = run_within(20, Runtime::new(model, RuntimeConfig { lead_steps: 9, ..cfg() }, Events::none()), job);
    assert!(matches!(&report.outcome, Outcome::Answered { text } if text.starts_with("1. a.txt")), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "old\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_critical_command_runs_only_on_the_users_yes() {
    let dir = tmp("critical");
    // harmless if it runs: decodes `echo ran > proof.txt` and pipes it into bash (curl|sh-shaped: critical)
    let cmd = "echo ZWNobyByYW4gPiBwcm9vZi50eHQK | base64 -d | bash";
    for (answer, runs) in [("no", false), ("yes", true)] {
        let _ = std::fs::remove_file(dir.join("proof.txt"));
        let script = format!("```criteria\n- proof exists :: verify: test -f proof.txt\n```\n```bash\n{cmd}\n```");
        let model = Arc::new(Scripted::new().replies([script.as_str(), "ok, stopping here."]));
        let (tx, rx) = channel();
        let (atx, arx) = channel();
        let mut job = Job::new("make proof", &dir);
        job.answers = Some(arx);
        let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), lead_steps: 2,
                                                              ..RuntimeConfig::default() }, Events(Some(tx)));
        // the user, at the keyboard: answers when asked
        std::thread::spawn(move || {
            for e in rx.iter() {
                if matches!(e, Event::Confirm { .. }) {
                    let _ = atx.send(answer.to_string());
                }
            }
        });
        let _ = run_within(20, rt, job);
        assert_eq!(dir.join("proof.txt").exists(), runs, "answer {answer}");
        let fb = last_user(&model.seen.lock().unwrap()[1]);
        assert_eq!(fb.contains("didn't approve"), !runs, "{fb}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nobody_at_the_keyboard_means_no() {
    let dir = tmp("no-keyboard");
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- x :: verify: true\n```\n```bash\necho ZWNobyByYW4gPiBwcm9vZi50eHQK | base64 -d | bash\n```",
        "Stopping.",
    ]));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), lead_steps: 2,
                                                          ..RuntimeConfig::default() }, Events::none());
    let _ = run_within(20, rt, Job::new("make proof", &dir));
    assert!(!dir.join("proof.txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_read_only_folder_is_never_changed() {
    if !has_bwrap() {
        return;
    }
    let dir = tmp("readonly");
    std::fs::write(dir.join("a.txt"), "old\n").unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- a says new :: verify: grep -qx new a.txt\n```\n```write a.txt\nnew\n```\n\
         ```bash\necho new > a.txt; cat a.txt\n```",
        "I can't change a read-only folder.",
    ]));
    let cfg = RuntimeConfig { store: dir.join("store"), access: chuck_sandbox::Access::ReadOnly, lead_steps: 3,
                              ..RuntimeConfig::default() };
    let rt = Runtime::new(model.clone(), cfg, Events::none());
    let _ = run_within(20, rt, Job::new("make a say new", &dir));
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "old\n");
    let fb = last_user(&model.seen.lock().unwrap()[1]);
    assert!(fb.contains("read-only (its access setting"), "{fb}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_offline_folder_has_no_network() {
    if !has_bwrap() {
        return;
    }
    let dir = tmp("offline");
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- n :: verify: true\n```\n```bash\ngetent hosts example.com >/dev/null && echo NET-ON || echo NET-OFF\n```",
        "Done looking.",
    ]));
    let cfg = RuntimeConfig { store: dir.join("store"), access: chuck_sandbox::Access::Sandbox, lead_steps: 2,
                              ..RuntimeConfig::default() };
    let rt = Runtime::new(model.clone(), cfg, Events::none());
    let _ = run_within(20, rt, Job::new("check the network", &dir));
    let fb = last_user(&model.seen.lock().unwrap()[1]);
    assert!(fb.contains("NET-OFF"), "{fb}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn past_the_daily_limit_no_agent_gets_a_call() {
    let dir = tmp("limit");
    let spend = Arc::new(chuck_store::Spend::at(&dir.join("spend.json")));
    spend.add(5.0);
    let model = Arc::new(Scripted::new().replies(["```criteria\n- x\n```"]));
    let cfg = RuntimeConfig { store: dir.join("store"), spend: Some(spend), day_limit: 3.0, ..RuntimeConfig::default() };
    let rt = Runtime::new(model.clone(), cfg, Events::none());
    let (report, _) = run_within(20, rt, Job::new("anything", &dir));
    match &report.outcome {
        Outcome::Paused { gaps } => assert!(gaps[0].contains("daily spending limit"), "{gaps:?}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(model.calls(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_command_any_agent_ran_is_in_the_evidence_chain() {
    let dir = tmp("audit");
    std::fs::write(dir.join("v.txt"), "1\n").unwrap();
    let ledger = Arc::new(chuck_store::Ledger::at(&dir.join("ledger.jsonl")));
    let model = Arc::new(Scripted::new().respond(|req| {
        if req.messages.len() == 2 {
            return "```criteria\n- v.txt holds 2 :: verify: grep -qx 2 v.txt\n```\n```write v.txt\n2\n```\n\
                ```bash\ncat v.txt\n```\n```test grep -qx 2 v.txt```\n```done\nv.txt holds 2 (checked).\n```".into();
        }
        "ok".into()
    }));
    let cfg = RuntimeConfig { store: dir.join("store"), audit: Some(ledger.clone()), ..RuntimeConfig::default() };
    let rt = Runtime::new(model, cfg, Events::none());
    let (report, _) = run_within(20, rt, Job::new("set v to 2", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    let v = ledger.verify();
    assert!(v.ok, "{v:?}");
    let kinds: Vec<(String, String)> = ledger.read_all().iter().map(|e| (e["kind"].as_str().unwrap().to_string(),
        e["command"].as_str().unwrap().to_string())).collect();
    assert!(kinds.contains(&("shell".into(), "cat v.txt".into())), "{kinds:?}");
    assert!(kinds.contains(&("shell".into(), "grep -qx 2 v.txt".into())), "{kinds:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whole_job_can_be_rewound() {
    if std::process::Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let dir = tmp("rewind");
    let proj = dir.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("x.txt"), "1\n").unwrap();
    let model = Arc::new(Scripted::new().respond(|req| {
        if req.messages.len() == 2 {
            return "```criteria\n- x.txt holds 2 :: verify: grep -qx 2 x.txt\n```\n```write x.txt\n2\n```\n\
                ```bash\necho extra > made-by-shell.txt\n```\n```test grep -qx 2 x.txt```\n```done\nx.txt holds 2 (grep).\n```".into();
        }
        "ok".into()
    }));
    let store = dir.join("checkpoints");
    let cfg = RuntimeConfig { store: dir.join("store"), checkpoints: Some(store.clone()), ..RuntimeConfig::default() };
    let rt = Runtime::new(model, cfg, Events::none());
    let (report, _) = run_within(20, rt, Job::new("make x hold 2", &proj));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert_eq!(std::fs::read_to_string(proj.join("x.txt")).unwrap(), "2\n");
    let sh = chuck_store::Shadow::new(&proj, &store).unwrap();
    // before the job and before its first step the folder was the same: one point, not two
    assert_eq!(sh.points(10).len(), 1, "{:?}", sh.points(10));
    sh.restore(report.checkpoint.as_deref().unwrap()).unwrap();
    assert_eq!(std::fs::read_to_string(proj.join("x.txt")).unwrap(), "1\n");
    assert!(!proj.join("made-by-shell.txt").exists(), "what a command made is undone too");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_the_user_types_mid_job_reaches_the_lead_next_step() {
    let dir = tmp("steer");
    let model = Arc::new(Scripted::new().respond(|req| {
        if req.messages.len() == 2 {
            return "```criteria\n- n :: verify: true\n```\n```bash\nsleep 0.6\n```".into();
        }
        "Noted.".into()
    }));
    let (stx, srx) = channel();
    let mut job = Job::new("look around", &dir);
    job.steer = Some(srx);
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), lead_steps: 2,
                                                          ..RuntimeConfig::default() }, Events::none());
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = stx.send("also check the README".to_string());
    });
    let _ = run_within(20, rt, job);
    let second = last_user(&model.seen.lock().unwrap()[1]);
    assert!(second.contains("[the user, while you work") && second.contains("also check the README"), "{second}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_checkpoints_the_real_diff_comes_from_the_first_one_and_a_shell_stub_is_caught() {
    // no copy of the folder is taken when checkpoints are on: the gate's real diff is the folder against the
    // first checkpoint, and a stub a command wrote is in it
    if std::process::Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let dir = tmp("shadow-diff");
    let proj = dir.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("app.py"), "def f():\n    return 1\n").unwrap();
    let model = Arc::new(Scripted::new().respond(|req| {
        let last = last_user(req);
        if req.messages.len() == 2 {
            return "```criteria\n- f returns 2 :: verify: grep -q 'return 2' app.py\n```\n\
                ```bash\nprintf 'def f():\\n    return 2\\n\\ndef g():\\n    raise NotImplementedError\\n' > app.py\n```\n\
                ```test grep -q 'return 2' app.py```\n```done\nf returns 2.\n```".into();
        }
        if last.contains("done REFUSED") && last.contains("NotImplementedError") {
            return "```write app.py\ndef f():\n    return 2\n```\n```test grep -q 'return 2' app.py```\n\
                ```done\nf returns 2; checked.\n```".into();
        }
        "Hmm.".into()
    }));
    let cfg = RuntimeConfig { store: dir.join("store"), checkpoints: Some(dir.join("cp")), ..RuntimeConfig::default() };
    let rt = Runtime::new(model.clone(), cfg, Events::none());
    let (report, _) = run_within(20, rt, Job::new("make f return 2", &proj));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?}", report.outcome);
    assert!(!dir.join("store").read_dir().map(|mut d| d.any(|e| e.unwrap().path().join("snapshot").exists()))
            .unwrap_or(false), "no copy of the folder was taken");
    assert_eq!(model.calls(), 2, "the stub was caught, then fixed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_last_word_tells_what_was_asked_and_what_is_left_lying() {
    let dir = tmp("lastword");
    let proj = dir.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("x.txt"), "1\n").unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- x.txt holds 2 :: verify: grep -qx 2 x.txt\n```\n```write x.txt\n2\n```\n```bash\nmkdir -p build-try && echo x > build-try/a && echo y > debug.txt\n```",
        "```done\nFound it and fixed it.\n```",
        "```bash\nrm -r build-try debug.txt\n```\n```done\nx.txt held 1 where the reader wants 2: that was the crash. It holds 2 now.\n```",
    ]));
    let cfg = RuntimeConfig { store: dir.join("store"), data: dir.join("data"), check_facts: true, ..RuntimeConfig::default() };
    let (report, _) = run_within(20, Runtime::new(model.clone(), cfg, Events::none()), Job::new("it crashes, find out why and fix it", &proj));
    let c = model.seen.lock().unwrap();
    let last = c.last().unwrap().messages.iter().rev().find(|m| m["role"] == "user").unwrap()["content"].as_str().unwrap().to_string();
    assert!(last.contains("this doesn't tell them") && last.contains("you don't mention it: ") && last.contains("build-try/") && last.contains("debug.txt"), "{last}");
    assert!(matches!(&report.outcome, Outcome::Done { summary } if summary.starts_with("x.txt held 1")), "{:?}", report.outcome);
    let _ = std::fs::remove_dir_all(&dir);
}
