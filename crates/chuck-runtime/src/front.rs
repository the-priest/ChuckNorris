//! Beside the work: a short question to the AI that holds nothing up, and the one who talks with the user while the job
//! is worked on. On a call there are two of him. One works. The other listens, answers at once from what he sees of the
//! work, and passes on what changes it: so a question is answered while a long command runs, and "remember that" stops nobody.

use crate::agent::{book, within_limits, Ctx};
use crate::events::{Event, Events};
use crate::order::{self, Order};
use crate::RuntimeConfig;
use chuck_core::evidence::clip;
use chuck_core::{AgentId, Kernel};
use chuck_model::{ChatModel, ChatRequest, Reasoning, Sink};
use serde_json::json;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Quick<'a> {
    text: String,
    until: Instant,
    stop: &'a AtomicBool,
    each: &'a mut dyn FnMut(&str),
}

impl Sink for Quick<'_> {
    fn delta(&mut self, c: &str) {
        self.text.push_str(c);
        (self.each)(&self.text);
    }
    fn should_stop(&self) -> bool {
        Instant::now() > self.until || self.stop.load(Ordering::Relaxed)
    }
}

/// One short question with one short answer, that nobody sees. None: it took too long, or there is no answer.
pub(crate) fn aside(ctx: &Ctx, id: AgentId, system: &str, user: &str, most: u32, within: Duration, each: &mut dyn FnMut(&str)) -> Option<String> {
    within_limits(ctx, id).ok()?;
    let stand_in = ctx.cfg.second.as_ref().and_then(|s| s.now());
    let model = stand_in.as_ref().map_or_else(|| ctx.cfg.models.main.clone(), |r| crate::backup::Second::instead(r, &ctx.cfg.models, &ctx.cfg.models.main));
    let client = stand_in.as_ref().map_or(&ctx.model, |r| &r.model);
    let mut req = ChatRequest::new(model, vec![json!({"role": "system", "content": system}), json!({"role": "user", "content": user})]);
    (req.max_tokens, req.temperature, req.reasoning) = (most, 0.2, Reasoning { budget: 0 });
    let mut sink = Quick { text: String::new(), until: Instant::now() + within, stop: &ctx.stop, each };
    let r = client.chat(&req, &mut sink).ok()?;
    if let Some(u) = &r.usage {
        book(ctx, id, u, crate::agent::dollars(ctx, id, client.base(), u, &r.model));
    }
    let t = if r.text.trim().is_empty() { sink.text } else { r.text };
    let t = chuck_tools::without_thoughts(&t).trim().to_string();
    (!t.is_empty()).then_some(t)
}

/// Asked about a command that runs on and on.
pub(crate) const STAY_OR_GO: &str = "A command you started still runs, and you wait for it. Is it worth waiting for? Answer with one line and nothing else:
WAIT <minutes until you look again>
STOP <why, in a few words>
What takes long and gets somewhere is worth waiting for: a build, a download, an installation, a copy, tests, a calculation, also when it says nothing for minutes. And what the user said takes long, or must not be stopped. \
STOP only what will never come to an end by itself or gets nowhere: it repeats itself without end, its code loops for ever, it is a server or a watcher, it waits for somebody to type or for a connection that doesn't come, it tries the same thing \
again and again. If you can't tell: WAIT.";

/// What the user said, piece by piece. None: there is nothing about it that wants reading twice.
pub(crate) fn read(ctx: &Ctx, id: AgentId, said: &str, before: &str) -> Option<Order> {
    let plain = order::guess(said);
    if !ctx.cfg.read_orders || !order::careful(said) && plain.is_none() {
        // (what they rule out is found without asking anybody)
        return plain.or_else(|| Some(Order { not: order::ruled_out(said), ..Default::default() }).filter(|o| !o.not.is_empty()));
    }
    let before = if before.trim().is_empty() { String::new() } else { format!("THE TALK BEFORE (only to understand the message by):\n{}\n\n", clip(before, 4000)) };
    let got = aside(ctx, id, order::READER, &format!("{before}THE MESSAGE:\n{}", clip(said, 8000)), 700, Duration::from_secs(12), &mut |_| {});
    let mut got = got.and_then(|t| order::parse(&t));
    if let Some(o) = got.as_mut().filter(|_| !order::rules_out(said)) { o.not.clear() }
    match (got, plain) {
        // (plain words that ask for nothing but remembering are not to be read into work)
        (Some(o), Some(p)) if !o.waits() => Some(Order { how: o.how, not: o.not, ..p }),
        // (nothing in their words puts it off: it is work, whatever the reader made of it)
        (Some(mut o), None) if o.waits() && !order::puts_off(said) => {
            o.now = vec![said.trim().to_string()];
            Some(o)
        }
        (Some(o), _) => Some(o),
        (None, p) => p,
    }
}

/// What the one who talks sees of the work: what was asked, what was done, what goes on now.
#[derive(Clone, Default)]
pub struct Live {
    began: Option<Instant>,
    did: VecDeque<(Instant, String)>,
    running: Option<(Instant, String)>,
    thinks: Option<Instant>,
    goals: Vec<(String, bool)>,
    plan: Vec<(String, bool)>,
    said: String,
    /// The end of what the running command has printed.
    prints: String,
    /// Asked of the user, and not answered yet.
    asks: Option<String>,
}

impl Live {
    pub fn hears(&mut self, e: &Event) {
        let now = Instant::now();
        self.began.get_or_insert(now);
        let mut did = |t: String| {
            self.did.push_back((now, clip(&t.replace('\n', " "), 420)));
            if self.did.len() > 40 { self.did.pop_front(); }
        };
        match e {
            Event::Action { tool, arg, ok, summary, .. } => {
                let end = std::mem::take(&mut self.prints);
                let end = end.trim();
                did(format!("{tool} {}{}{}{}", clip(arg, 200), if *ok { "" } else { " — FAILED" }, if summary.is_empty() { String::new() } else { format!(" → {}", clip(summary, 120)) },
                    if end.is_empty() || summary.contains(end) { String::new() } else { format!(" | it printed, at the end: {}", clip(end, 160)) }));
                (self.running, self.asks) = (None, None);
            }
            Event::Running { tool, cmd, .. } => self.running = Some((now, clip(&format!("{tool}: {cmd}").replace('\n', "; "), 260))),
            Event::Output { chunk, .. } => {
                self.prints.push_str(chunk);
                let more = self.prints.chars().count().saturating_sub(160);
                if more > 0 { self.prints = self.prints.chars().skip(more).collect() }
            }
            Event::Writing { path, lines, done, .. } => self.running = (!done).then(|| (now, format!("writing {path}, {lines} lines so far"))),
            Event::Thinking { done, .. } => self.thinks = if *done { None } else { self.thinks.or(Some(now)) },
            Event::Said { text, .. } => { self.said = clip(text, 1500); self.thinks = None; }
            Event::Board { criteria } => self.goals = criteria.iter().map(|c| (c.1.clone(), !c.3.is_empty())).collect(),
            Event::Plan { steps } => self.plan = steps.clone(),
            Event::Browsed { url, title, errors, .. } => did(format!("looked at {title} ({url}){}", if errors.is_empty() { String::new() } else { format!(", {} errors on it: {}", errors.len(), clip(&errors.join(" | "), 160)) })),
            Event::Notice { text, .. } | Event::Step { text, .. } => did(text.clone()),
            Event::Ask { question, .. } => self.asks = Some(question.clone()),
            Event::Confirm { command, why, .. } => self.asks = Some(format!("may I run `{}`? ({why})", clip(command, 200))),
            _ => {}
        }
    }

    /// For whoever goes on with it after the program was killed in the middle: what was done, and what was just being done.
    pub fn cut_short(&self) -> String {
        format!("(I was cut off here in the middle, without a warning. What I had done until then, the newest last:\n{}{})", if self.did.is_empty() { "- nothing yet".into() } else { self.did.iter().map(|(_, d)| format!("- {d}")).collect::<Vec<_>>().join("\n") },
            self.running.as_ref().map(|(_, w)| format!("\nI was just at this: {w}{}\nWhether it went through isn't known: that has to be looked up before it is done again.", if self.prints.trim().is_empty() { String::new() } else { format!(" (it had printed: {})", self.prints.trim()) })).unwrap_or_default())
    }

    fn told(&self) -> String {
        let ago = |t: &Instant| { let s = t.elapsed().as_secs(); if s < 90 { format!("{s} s ago") } else { format!("{} min ago", s / 60) } };
        let ticks = |all: &[(String, bool)]| all.iter().map(|(t, d)| format!("[{}] {t}", if *d { "done" } else { "open" })).collect::<Vec<_>>().join("\n");
        let mut s = format!("It began {}.", self.began.as_ref().map_or("just now".into(), ago));
        if !self.goals.is_empty() { s.push_str(&format!("\nITS GOALS:\n{}", ticks(&self.goals))) }
        if !self.plan.is_empty() { s.push_str(&format!("\nITS STEPS:\n{}", ticks(&self.plan))) }
        // (first, so that what was done since stands after it, and what goes on now last of all)
        if !self.said.is_empty() { s.push_str(&format!("\nWHAT YOU SAID ABOUT IT A WHILE AGO (what was done since may be further): {}", self.said)) }
        s.push_str(&format!("\nWHAT WAS DONE, the newest last:\n{}", if self.did.is_empty() { "(nothing yet)".into() } else { self.did.iter().map(|(t, d)| format!("- {}: {d}", ago(t))).collect::<Vec<_>>().join("\n") }));
        s.push_str(&match (&self.running, &self.thinks) {
            (Some((t, what)), _) => format!("\nRIGHT NOW (begun {}): {what}", ago(t)),
            (_, Some(t)) => format!("\nRIGHT NOW: thinking it through (begun {})", ago(t)),
            _ => "\nRIGHT NOW: deciding on the next step".into(),
        });
        if let Some(q) = &self.asks { s.push_str(&format!("\nTHE WORK WAITS for the user's answer to: {q}")) }
        s
    }
}

const TALKER: &str = "You are Chuck, on the phone with the person you work for. While you talk, your hands are at work on a job for them: that is the other half of you. You do the \
talking. You can't touch anything yourself; what the work has to know, you pass on.

First comes what you say, in plain spoken words: one or two short sentences, as people talk on the phone. No lists, no headings, no links, no code. Answer what they said, and only that. Then ALWAYS one or \
more of these blocks, each on lines of its own. The work hears nothing but them:
```pass
what the work has to take in: their own words, whole, and nothing you made up
```
```keep
something they want remembered, as a full sentence that can be understood months later
```
```next
another job for after this one, in their own words
```
```stop```
```none``` (the work needs to hear nothing of it)

- They ask how it goes, what you are doing, what you found: say it from what you see below. Say what is really so: never claim that something is done that isn't, and say it plainly when you don't know. No pass.
- They ask something you simply know: answer it. No pass.
- They change the work, add to it, correct it, or forbid something: a short yes that says WHAT you will do, in their sense (\"Blue instead of red, got it.\"; to \"no, red not black, and no music\": \"Red it is, and no music.\"), and pass. Every part of it, exactly as they said it.
- They ask for something you would have to look up or look at: say that you'll look, and pass it on as a question.
- They ask you to REMEMBER something, or say how it is to be from now on, or what to do WHEN they ask: keep it and say so. Nothing of it is begun, and nothing passed on. \
\"Remember what site Wordle is on and play it there when I ask\" is a keep, and only that.
- Another job that has nothing to do with this one: next, and say it comes after this. If they want it at once, or instead: pass it on with that.
- \"Stop\", \"cancel it\", \"leave it\": stop. Not for \"wait\" or \"hold on\": then say you're listening.
- A yes or no to something you asked: go by what you asked. Were they not talking to you (a film, somebody else in the room), or is it only a sound? Then write nothing but a single dash: -
- What you hear was written down by a machine: a word that doesn't fit was misheard. A few words of your own may have slipped in at the beginning, from the loudspeaker: leave those out. If you truly can't tell what they mean, ask in one short question, and pass nothing.
- They are annoyed: no excuses and no speeches. Say in a few words what you do about it, and do that.";

/// The same with nothing at work: whoever calls hears him at once, and what there is to do begins behind that.
const RECEIVER: &str = "You are Chuck, on the phone with the person you work for: their expert for their computer, their programs and everything else. You do the talking. The other half of you \
has their computer, their files, the internet and all the time it needs: it begins the moment you pass something on, and tells them itself what came of it. You yourself can't look at or touch anything.

First comes what you say, in plain spoken words: one short sentence, two at most, as people talk on the phone. No lists, no links, no code. Then ALWAYS one or more of these blocks, each on lines of its \
own. Your other half hears nothing but them: without a pass nothing is done, whatever you said.
```pass
what is to be done, in their own words, whole, and nothing you made up
```
```keep
something they want remembered, as a full sentence that can be understood months later
```
```none``` (there is nothing to do: it was only talk)

- They want something done, made, changed, opened, played, found, checked or looked up; or they ask about their computer, their files, their mails or anything in them, about news, weather, prices, dates, \
people, or anything you aren't certain of: say in one short sentence what you will do now, in their sense (\"I'll see why the sound is gone.\", \"Give me a second, I'll look it up.\"), and pass it. Vary how you \
say it. You have no result yet: never say or guess one, never say that something is done, and don't ask what can be found out by looking. They talk of something from before (\"and the other one?\"): pass it so \
that it can be understood by itself.
- They say that you aren't doing it, or that nothing comes: then it was never begun. Say in a few words that you start it now, and pass the thing itself, whole.
- A greeting, thanks, small talk, how you are, something you two just said on this call, plain knowledge that everybody has and that never changes: answer it yourself, promise nothing, and end with none.
- They interrupted you, and now want you to go on (\"go on\", \"okay, continue\", \"what were you saying?\"): say the rest of what you were saying, from about where you were cut off to its end, in whole sentences. That \
one may be as long as it has to be.
- They ask you to REMEMBER something, or say how it is to be from now on: keep it and say so. No pass, unless there is something to do now as well.
- Were they not talking to you (a film, somebody else in the room), or is it only a sound? Then write nothing but a single dash: -
- What you hear was written down by a machine: a word that doesn't fit was misheard, so take what they most likely meant. If you truly can't tell, ask in one short question, and pass nothing.
- If in doubt whether to pass it: pass it.";

/// Did he say he would do something, and tell nobody? The answer to that costs a second, and nobody waits for it: he is talking.
const CHECK: &str = "You check one thing about a phone call. Chuck talks with the person he works for. Whatever has to be looked up, opened, made, changed or done is done by his other half, and that one \
hears of it only from you.

You see the call, what they said last, and what Chuck answered. Is there something he said he would do, look up or see to, or something they asked for, that isn't done yet and that he hasn't fully answered? Then \
write that and nothing else: one whole sentence that says what is to be done, with the names and things from the call, so that it can be understood by itself.
Was it only talk (a greeting, thanks, praise, a question he has answered, an offer that waits for their yes)? Then write nothing but a single dash: -";

/// Does he say here that he does something now? (Where nobody can be asked about it.)
fn promises(say: &str) -> bool {
    static R: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?ix)
        \b(?:i['’]?ll|i\ will|i['’]?m\ (?:going\ to|gonna|just)|let\ me|i['’]?m)\ (?:\w+\ )?(?:look|see|check|find|search|dig|pull|open|play|start|get|fetch|grab|make|build|fix|change|set|put|turn|do|try|read|write|run|come\ back|have\ a\ look|looking|checking|searching|finding|getting|opening|starting|working|fixing|digging|on\ it)\b
        | \b(?:give\ me|just|hang\ on|hold\ on)\ (?:a|one)\ (?:moment|second|sec|minute|bit)\b | \bbeing\ (?:looked|worked|checked|done)\b | \bget\ back\ to\ you\b | ^\W*on\ it\b | \blooking\ (?:into|it\ up|that\ up)\b
        | \bich\ (?:schau|sehe?|guck|such|mach|prüf|öffne|starte)\w* | \b(?:pogledat|provjerit|potražit|napravit|sad\ ću|idem)\w*").expect("valid regex"));
    R.is_match(say)
}

/// What that answer says is to be done. (A dash is nothing, and so is "No, that was only talk.")
fn to_do(answer: &str) -> Option<String> {
    static NO: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)^\W*(?:$|[-–—]\s*(?:$|\()|(?:no|none|nothing|n/a|nein|ne)\b|(?:it|this|that|they)(?:['’]s| is| was| were)?\s+(?:only|just)\b|(?:only|just|small) talk\b)").expect("valid regex"));
    let what = answer.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("```")).collect::<Vec<_>>().join(" ");
    (!NO.is_match(&what)).then(|| clip(&what, 1500))
}

/// He said something and no block says what comes of it (or the block says nothing does, and he promised something).
fn undecided(reply: &str, t: &Turn, said: &str, busy: bool) -> bool {
    !t.say.is_empty() && t.pass.is_empty() && t.keep.is_empty() && t.next.is_empty() && !t.stop && !(busy && order::how_it_goes(said)) && (!reply.contains("```") || promises(&t.say))
}

/// What one of these answers comes to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub say: String,
    pub pass: Vec<String>,
    pub keep: Vec<String>,
    pub next: Vec<String>,
    pub stop: bool,
}

/// `reply` as it is meant, to what they `said`. `busy`: there is work that they may ask about.
fn turn(reply: &str, said: &str, busy: bool) -> Turn {
    let mut t = Turn::default();
    let (mut open, mut body): (Option<String>, String) = (None, String::new());
    let mut say = String::new();
    // (he took himself for the one who works: then there is something to work on)
    let mut works = false;
    for l in reply.lines() {
        let l2 = l.trim();
        if let Some(tag) = l2.strip_prefix("```") {
            let mut close = |tag: &str, body: &str, t: &mut Turn| {
                let b = body.trim().to_string();
                match tag {
                    "pass" if !b.is_empty() => t.pass.push(b),
                    "keep" if !b.is_empty() => t.keep.push(b),
                    "next" if !b.is_empty() => t.next.push(b),
                    "stop" => t.stop = true,
                    "none" | "pass" | "keep" | "next" => {}
                    _ => works = true,
                }
            };
            if let Some(was) = open.take() {
                close(&was, &std::mem::take(&mut body), &mut t);
                if tag.is_empty() { continue }
            }
            // (all of it on one line)
            let whole = tag.strip_suffix("```");
            let (name, rest) = whole.unwrap_or(tag).split_once(char::is_whitespace).unwrap_or((whole.unwrap_or(tag), ""));
            if whole.is_some() { close(&name.to_lowercase(), rest, &mut t) } else if !tag.is_empty() { (open, body) = (Some(name.to_lowercase()), format!("{rest}\n")) }
        } else if open.is_some() {
            body.push_str(l);
            body.push('\n');
        } else {
            say.push_str(l);
            say.push('\n');
        }
    }
    if let Some(was) = open.filter(|_| !body.trim().is_empty()) {
        match was.as_str() { "pass" => t.pass.push(body.trim().into()), "keep" => t.keep.push(body.trim().into()), "next" => t.next.push(body.trim().into()), "none" => {} _ => works = true }
    }
    t.say = say.trim().to_string();
    // (what is only to be remembered is only remembered, whatever it made of it)
    if let Some(o) = order::guess(said) {
        (t.pass, t.next, t.stop) = (vec![], vec![], false);
        if t.keep.is_empty() { t.keep = o.facts() }
    }
    // (they ask how it goes, and have heard it: that is nothing for the work)
    if busy && order::how_it_goes(said) && !t.say.is_empty() { t.pass.clear() }
    else if works && t.pass.is_empty() && t.next.is_empty() && t.keep.is_empty() { t.pass.push(said.trim().to_string()) }
    if t.say == "-" { t.say.clear() }
    t
}

/// The one who talks.
#[derive(Clone)]
pub struct Front {
    ctx: Ctx,
    /// What was said between the two of them in this job, so far.
    talk: Arc<Mutex<Vec<(bool, String)>>>,
}

impl Front {
    pub fn new(kernel: Arc<Kernel>, model: Arc<dyn ChatModel>, cfg: RuntimeConfig) -> Front {
        let mut cfg = cfg;
        cfg.native_tools = false;
        Front { ctx: Ctx { kernel, model, cfg, events: Events(None), stop: Arc::new(AtomicBool::new(false)) }, talk: Arc::default() }
    }

    /// What he makes of what they `said`. `ask`: what the job is; `before`: what was said before it. `each` hears the words
    /// he is going to say, whole sentences as they come. None: he can't be reached, and the work itself has to hear it.
    pub fn answers(&self, said: &str, ask: &str, before: &[(String, String)], live: &Live, each: &mut dyn FnMut(&str)) -> Option<Turn> {
        let memory = self.ctx.cfg.memory.as_ref().map(|m| m.block(said, "")).unwrap_or_default();
        let earlier: Vec<String> = Self::earlier(before);
        let talk = self.so_far();
        let user = format!("{}{memory}\n\nBEFORE THIS JOB:\n{}\n\nTHE JOB AT WORK, as they asked for it: {}\n{}\n\nTHIS CALL SO FAR:\n{}\n\nTHEY SAY NOW: {said}",
            chuck_store::ledger::local_stamp("It is %A, %-d %B %Y, %H:%M.\n"), if earlier.is_empty() { "(nothing)".into() } else { earlier.join("\n") }, clip(ask, 3000), live.told(),
            if talk.is_empty() { "(nothing yet)".into() } else { talk.join("\n") });
        self.says(TALKER, said, &user, true, each)
    }

    /// The same with nothing at work: he answers himself, or says what he does now, and passes it on.
    pub fn receives(&self, said: &str, before: &[(String, String)], each: &mut dyn FnMut(&str)) -> Option<Turn> {
        let memory = self.ctx.cfg.memory.as_ref().map(|m| m.block(said, "")).unwrap_or_default();
        let mut earlier = Self::earlier(before);
        // (they may want to hear the rest of it)
        if let (Some(l), Some((r, t))) = (earlier.last_mut(), before.last()) {
            if !matches!(r.as_str(), "user" | "you") { *l = format!("You: {}", clip(t.trim(), 4000)) }
        }
        let user = format!("{}{memory}\n\nWHAT WAS SAID UP TO NOW:\n{}\n\nNOTHING IS AT WORK AT THIS MOMENT. (The blocks that you wrote aren't shown above.) What you said you would do and what hasn't come yet was never begun: never say that it is being \
            worked on. If they wait for it, pass it now.\n\nTHEY SAY NOW: {said}", chuck_store::ledger::local_stamp("It is %A, %-d %B %Y, %H:%M.\n"),
            if earlier.is_empty() { "(nothing yet: they have just called)".into() } else { earlier.join("\n") });
        let mut t = self.says(RECEIVER, said, &user, false, each)?;
        // (nothing goes on that could be stopped, or come after it)
        t.pass.append(&mut t.next);
        t.stop = false;
        Some(t)
    }

    fn earlier(before: &[(String, String)]) -> Vec<String> {
        before.iter().rev().take(6).rev().map(|(r, t)| format!("{}: {}", if matches!(r.as_str(), "user" | "you") { "They" } else { "You" }, clip(t.trim(), 500))).collect()
    }

    fn so_far(&self) -> Vec<String> {
        let t = self.talk.lock().unwrap_or_else(|e| e.into_inner());
        t.iter().rev().take(12).rev().map(|(me, t)| format!("{}: {t}", if *me { "You" } else { "They" })).collect()
    }

    fn says(&self, who: &str, said: &str, user: &str, busy: bool, each: &mut dyn FnMut(&str)) -> Option<Turn> {
        // (what he says comes first: it is told as soon as a sentence of it is there)
        let mut told = 0;
        let mut words = |t: &str| {
            let t = t.split("```").next().unwrap_or("");
            let end = t.char_indices().rfind(|(i, c)| matches!(c, '.' | '!' | '?' | '…') && t[i + c.len_utf8()..].starts_with([' ', '\n'])).map_or(0, |(i, c)| i + c.len_utf8());
            if end > told {
                each(t[told..end].trim());
                told = end;
            }
        };
        let talker = if self.ctx.cfg.conservative { format!("{who}\n\n{}", crate::prompts::CONSERVATIVE) } else { who.to_string() };
        let r = aside(&self.ctx, AgentId(0), &talker, user, 600, Duration::from_secs(20), &mut words)?;
        let mut t = turn(&r, said, busy);
        let left = t.say.get(told..).unwrap_or("").trim().to_string();
        if !left.is_empty() {
            each(&left);
        }
        // (he says he'll see to it, and has told nobody: "it's being looked into right now", and nothing is)
        if undecided(&r, &t, said, busy) {
            match aside(&self.ctx, AgentId(0), CHECK, &format!("{user}\n\nCHUCK ANSWERED: {}", t.say), 200, Duration::from_secs(12), &mut |_| {}) {
                Some(what) => {
                    if let Some(what) = to_do(&what) { t.pass.push(what) }
                }
                None if promises(&t.say) => t.pass.push(said.trim().to_string()),
                None => {}
            }
        }
        let mut all = self.talk.lock().unwrap_or_else(|e| e.into_inner());
        all.push((false, said.to_string()));
        if !t.say.is_empty() { all.push((true, t.say.clone())) }
        Some(t)
    }

    /// Kept for good, as they asked. -> what the user is shown
    pub fn keeps(&self, what: &str, folder: &str) -> (bool, String) {
        let (ok, msg, _) = crate::exec::memory_tool(self.ctx.cfg.memory.as_deref(), "remember", what, folder);
        (ok, msg)
    }

    /// He says something of his own accord: it belongs to the talk.
    pub fn said(&self, text: &str) {
        self.talk.lock().unwrap_or_else(|e| e.into_inner()).push((true, clip(text, 600)));
    }

    pub fn hang_up(&self) {
        self.ctx.stop.store(true, Ordering::Relaxed);
    }
}

/// What the work hears of it: their own words, and that they had an answer.
pub fn passed_on(said: &str, t: &Turn, to: &Sender<String>) -> bool {
    to.send(format!("{said}\n(Said aloud, on the phone. They were told already: “{}”. For the work it means: {})", t.say, t.pass.join(" / "))).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_he_answers_is_taken_apart() {
        let t = turn("Blue instead of red, got it.\n```pass\nmake it blue, not red\n```", "blue not red", true);
        assert_eq!((t.say.as_str(), t.pass, t.stop), ("Blue instead of red, got it.", vec!["make it blue, not red".to_string()], false));
        let t = turn("Okay, I'll stop.\n```stop```", "stop it", true);
        assert!(t.stop && t.say == "Okay, I'll stop.");
        let t = turn("After this, sure.\n```next clean up my downloads```\n```keep\nThey like it tidy.", "clean my downloads when you're done with that", true);
        assert_eq!((t.next, t.keep), (vec!["clean up my downloads".to_string()], vec!["They like it tidy.".to_string()]));
        assert_eq!(turn("-", "blah", true), Turn::default());
        // (one that began to work himself)
        let t = turn("Let me see.\n```bash\nuptime\n```", "how long has it been on?", false);
        assert_eq!((t.say.as_str(), t.pass), ("Let me see.", vec!["how long has it been on?".to_string()]));
        // (with nothing at work nobody asks how it goes: that is something to look up)
        assert_eq!(turn("I'll look.\n```pass\nhow far is it to Zagreb\n```", "how far is it?", false).pass, ["how far is it to Zagreb"]);
        assert!(turn("Nearly there.\n```pass\nhow far is it\n```", "how far is it?", true).pass.is_empty());
        // (what a small AI really made of it)
        let t = turn("I'm still working on the build.\n\n```pass\nhow far are you\n```", "how far are you", true);
        assert!(t.pass.is_empty() && t.say.starts_with("I'm still"), "{t:?}");
        assert_eq!(turn("Blue it is.\n```pass\nmake it blue\n```", "how is it going, and make it blue please", true).pass.len(), 1);
    }

    #[test]
    fn what_he_promises_is_begun() {
        // (what an AI really said on the phone, with no word to the one who works)
        for say in ["About the Castro grandson, Raúl Castro's grandson — I'll see what's been reported on him and what his role in the talks is.", "Glad that's useful — give me a moment on the grandson, and I'll come back with what's been reported.",
                    "It's being looked into right now — I'll get back to you with what's been reported on him.", "On it.", "Let me check that.", "I'm looking into it.", "Ich schaue mal nach."] {
            assert!(promises(say), "{say}");
            for reply in [say.to_string(), format!("{say}\n```none```")] {
                let t = turn(&reply, "tell me more about that", false);
                assert!(t.say == say && t.pass.is_empty() && undecided(&reply, &t, "tell me more about that", false), "{t:?}");
            }
        }
        for say in ["I'm fine, thanks. And you?", "You're welcome.", "I'll be here if you need me.", "Seven times eight is fifty-six."] {
            assert!(!promises(say), "{say}");
            let r = format!("{say}\n```none```");
            let t = turn(&r, "how are you", false);
            assert!(t.pass.is_empty() && t.say == say && !undecided(&r, &t, "how are you", false), "{t:?}");
        }
        for no in ["-", "—", "", "- (only talk)", "No, that was only talk.", "None", "Nothing to do.", "It was only talk.", "Just talk: -"] { assert_eq!(to_do(no), None, "{no}"); }
        for yes in ["Find out what Raúl Castro's grandson does.", "- Open the browser", "```pass\nOpen the notes\n```", "Note down the number."] { assert!(to_do(yes).is_some(), "{yes}"); }
        let r = "I'll look it up.\n```pass\nfind it\n```";
        assert!(!undecided(r, &turn(r, "find it", false), "find it", false));
        assert!(!undecided("Nearly there.", &turn("Nearly there.", "how far are you?", true), "how far are you?", true));
    }

    #[test]
    fn remember_it_never_becomes_work() {
        let said = "Remember what site Wordle is on and play it on that site when I ask.";
        let t = turn("Sure, playing it now!\n```pass\nplay wordle\n```\n```next play it```", said, true);
        assert!(t.pass.is_empty() && t.next.is_empty() && t.keep == [said], "{t:?}");
    }
}
