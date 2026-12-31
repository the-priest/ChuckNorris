//! Talking to Chuck: speech to text on this machine, nothing uploaded. A
//! model for the language you speak ([`Ear`]) and the Silero voice-activity
//! detector run in stt_server.py (in the voice environment), which writes
//! your words down while you say them and ends by itself when nobody has
//! talked for ten minutes. The microphone is read with parecord, else
//! pw-record, else arecord, as raw 16 kHz mono.

use crate::hear::{self, Model};
use crate::speak::{data_dir, sidecar, voice_dir, voice_python, which, Lasting, STT_SERVER};
use chuck_store::Settings;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) const MODEL_FILES: &[&str] = &["preprocess.onnx", "encode.int8.onnx", "uncached_decode.int8.onnx",
    "cached_decode.int8.onnx", "tokens.txt"];
pub(crate) const MODEL_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-moonshine-base-en-int8.tar.bz2";

/// What takes his own voice out of the microphone: beside the listener, which reads it.
const ROOM: &str = include_str!("room.py");

/// How long the listener stays up with nothing to do: it holds the model.
const IDLE: Duration = Duration::from_secs(600);

fn vad() -> PathBuf {
    voice_dir().join("stt/silero_vad.onnx")
}

/// Who listens: the model for the language you speak.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ear {
    /// None: Moonshine, small and quick, for English alone.
    model: Option<Model>,
    /// The language ("": the model finds out which).
    language: &'static str,
}

/// The languages to choose from in Settings, by code: those that are
/// understood well enough to talk to a computer in.
const SPOKEN: &str = "af ar hy az be bs bg yue ca zh hr cs da nl en et fi fr gl de el he hi hu is id it ja kn kk ko lv lt mk ms mt mr mi ne no fa pl pt ro ru sr sk sl es sw sv tl ta th tr uk ur vi cy";

/// (code, its name) of each, by name.
pub fn languages() -> Vec<(&'static str, String)> {
    let mut all: Vec<_> = SPOKEN.split(' ').map(|c| {
        let n = hear::name(c);
        (c, n[..1].to_uppercase() + &n[1..])
    }).collect();
    all.sort_by(|a, b| a.1.cmp(&b.1));
    all
}

/// The language this computer is set to.
pub fn of_this_computer() -> &'static str {
    let set = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty()).unwrap_or_default();
    match set.split(['_', '.', '@']).next().unwrap_or("") {
        "nb" | "nn" => "no",
        l => hear::language(l).filter(|c| SPOKEN.split(' ').any(|s| s == *c)).unwrap_or("en"),
    }
}

impl Ear {
    /// For a language by its code; "any": any European one, it finds out which.
    pub fn of(language: &str) -> Ear {
        match hear::language(language) {
            _ if language == "any" => Ear { model: Some(Model::Parakeet), language: "" },
            None | Some("en") => Ear { model: None, language: "en" },
            // (written the way Croatian is, by a model that keeps up with you)
            Some(l @ ("sr" | "bs")) => Ear { model: Some(Model::Parakeet), language: l },
            Some(l) => Ear { model: Some(Model::of(Some(l))), language: l },
        }
    }

    /// As set, else for the language of this computer (which English does for until its own is installed).
    pub fn from(s: &Settings) -> Ear {
        match s.str("voice_language").unwrap_or("") {
            "" => {
                let (own, english) = (Ear::of(of_this_computer()), Ear::of("en"));
                if !own.ready() && english.ready() { english } else { own }
            }
            l => Ear::of(l),
        }
    }

    pub(crate) fn dir(&self) -> PathBuf {
        self.model.map_or_else(|| voice_dir().join("stt/moonshine-base-en"), Model::dir)
    }

    pub(crate) fn files(&self) -> &'static [&'static str] {
        self.model.map_or(MODEL_FILES, Model::files)
    }

    pub(crate) fn url(&self) -> &'static str {
        self.model.map_or(MODEL_URL, Model::url)
    }

    fn kind(&self) -> &'static str {
        self.model.map_or("moonshine", Model::word)
    }

    /// What it understands, in words.
    pub fn hears(&self) -> String {
        match self.language {
            "" => "any European language".into(),
            l => languages().into_iter().find(|(c, _)| *c == l).map_or_else(|| l.to_string(), |(_, n)| n),
        }
    }

    /// How much there is to fetch, in MB, when nothing is here yet.
    pub fn size(&self) -> u32 {
        match self.model { None => 250, Some(Model::Parakeet) => 480, Some(Model::Sense) => 230, Some(Model::Whisper) => 540 }
    }

    pub fn ready(&self) -> bool {
        voice_python().is_some() && vad().exists() && self.files().iter().all(|f| self.dir().join(f).exists())
    }

    /// How listening stands, for people.
    pub fn status(&self, custom_mic: &str) -> String {
        if !self.ready() {
            return "Not set up yet".into();
        }
        match recorders(custom_mic).first() {
            Some(r) => format!("Listens for {}. The microphone is read with {}", self.hears(), r[0]),
            None => "No recorder: install pipewire (pw-record), pulseaudio-utils or alsa-utils".into(),
        }
    }
}

/// How the voice comes to be here.
pub const HOW: &str = "Settings › Voice sets it up, or: chuck voice install";

/// What the ears report.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Listening,
    /// You started talking.
    Speech,
    /// The input level (for a meter), about twenty a second.
    Level(f32),
    /// What you said up to now, while you go on.
    Partial(String),
    /// You were heard, and the model isn't there yet.
    Loading,
    /// What you said.
    Final(String),
    /// No speech before the wait ran out.
    Nothing,
    Cancelled,
    Error(String),
    /// What is heard from now on isn't the loudspeaker (false: it may be).
    Clear(bool),
}

/// What records what the loudspeaker plays, best first.
fn played() -> Vec<Vec<String>> {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    #[cfg(windows)]
    if let Some(me) = crate::speak::me() {
        return vec![v(&[&me, "win-played"])];
    }
    [v(&["parecord", "--raw", "--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=60", "--device=@DEFAULT_MONITOR@"]),
     v(&["pw-record", "-P", "{ stream.capture.sink=true }", "--rate", "16000", "--channels", "1", "--format", "s16", "--raw", "-"]),
     v(&["pw-record", "-P", "{ stream.capture.sink=true }", "--rate", "16000", "--channels", "1", "--format", "s16", "-"])]
        .into_iter().filter(|a| which(&a[0]).is_some()).collect()
}

/// Recorders to try, best first (or the user's own command alone).
pub fn recorders(custom: &str) -> Vec<Vec<String>> {
    let custom = custom.trim();
    if !custom.is_empty() {
        return vec![match custom.strip_prefix("sh -c ") {
            Some(rest) => vec!["sh".into(), "-c".into(), rest.into()],
            None => custom.split_whitespace().map(String::from).collect(),
        }];
    }
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    #[cfg(windows)]
    if let Some(me) = crate::speak::me() {
        return vec![v(&[&me, "win-record", "16000"])];
    }
    // --latency-msec: else pipewire-pulse hands audio over in 2 s fragments
    [v(&["parecord", "--raw", "--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=60"]),
     v(&["pw-record", "--rate", "16000", "--channels", "1", "--format", "s16", "--raw", "-"]),
     v(&["pw-record", "--rate", "16000", "--channels", "1", "--format", "s16", "-"]),
     v(&["arecord", "-q", "-t", "raw", "-f", "S16_LE", "-r", "16000", "-c", "1"])]
        .into_iter().filter(|a| which(&a[0]).is_some()).collect()
}

struct Server {
    proc: Lasting,
    ear: Ear,
    used: Instant,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.proc.kill();
    }
}

#[derive(Default)]
struct Inner {
    server: Option<Server>,
    started: u64,
    /// Where the current listen's events go.
    to: Option<Sender<Heard>>,
    /// It goes on after each sentence, until it is cancelled.
    stays: bool,
    busy: bool,
    /// The recorder that worked last time: tried first.
    good: Option<Vec<String>>,
}

impl Inner {
    /// -> it has it.
    fn tell(&mut self, what: &Value) -> bool {
        let Some(s) = &mut self.server else { return false };
        s.used = Instant::now();
        writeln!(s.proc.stdin, "{what}").and_then(|()| s.proc.stdin.flush()).is_ok()
    }

    /// This listen has ended.
    fn over(&mut self) {
        self.busy = false;
        self.to = None;
    }
}

/// The warm listener. Cheap to clone; one per app.
#[derive(Clone, Default)]
pub struct Ears {
    inner: Arc<Mutex<Inner>>,
    /// One at a time is started.
    starting: Arc<Mutex<()>>,
}

impl Ears {
    pub fn new() -> Ears {
        Ears::default()
    }

    pub fn busy(&self) -> bool {
        self.inner.lock().unwrap().busy
    }

    /// The listener for `ear` is up.
    fn start(&self, ear: &Ear) -> Result<(), String> {
        let _one = self.starting.lock().unwrap_or_else(|e| e.into_inner());
        let n = {
            let mut i = self.inner.lock().unwrap();
            // (one that is about to end by itself isn't asked any more)
            if i.server.as_ref().is_some_and(|s| s.proc.alive() && s.ear == *ear && s.used.elapsed() < IDLE - Duration::from_secs(20)) {
                return Ok(());
            }
            i.server = None;
            i.started += 1;
            i.started
        };
        let py = voice_python().ok_or("voice input isn't installed")?;
        let script = sidecar("stt_server.py", STT_SERVER).and_then(|p| sidecar("room.py", ROOM).map(|_| p)).map_err(|e| e.to_string())?;
        let _ = std::fs::create_dir_all(data_dir());
        let how = json!({"kind": ear.kind(), "model": ear.dir(), "vad": vad(), "language": ear.language, "idle": IDLE.as_secs()});
        let mut proc = Lasting::start(&[py.display().to_string(), "-u".into(), script.display().to_string(), how.to_string()], &data_dir())?;
        let out = proc.stdout.take().ok_or("no stdout")?;
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let inner = self.inner.clone();
        std::thread::Builder::new().name("stt-read".into()).spawn(move || {
            let mut first = Some(ready_tx);
            for l in BufReader::new(out).lines() {
                let Ok(l) = l else { break };
                let Ok(ev) = serde_json::from_str::<Value>(&l) else { continue };
                if let Some(tx) = first.take() {
                    let _ = tx.send(ev);
                    continue;
                }
                let kind = ev.get("event").and_then(Value::as_str).unwrap_or("");
                let mut i = inner.lock().unwrap();
                if i.started != n {
                    break;
                }
                if kind == "recorder" {
                    i.good = ev.get("argv").and_then(|a| serde_json::from_value(a.clone()).ok());
                    continue;
                }
                let text = |k: &str| ev.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
                let heard = match kind {
                    "listening" => Heard::Listening,
                    "speech" => Heard::Speech,
                    "level" => Heard::Level(ev.get("rms").and_then(Value::as_f64).unwrap_or(0.0) as f32),
                    "partial" => Heard::Partial(text("text")),
                    "loading" => Heard::Loading,
                    "clear" => Heard::Clear(ev.get("is").and_then(Value::as_bool).unwrap_or(false)),
                    "final" => Heard::Final(text("text")),
                    "nothing" => Heard::Nothing,
                    "cancelled" => Heard::Cancelled,
                    "error" => Heard::Error(text("error")),
                    _ => continue,
                };
                let end = if i.stays { matches!(heard, Heard::Cancelled | Heard::Error(_)) } else { matches!(heard, Heard::Final(_) | Heard::Nothing | Heard::Cancelled | Heard::Error(_)) };
                // (one that is listened to all the time is in use)
                if let Some(s) = i.server.as_mut() { s.used = Instant::now(); }
                if let Some(to) = &i.to {
                    let _ = to.send(heard);
                }
                if end {
                    i.over();
                }
            }
            // the server is gone: whoever was listening must hear so
            let mut i = inner.lock().unwrap();
            if i.started == n {
                if let Some(to) = i.to.take().filter(|_| i.busy) {
                    let _ = to.send(Heard::Error("the listener stopped".into()));
                }
                i.over();
                i.server = None;
            }
        }).map_err(|e| e.to_string())?;
        let first = ready_rx.recv_timeout(Duration::from_secs(30)).map_err(|_| "the listener didn't start".to_string())?;
        if first.get("event").and_then(Value::as_str) != Some("ready") {
            proc.kill();
            return Err(first.get("error").and_then(Value::as_str).unwrap_or("the listener didn't start").to_string());
        }
        self.inner.lock().unwrap().server = Some(Server { proc, ear: ear.clone(), used: Instant::now() });
        Ok(())
    }

    /// Load the model in the background: the first words are written down at once.
    pub fn warm(&self, ear: &Ear) {
        if ear.ready() && !self.busy() {
            let (me, ear) = (self.clone(), ear.clone());
            std::thread::Builder::new().name("stt-warm".into()).spawn(move || {
                let _ = me.start(&ear);
            }).ok();
        }
    }

    /// Listen for one utterance; events go to `to`. Returns at once.
    pub fn listen(&self, to: Sender<Heard>, ear: &Ear, custom_mic: &str, max_wait: f64, max_len: f64) {
        self.listen_for(to, ear, custom_mic, max_wait, max_len, false);
    }

    /// Listen until it is cancelled, one sentence after the other: a call. The microphone is never closed in between.
    pub fn stay(&self, to: Sender<Heard>, ear: &Ear, custom_mic: &str, max_len: f64) {
        self.listen_for(to, ear, custom_mic, 600.0, max_len, true);
    }

    /// What was heard up to now was the loudspeaker: forget it, and go on.
    pub fn forget(&self) {
        let mut i = self.inner.lock().unwrap();
        if i.busy {
            i.tell(&json!({"cmd": "drop"}));
        }
    }

    fn listen_for(&self, to: Sender<Heard>, ear: &Ear, custom_mic: &str, max_wait: f64, max_len: f64, stay: bool) {
        {
            let mut i = self.inner.lock().unwrap();
            if i.busy {
                return;
            }
            i.busy = true;
            i.stays = stay;
            i.to = Some(to.clone());
        }
        let (me, ear, custom) = (self.clone(), ear.clone(), custom_mic.to_string());
        std::thread::Builder::new().name("stt-listen".into()).spawn(move || {
            let fail = |why: String| {
                let mut i = me.inner.lock().unwrap();
                i.over();
                let _ = to.send(Heard::Error(why));
            };
            let mut chain = recorders(&custom);
            if chain.is_empty() {
                return fail(if ear.ready() { ear.status(&custom) } else { format!("Not set up yet. {HOW}") });
            }
            if let Err(e) = me.start(&ear) {
                return fail(e);
            }
            let mut i = me.inner.lock().unwrap();
            if !i.busy {
                return; // cancelled while the model loaded
            }
            if let Some(g) = i.good.clone() {
                chain.retain(|a| *a != g);
                chain.insert(0, g);
            }
            let mut msg = json!({"cmd": "listen", "recorders": chain, "max_wait": max_wait, "max_len": max_len, "stay": stay});
            // (on a call the microphone is open while he speaks, and has him in it)
            if stay { msg["played"] = json!(played()) }
            if !i.tell(&msg) {
                drop(i);
                fail("the listener stopped".into());
            }
        }).ok();
    }

    /// Stop listening (what was heard so far is dropped).
    pub fn cancel(&self) {
        let mut i = self.inner.lock().unwrap();
        if !i.busy {
            return;
        }
        if !i.tell(&json!({"cmd": "cancel"})) {
            // still loading: the listen thread sees busy=false and doesn't start
            i.busy = false;
            if let Some(to) = i.to.take() {
                let _ = to.send(Heard::Cancelled);
            }
        }
    }

    /// That was all: what was said up to now comes back.
    pub fn finish(&self) {
        let mut i = self.inner.lock().unwrap();
        if i.busy {
            i.tell(&json!({"cmd": "finish"}));
        }
    }

    pub fn shutdown(&self) {
        let mut i = self.inner.lock().unwrap();
        i.server = None;
        i.over();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_fits_the_language() {
        let of = |l: &str| (Ear::of(l).kind(), Ear::of(l).language);
        assert_eq!([of("en"), of("de"), of("hr"), of("sr"), of("ja"), of("tr"), of("any"), of("klingon")],
                   [("moonshine", "en"), ("parakeet", "de"), ("parakeet", "hr"), ("parakeet", "sr"), ("sense", "ja"), ("whisper", "tr"), ("parakeet", ""), ("moonshine", "en")]);
        let all = languages();
        assert!(all.len() == SPOKEN.split(' ').count() && all.iter().all(|(c, n)| hear::language(n) == Some(*c)), "{all:?}");
        assert_eq!((Ear::of("hr").hears(), Ear::of("any").hears()), ("Croatian".into(), "any European language".into()));
    }
}
