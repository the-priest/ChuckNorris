//! chuck-model — the only way an agent thinks: a model that answers, whoever
//! serves it.
//!
//! One trait, [`ChatModel`], with a client for each way of talking to one
//! ([`OpenAi`], [`Anthropic`], [`Ollama`]; [`connect`] picks by [`Provider`])
//! and a scripted stand-in for tests ([`Scripted`]). Every model call Chuck
//! makes goes through it from its own thread; a client is `Send + Sync` and
//! shares a connection pool.

mod anthropic;
pub mod net;
pub use net::cause as net_cause;
pub use net::{follow, roots};
mod ollama;
mod openai;
pub mod pricing;
pub mod provider;
mod scripted;

pub use pricing::{fmt_tokens, fmt_usd, is_free, ANY_FREE, price_for, price_words, sees_images, Usage, UNKNOWN};
pub use anthropic::Anthropic;
pub use ollama::Ollama;
pub use openai::OpenAi;
pub use provider::{is_local, is_near, provider, Api, Provider, FREE_MEANS, PROVIDERS};
pub use scripted::{shape_problem, Scripted};

use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

pub use net::A_THOUGHT;

/// How deep a thinking model is asked to think, in tokens (0: not at all).
/// It is a depth and no limit: a thought takes the time and the length it
/// takes. Whoever listens (`Sink::should_stop`) judges whether it still is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reasoning {
    pub budget: u32,
}

impl Default for Reasoning {
    fn default() -> Reasoning {
        Reasoning { budget: 2048 }
    }
}

/// How deep a thought may go. Services call it effort, and each has its own
/// words for it (DeepSeek: low, high, max); a budget of tokens says the same
/// to those that count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effort {
    Low,
    Medium,
    High,
    Max,
}

impl Effort {
    pub const ALL: [Effort; 4] = [Effort::Low, Effort::Medium, Effort::High, Effort::Max];

    /// The tokens a thought of this depth may take.
    pub const fn tokens(self) -> u32 {
        match self {
            Effort::Low => 2048,
            Effort::Medium => 8192,
            Effort::High => 16_384,
            Effort::Max => 32_768,
        }
    }

    /// How deep a budget of so many tokens goes.
    pub fn of(budget: u32) -> Effort {
        Effort::ALL.into_iter().find(|e| budget <= e.tokens()).unwrap_or(Effort::Max)
    }

    pub const fn key(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Max => "max",
        }
    }

    /// As people say it: "mid", "HIGH", "x-high", "maximum".
    pub fn parse(s: &str) -> Option<Effort> {
        let w: String = s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        Some(match w.as_str() {
            "low" | "lo" | "small" | "little" | "brief" | "short" | "light" | "minimal" | "min" => Effort::Low,
            "medium" | "med" | "mid" | "middle" | "normal" | "standard" => Effort::Medium,
            "high" | "hi" | "deep" | "hard" | "big" => Effort::High,
            "max" | "maximum" | "highest" | "xhigh" | "extrahigh" | "ultra" | "deepest" | "full" => Effort::Max,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct ChatRequest {
    pub model: String,
    /// OpenAI-style messages: {"role": ..., "content": string | parts}.
    pub messages: Vec<Value>,
    pub temperature: f32,
    pub max_tokens: u32,
    pub reasoning: Reasoning,
    /// Functions the model may call (OpenAI-style `tools`): what it calls
    /// comes back in [`Outcome::calls`], parsed by the API rather than
    /// written out as text. A server that refuses them gets the request
    /// without them.
    pub tools: Option<Value>,
    /// The last reply to this went round in circles: sent with a penalty on
    /// what was already written.
    pub unstick: bool,
}

impl ChatRequest {
    pub fn new(model: impl Into<String>, messages: Vec<Value>) -> ChatRequest {
        ChatRequest { model: model.into(), messages, temperature: 0.35, max_tokens: 8192,
                      reasoning: Reasoning::default(), tools: None, unstick: false }
    }

    pub fn sent_chars(&self) -> usize {
        self.messages.iter().map(|m| match m.get("content") {
            Some(Value::String(s)) => s.len(),
            Some(other) => other.to_string().len(),
            None => 0,
        }).sum()
    }
}

/// Things worth telling the user while a call runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// A transient failure; trying again.
    Retrying { attempt: u32, why: String },
    /// The server refused an optional parameter; it was dropped.
    OptionDropped(&'static str),
}

/// Where a streaming reply goes.
pub trait Sink {
    fn think(&mut self, _chunk: &str) {}
    fn delta(&mut self, _chunk: &str) {}
    fn notice(&mut self, _n: Notice) {}
    /// A function call's arguments as they stream in: call `index` (named
    /// `name`), the next `piece` of its JSON.
    fn call(&mut self, _index: usize, _name: &str, _piece: &str) {}
    /// Checked between chunks: true stops the call (Esc, or the kernel's KILL).
    fn should_stop(&self) -> bool {
        false
    }
}

/// A sink that keeps everything (tests, headless runs).
#[derive(Default, Debug)]
pub struct Collect {
    pub text: String,
    pub reasoning: String,
    pub notices: Vec<Notice>,
}

impl Sink for Collect {
    fn think(&mut self, c: &str) {
        self.reasoning.push_str(c);
    }
    fn delta(&mut self, c: &str) {
        self.text.push_str(c);
    }
    fn notice(&mut self, n: Notice) {
        self.notices.push(n);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub text: String,
    pub reasoning: String,
    pub usage: Option<Usage>,
    /// "stop", "length", ...: "length" means the reply was cut at its limit, "broken" that the line or the service
    /// broke it off. Both are to be continued.
    pub finish: Option<String>,
    /// The model that actually answered.
    pub model: String,
    /// Functions it called: (name, arguments as the JSON text it sent).
    pub calls: Vec<(String, String)>,
}

impl Outcome {
    pub fn was_cut(&self) -> bool {
        matches!(self.finish.as_deref(), Some("length" | "broken"))
    }

    /// Not by its limit: the line or the service broke it off.
    pub fn broke(&self) -> bool {
        self.finish.as_deref() == Some("broken")
    }
}

/// A picture a service made.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    /// Where to download it (for an hour or so).
    Url(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ModelError {
    /// The account is out of money: only its owner can change that.
    #[error("The account is out of credit (“{0}”): top it up at the AI service, then keep going.")]
    NoCredit(String),
    /// The conversation doesn't fit the model: a shorter one may.
    #[error("The conversation is too long for this model: {0}")]
    TooLong(String),
    #[error("The model declined this request: {0}")]
    Declined(String),
    #[error("API key rejected — check it in Settings.")]
    Unauthorized,
    /// The key is good, and this model (or this place) isn't open to it.
    #[error("The AI service doesn't let this account use that model (“{0}”): it may want the account verified first, or choose another model in Settings.")]
    Forbidden(String),
    /// What a service gives away in a day is used up: waiting a minute won't bring it back.
    #[error("Today's free requests are used up (OpenRouter gives 50 a day, and 1,000 to whoever has ever bought $10 of credit there). They are back tomorrow. To go on now, choose a paid model or another service in Settings.")]
    FreeUsedUp,
    #[error("Rate limited by the API. Give it a moment.")]
    RateLimited,
    #[error("API error (HTTP {status}): {message}")]
    Http { status: u16, message: String },
    #[error("The AI's service can't be reached: {0}. Is this computer online?")]
    Network(String),
    #[error("The API went silent for too long. Try again.")]
    Timeout,
    #[error("stopped")]
    Stopped,
    /// The call's own thread died (a bug, not the network): trying again
    /// would only do it again.
    #[error("the model call crashed: {0}")]
    Crashed(String),
}

impl ModelError {
    /// Only what went wrong, to stand within a sentence.
    pub fn why(&self) -> String {
        match self {
            ModelError::Network(why) => why.clone(),
            ModelError::Timeout => "it was silent for too long".into(),
            ModelError::RateLimited => "it says there are too many requests just now".into(),
            ModelError::Http { status, message } => format!("error {status}: {}", message.trim_end_matches('.')),
            e => e.to_string().trim_end_matches('.').to_string(),
        }
    }

    /// Worth retrying: a dropped connection, a timeout, 429 or 5xx.
    pub fn transient(&self) -> bool {
        match self {
            ModelError::RateLimited | ModelError::Network(_) | ModelError::Timeout => true,
            ModelError::Http { status, .. } => matches!(status, 408 | 425 | 500..=599),
            _ => false,
        }
    }
}

/// The one way an agent thinks.
pub trait ChatModel: Send + Sync {
    fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError>;

    /// Make a picture from words, `size` pixels wide and high. `model`: the one
    /// chosen in the settings (None: the service's best known). -> (the model that drew it, the picture)
    fn draw(&self, _model: Option<&str>, _prompt: &str, _size: (u32, u32)) -> Result<(String, Drawn), ModelError> {
        Err(ModelError::Declined("this AI service makes no pictures".into()))
    }

    /// The models this key can use (to choose from, and to check the chosen one).
    fn list_models(&self) -> Result<Vec<String>, ModelError> {
        Ok(Vec::new())
    }

    /// How many tokens a server on this computer or in this house holds for
    /// `model`, where it says so.
    fn window(&self, _model: &str) -> Option<u32> {
        None
    }

    /// The address it asks ("" for a scripted one).
    fn base(&self) -> &str {
        ""
    }
}

/// How a connection behaves, whoever is behind it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    /// The longest silence before a call is tried again.
    pub stall: Duration,
    /// How hard Claude works at each reply (low … max).
    pub effort: String,
    /// The context a model on this computer gets, in tokens.
    pub local_ctx: u32,
}

/// A client for this service at `base` (its own address when empty).
pub fn connect(p: &Provider, base: &str, key: &str, t: &Tuning) -> Arc<dyn ChatModel> {
    let base = if base.trim().is_empty() { p.base } else { base };
    match p.api {
        Api::OpenAi => Arc::new(OpenAi::new(base, key, t.stall)),
        Api::Anthropic => Arc::new(Anthropic::new(base, key, t.stall, &t.effort)),
        Api::Ollama => Arc::new(Ollama::new(base, key, t.stall, t.local_ctx)),
    }
}

enum Piece {
    Think(String),
    Delta(String),
    Notice(Notice),
    Call(usize, String, String),
    End(Result<Outcome, ModelError>),
}

struct Relay {
    tx: std::sync::mpsc::Sender<Piece>,
    stop: Arc<AtomicBool>,
}

impl Sink for Relay {
    fn think(&mut self, c: &str) {
        let _ = self.tx.send(Piece::Think(c.to_string()));
    }
    fn delta(&mut self, c: &str) {
        let _ = self.tx.send(Piece::Delta(c.to_string()));
    }
    fn notice(&mut self, n: Notice) {
        let _ = self.tx.send(Piece::Notice(n));
    }
    fn call(&mut self, i: usize, name: &str, piece: &str) {
        let _ = self.tx.send(Piece::Call(i, name.to_string(), piece.to_string()));
    }
    fn should_stop(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// [`ChatModel::chat`], but a Stop is honoured within a tenth of a second
/// even while the connection is silent (connecting, or a server that hasn't
/// sent a byte yet): the call runs on its own thread, and on Stop it is
/// abandoned — it ends by itself at its next chunk or its stall timeout, and
/// nothing it produces afterwards reaches anyone.
pub fn chat_interruptible(model: &Arc<dyn ChatModel>, req: &ChatRequest, sink: &mut dyn Sink)
    -> Result<Outcome, ModelError>
{
    if sink.should_stop() {
        return Err(ModelError::Stopped);
    }
    let (tx, rx) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let relay_stop = stop.clone();
    let (m, r) = (model.clone(), req.clone());
    std::thread::Builder::new().name("chuck-model-call".into()).spawn(move || {
        let mut relay = Relay { tx: tx.clone(), stop: relay_stop };
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.chat(&r, &mut relay)))
            .unwrap_or_else(|p| Err(ModelError::Crashed(p.downcast_ref::<String>().cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "a panic".into()))));
        let _ = tx.send(Piece::End(out));
    }).map_err(|e| ModelError::Network(format!("couldn't start the call: {e}")))?;
    loop {
        if sink.should_stop() {
            stop.store(true, Ordering::Relaxed);
            return Err(ModelError::Stopped);
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Piece::Think(c)) => sink.think(&c),
            Ok(Piece::Delta(c)) => sink.delta(&c),
            Ok(Piece::Notice(n)) => sink.notice(n),
            Ok(Piece::Call(i, name, piece)) => sink.call(i, &name, &piece),
            Ok(Piece::End(out)) => return out,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(ModelError::Crashed("the call ended without a result".into()));
            }
        }
    }
}

#[cfg(test)]
mod interrupt_tests {
    use super::*;

    struct Hang;
    impl ChatModel for Hang {
        fn chat(&self, _: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
            sink.delta("partial ");
            std::thread::sleep(Duration::from_secs(5)); // a silent server: no chunk to check Stop at
            Ok(Outcome::default())
        }
    }

    struct Watch {
        got: String,
        flag: Arc<AtomicBool>,
    }
    impl Sink for Watch {
        fn delta(&mut self, c: &str) {
            self.got.push_str(c);
        }
        fn should_stop(&self) -> bool {
            self.flag.load(Ordering::Relaxed)
        }
    }

    #[test]
    fn stop_wins_over_a_silent_connection() {
        let m: Arc<dyn ChatModel> = Arc::new(Hang);
        let flag = Arc::new(AtomicBool::new(false));
        let f2 = flag.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            f2.store(true, Ordering::Relaxed);
        });
        let mut w = Watch { got: String::new(), flag };
        let t0 = std::time::Instant::now();
        let r = chat_interruptible(&m, &ChatRequest::new("m", vec![]), &mut w);
        assert_eq!(r.unwrap_err(), ModelError::Stopped);
        assert!(t0.elapsed() < Duration::from_secs(1), "{:?}", t0.elapsed());
        assert_eq!(w.got, "partial ");
    }

    #[test]
    fn a_normal_call_passes_through() {
        let m: Arc<dyn ChatModel> = Arc::new(Scripted::new().replies(["hello there"]));
        let mut c = Collect::default();
        let out = chat_interruptible(&m, &ChatRequest::new("m", vec![serde_json::json!({"role": "user", "content": "hi"})]), &mut c)
            .unwrap();
        assert_eq!(out.text, "hello there");
        assert_eq!(c.text, "hello there");
    }
}
