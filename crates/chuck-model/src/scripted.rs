//! A stand-in model for tests: replies come from a script, per model id or
//! from a shared queue, and every request is recorded.

use crate::{ChatModel, ChatRequest, ModelError, Outcome, Sink, Usage};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

/// A reply function gets the request and returns the reply text.
type Responder = Box<dyn Fn(&ChatRequest) -> String + Send + Sync>;

#[derive(Default)]
pub struct Scripted {
    queues: Mutex<HashMap<String, VecDeque<String>>>,
    shared: Mutex<VecDeque<String>>,
    responder: Option<Responder>,
    pub seen: Mutex<Vec<ChatRequest>>,
    /// Characters per streamed piece (0: 40).
    piece: usize,
}

impl Scripted {
    pub fn new() -> Scripted {
        Scripted::default()
    }

    /// Stream replies `n` characters at a time (a real API sends a token or a few).
    pub fn chunk(mut self, n: usize) -> Scripted {
        self.piece = n.max(1);
        self
    }

    /// Replies for any model, in order.
    pub fn replies(self, rs: impl IntoIterator<Item = impl Into<String>>) -> Scripted {
        self.shared.lock().unwrap().extend(rs.into_iter().map(Into::into));
        self
    }

    /// Replies for one model id (checked before the shared queue).
    pub fn for_model(self, model: &str, rs: impl IntoIterator<Item = impl Into<String>>) -> Scripted {
        self.queues.lock().unwrap().entry(model.to_string()).or_default()
            .extend(rs.into_iter().map(Into::into));
        self
    }

    /// Compute replies from the request (when order across threads varies).
    pub fn respond(mut self, f: impl Fn(&ChatRequest) -> String + Send + Sync + 'static) -> Scripted {
        self.responder = Some(Box::new(f));
        self
    }

    pub fn calls(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

/// What a strict chat API refuses: after the system prompt, turns must
/// alternate user / assistant, start with the user, end with the user (it
/// is asked to reply), and none may be empty. A fake that accepts what the
/// real one wouldn't hides bugs.
pub fn shape_problem(req: &ChatRequest) -> Option<String> {
    let turns: Vec<&serde_json::Value> = req.messages.iter().skip_while(|m| m["role"] == "system").collect();
    if turns.iter().any(|m| m["role"] == "system") {
        return Some("a system message after the conversation started".into());
    }
    let mut want = "user";
    for (i, m) in turns.iter().enumerate() {
        if m["role"] != want {
            return Some(format!("message {i} is {} where a {want} turn belongs (roles must alternate)", m["role"]));
        }
        let empty = match &m["content"] {
            serde_json::Value::String(t) => t.trim().is_empty(),
            serde_json::Value::Array(a) => a.is_empty(),
            _ => true,
        };
        if empty {
            return Some(format!("message {i} ({want}) is empty"));
        }
        want = if want == "user" { "assistant" } else { "user" };
    }
    (want != "assistant").then(|| "the last message isn't the user's".into())
}

impl ChatModel for Scripted {
    /// A tiny real picture, whatever was asked for.
    fn draw(&self, model: Option<&str>, prompt: &str, _: (u32, u32)) -> Result<(String, crate::Drawn), ModelError> {
        if prompt.contains("refuse") {
            return Err(ModelError::Declined("not that".into()));
        }
        const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\rIDATx\x9cc\xf8\xcf\xc0\xf0\x1f\0\x05\0\x01\xff\x89\x99=\x1d\0\0\0\0IEND\xaeB`\x82";
        Ok((model.unwrap_or("painter").to_string(), crate::Drawn::Bytes(PNG.to_vec())))
    }

    fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).push(req.clone());
        if let Some(p) = shape_problem(req) {
            return Err(ModelError::Http { status: 400, message: format!("invalid messages: {p}") });
        }
        if sink.should_stop() {
            return Err(ModelError::Stopped);
        }
        // no lock is held while the responder runs: agents' calls go on in parallel, as on the real API
        let queued = self.queues.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&req.model).and_then(|q| q.pop_front());
        let queued = queued.or_else(|| self.shared.lock().unwrap_or_else(|e| e.into_inner()).pop_front());
        let text = queued.or_else(|| self.responder.as_ref().map(|f| f(req))).unwrap_or_else(|| "Done.".to_string());
        // `@cut` at the end: the reply stops at the length limit there
        // (`@broken`: the line breaks there)
        let (text, cut) = match (text.strip_suffix("@cut"), text.strip_suffix("@broken")) {
            (Some(t), _) => (t.to_string(), Some("length")),
            (_, Some(t)) => (t.to_string(), Some("broken")),
            _ => (text, None),
        };
        // `@thought` first: a server that files the whole reply under its thoughts
        if let Some(t) = text.strip_prefix("@thought\n") {
            sink.think(t);
            return Ok(Outcome { reasoning: t.to_string(), finish: Some("stop".into()), model: req.model.clone(), usage: Some(Usage { prompt: 50, completion: 5, ..Usage::default() }), ..Outcome::default() });
        }
        // `@thinks 3000\n…\n@says\n` first: it thinks that, over so many milliseconds, and then goes on
        let (mut thought, mut text) = (String::new(), text);
        if let Some((ms, (t, says))) = text.strip_prefix("@thinks ").and_then(|r| r.split_once('\n')).and_then(|(ms, r)| Some((ms.trim().parse::<u64>().ok()?, r.split_once("\n@says\n")?))) {
            let letters: Vec<char> = t.chars().collect();
            let pieces = letters.len().div_ceil((ms / 30).max(1) as usize).max(1);
            let pause = std::time::Duration::from_micros(ms * 1000 / letters.len().div_ceil(pieces).max(1) as u64);
            let begun = std::time::Instant::now();
            for (n, p) in letters.chunks(pieces).enumerate() {
                if sink.should_stop() {
                    return Err(ModelError::Stopped);
                }
                sink.think(&p.iter().collect::<String>());
                // (by the clock: some systems sleep longer than they are asked to)
                std::thread::sleep((pause * (n as u32 + 1)).saturating_sub(begun.elapsed()));
            }
            (thought, text) = (t.to_string(), says.to_string());
        }
        // `@call name {json}` lines are function calls, as the API returns them when tools were offered
        let mut calls = Vec::new();
        let text = if req.tools.is_some() && text.contains("@call ") {
            let mut kept = Vec::new();
            for line in text.lines() {
                match line.trim_start().strip_prefix("@call ").and_then(|r| r.split_once(' ')) {
                    Some((name, args)) => calls.push((name.to_string(), args.trim().to_string())),
                    None => kept.push(line),
                }
            }
            kept.join("\n")
        } else {
            text
        };
        let chars: Vec<char> = text.chars().collect();
        let piece = if self.piece == 0 { 40 } else { self.piece };
        for chunk in chars.chunks(piece) {
            sink.delta(&chunk.iter().collect::<String>());
        }
        // calls stream their arguments in pieces too, as the API sends them
        for (i, (name, args)) in calls.iter().enumerate() {
            let a: Vec<char> = args.chars().collect();
            for piece in a.chunks(40) {
                sink.call(i, name, &piece.iter().collect::<String>());
            }
        }
        Ok(Outcome {
            usage: Some(Usage { prompt: (req.sent_chars() / 4) as u64 + 50, completion: (text.len() / 4) as u64 + 5,
                                ..Usage::default() }),
            text, reasoning: thought, finish: Some(if let Some(why) = cut { why } else if calls.is_empty() { "stop" } else { "tool_calls" }.into()),
            model: req.model.clone(), calls,
        })
    }
}
