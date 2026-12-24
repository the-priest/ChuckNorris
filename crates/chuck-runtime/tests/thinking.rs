//! An AI may think as long as it likes. Only a thought that is none any more
//! is stopped, and what it had worked out by then is never lost.

use chuck_model::{shape_problem, ChatModel, ChatRequest, ModelError, Outcome as Reply, Reasoning, Sink};
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// (what it thinks, what it says, how the reply ends)
type Said = (String, &'static str, &'static str);

type Says = Box<dyn Fn(usize, &ChatRequest) -> Said + Send + Sync>;

/// Thinks aloud, as a service sends it: a few words at a time.
struct Thinker {
    says: Says,
    seen: Mutex<Vec<ChatRequest>>,
    /// How long it takes over each piece.
    slow: Duration,
}

impl ChatModel for Thinker {
    fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<Reply, ModelError> {
        assert_eq!(shape_problem(req), None);
        let n = { let mut s = self.seen.lock().unwrap(); s.push(req.clone()); s.len() };
        let (thought, text, finish) = (self.says)(n, req);
        let letters: Vec<char> = thought.chars().collect();
        for p in letters.chunks(if self.slow.is_zero() { 31 } else { 400 }) {
            if sink.should_stop() {
                return Err(ModelError::Stopped);
            }
            std::thread::sleep(self.slow);
            sink.think(&p.iter().collect::<String>());
        }
        if !text.is_empty() {
            sink.delta(text);
        }
        Ok(Reply { text: text.into(), reasoning: thought, finish: Some(finish.into()), model: req.model.clone(), ..Reply::default() })
    }
}

struct Ran {
    outcome: Outcome,
    asked: Vec<ChatRequest>,
    events: Vec<Event>,
}

fn run(name: &str, slow: u64, steer: Option<Receiver<String>>, stop: Option<Arc<AtomicBool>>, says: impl Fn(usize, &ChatRequest) -> Said + Send + Sync + 'static) -> Ran {
    let dir = std::env::temp_dir().join(format!("chuck-thinking-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let model = Arc::new(Thinker { says: Box::new(says), seen: Mutex::default(), slow: Duration::from_millis(slow) });
    let (tx, rx) = channel();
    let cfg = RuntimeConfig { store: dir.join(".s"), reasoning: Reasoning { budget: 32_768 }, think_each_step: true, ..RuntimeConfig::default() };
    let mut job = Job::new("which knot holds best on a fishing line?", &dir);
    job.steer = steer;
    if let Some(s) = stop {
        job.stop = s;
    }
    let r = Runtime::new(model.clone(), cfg, Events(Some(tx))).run(job);
    let _ = std::fs::remove_dir_all(&dir);
    let asked = std::mem::take(&mut *model.seen.lock().unwrap());
    let events: Vec<Event> = rx.try_iter().collect();
    // what is between it and Chuck is shown to nobody
    for e in &events {
        if let Event::Said { text, .. } | Event::Typing { text, .. } | Event::Step { text, .. } | Event::Notice { text, .. } = e {
            assert!(!text.contains("thoughts_so_far") && !text.contains("were stopped there"), "{e:?}");
        }
    }
    Ran { outcome: r.outcome, asked, events }
}

fn last(r: &ChatRequest) -> String {
    r.messages.last().unwrap()["content"].as_str().unwrap().to_string()
}

fn answered(r: &Ran, with: &str) {
    assert!(matches!(&r.outcome, Outcome::Answered { text } if text == with), "{:?}", r.outcome);
}

/// Thoughts nobody wrote for a test: the history of this program, and how it works.
fn honest(letters: usize) -> String {
    concat!(include_str!("../../../CHANGELOG.md"), include_str!("../src/lead.rs"), include_str!("../src/exec.rs"), include_str!("../src/agent.rs")).chars().filter(|c| *c != '`').skip(4000).take(letters).collect()
}

fn thoughts(r: &Ran) -> Vec<(u64, String)> {
    r.events.iter().filter_map(|e| match e { Event::Thinking { secs, text, done: true, .. } => Some((*secs, text.clone())), _ => None }).collect()
}

const KNOT: &str = "The Palomar knot.";

#[test]
fn a_long_thought_is_heard_to_its_end() {
    let t = honest(500_000);
    assert!(t.len() > 400_000);
    let (begins, ends) = (t[..60].trim().to_string(), t.trim_end().chars().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect::<String>());
    let r = run("long", 0, None, None, move |_, _| (t.clone(), KNOT, "stop"));
    answered(&r, KNOT);
    assert_eq!(r.asked.len(), 1);
    let done = thoughts(&r);
    assert!(done.len() == 1 && done[0].1.starts_with(&begins) && done[0].1.ends_with(&ends) && done[0].1.len() < 70_000, "{}", done.len());
    assert!(r.events.iter().any(|e| matches!(e, Event::Thinking { done: false, .. })), "it is seen while it thinks");
}

#[test]
fn where_it_goes_round_or_stops_making_sense_it_is_brought_back_and_goes_on_thinking() {
    let circle = |i: usize| format!("{} maybe the clinch knot is better after all, but then it slips when wet {}. Let me think about the clinch knot again. ",
        ["Hmm,", "Wait,", "Actually,", "But no,", "OK so"][i % 5], ["once more", "again", "there", "as well"][i % 4]);
    let circles: String = (0..3000).map(circle).collect();
    let same = "But is that so? ".repeat(20_000);
    let mut d = 88172645463325252u64;
    let mut dice = move |n: usize| { d ^= d << 13; d ^= d >> 7; d ^= d << 17; (d % n as u64) as usize };
    let bits = ["ing", "ви", "ση", "الم", "浩荡", "ป", "ment", "ност", "kar", "글", "ध्य", "ex", "ло", "ία", "น้ำ", "שלו", "ist", "하", "ura", "zz", "και"];
    let salad: String = (0..40_000).map(|_| format!("{}{} ", bits[dice(bits.len())], bits[dice(bits.len())])).collect();
    for (name, rubbish, told) in [("circles", circles, "went round in circles"), ("same", same, "went round in circles"), ("salad", salad, "stopped making sense")] {
        let good = format!("{}\n\nSo a doubled line through the eye is what counts.\n\n", honest(5000));
        let g = good.clone();
        let r = run(name, 0, None, None, move |n, _| if n == 1 { (format!("{g}{rubbish}"), "", "length") } else { ("That settles it.".into(), KNOT, "stop") });
        answered(&r, KNOT);
        assert_eq!(r.asked.len(), 2, "{name}");
        let l = last(&r.asked[1]);
        assert!(l.contains(told) && l.contains("a doubled line through the eye is what counts") && l.contains(honest(5000)[..200].trim()), "{name}: {l}");
        assert!(l.len() < good.len() + 16_000, "{name}: {} letters of it went along", l.len());
        assert_eq!((r.asked[1].reasoning.budget, r.asked[1].unstick), (32_768, false), "{name}: it goes on thinking");
        assert!(r.events.iter().any(|e| matches!(e, Event::Step { text, .. } if text.contains("goes on from where"))), "{name}");
        let done = thoughts(&r);
        assert!(done.len() == 1 && done[0].1.ends_with("That settles it.") && done[0].1.contains("a doubled line"), "{name}: one thought, whatever it took: {}", done.len());
    }
}

#[test]
fn one_that_never_finds_its_way_answers_without_thinking_or_the_job_ends() {
    // it only loses itself when it thinks
    let r = run("lost", 0, None, None, |_, req| if req.reasoning.budget > 0 { ("Round and round it goes. ".repeat(9000), "", "length") } else { (String::new(), KNOT, "stop") });
    answered(&r, KNOT);
    assert_eq!(r.asked.iter().map(|q| q.reasoning.budget > 0).collect::<Vec<_>>(), [true, true, true, false]);
    assert!(r.asked.iter().all(|q| last(q).matches("<thoughts_so_far>").count() <= 1), "each time it hears it once");
    // it always does, whatever it is told
    let t = Instant::now();
    let r = run("hopeless", 0, None, None, |_, _| ("Round and round it goes. ".repeat(9000), "", "length"));
    assert!(matches!(r.outcome, Outcome::Paused { .. }) && r.asked.len() < 60 && t.elapsed() < Duration::from_secs(60), "{:?} after {}", r.outcome, r.asked.len());
}

#[test]
fn a_thought_longer_than_one_reply_goes_on_in_the_next() {
    for (name, how, says) in [("full", "length", "filled the whole length"), ("line", "broken", "connection broke")] {
        let all: Vec<char> = honest(120_000).chars().collect();
        let part = move |n: usize| all[(n - 1) * 30_000..n * 30_000].iter().collect::<String>();
        let p = part.clone();
        let r = run(name, 0, None, None, move |n, _| if n < 4 { (p(n), "", how) } else { (p(4), KNOT, "stop") });
        answered(&r, KNOT);
        assert_eq!(r.asked.len(), 4, "{name}");
        for (i, q) in r.asked.iter().enumerate().skip(1) {
            let (l, had) = (last(q), part(i));
            let end = had.trim_end().chars().rev().take(100).collect::<Vec<_>>().into_iter().rev().collect::<String>();
            assert!(l.contains(says) && l.contains(&end) && l.matches("<thoughts_so_far>").count() == 1, "{name} {i}: {l}");
            assert!(q.reasoning.budget > 0 && l.len() < 60_000, "{name} {i}");
        }
        assert_eq!(thoughts(&r).len(), 1, "{name}: one thought");
    }
}

#[test]
fn what_you_say_is_heard_in_the_middle_of_a_thought_and_the_thought_goes_on() {
    let (tx, rx) = channel();
    let t = Instant::now();
    // (left alone, the first one would take a minute)
    let r = run("spoken", 50, Some(rx), None, move |n, _| {
        if n > 1 {
            return ("Braided, then.".into(), "The Palomar knot, doubled.", "stop");
        }
        let tx = tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            tx.send("for braided line, I mean".into()).unwrap();
        });
        (honest(480_000), "Too late.", "stop")
    });
    answered(&r, "The Palomar knot, doubled.");
    assert!(r.asked.len() == 2 && t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
    let l = last(&r.asked[1]);
    assert!(l.contains("for braided line, I mean") && l.contains("they spoke to you while you were thinking") && l.contains(honest(480_000)[..100].trim()), "{l}");
    assert!(r.asked[1].reasoning.budget > 0);
}

#[test]
fn stop_ends_a_thought_at_once() {
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    let t = Instant::now();
    let r = run("stop", 50, None, Some(stop), move |_, _| {
        // (half a second after it began to think, however long it took until then)
        let s = s.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            s.store(true, Ordering::Relaxed);
        });
        (honest(480_000), "Too late.", "stop")
    });
    assert!(!matches!(r.outcome, Outcome::Answered { .. }) && r.asked.len() == 1 && t.elapsed() < Duration::from_secs(5), "{:?} {:?}", r.outcome, t.elapsed());
    assert!(thoughts(&r).len() == 1, "what it had thought can still be read");
}
