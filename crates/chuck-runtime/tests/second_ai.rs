//! A second AI: it goes on where the first can't, gives the work back when the first is there again, is asked when the
//! first gets nowhere, and is left alone as long as none of this happens.

use chuck_win::names::Real;
use chuck_core::Models;
use chuck_model::{ChatModel, ChatRequest, ModelError, Notice, Outcome as Said, Scripted, Sink};
use chuck_runtime::backup::{Ready, Second};
use chuck_runtime::{Event, Events, Job, JobReport, Outcome, Runtime, RuntimeConfig};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// An AI whose service has bad moments: each call takes the next one of them (None: it answers).
struct Moody {
    inner: Scripted,
    moods: Mutex<VecDeque<Option<ModelError>>>,
    /// What it does when none is left.
    then: Option<ModelError>,
}

impl ChatModel for Moody {
    fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<Said, ModelError> {
        match self.moods.lock().unwrap().pop_front().unwrap_or_else(|| self.then.clone()) {
            None => self.inner.chat(req, sink),
            Some(e) => {
                self.inner.seen.lock().unwrap().push(req.clone());
                Err(e)
            }
        }
    }
    fn list_models(&self) -> Result<Vec<String>, ModelError> {
        Ok(vec![])
    }
}

fn moody(inner: Scripted, moods: impl IntoIterator<Item = Option<ModelError>>, then: Option<ModelError>) -> Arc<Moody> {
    Arc::new(Moody { inner, moods: Mutex::new(moods.into_iter().collect()), then })
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().real().unwrap().join(format!("chuck-second-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("notes.txt"), "the answer is 42\n").unwrap();
    d
}

fn second(model: Arc<dyn ChatModel>) -> Second {
    Second::new("FirstCo", "SecondCo", "", Box::new(move || Ok(Ready { model: model.clone(), models: Models { main: "two/helper".into(), vision: String::new() }, chars: 40_000 })))
}

fn cfg(name: &str, two: Option<Second>) -> RuntimeConfig {
    let d = std::env::temp_dir().join(format!("chuck-second-{}-{name}-store", std::process::id()));
    RuntimeConfig { store: d.join("work"), data: d.join("data"), bwrap: false, outage_wait: Duration::from_secs(4), second: two.map(Arc::new),
                    models: Models { main: "one/first".into(), vision: String::new() }, ..RuntimeConfig::default() }
}

fn run(model: Arc<dyn ChatModel>, c: RuntimeConfig, name: &str, ask: &str) -> (JobReport, Vec<Event>) {
    let (tx, rx) = channel();
    let r = Runtime::new(model, c, Events(Some(tx))).run(Job::new(ask, folder(name)));
    (r, rx.try_iter().collect())
}

/// What the user was told.
fn told(ev: &[Event]) -> Vec<String> {
    ev.iter().filter_map(|e| match e {
        Event::Notice { text, .. } | Event::Step { text, .. } => Some(text.clone()),
        _ => None,
    }).collect()
}

fn answer(r: &JobReport) -> String {
    match &r.outcome {
        Outcome::Answered { text, .. } => text.clone(),
        o => format!("{o:?}"),
    }
}

#[test]
fn it_isnt_asked_while_the_first_answers() {
    let two = Arc::new(Scripted::new());
    let (r, ev) = run(Arc::new(Scripted::new().replies(["```read notes.txt```", "It is 42."])), cfg("alone", Some(second(two.clone()))), "alone", "what is the answer in notes.txt?");
    assert!(answer(&r).contains("42") && two.calls() == 0, "{:?} {:?}", r.outcome, told(&ev));
}

/// In the middle of a job the first is gone, with every reason there is to be: the second goes on in the same
/// conversation, and it is said once, in words that say what to do.
#[test]
fn it_goes_on_in_the_middle_of_a_job() {
    for (name, e, says) in [
        ("credit", ModelError::NoCredit("balance 0".into()), "The account at FirstCo is out of credit: helper at SecondCo goes on"),
        ("key", ModelError::Unauthorized, "FirstCo no longer takes the key: helper at SecondCo goes on"),
        ("down", ModelError::Http { status: 503, message: "overloaded".into() }, "FirstCo isn't answering (error 503: overloaded): helper at SecondCo goes on"),
        ("line", ModelError::Network("connection refused".into()), "FirstCo isn't answering (connection refused): helper"),
        ("gone", ModelError::Http { status: 404, message: "no such model".into() }, "FirstCo doesn't let this account use its model: helper"),
    ] {
        let one = moody(Scripted::new().replies(["```read notes.txt```"]), [None], Some(e.clone()));
        let two = Arc::new(Scripted::new().replies(["```bash\nwc -l notes.txt\n```", "It is 42, in one line."]));
        let t0 = Instant::now();
        let (r, ev) = run(one.clone(), cfg(name, Some(second(two.clone()))), name, "what is the answer in notes.txt, and how many lines has it?");
        assert!(answer(&r).contains("42") && t0.elapsed() < Duration::from_secs(20), "{name}: {:?} {:?}", r.outcome, told(&ev));
        let t = told(&ev);
        assert_eq!(t.iter().filter(|t| t.contains("goes on")).count(), 1, "{name}: {t:?}");
        assert!(t.iter().any(|t| t.starts_with(says)), "{name}: {t:?}");
        // (it has the whole conversation, and is asked by its own model's name)
        let seen = two.seen.lock().unwrap();
        assert!(seen.iter().all(|q| q.model == "two/helper"), "{name}");
        let all: String = seen[0].messages.iter().filter_map(|m| m["content"].as_str()).collect();
        assert!(all.contains("how many lines") && all.contains("the answer is 42"), "{name}: {all}");
        assert_eq!(one.inner.calls(), 2, "{name}: the first is left alone meanwhile");
    }
}

/// Without a second one, or with one that only gives advice, all is as before.
#[test]
fn only_one_that_may_go_on_does() {
    let two = Arc::new(Scripted::new());
    let mut only_advice = second(two.clone());
    only_advice.goes_on = false;
    let one = || moody(Scripted::new(), [], Some(ModelError::Unauthorized));
    for (name, s) in [("noone", None), ("advice", Some(only_advice))] {
        let (r, ev) = run(one(), cfg(name, s), name, "what is in notes.txt?");
        assert!(format!("{:?}", r.outcome).contains("API key rejected"), "{:?} {:?}", r.outcome, told(&ev));
    }
    assert_eq!(two.calls(), 0);
}

/// Both can't: that ends the job at once, and it says why of both.
#[test]
fn when_neither_can_both_reasons_are_told() {
    let two = moody(Scripted::new(), [], Some(ModelError::Unauthorized));
    let (r, ev) = run(moody(Scripted::new(), [], Some(ModelError::NoCredit("0".into()))), cfg("neither", Some(second(two.clone()))), "neither", "what is in notes.txt?");
    let o = format!("{:?}", r.outcome);
    assert!(o.contains("out of credit") && o.contains("SecondCo couldn't go on for it: API key rejected"), "{o} {:?}", told(&ev));
    assert!(two.inner.calls() <= 2, "{}", two.inner.calls());
}

/// Both are only away for a moment: whichever comes back first goes on.
#[test]
fn both_away_whoever_is_back_first_goes_on() {
    let down = || Some(ModelError::Network("connection refused".into()));
    let one = moody(Scripted::new().replies(["It is 42."]), [down(), down()], None);
    let two = moody(Scripted::new(), [], down());
    let (r, ev) = run(one, cfg("both", Some(second(two))), "both", "what is the answer in notes.txt?");
    assert!(answer(&r).contains("42"), "{:?} {:?}", r.outcome, told(&ev));
}

/// Too many requests for a second: not worth another AI.
#[test]
fn a_busy_second_is_waited_for() {
    let two = Arc::new(Scripted::new());
    let one = moody(Scripted::new().replies(["It is 42."]), [Some(ModelError::RateLimited)], None);
    let (r, ev) = run(one, cfg("busy", Some(second(two.clone()))), "busy", "what is the answer in notes.txt?");
    assert!(answer(&r).contains("42") && two.calls() == 0, "{:?} {:?}", r.outcome, told(&ev));
}

/// A client that would try again for minutes by itself is taken off after its second try.
#[test]
fn one_that_keeps_trying_isnt_waited_out() {
    struct Slow;
    impl ChatModel for Slow {
        fn chat(&self, _: &ChatRequest, sink: &mut dyn Sink) -> Result<Said, ModelError> {
            for attempt in 1..100 {
                if sink.should_stop() {
                    return Err(ModelError::Stopped);
                }
                sink.notice(Notice::Retrying { attempt, why: "it was silent for too long".into() });
                std::thread::sleep(Duration::from_millis(300));
            }
            Err(ModelError::Timeout)
        }
    }
    let two = Arc::new(Scripted::new().replies(["It is 42."]));
    let t0 = Instant::now();
    let (r, ev) = run(Arc::new(Slow), cfg("slow", Some(second(two))), "slow", "what is the answer in notes.txt?");
    assert!(answer(&r).contains("42") && t0.elapsed() < Duration::from_secs(15), "{:?} {:?}", r.outcome, told(&ev));
    assert!(told(&ev).iter().any(|t| t.contains("FirstCo isn't answering (it was silent for too long)")), "{:?}", told(&ev));
}

/// It holds less than the first: the conversation is made to fit, and still has the task.
#[test]
fn a_smaller_one_gets_a_shorter_conversation() {
    let long = "words of a long earlier talk ".repeat(4000);
    let mut job = Job::new("what is the answer in notes.txt?", folder("small"));
    job.history = (0..6).map(|i| (if i % 2 == 0 { "user" } else { "assistant" }.to_string(), format!("{i} {long}"))).collect();
    let two = Arc::new(Scripted::new().replies(["It is 42."]));
    let r = Runtime::new(moody(Scripted::new(), [], Some(ModelError::Unauthorized)), cfg("small", Some(second(two.clone()))), Events::none()).run(job);
    assert!(answer(&r).contains("42"), "{:?}", r.outcome);
    let seen = two.seen.lock().unwrap();
    let all: Vec<&str> = seen[0].messages.iter().filter_map(|m| m["content"].as_str()).collect();
    assert!(all.last().unwrap().contains("what is the answer"), "{:?}", all.last().map(|t| t.len()));
}

/// The first goes in circles: the second looks at it for itself, and what it says begins the new start.
#[test]
fn stuck_it_asks_the_other_one() {
    let one = Arc::new(Scripted::new().respond(|req| {
        let first = req.messages[1]["content"].as_str().unwrap_or("").to_string();
        if first.contains("<advice>") {
            assert!(first.contains("line 1 of notes.txt says 42") && first.contains("can be wrong"), "{first}");
            if req.messages.len() == 2 { "```write out.txt\n42\n```\n```test grep -q 42 out.txt```\n```done\nout.txt says 42.\n```".into() } else { "?".into() }
        } else if req.messages.len() == 2 {
            "```criteria\n- out.txt says it :: verify: grep -q 42 out.txt\n```\n```bash\nfalse\n```".into()
        } else {
            "I'm afraid this can't be done.".into()
        }
    }));
    let two = Arc::new(Scripted::new().replies(["```read notes.txt```", "REPORT: the cause: line 1 of notes.txt says 42, and it was never read. Write that."]));
    let c = RuntimeConfig { persist: true, ..cfg("stuck", Some(second(two.clone()))) };
    let (r, ev) = run(one, c, "stuck", "make out.txt say the answer");
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?} {:?}", r.outcome, told(&ev));
    assert!(told(&ev).iter().any(|t| t == "Stuck: asking helper what it would do"), "{:?}", told(&ev));
    let seen = two.seen.lock().unwrap();
    let asked = seen[0].messages[1]["content"].as_str().unwrap();
    assert!(asked.contains("make out.txt say the answer") && asked.contains("It is stuck") && asked.contains("`false`") && asked.contains("missing"), "{asked}");
    assert!(ev.iter().any(|e| matches!(e, Event::AgentStarted { name, model, .. } if name == "adviser" && model == "two/helper")));
    // (one that may only go on isn't asked)
    let quiet = Arc::new(Scripted::new());
    let mut silent = second(quiet.clone());
    silent.advises = false;
    let c = RuntimeConfig { persist: true, ..cfg("stuck2", Some(silent)) };
    let never = Arc::new(Scripted::new().respond(|req| if req.messages.len() == 2 { "```criteria\n- x :: verify: false\n```\n```bash\nfalse\n```".into() } else { "I'm afraid this can't be done.".into() }));
    run(never, c, "stuck2", "make out.txt say the answer");
    assert_eq!(quiet.calls(), 0);
}
