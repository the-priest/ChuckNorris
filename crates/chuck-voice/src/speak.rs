//! Speaking: Kokoro (natural, kept warm in its own process), else Piper,
//! else espeak-ng. A reply is cleaned, cut into pieces of whole sentences
//! ([`clean::pieces`]), synthesised ahead of playback, and — for Kokoro —
//! streamed into ONE player with the silence that belongs between them.
//! Speech starts only once the rest can keep up with it, so it never runs dry
//! in the middle of a sentence. `stop()` silences it at once.

use crate::clean::{self, Piece};
use crate::veteran::{self, VETERAN};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const KOKORO_RATE: u32 = 24_000;
pub const DEFAULT_KOKORO_VOICE: &str = "am_michael:0.6,am_fenrir:0.4";
/// A lawman of Chuck's own: two voices mixed, a little lower, with a Texan's drawl (`ways` in kokoro_server.py).
pub const RANGER: &str = "am_onyx:0.6,am_michael:0.4@0.92 drawl";
/// (voice, what it sounds like), for Settings.
pub const KOKORO_VOICES: &[(&str, &str)] = &[
    (DEFAULT_KOKORO_VOICE, "Chuck, deep and steady"),
    (RANGER, "Ranger, a low, dry Texan"),
    (VETERAN, "Veteran, an old soldier"),
    ("af_heart", "Heart, the most natural"), ("af_bella", "Bella, bright and expressive"),
    ("am_michael", "Michael, calm American"), ("am_fenrir", "Fenrir, deeper American"),
    ("am_puck", "Puck, lively American"), ("am_onyx", "Onyx, low American"), ("af_nicole", "Nicole, soft and close"),
    ("af_sarah", "Sarah, clear American"), ("bm_george", "George, British"),
    ("bm_fable", "Fable, British storyteller"), ("bf_emma", "Emma, British"),
];

const KOKORO_SERVER: &str = include_str!("kokoro_server.py");
/// Where it pauses, and how English is said: beside the server, which reads them.
const ENGLISH: [(&str, &[u8]); 5] = [("rhythm.py", include_bytes!("rhythm.py")), ("english.py", include_bytes!("english.py")), ("american.z", include_bytes!("words/american.z")),
    ("british.z", include_bytes!("words/british.z")), ("names.txt", include_bytes!("words/names.txt"))];
pub(crate) const STT_SERVER: &str = include_str!("stt_server.py");

// ── where things are (the installer's places, shared with the Python app) ──

pub fn data_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into()).join(".local/share/chucknorris")
}

pub fn voice_dir() -> PathBuf {
    data_dir().join("voices")
}

/// The voice environment's Python (kokoro-onnx, sherpa-onnx, numpy).
pub fn voice_python() -> Option<PathBuf> {
    Some(chuck_win::names::in_venv(&data_dir().join("voice"), "python")).filter(|p| p.exists())
}

pub fn kokoro_files() -> (PathBuf, PathBuf) {
    let d = voice_dir().join("kokoro");
    (d.join("kokoro-v1.0.onnx"), d.join("voices-v1.0.bin"))
}

pub fn kokoro_ready() -> bool {
    let (m, v) = kokoro_files();
    voice_python().is_some() && m.exists() && v.exists()
}

/// A sidecar script (or what it reads), written where it can be run from: the
/// one built into this binary, so it always matches.
pub(crate) fn sidecar(name: &str, text: impl AsRef<[u8]>) -> std::io::Result<PathBuf> {
    let text = text.as_ref();
    let dir = data_dir().join("rust-sidecars");
    std::fs::create_dir_all(&dir)?;
    let p = dir.join(name);
    if std::fs::read(&p).ok().as_deref() != Some(text) {
        let tmp = dir.join(format!(".{name}.{}", std::process::id()));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &p)?;
    }
    Ok(p)
}

pub fn which(cmd: &str) -> Option<PathBuf> {
    if cmd.contains('/') {
        return Some(PathBuf::from(cmd)).filter(|p| p.is_file());
    }
    std::env::split_paths(&std::env::var_os("PATH")?).flat_map(|d| chuck_win::names::programs(&d, cmd)).find(|p| chuck_win::names::starts(p))
}

/// What a player, or who makes the voice, is told in the middle of its work.
#[derive(Clone, Copy)]
enum Tell {
    End,
    Wait,
    GoOn,
    /// The sentence it is at is no longer wanted.
    Hush,
}

/// `pid` is a program of our own that wasn't waited for yet.
fn tell(pid: i32, what: Tell) {
    #[cfg(windows)]
    match what {
        Tell::End => { chuck_win::running::end(pid as u32); }
        Tell::Wait | Tell::GoOn => { chuck_win::running::hold(pid as u32, matches!(what, Tell::Wait)); }
        // (it looks for this: see veteran_server.py)
        Tell::Hush => { let _ = std::fs::write(std::env::temp_dir().join(format!("chuck-hush-{pid}")), ""); }
    }
    // SAFETY: a signal to a program of our own
    #[cfg(unix)]
    unsafe {
        libc::kill(pid, match what { Tell::End => libc::SIGKILL, Tell::Wait => libc::SIGSTOP, Tell::GoOn => libc::SIGCONT, Tell::Hush => libc::SIGUSR1 });
    }
}

/// A command in its own process group, ended if Chuck dies, ended with
/// everything else when Chuck quits.
fn spawn(argv: &[String], stdin: Stdio, stdout: Stdio) -> std::io::Result<(Child, chuck_tools::Service)> {
    let mut c = Command::new(&argv[0]);
    chuck_tools::tag(&mut c);
    c.args(&argv[1..]).stdin(stdin).stdout(stdout).stderr(Stdio::null());
    chuck_tools::helper(&mut c);
    let child = c.spawn()?;
    let guard = chuck_tools::Service::register(child.id() as i32);
    Ok((child, guard))
}

/// A long-lived helper (Kokoro, the listener): started on a thread that
/// lives exactly as long as it — the parent-death signal follows the thread
/// that started a process, so one started from a passing thread would die
/// with that thread. -> (stdin, stdout, pid, exited flag, its group's guard).
pub(crate) struct Lasting {
    pub stdin: ChildStdin,
    /// Taken by whoever reads it.
    pub stdout: Option<std::process::ChildStdout>,
    pub pid: i32,
    pub exited: Arc<std::sync::atomic::AtomicBool>,
    pub guard: chuck_tools::Service,
}

impl Lasting {
    pub fn start(argv: &[String], cwd: &Path) -> Result<Lasting, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let exited = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (argv, cwd, ex) = (argv.to_vec(), cwd.to_path_buf(), exited.clone());
        std::thread::Builder::new().name("voice-helper".into()).spawn(move || {
            let mut c = Command::new(&argv[0]);
            chuck_tools::tag(&mut c);
            c.args(&argv[1..]).current_dir(&cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
            chuck_tools::helper(&mut c);
            match c.spawn() {
                Ok(mut child) => {
                    let _ = tx.send(Ok((child.stdin.take(), child.stdout.take(), child.id() as i32)));
                    let _ = child.wait();
                    ex.store(true, Ordering::SeqCst);
                }
                Err(e) => {
                    let _ = tx.send(Err(e.to_string()));
                }
            }
        }).map_err(|e| e.to_string())?;
        let (stdin, stdout, pid) = rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "it didn't start".to_string())??;
        let (Some(stdin), Some(stdout)) = (stdin, stdout) else { return Err("no pipes to it".into()) };
        Ok(Lasting { stdin, stdout: Some(stdout), pid, exited, guard: chuck_tools::Service::register(pid) })
    }

    pub fn alive(&self) -> bool {
        !self.exited.load(Ordering::SeqCst)
    }

    pub fn kill(&self) {
        self.guard.end();
    }
}

/// Not the OTHER piper (libratbag's mouse configurator, a Python script).
fn is_tts_piper(p: &Path) -> bool {
    let Ok(head) = std::fs::read(p).map(|b| b.into_iter().take(8192).collect::<Vec<u8>>()) else { return true };
    if head.starts_with(b"\x7fELF") {
        return true;
    }
    let t = String::from_utf8_lossy(&head);
    !["piper.application", "gi.require_version", "ratbag"].iter().any(|b| t.contains(b))
}

/// So much faster than a voice speaks by itself Chuck reads to you, when the speed in Settings is 1: as fast as every word is still
/// understood (tried with the model that listens). By itself Kokoro says 200 words a minute, and the Veteran 225: both come to
/// about 265. What is made to be kept, a narration or a film's voice, stays as it is.
const LIVELY: f64 = 1.35;
const LIVELY_VETERAN: f64 = 1.2;

/// What the settings say about speaking.
#[derive(Clone, Debug)]
pub struct Prefs {
    /// "auto", "kokoro", "piper" or "espeak".
    pub engine: String,
    pub kokoro_voice: String,
    pub speed: f64,
    pub pitch: i32,
    pub piper_model: String,
    pub piper_bin: String,
    /// The user's own player command for raw 24 kHz s16 mono (else probed).
    pub player: String,
    pub max_chars: usize,
}

impl Prefs {
    pub fn from(s: &chuck_store::Settings) -> Prefs {
        let st = |k: &str| s.str(k).unwrap_or("").trim().to_string();
        let engine = Some(st("voice_engine")).filter(|e| !e.is_empty()).unwrap_or_else(|| "auto".into()).to_lowercase();
        // (before he was one of the voices, the Veteran was an engine called "local")
        let local = engine == "local";
        Prefs {
            engine: if local { "auto".into() } else { engine },
            kokoro_voice: if local { VETERAN.into() } else { Some(st("kokoro_voice")).filter(|v| !v.is_empty()).unwrap_or_else(|| DEFAULT_KOKORO_VOICE.into()) },
            speed: s.num("voice_speed", 1.0, 0.5, 2.0),
            pitch: s.num("voice_pitch", 45.0, 0.0, 99.0) as i32,
            piper_model: st("piper_model"),
            piper_bin: st("piper_bin"),
            player: st("voice_player"),
            max_chars: s.num("voice_max_chars", 20_000.0, 200.0, 200_000.0) as usize,
        }
    }
}

impl Prefs {
    /// The Veteran is the one chosen (Piper and espeak-ng have voices of their own).
    pub fn veteran(&self) -> bool {
        self.kokoro_voice == VETERAN && matches!(self.engine.as_str(), "auto" | "kokoro")
    }

    /// The same, for somebody who sits in front of it and wants to know what is in it.
    fn lively(&self) -> Prefs {
        Prefs { speed: self.speed * if self.veteran() { LIVELY_VETERAN } else { LIVELY }, ..self.clone() }
    }

    /// The same, read by Chuck's own voice.
    fn without_veteran(&self) -> Prefs {
        Prefs { kokoro_voice: DEFAULT_KOKORO_VOICE.into(), ..self.clone() }
    }
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { engine: "auto".into(), kokoro_voice: DEFAULT_KOKORO_VOICE.into(), speed: 1.0, pitch: 45,
                piper_model: String::new(), piper_bin: String::new(), player: String::new(), max_chars: 20_000 }
    }
}

pub fn piper_bin(p: &Prefs) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if !p.piper_bin.is_empty() {
        cands.push(PathBuf::from(&p.piper_bin));
    }
    cands.push(data_dir().join("piper/bin/piper"));
    if let Some(h) = std::env::var_os("HOME") {
        cands.push(PathBuf::from(h).join(".local/bin/piper"));
    }
    if let Some(w) = which("piper") {
        cands.push(w);
    }
    cands.into_iter().find(|c| c.is_file() && is_tts_piper(c))
}

/// The language a Piper voice speaks, as its .onnx.json says.
fn speaks(model: &Path) -> String {
    std::fs::read(format!("{}.json", model.display())).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["language"]["family"].as_str().or(v["espeak"]["voice"].as_str()).map(|s| s.chars().take(2).collect())).unwrap_or_default()
}

/// A Piper voice model with its .onnx.json beside it.
pub fn piper_model(p: &Prefs) -> Option<PathBuf> {
    let has_json = |m: &Path| PathBuf::from(format!("{}.json", m.display())).exists();
    if !p.piper_model.is_empty() && Path::new(&p.piper_model).exists() && has_json(Path::new(&p.piper_model)) {
        return Some(PathBuf::from(&p.piper_model));
    }
    let mut models: Vec<PathBuf> = std::fs::read_dir(voice_dir()).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "onnx") && has_json(p)).collect();
    models.sort();
    models.into_iter().next()
}

/// Who reads it: a speaker of Kokoro's and the language, or a model of its own.
#[derive(Clone)]
pub(crate) struct Speaker {
    voice: String,
    lang: String,
    pub(crate) model: Option<PathBuf>,
}

impl Speaker {
    pub(crate) fn veteran(&self) -> bool {
        self.voice == VETERAN
    }
}

/// How something is read in a language.
pub(crate) enum Way {
    Kokoro(Speaker),
    Files(&'static str),
}

// ── Kokoro (and the Veteran's model, which is asked the same way), kept warm ──

struct Kokoro {
    proc: Lasting,
    lines: Receiver<String>,
    seq: u64,
    /// It pauses between the sentences of one text (kokoro-onnx 0.6 on).
    pauses: bool,
}

impl Kokoro {
    fn start(old: bool) -> Result<Kokoro, String> {
        for (name, what) in ENGLISH {
            sidecar(name, what).map_err(|e| e.to_string())?;
        }
        let script = sidecar("kokoro_server.py", KOKORO_SERVER).map_err(|e| e.to_string())?;
        let argv = if old { veteran::command()? } else {
            let py = voice_python().ok_or("Kokoro isn't installed")?;
            let (model, voices) = kokoro_files();
            vec![py.display().to_string(), "-u".into(), script.display().to_string(), model.display().to_string(), voices.display().to_string()]
        };
        let mut proc = Lasting::start(&argv, &data_dir())?;
        let out = proc.stdout.take().ok_or("no stdout")?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new().name("kokoro-read".into()).spawn(move || {
            for l in BufReader::new(out).lines() {
                let Ok(l) = l else { break };
                if tx.send(l).is_err() {
                    break;
                }
            }
        }).map_err(|e| e.to_string())?;
        let mut k = Kokoro { proc, lines: rx, seq: 0, pauses: false };
        let first: Value = k.reply(Duration::from_secs(if old { 240 } else { 90 }))?;
        if first.get("ready").and_then(Value::as_bool) != Some(true) {
            k.proc.kill();
            return Err(first.get("error").and_then(Value::as_str).unwrap_or("Kokoro didn't start").to_string());
        }
        k.pauses = first.get("pauses").and_then(Value::as_bool) == Some(true);
        Ok(k)
    }

    fn reply(&mut self, timeout: Duration) -> Result<Value, String> {
        let l = self.lines.recv_timeout(timeout).map_err(|e| match e {
            std::sync::mpsc::RecvTimeoutError::Timeout => format!("Kokoro didn't answer within {}s", timeout.as_secs()),
            _ => "Kokoro stopped".to_string(),
        })?;
        serde_json::from_str(&l).map_err(|e| format!("Kokoro said something unreadable: {e}"))
    }

    fn alive(&mut self) -> bool {
        self.proc.alive()
    }

    /// Raw 24 kHz 16-bit mono PCM for `text`.
    fn synth(&mut self, text: &str, who: &Speaker, speed: f64, scratch: &Path) -> Result<Vec<u8>, String> {
        self.seq += 1;
        let id = self.seq.to_string();
        let out = scratch.join(format!("k-{id}.pcm"));
        let mut req = json!({"id": id, "text": text, "voice": who.voice, "lang": who.lang, "speed": speed, "out": out,
                             "sentence": clean::SENTENCE / speed.max(0.5), "comma": 0.12 / speed.max(0.5)});
        if let Some(m) = &who.model {
            req["model"] = json!(m);
        }
        writeln!(self.proc.stdin, "{req}").and_then(|_| self.proc.stdin.flush()).map_err(|e| format!("Kokoro is gone ({e})"))?;
        loop {
            let m = self.reply(Duration::from_secs(if who.veteran() { 300 } else { 120 }))?;
            if m.get("id").and_then(Value::as_str) == Some(&id) {
                if m.get("ok").and_then(Value::as_bool) != Some(true) {
                    return Err(m.get("error").and_then(Value::as_str).unwrap_or("synthesis failed").to_string());
                }
                let pcm = std::fs::read(&out).map_err(|e| e.to_string());
                let _ = std::fs::remove_file(&out);
                return pcm;
            }
        }
    }
}

impl Drop for Kokoro {
    fn drop(&mut self) {
        self.proc.kill();
    }
}

// ── players ──────────────────────────────────────────────────────────────

/// This very program: on Windows it is its own loudspeaker and microphone (see `chuck_win::audio`).
#[cfg(windows)]
pub(crate) fn me() -> Option<String> {
    std::env::current_exe().ok().filter(|p| p.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("chuck") || n.eq_ignore_ascii_case("chuckw"))).map(|p| p.display().to_string())
}

/// The voice every computer of its kind has: a robotic one, but there at once. (Windows' own is asked through PowerShell.)
pub fn robot() -> Option<&'static str> {
    ["espeak-ng"].into_iter().chain(cfg!(windows).then_some("powershell")).find(|r| which(r).is_some())
}

/// Raw 16-bit PCM on stdin, best first. Which works is checked, not
/// assumed: PipeWire 1.2+ reads raw stdin only with --raw; 1.0 has no --raw.
fn raw_players() -> Vec<Vec<String>> {
    let r = KOKORO_RATE.to_string();
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    #[cfg(windows)]
    if let Some(me) = me() {
        return vec![v(&[&me, "win-play", &r])];
    }
    vec![
        v(&["paplay", "--raw", &format!("--rate={r}"), "--channels=1", "--format=s16le", "--latency-msec=200"]),
        v(&["pw-play", "--raw", "--rate", &r, "--channels", "1", "--format", "s16", "-"]),
        v(&["pw-play", "--rate", &r, "--channels", "1", "--format", "s16", "-"]),
        v(&["aplay", "-q", "-t", "raw", "-f", "S16_LE", "-r", &r, "-c", "1"]),
        v(&["ffplay", "-nodisp", "-autoexit", "-loglevel", "error", "-f", "s16le", "-ar", &r, "-ac", "1", "-i", "-"]),
    ]
}

/// 0.1 s of silence through it: does it really play?
fn probe(argv: &[String]) -> Result<(), String> {
    let (mut child, _g) = spawn(argv, Stdio::piped(), Stdio::null()).map_err(|e| e.to_string())?;
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(&vec![0u8; (KOKORO_RATE / 10 * 2) as usize]);
    }
    let t0 = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) => return Err(format!("exit {}", s.code().unwrap_or(-1))),
            Ok(None) if t0.elapsed() > Duration::from_secs(8) => {
                let _ = child.kill();
                return Err("it hung".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// One player for a whole reply: chunks go into it back to back.
struct Stream {
    child: Option<(Child, chuck_tools::Service)>,
    /// (whoever wants him to be quiet has the player stop, whatever is in its pipe yet)
    player: Playing,
}

/// The player that plays, and whether it is held.
type Playing = Arc<Mutex<(Option<i32>, bool)>>;

impl Stream {
    fn write(&mut self, argv: &[String], pcm: &[u8], current: &dyn Fn() -> bool) -> bool {
        // (held before a sound of it was heard: it waits)
        while self.child.is_none() && self.player.lock().unwrap().1 {
            if !current() { return false }
            std::thread::sleep(Duration::from_millis(15));
        }
        if self.child.is_none() {
            match spawn(argv, Stdio::piped(), Stdio::null()) {
                Ok(c) => {
                    self.player.lock().unwrap().0 = Some(c.0.id() as i32);
                    self.child = Some(c);
                }
                Err(_) => return false,
            }
        }
        let (child, _) = self.child.as_mut().unwrap();
        let Some(stdin) = child.stdin.as_mut() else { return false };
        // 0.2 s at a time: Stop is never far off
        for part in pcm.chunks((KOKORO_RATE / 5 * 2) as usize) {
            if !current() {
                self.kill();
                return false;
            }
            if stdin.write_all(part).is_err() {
                return false;
            }
        }
        stdin.flush().is_ok()
    }

    /// Let the tail play out (unless stopped).
    fn finish(&mut self, current: &dyn Fn() -> bool) {
        let Some((child, _)) = self.child.as_mut() else { return };
        drop(child.stdin.take());
        loop {
            // (under one lock: once it was waited for, its number is somebody else's)
            let mut p = self.player.lock().unwrap();
            let done = child.try_wait();
            if !matches!(done, Ok(None)) { p.0 = None }
            drop(p);
            match done {
                Ok(None) if current() => std::thread::sleep(Duration::from_millis(50)),
                Ok(None) => {
                    self.kill();
                    return;
                }
                _ => return,
            }
        }
    }

    fn kill(&mut self) {
        if let Some((mut c, _)) = self.child.take() {
            // (its number is nobody's once it was waited for)
            self.player.lock().unwrap().0 = None;
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Play a wav file, stoppable. True if it played to the end.
fn play_wav(path: &Path, current: &dyn Fn() -> bool) -> bool {
    let p = path.display().to_string();
    #[cfg(windows)]
    let own = me().map(|m| vec![m, "win-play-file".to_string(), p.clone()]);
    #[cfg(not(windows))]
    let own: Option<Vec<String>> = None;
    for argv in own.into_iter().chain([vec!["paplay".to_string(), p.clone()], vec!["aplay".into(), "-q".into(), p.clone()],
                 vec!["ffplay".into(), "-nodisp".into(), "-autoexit".into(), "-loglevel".into(), "quiet".into(), p.clone()]]) {
        if which(&argv[0]).is_none() && !Path::new(&argv[0]).is_file() {
            continue;
        }
        let Ok((mut child, _g)) = spawn(&argv, Stdio::null(), Stdio::null()) else { continue };
        loop {
            match child.try_wait() {
                Ok(Some(_)) => return true,
                Ok(None) if !current() => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                Err(_) => return false,
            }
        }
    }
    false
}

// ── the voice ────────────────────────────────────────────────────────────

#[derive(Default)]
struct Inner {
    /// Kokoro's process and whether it has gone, to end it; and the Veteran's.
    procs: [Option<(i32, Arc<std::sync::atomic::AtomicBool>)>; 2],
    /// Kokoro broke mid-reply: the other voices speak until then. And the Veteran: then Kokoro does.
    down_until: [Option<Instant>; 2],
    player: Option<Vec<String>>,
    bad_players: Vec<Vec<String>>,
    last_error: String,
    /// Seconds this computer takes to make a second of speech, as last seen: Kokoro, and the Veteran.
    pace: [Option<f64>; 2],
    /// What was read last, for the next words that don't tell their language.
    lang: Option<&'static str>,
    doing: Option<String>,
    /// Languages whose voices are being fetched.
    fetching: std::collections::HashSet<&'static str>,
    trouble: Option<(u64, String)>,
    /// A language whose voice could not be fetched, when, and why.
    no_voice: Option<(&'static str, Instant, String)>,
}

/// How long `text` takes to say, about.
fn seconds(text: &str, speed: f64) -> f64 {
    0.3 + text.chars().count() as f64 / 15.0 / speed.max(0.5)
}

/// The first piece (`ready` seconds of speech) is made: how long to wait with
/// it so that none of the `rest` comes late, when a second of speech takes
/// `pace` seconds to make. On a slow computer that can't be helped entirely:
/// after `most` seconds it speaks, and what lateness is left falls between sentences.
fn head_start(ready: f64, rest: &[Piece], pace: f64, speed: f64, most: f64) -> f64 {
    let (mut made, mut heard, mut wait) = (0.0f64, ready, 0.0f64);
    for p in rest {
        let long = seconds(&p.text, speed);
        made += long * pace * 1.15;
        wait = wait.max(made - heard);
        heard += long + p.pause / speed.max(0.5);
    }
    wait.clamp(0.0, most)
}

fn silence(seconds: f64) -> Vec<u8> {
    vec![0u8; (KOKORO_RATE as f64 * seconds.clamp(0.0, 3.0)) as usize * 2]
}

/// Notes one after the other, each struck softly and dying away.
fn tune(all: &[(f64, f64)]) -> Vec<u8> {
    let rate = KOKORO_RATE as f64;
    all.iter().flat_map(|&(high, long)| (0..(long * rate) as usize).flat_map(move |i| {
        let t = i as f64 / rate;
        let loud = (t / 0.006).min(1.0) * (-t * 4.5 / long).exp() * ((long - t) / 0.01).clamp(0.0, 1.0);
        // (struck like a small bell: with all its pitches the room is known by it, and how long the sound is on its way)
        let wave = [(1.0, 1.0), (2.0, 0.3), (2.76, 0.22), (5.4, 0.16), (8.93, 0.1)].iter().map(|(n, k)| k * (-t * 9.0 * (n - 1.0)).exp() * (t * n * high * std::f64::consts::TAU).sin()).sum::<f64>();
        ((wave * loud * 0.11 * 32767.0) as i16).to_le_bytes()
    })).collect()
}

/// `clean` cut at the end of a sentence, at most `most` characters.
fn at_most(clean: String, most: usize) -> String {
    let Some((end, _)) = clean.char_indices().nth(most) else { return clean };
    let head = &clean[..end];
    let cut = head.rfind(['.', '!', '?', '\n']).map_or(end, |i| i + 1);
    head[..cut].to_string()
}

/// Chuck's voice. Cheap to clone; one per app.
#[derive(Clone, Default)]
pub struct Voice {
    gen: Arc<AtomicU64>,
    /// The newest speech that has ended (finished, or stopped).
    ended: Arc<AtomicU64>,
    /// The newest speech that can be heard already.
    heard: Arc<AtomicU64>,
    /// This one ends with the sentence it is at.
    enough: Arc<AtomicU64>,
    /// What is said after that, in turn: nothing is cut off, and nothing left out.
    next: Arc<Mutex<std::collections::VecDeque<(String, Prefs)>>>,
    /// (held for a moment only: the window asks here)
    inner: Arc<Mutex<Inner>>,
    /// Kokoro is used by one reply at a time; so is the Veteran, who is only there once he is chosen.
    engines: [Arc<Mutex<Option<Kokoro>>>; 2],
    playing: Playing,
    /// The Veteran is at a sentence of a reply now.
    at_it: Arc<std::sync::atomic::AtomicBool>,
    /// What he has made of a reply that is still being written: the words, how fast, the sound (None: he is at it).
    early: Early,
}

type Early = Arc<Mutex<Vec<(String, f64, Option<Vec<u8>>)>>>;
/// Sentences of one paragraph are said together up to so many characters.
const TOGETHER: usize = 220;
/// So many pieces of a reply that is still being written are made ready.
const AHEAD: usize = 4;

impl Voice {
    pub fn new() -> Voice {
        Voice::default()
    }

    /// It broke a short while ago, and rests.
    fn down(&self, old: bool) -> bool {
        self.inner.lock().unwrap().down_until[old as usize].is_some_and(|t| Instant::now() < t)
    }

    /// Which engine will speak: veteran, kokoro, piper or espeak (None: none can).
    pub fn engine_for(&self, p: &Prefs) -> Option<&'static str> {
        if p.veteran() && veteran::ready() && !self.down(true) {
            return Some("veteran");
        }
        let want = p.engine.as_str();
        if matches!(want, "auto" | "kokoro") && kokoro_ready() && !self.down(false) {
            return Some("kokoro");
        }
        if matches!(want, "auto" | "piper" | "kokoro") && piper_bin(p).is_some() && piper_model(p).is_some() {
            return Some("piper");
        }
        robot().map(|_| "espeak")
    }

    /// A line on how speaking stands, for Settings.
    pub fn status(&self, p: &Prefs) -> String {
        let err = self.inner.lock().unwrap().last_error.clone();
        let base = match self.engine_for(p) {
            Some("veteran") => "The Veteran (English; other languages are read by their own voices)".into(),
            Some("kokoro") if p.veteran() => format!("Kokoro: Chuck, until the Veteran {}", if veteran::ready() { "is well again" } else { "is set up" }),
            Some("kokoro") => format!("Kokoro: {}", KOKORO_VOICES.iter().find(|v| v.0 == p.kokoro_voice).map_or(p.kokoro_voice.as_str(), |v| v.1)),
            Some("piper") => format!("Piper: {}", piper_model(p).and_then(|m| m.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .unwrap_or_default()),
            Some(_) if cfg!(windows) => "Windows' own. The natural one isn't set up yet".into(),
            Some(_) => "A robotic one (espeak-ng). The natural one isn't set up yet".into(),
            None => "Not set up yet".into(),
        };
        // (as it was with the last sentences he made)
        let late = p.veteran() && self.engine_for(p) == Some("veteran") && self.inner.lock().unwrap().pace[1].is_some_and(|p| p > 1.1);
        if !err.is_empty() { format!("{base}. The last problem: {err}") }
            else if late { "The Veteran. This computer needs longer to make his voice than he needs to speak, so he stops between sentences. Chuck's own voice is several times quicker".into() }
            else { base }
    }

    /// Start Kokoro (or the Veteran) now, so the first reply speaks at once.
    pub fn warm(&self, p: &Prefs) {
        let old = match self.engine_for(p) {
            Some("veteran") => true,
            Some("kokoro") => false,
            _ => return,
        };
        let me = self.clone();
        std::thread::Builder::new().name("kokoro-warm".into()).spawn(move || {
            let mut k = me.engines[old as usize].lock().unwrap();
            me.player();
            if let Err(e) = me.wake(&mut k, old) {
                me.inner.lock().unwrap().last_error = e;
            }
        }).ok();
    }

    /// What it is busy with before it can speak (fetching a language's voice).
    pub fn doing(&self) -> Option<String> {
        self.inner.lock().unwrap().doing.clone()
    }

    /// Why speech `gen` could not be heard, if it couldn't.
    pub fn trouble(&self, gen: u64) -> Option<String> {
        self.inner.lock().unwrap().trouble.clone().filter(|t| t.0 == gen).map(|t| t.1)
    }

    /// Nothing here can play sound: why.
    pub fn mute(&self, p: &Prefs) -> Option<String> {
        (p.player.is_empty() && self.player().is_none()).then(|| self.inner.lock().unwrap().last_error.clone())
    }

    /// Who reads `lang` for speech `gen`. A voice that isn't here yet is
    /// fetched; without one espeak-ng reads. Never the sounds of another language.
    pub(crate) fn way(&self, p: &Prefs, lang: &'static str, gen: u64) -> Result<Way, String> {
        if p.kokoro_voice == VETERAN {
            if lang == "en" && self.engine_for(p) == Some("veteran") {
                return Ok(Way::Kokoro(Speaker { voice: VETERAN.into(), lang: "en-us".into(), model: None }));
            }
            // (he speaks English; what isn't, and all of it while he isn't set up, Chuck's own voice reads)
            return self.way(&p.without_veteran(), lang, gen);
        }
        let name = crate::tongue::name(lang);
        let engine = self.engine_for(p);
        if lang == "en" {
            return match engine {
                Some("kokoro") => Ok(Way::Kokoro(Speaker { voice: p.kokoro_voice.clone(), lang: "en-us".into(), model: None })),
                Some(e) => Ok(Way::Files(e)),
                None => Err("there is no voice yet".into()),
            };
        }
        // the user's own Piper voice, if it speaks this
        let own = (!p.piper_model.is_empty()).then(|| piper_model(p)).flatten().filter(|m| speaks(m) == lang);
        if own.is_some() && piper_bin(p).is_some() && matches!(p.engine.as_str(), "auto" | "piper") {
            return Ok(Way::Files("piper"));
        }
        let mut why = format!("there is no voice for {name}");
        if p.engine != "espeak" && engine == Some("kokoro") || p.engine == "piper" && kokoro_ready() {
            if let Some((voice, code)) = crate::voices::kokoro(lang, &p.kokoro_voice) {
                return Ok(Way::Kokoro(Speaker { voice: voice.into(), lang: code.into(), model: None }));
            }
            if let Some(v) = crate::voices::Own::of(lang) {
                let until = crate::voices::meanwhile(lang, &p.kokoro_voice);
                match if v.here() { Ok(v.model()) } else { self.fetch(v, until.is_some(), gen) } {
                    Ok(m) => return Ok(Way::Kokoro(Speaker { voice: String::new(), lang: lang.into(), model: Some(m) })),
                    Err(e) => why = format!("the {name} voice couldn't be fetched: {e}"),
                }
                if let Some((voice, code)) = until {
                    return Ok(Way::Kokoro(Speaker { voice: voice.into(), lang: code.into(), model: None }));
                }
            }
        }
        if robot().is_some() { Ok(Way::Files("espeak")) } else { Err(why) }
    }

    /// The voice `v`, fetched on a thread of its own: a reading that is stopped,
    /// or that another voice can do meanwhile (`other`: after some seconds),
    /// doesn't wait for it, and the next one has it.
    fn fetch(&self, v: crate::voices::Own, other: bool, gen: u64) -> Result<PathBuf, String> {
        let start = {
            let mut i = self.inner.lock().unwrap();
            if let Some((_, _, e)) = i.no_voice.as_ref().filter(|(l, t, _)| *l == v.lang && t.elapsed() < Duration::from_secs(300)) {
                return Err(e.clone());
            }
            i.no_voice = None;
            i.fetching.insert(v.lang)
        };
        if start {
            let me = self.clone();
            let run = move || {
                let r = crate::install::language(v, &|m| me.inner.lock().unwrap().doing = Some(m.to_string()), &|| false);
                let mut i = me.inner.lock().unwrap();
                i.doing = None;
                i.no_voice = r.err().map(|e| (v.lang, Instant::now(), e));
                i.fetching.remove(v.lang);
            };
            if let Err(e) = std::thread::Builder::new().name("fetch-voice".into()).spawn(run) {
                self.inner.lock().unwrap().fetching.remove(v.lang);
                return Err(e.to_string());
            }
        }
        let t0 = Instant::now();
        while self.gen.load(Ordering::SeqCst) == gen && !(other && t0.elapsed() > Duration::from_secs(12)) {
            let i = self.inner.lock().unwrap();
            if !i.fetching.contains(v.lang) {
                return i.no_voice.as_ref().map_or_else(|| Ok(v.model()), |n| Err(n.2.clone()));
            }
            drop(i);
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("it is still on its way".into())
    }

    /// Silence, now.
    pub fn stop(&self) {
        let mut next = self.next.lock().unwrap();
        next.clear();
        let g = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.ended.fetch_max(g, Ordering::SeqCst);
        let mut p = self.playing.lock().unwrap();
        // SAFETY: a player of our own that wasn't waited for yet
        if let Some(pid) = p.0 { tell(pid, Tell::End) }
        p.1 = false;
        drop(p);
        self.hush();
    }

    /// A few soft notes (how high, how long), by themselves: the line is open, or it is closed.
    pub fn notes(&self, all: &'static [(f64, f64)], p: &Prefs) {
        let (me, own) = (self.clone(), p.player.clone());
        std::thread::Builder::new().name("notes".into()).spawn(move || {
            let Some(player) = (if own.is_empty() { me.player() } else { Some(own.split_whitespace().map(String::from).collect()) }) else { return };
            let mut s = Stream { child: None, player: Default::default() };
            s.write(&player, &tune(all), &|| true);
            s.finish(&|| true);
        }).ok();
    }

    /// He falls silent in the middle of a word, and can go on from there: somebody may be speaking. -> he was speaking
    pub fn hold(&self) -> bool {
        self.signal(true)
    }

    /// It was nobody: he goes on.
    pub fn go_on(&self) {
        self.signal(false);
    }

    fn signal(&self, hold: bool) -> bool {
        let speaks = self.speaking(self.speaking_gen());
        let mut p = self.playing.lock().unwrap();
        if p.1 != hold && (speaks || !hold) {
            p.1 = hold;
            // SAFETY: as above
            if let Some(pid) = p.0 { tell(pid, if hold { Tell::Wait } else { Tell::GoOn }) }
        }
        speaks
    }

    /// There is something newer to say than `gen`: it ends with the sentence it is at, or right here if nobody has heard any
    /// of it yet.
    pub fn enough(&self, gen: u64) {
        if self.speaking(gen) {
            self.enough.store(gen, Ordering::SeqCst);
            if self.heard.load(Ordering::SeqCst) != gen {
                self.stop();
            }
        }
    }

    /// This is said in a moment, just as it is: it is made ready.
    pub fn prepare_all(&self, text: &str, p: &Prefs) {
        self.make_ready(text, p, true);
    }

    /// This much of a reply is written, and it will be read: the Veteran makes its first sentences ready meanwhile. (He takes
    /// about as long to make one as to say it: begun only when all is written, he would be silent for that long.)
    pub fn prepare(&self, so_far: &str, p: &Prefs) {
        self.make_ready(so_far, p, false);
    }

    fn make_ready(&self, so_far: &str, p: &Prefs, all: bool) {
        let p = &p.lively();
        if self.engine_for(p) != Some("veteran") || crate::tongue::of(so_far).is_none_or(|l| l.0 != "en") {
            return;
        }
        let some = &so_far[..so_far.char_indices().nth(1500).map_or(so_far.len(), |c| c.0)];
        let pieces = clean::pieces(&clean::clean_in(some, "en"), TOGETHER);
        // (the last one may still change with what comes)
        let new: Vec<String> = {
            let mut early = self.early.lock().unwrap();
            let new: Vec<String> = pieces.iter().take(pieces.len().saturating_sub(usize::from(!all)).min(AHEAD)).map(|q| q.text.clone())
                .filter(|t| !early.iter().any(|e| e.0 == *t && e.1 == p.speed)).collect();
            early.extend(new.iter().map(|t| (t.clone(), p.speed, None)));
            let old = early.len().saturating_sub(2 * AHEAD);
            early.drain(..old);
            new
        };
        if new.is_empty() {
            return;
        }
        let (me, speed) = (self.clone(), p.speed);
        let _ = std::thread::Builder::new().name("voice-ahead".into()).spawn(move || {
            let who = Speaker { voice: VETERAN.into(), lang: "en-us".into(), model: None };
            for text in new {
                let mut k = me.engines[1].lock().unwrap();
                if !me.early.lock().unwrap().iter().any(|e| e.0 == text && e.1 == speed) {
                    continue; // (something else is read by now)
                }
                let made = me.wake(&mut k, true).and_then(|_| {
                    let t0 = Instant::now();
                    let r = k.as_mut().ok_or("Kokoro stopped")?.synth(&text, &who, speed, &Voice::scratch());
                    r.inspect(|pcm| me.took(true, t0.elapsed(), pcm))
                });
                let mut early = me.early.lock().unwrap();
                match made {
                    Ok(pcm) => early.iter_mut().filter(|e| e.0 == text && e.1 == speed).for_each(|e| e.2 = Some(pcm.clone())),
                    Err(_) => early.retain(|e| e.0 != text), // (if he can't, it shows when it is read)
                }
            }
        });
    }

    /// How long it took to make this much: so fast is this computer.
    fn took(&self, old: bool, time: Duration, pcm: &[u8]) {
        let long = pcm.len() as f64 / 2.0 / KOKORO_RATE as f64;
        if long > 0.8 {
            let now = time.as_secs_f64() / long;
            let pace = &mut self.inner.lock().unwrap().pace[old as usize];
            *pace = Some(pace.map_or(now, |was| was * 0.5 + now * 0.5));
        }
    }

    /// This is read now: what is being made ready for something else isn't waited for.
    fn drop_others(&self, clean: &str) {
        let mut early = self.early.lock().unwrap();
        let had = early.len();
        early.retain(|e| e.2.is_some() || clean.contains(&e.0));
        if early.len() < had {
            drop(early);
            self.leave_it();
        }
    }

    /// `text` is being made ready, or will be next.
    fn coming(&self, text: &str, speed: f64) -> bool {
        self.early.lock().unwrap().iter().any(|e| e.0 == text && e.1 == speed && e.2.is_none())
    }

    /// `text`, if it was made ready.
    fn ahead(&self, text: &str, speed: f64) -> Option<Vec<u8>> {
        let mut early = self.early.lock().unwrap();
        let i = early.iter().position(|e| e.0 == text && e.1 == speed && e.2.is_some())?;
        early.remove(i).2
    }

    /// The sentence the Veteran is still working at is no longer wanted: what is said next needn't wait those seconds for it.
    fn hush(&self) {
        if self.at_it.load(Ordering::SeqCst) {
            self.leave_it();
        }
    }

    /// The Veteran leaves the sentence he is at.
    fn leave_it(&self) {
        if let Some((pid, _)) = self.inner.lock().unwrap().procs[1].as_ref().filter(|p| !p.1.load(Ordering::SeqCst)) {
            // SAFETY: a process of our own, not gone yet, that has said it is ready (it listens for this since)
            tell(*pid, Tell::Hush);
        }
    }

    /// Is speech `gen` (what [`Voice::speak`] returned) still being spoken?
    pub fn speaking(&self, gen: u64) -> bool {
        gen != 0 && self.gen.load(Ordering::SeqCst) == gen && self.ended.load(Ordering::SeqCst) < gen
    }

    /// Stop and end Kokoro and the Veteran (the app is closing).
    pub fn shutdown(&self) {
        self.stop();
        let procs = self.inner.lock().map(|mut i| std::mem::take(&mut i.procs)).unwrap_or_default();
        for (pid, _) in procs.into_iter().flatten().filter(|p| !p.1.load(Ordering::SeqCst)) {
            // SAFETY: a process group of our own, not gone yet
            chuck_tools::end_all_of(pid as u32);
        }
    }

    pub fn speaking_gen(&self) -> u64 {
        self.gen.load(Ordering::SeqCst)
    }

    /// The raw player that works here, found once (None: why is in last_error).
    fn player(&self) -> Option<Vec<String>> {
        let mut i = self.inner.lock().unwrap();
        if let Some(p) = &i.player {
            return Some(p.clone());
        }
        let mut tried = Vec::new();
        for argv in raw_players() {
            if which(&argv[0]).is_none() || i.bad_players.contains(&argv) {
                continue;
            }
            match probe(&argv) {
                Ok(()) => {
                    i.player = Some(argv.clone());
                    return Some(argv);
                }
                Err(why) => {
                    tried.push(format!("{}: {why}", argv[0]));
                    i.bad_players.push(argv);
                }
            }
        }
        i.last_error = if tried.is_empty() {
            "no audio player found (install pipewire-pulse or pulseaudio-utils for paplay, or alsa-utils for aplay)".into()
        } else {
            format!("no audio player could play sound: {}", tried.join("; "))
        };
        None
    }

    /// Speak `text` in full; returns at once, with the speech's number for
    /// [`Voice::speaking`] (0: nothing to say). Anything already speaking stops.
    ///
    /// It is read in the language it is written in; a word or two that don't
    /// tell are taken for the one spoken last.
    pub fn speak(&self, text: &str, p: &Prefs) -> u64 {
        let mut next = self.next.lock().unwrap();
        next.clear();
        self.begin(text, &p.lively(), None)
    }

    /// The same, when all that is being said, and waits to be, has been said in full. -> the number of what is said now
    pub fn then(&self, text: &str, p: &Prefs) -> u64 {
        let mut next = self.next.lock().unwrap();
        let now = self.gen.load(Ordering::SeqCst);
        if next.is_empty() && !self.speaking(now) {
            return self.begin(text, &p.lively(), None);
        }
        next.push_back((text.to_string(), p.lively()));
        now
    }

    /// How much waits to be said after this.
    pub fn waiting(&self) -> usize {
        self.next.lock().unwrap().len()
    }

    /// Speech `gen` is over: what waited comes now, unless something else was begun, or it was stopped.
    fn goes_on(&self, gen: u64) {
        let mut next = self.next.lock().unwrap();
        self.ended.fetch_max(gen, Ordering::SeqCst);
        while self.gen.load(Ordering::SeqCst) == gen {
            let Some((text, p)) = next.pop_front() else { return };
            // (0: there was nothing in it to be said)
            if self.begin(&text, &p, Some(gen)) != 0 {
                return;
            }
        }
    }

    /// `after`: only if nothing else was said since.
    fn begin(&self, text: &str, p: &Prefs, after: Option<u64>) -> u64 {
        let lang = {
            let mut i = self.inner.lock().unwrap();
            let l = crate::tongue::of(text).map_or(i.lang.unwrap_or("en"), |l| l.0);
            i.lang = Some(l);
            l
        };
        let most = p.max_chars;
        // (a long one is made ready beside: pages of it take a second, and whoever asked goes on)
        let ready = if text.len() > 6000 { None } else {
            match at_most(clean::clean_in(text, lang), most) { c if c.is_empty() => return 0, c => Some(c) }
        };
        let text = if ready.is_none() { text.to_string() } else { String::new() };
        let gen = match after {
            Some(g) if self.gen.compare_exchange(g, g + 1, Ordering::SeqCst, Ordering::SeqCst).is_err() => return 0,
            Some(g) => g + 1,
            None => {
                let g = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
                // (one that is held can't make way by itself)
                let mut p = self.playing.lock().unwrap();
                if let (Some(pid), true) = *p {
                    // SAFETY: a player of our own that wasn't waited for yet
                    tell(pid, Tell::End);
                }
                p.1 = false;
                g
            }
        };
        self.hush();
        let me = self.clone();
        let p = p.clone();
        let started = std::thread::Builder::new().name("speak".into()).spawn(move || {
            let clean = ready.unwrap_or_else(|| at_most(clean::clean_in(&text, lang), most));
            // (he takes a lot of memory: no longer than he is wanted)
            if let Some(mut k) = (!p.veteran()).then(|| me.engines[1].try_lock().ok()).flatten() {
                *k = None;
            }
            me.drop_others(&clean);
            match me.way(&p, lang, gen) {
                _ if clean.is_empty() => {}
                Ok(Way::Kokoro(who)) => me.speak_kokoro(&clean, gen, &p, who, lang),
                Ok(Way::Files(e)) => me.speak_files(&clean::pieces(&clean, 240), gen, &p, e, lang),
                Err(e) => me.inner.lock().unwrap().trouble = Some((gen, e)),
            }
            me.goes_on(gen);
        });
        if started.is_err() {
            self.ended.fetch_max(gen, Ordering::SeqCst);
        }
        gen
    }

    /// `text` said by `who`, as raw sound; an engine that broke is started once more.
    pub(crate) fn sound(&self, text: &str, who: &Speaker, speed: f64) -> Result<Vec<u8>, String> {
        let old = who.veteran();
        let mut k = self.engines[old as usize].lock().unwrap();
        let scratch = Voice::scratch();
        let once = |k: &mut Option<Kokoro>| self.wake(k, old).and_then(|_| k.as_mut().ok_or("Kokoro stopped")?.synth(text, who, speed, &scratch));
        once(&mut k).or_else(|_| {
            *k = None;
            once(&mut k)
        })
    }

    /// Does `who` pause between the sentences of one text?
    pub(crate) fn pauses(&self, who: &Speaker) -> Result<bool, String> {
        let old = who.veteran();
        self.wake(&mut self.engines[old as usize].lock().unwrap(), old)
    }

    /// A number for something that is said, and what was said before it ends.
    pub(crate) fn next(&self) -> u64 {
        self.gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// (what is spoken is nobody else's to hear)
    pub(crate) fn scratch() -> PathBuf {
        chuck_tools::scratch::place().unwrap_or_else(|_| std::env::temp_dir())
    }

    /// The warm Kokoro (`old`: the Veteran), started if it isn't. -> whether it pauses between sentences itself.
    fn wake(&self, k: &mut Option<Kokoro>, old: bool) -> Result<bool, String> {
        if k.as_mut().is_none_or(|k| !k.alive()) {
            *k = None;
            // (he takes some seconds to come: whoever waits is told)
            const COMES: &str = "The Veteran is on his way…";
            if old {
                self.inner.lock().unwrap().doing.get_or_insert_with(|| COMES.into());
            }
            let new = Kokoro::start(old);
            self.inner.lock().unwrap().doing.take_if(|d| d == COMES);
            let new = new?;
            self.inner.lock().unwrap().procs[old as usize] = Some((new.proc.pid, new.proc.exited.clone()));
            *k = Some(new);
        }
        Ok(k.as_ref().is_some_and(|k| k.pauses))
    }

    fn speak_kokoro(&self, clean: &str, gen: u64, p: &Prefs, who: Speaker, lang: &'static str) {
        let current = || self.gen.load(Ordering::SeqCst) == gen;
        let old = who.veteran();
        let other = |p: &Prefs| if lang == "en" && piper_bin(p).is_some() && piper_model(p).is_some() { "piper" } else { "espeak" };
        let Some(player) = (if p.player.is_empty() { self.player() } else { Some(p.player.split_whitespace().map(String::from).collect()) })
        else {
            return self.speak_files(&clean::pieces(clean, 240), gen, p, other(p), lang);
        };
        // one reply at a time has it (what is ready already, or as good as, needn't wait for it)
        let ready = old && clean::pieces(clean, TOGETHER).first().is_some_and(|q| self.early.lock().unwrap().iter().any(|e| e.0 == q.text && e.1 == p.speed));
        let woken = if ready { Ok(true) } else { self.wake(&mut self.engines[old as usize].lock().unwrap(), old) };
        let pauses = match woken {
            Ok(b) => b,
            Err(e) => {
                if old {
                    self.broke(old, e);
                    return self.speak_instead(clean, gen, p, lang);
                }
                self.inner.lock().unwrap().last_error = e;
                return self.speak_files(&clean::pieces(clean, 240), gen, p, other(p), lang);
            }
        };
        // an engine that runs one sentence into the next gets them one by one
        let pieces = clean::pieces(clean, if pauses && who.model.is_none() { TOGETHER } else { 0 });
        let (tx, rx) = sync_channel::<Option<Vec<u8>>>(3);
        let me = self.clone();
        let (speed, texts) = (p.speed, pieces.iter().map(|p| p.text.clone()).collect::<Vec<_>>());
        let producer = std::thread::Builder::new().name("kokoro-synth".into()).spawn(move || {
            let mut held = None;
            let scratch = Voice::scratch();
            for text in &texts {
                if me.gen.load(Ordering::SeqCst) != gen {
                    break;
                }
                // (made ready, or being made: whoever makes it has him until all of that is done, and what is there is said meanwhile)
                while old && held.is_none() && me.coming(text, speed) && me.gen.load(Ordering::SeqCst) == gen {
                    std::thread::sleep(Duration::from_millis(15));
                }
                let mut there = if old { me.ahead(text, speed) } else { None };
                if there.is_none() && held.is_none() {
                    held = Some(me.engines[old as usize].lock().unwrap());
                    there = if old { me.ahead(text, speed) } else { None };
                    // (from here on all of it is made here)
                    me.early.lock().unwrap().retain(|e| e.2.is_some());
                }
                if let Some(pcm) = there {
                    if tx.send(Some(pcm)).is_err() {
                        break;
                    }
                    continue;
                }
                let Some(k) = held.as_mut() else { break };
                let t0 = Instant::now();
                let r = me.wake(k, old).and_then(|_| {
                    me.at_it.store(old, Ordering::SeqCst);
                    // (whoever has something newer to say hushes him if he is at it, or is seen here)
                    let wanted = || !old || me.gen.load(Ordering::SeqCst) == gen;
                    let mut say = || k.as_mut().ok_or("Kokoro stopped")?.synth(text, &who, speed, &scratch);
                    let r = if !wanted() { Err("nobody waits for it any more".to_string()) } else {
                        match say() {
                            Err(e) if e.starts_with("Hushed") && wanted() => say(), // (that was meant for the one before)
                            r => r,
                        }
                    };
                    me.at_it.store(false, Ordering::SeqCst);
                    r
                });
                match r {
                    Ok(pcm) => {
                        me.took(old, t0.elapsed(), &pcm);
                        if tx.send(Some(pcm)).is_err() {
                            break;
                        }
                    }
                    // (hushed, as something else is to be said: nothing is wrong with him)
                    Err(_) if old && me.gen.load(Ordering::SeqCst) != gen => break,
                    Err(e) => {
                        me.broke(old, e);
                        **k = None;
                        let _ = tx.send(None);
                        break;
                    }
                }
            }
        });
        let mut stream = Stream { child: None, player: self.playing.clone() };
        let mut made: std::collections::VecDeque<Vec<u8>> = Default::default();
        // the next piece, waiting for it at most `most`; Err: there is none to come
        let get = |made: &mut std::collections::VecDeque<Vec<u8>>, most: Duration| -> Result<bool, bool> {
            match rx.recv_timeout(most) {
                Ok(Some(pcm)) => { made.push_back(pcm); Ok(true) }
                Ok(None) => Err(true),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(false),
                Err(_) => Err(false),
            }
        };
        let (mut spoken, mut broke) = (0, false);
        // (something newer is to be said: not in the middle of a sentence, though)
        let enough = |spoken: usize| spoken > 0 && !pieces[spoken - 1].mid && self.enough.load(Ordering::SeqCst) == gen;
        'all: while current() && spoken < pieces.len() && !enough(spoken) {
            let here = &pieces[spoken];
            while made.is_empty() {
                match get(&mut made, Duration::from_millis(200)) {
                    Err(b) => { broke = b; break 'all }
                    Ok(_) if !current() => break 'all,
                    Ok(_) => {}
                }
            }
            let pace = self.inner.lock().unwrap().pace[old as usize].unwrap_or(if old { 1.0 } else { 0.5 });
            let long = made[0].len() as f64 / 2.0 / KOKORO_RATE as f64;
            let rest = &pieces[spoken + 1..];
            if spoken == 0 && !rest.is_empty() {
                // (what is made already isn't waited for)
                while get(&mut made, Duration::ZERO) == Ok(true) {}
                let there = made.len().min(pieces.len());
                let long = made.iter().zip(&pieces).map(|(m, q)| m.len() as f64 / 2.0 / KOKORO_RATE as f64 + q.pause / speed.max(0.5)).sum::<f64>();
                let (rest, long) = (&pieces[there..], long - here.pause);
                let until = Instant::now() + Duration::from_secs_f64(head_start(long + here.pause, rest, pace, speed, if old { 0.8 } else { 5.0 }));
                while current() && Instant::now() < until && made.len() < pieces.len().min(4) {
                    let left = until.saturating_duration_since(Instant::now()).min(Duration::from_millis(200));
                    if get(&mut made, left).is_err() {
                        break; // told again below, once what is made has been said
                    }
                }
            }
            // half a sentence isn't said before its other half is (nearly) there
            let next = rest.first().map_or(0.0, |q| seconds(&q.text, speed) * pace);
            if !old && here.mid && !rest.is_empty() && made.len() < 2 && next * 1.3 > long {
                while current() && made.len() < 2 && get(&mut made, Duration::from_millis(200)).is_ok() {}
            }
            // (the Veteran would be waited for too long: it is enough if that comes in time, or nearly so; and at the beginning he was
            // waited for already)
            if old && here.mid && !rest.is_empty() && made.len() < 2 {
                let until = Instant::now() + Duration::from_secs_f64((next * 1.15 - long - here.pause).clamp(0.0, if spoken == 0 { 0.0 } else { 1.2 }));
                while current() && made.len() < 2 && Instant::now() < until {
                    if get(&mut made, until.saturating_duration_since(Instant::now()).min(Duration::from_millis(200))).is_err() {
                        break;
                    }
                }
            }
            let mut pcm = made.pop_front().unwrap();
            pcm.extend_from_slice(&silence(here.pause / speed.max(0.5)));
            self.heard.fetch_max(gen, Ordering::SeqCst);
            if !stream.write(&player, &pcm, &current) {
                if current() {
                    broke = true;
                    let mut i = self.inner.lock().unwrap();
                    i.player = None;
                    i.bad_players.push(player.clone());
                }
                break;
            }
            spoken += 1;
        }
        broke |= spoken < pieces.len() && !enough(spoken) && self.down(old);
        stream.finish(&current);
        drop(rx);
        if let Ok(h) = producer {
            let _ = h.join();
        }
        if broke && current() {
            // Kokoro (or its player) broke: another voice reads the rest
            if old && self.down(true) {
                let rest = pieces[spoken..].iter().map(|q| format!("{}{}", q.text, if q.pause > clean::SENTENCE * 1.5 { "\n\n" } else { " " })).collect::<String>();
                return self.speak_instead(rest.trim(), gen, p, lang);
            }
            self.speak_files(&pieces[spoken..], gen, p, other(p), lang);
        }
    }

    /// Broken: other voices speak for a few minutes.
    fn broke(&self, old: bool, why: String) {
        let mut i = self.inner.lock().unwrap();
        i.last_error = if old { format!("the Veteran: {why}") } else { why };
        i.procs[old as usize] = None;
        i.down_until[old as usize] = Some(Instant::now() + Duration::from_secs(300));
    }

    /// The Veteran can't: Chuck's own voice says it, or whoever is there.
    fn speak_instead(&self, clean: &str, gen: u64, p: &Prefs, lang: &'static str) {
        let p = p.without_veteran();
        match self.way(&p, lang, gen) {
            Ok(Way::Kokoro(who)) => self.speak_kokoro(clean, gen, &p, who, lang),
            Ok(Way::Files(e)) => self.speak_files(&clean::pieces(clean, 240), gen, &p, e, lang),
            Err(e) => self.inner.lock().unwrap().trouble = Some((gen, e)),
        }
    }

    /// Piper or espeak-ng, a wav per piece, two ahead of playback.
    fn speak_files(&self, pieces: &[Piece], gen: u64, p: &Prefs, engine: &str, lang: &'static str) {
        let current = || self.gen.load(Ordering::SeqCst) == gen;
        let (tx, rx) = sync_channel::<(Option<PathBuf>, f64)>(2);
        let mids: Vec<bool> = pieces.iter().map(|q| q.mid).collect();
        let (p2, engine2, pieces) = (p.clone(), engine.to_string(), pieces.to_vec());
        let g = self.gen.clone();
        let producer = std::thread::Builder::new().name("synth".into()).spawn(move || {
            let scratch = Voice::scratch();
            for (n, piece) in pieces.iter().enumerate() {
                if g.load(Ordering::SeqCst) != gen {
                    break;
                }
                let out = scratch.join(format!("say-{gen}-{n}.wav"));
                let ok = synth_file(&piece.text, &out, &p2, &engine2, lang);
                if tx.send((ok.then_some(out), piece.pause)).is_err() {
                    break;
                }
            }
        });
        let mut mids = mids.into_iter();
        let mut enough = false;
        while current() && !enough {
            match rx.recv_timeout(Duration::from_secs(120)) {
                Ok((Some(wav), pause)) => {
                    self.heard.fetch_max(gen, Ordering::SeqCst);
                    play_wav(&wav, &current);
                    let _ = std::fs::remove_file(&wav);
                    // starting the player again is part of the pause
                    let until = Instant::now() + Duration::from_secs_f64((pause / p.speed.max(0.5) - 0.12).max(0.0));
                    while current() && Instant::now() < until {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    enough = !mids.next().unwrap_or(false) && self.enough.load(Ordering::SeqCst) == gen;
                }
                Ok((None, _)) => { mids.next(); continue } // one piece failed: skip it, speak the rest
                Err(_) => break,
            }
        }
        drop(rx);
        if let Ok(h) = producer {
            let _ = h.join();
        }
        if let Ok(rd) = std::fs::read_dir(Voice::scratch()) {
            for e in rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&format!("say-{gen}-"))) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// One chunk to a wav file (Piper, else espeak-ng). False: it couldn't.
pub(crate) fn synth_file(chunk: &str, out: &Path, p: &Prefs, engine: &str, lang: &str) -> bool {
    let timeout = Duration::from_secs((8 + chunk.len() as u64 / 8).clamp(20, 90));
    let run = |argv: Vec<String>| -> bool {
        let Ok((mut child, _g)) = spawn(&argv, Stdio::piped(), Stdio::null()) else { return false };
        if let Some(mut i) = child.stdin.take() {
            let _ = i.write_all(chunk.as_bytes());
        }
        let t0 = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if t0.elapsed() > timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                Err(_) => return false,
            }
        }
        out.metadata().is_ok_and(|m| m.len() > 64)
    };
    if engine == "piper" {
        if let (Some(b), Some(m)) = (piper_bin(p), piper_model(p)) {
            let mut argv = vec![b.display().to_string(), "-m".into(), m.display().to_string(), "-f".into(), out.display().to_string()];
            if (p.speed - 1.0).abs() > 0.01 {
                argv.extend(["--length-scale".into(), format!("{:.3}", 1.0 / p.speed)]);
            }
            // a full stop is a pause (a Piper that doesn't know the option says it its own way)
            let mut paused = argv.clone();
            paused.extend(["--sentence-silence".into(), format!("{:.2}", clean::SENTENCE / p.speed.max(0.5))]);
            if run(paused) || run(argv) {
                return true;
            }
        }
    }
    if which("espeak-ng").is_some() {
        let rate = ((p.speed * 180.0) as i32).clamp(80, 450);
        return run(vec!["espeak-ng".into(), "-v".into(), crate::voices::espeak(lang).into(), "-p".into(), p.pitch.clamp(0, 99).to_string(),
                        "-s".into(), rate.to_string(), "-w".into(), out.display().to_string()]);
    }
    if cfg!(windows) {
        // (what is to be said comes through stdin, and where to and how beside the script: nothing in them can be a command.
        // For another language a voice that speaks it, if there is one)
        const SAYS: &str = r#"$i = New-Object IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8); $t = $i.ReadToEnd()
Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate = [int]$args[1]
$v = $s.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $args[2] } | Select-Object -First 1; if ($v) { $s.SelectVoice($v.VoiceInfo.Name) }
$f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(24000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$s.SetOutputToWaveFile($args[0], $f); $s.Speak($t); $s.Dispose()"#;
        let Ok(script) = chuck_tools::scratch::name("ps1") else { return false };
        if std::fs::write(&script, SAYS).is_err() {
            return false;
        }
        let rate = ((p.speed - 1.0) * 8.0).round().clamp(-10.0, 10.0) as i32;
        let r = run(["powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"].iter().map(|s| s.to_string())
            .chain([script.display().to_string(), out.display().to_string(), rate.to_string(), if lang.is_empty() { "en".into() } else { lang.into() }]).collect());
        let _ = std::fs::remove_file(&script);
        return r;
    }
    false
}
