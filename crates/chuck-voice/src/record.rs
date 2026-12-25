//! Speech into a file: an audiobook with its chapters, a voice-over that keeps to a film's times, a talk between two.

use crate::clean;
use crate::speak::{piper_bin, piper_model, synth_file, which, Prefs, Speaker, Voice, Way, DEFAULT_KOKORO_VOICE, KOKORO_RATE, KOKORO_VOICES};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const RATE: usize = KOKORO_RATE as usize;
/// The files that can be made.
pub const KINDS: &[&str] = &["mp3", "m4a", "m4b", "ogg", "opus", "flac", "wav"];

/// What one voice says in one go: a chapter, a turn of a talk, a subtitle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    /// Whose voice ("" : the one chosen).
    pub voice: String,
    pub text: String,
    /// A mark in the file, to go to.
    pub title: Option<String>,
    /// Silence before it, in seconds.
    pub gap: f64,
    /// It begins at this second, and the next one at that.
    pub at: Option<(f64, f64)>,
}

/// How far it is: seconds made, the part it is in, and how much of the text is done (0 to 1).
pub struct Far {
    pub secs: f64,
    pub part: usize,
    pub done: f64,
}

#[derive(Debug, Default)]
pub struct Made {
    pub secs: f64,
    /// (its second, its title)
    pub chapters: Vec<(f64, String)>,
    /// Which engine read it, when it wasn't the natural voice.
    pub engine: Option<&'static str>,
    /// Subtitles that didn't fit their time, and began later than they should: how many, and the most seconds.
    pub late: (usize, f64),
}

pub enum Not {
    Stopped,
    Failed(String),
}

impl From<String> for Not {
    fn from(e: String) -> Not {
        Not::Failed(e)
    }
}

/// The voice somebody means by "Heart", "am_michael", "a woman" or "British man".
pub fn voice(name: &str) -> Option<&'static str> {
    let n = name.trim().trim_matches(['"', '\'']).to_lowercase();
    let has = |w: &str| n.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    let known = |v: &(&'static str, &str)| v.0 == n || v.1.split(',').next().is_some_and(|x| has(&x.to_lowercase())) || v.0.split('_').nth(1).is_some_and(|x| !v.0.contains(':') && x == n);
    if n.is_empty() || n == "default" { return Some(DEFAULT_KOKORO_VOICE) }
    KOKORO_VOICES.iter().find(|v| known(v)).map(|v| v.0).or_else(|| {
        let (she, he) = (["woman", "female", "girl", "lady", "she"].iter().any(|w| has(w)), ["man", "male", "boy", "he"].iter().any(|w| has(w)));
        let british = ["british", "english", "uk"].iter().any(|w| has(w));
        match (she, he, british) { (true, _, true) => Some("bf_emma"), (_, true, true) => Some("bm_george"), (true, ..) => Some("af_heart"), (_, true, _) => Some("am_michael"), _ => None }
    })
}

/// What a voice is called.
pub fn called(id: &str) -> &str {
    KOKORO_VOICES.iter().find(|v| v.0 == id).map_or(id, |v| v.1.split(',').next().unwrap_or(id))
}

/// The voices there are, for whoever named one there isn't.
pub fn voices() -> String {
    KOKORO_VOICES.iter().map(|v| format!("{} ({})", v.1.split(',').next().unwrap_or(v.0), v.1.split_once(", ").map_or("", |x| x.1))).collect::<Vec<_>>().join(", ")
}

/// What reads `lang` is put here if it isn't yet.
pub fn ready(lang: &str, p: &Prefs, say: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> Result<(), String> {
    let natural = matches!(p.engine.as_str(), "auto" | "kokoro") || p.engine == "piper" && lang != "en";
    if natural && !crate::speak::kokoro_ready() {
        crate::install::kokoro(say)?;
    }
    let own = piper_bin(p).is_some() && piper_model(p).is_some() && p.engine != "kokoro";
    match crate::voices::Own::of(lang).filter(|v| natural && !own && crate::voices::kokoro(lang, "").is_none() && !v.here()) {
        Some(v) => crate::install::language(v, say, stop).map(|_| ()),
        None => Ok(()),
    }
}

fn silence(seconds: f64) -> Vec<u8> {
    vec![0u8; (RATE as f64 * seconds.max(0.0)) as usize * 2]
}

fn long(pcm: &[u8]) -> f64 {
    pcm.len() as f64 / 2.0 / RATE as f64
}

/// A wav file's sound at our rate, in one channel.
fn wav(b: &[u8]) -> Option<Vec<u8>> {
    let (mut at, mut rate, mut ch) = (12, 0usize, 1usize);
    let num = |i: usize, n: usize| b.get(i..i + n).map(|x| x.iter().rev().fold(0usize, |a, c| a << 8 | *c as usize));
    if b.get(..4)? != b"RIFF" { return None }
    while let Some(size) = num(at + 4, 4) {
        match b.get(at..at + 4)? {
            b"fmt " => {
                (ch, rate) = (num(at + 10, 2)?.max(1), num(at + 12, 4)?);
                if num(at + 22, 2)? != 16 { return None }
            }
            b"data" => {
                let from: Vec<f64> = b[at + 8..(at + 8 + size).min(b.len())].chunks_exact(2 * ch).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64).collect();
                if rate == 0 { return None }
                let n = from.len() * RATE / rate;
                return Some((0..n).flat_map(|i| {
                    let x = i as f64 * rate as f64 / RATE as f64;
                    let (a, f) = (x as usize, x.fract());
                    let (l, r) = (from[a.min(from.len() - 1)], from[(a + 1).min(from.len() - 1)]);
                    ((l + (r - l) * f) as i16).to_le_bytes()
                }).collect());
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    None
}

impl Voice {
    /// One piece said by whoever it is.
    fn one(&self, text: &str, way: &Way, p: &Prefs, lang: &'static str) -> Result<Vec<u8>, String> {
        match way {
            Way::Kokoro(who) => self.sound(text, who, p.speed),
            Way::Files(e) => {
                let f = Voice::scratch().join(format!("rec-{}-{}.wav", std::process::id(), self.next()));
                let ok = synth_file(text, &f, p, e, lang);
                let b = std::fs::read(&f).unwrap_or_default();
                let _ = std::fs::remove_file(&f);
                if ok { wav(&b).ok_or_else(|| format!("{e} made something that is no sound")) } else { Err(format!("{e} couldn't say it")) }
            }
        }
    }

    /// Everything `parts` say, in the language `lang`, handed to `out` as it is made: raw 24 kHz, 16 bits, one channel.
    pub fn record(&self, parts: &[Part], p: &Prefs, lang: &'static str, out: &mut dyn FnMut(&[u8]) -> Result<(), String>, stop: &(dyn Fn() -> bool + Sync), on: &mut dyn FnMut(Far)) -> Result<Made, Not> {
        let gen = self.next();
        // (each voice once: who reads it doesn't change on the way)
        let mut ways: Vec<(&str, Prefs, Way)> = Vec::new();
        for x in parts {
            if !ways.iter().any(|w| w.0 == x.voice) {
                let p = if x.voice.is_empty() { p.clone() } else { Prefs { kokoro_voice: x.voice.clone(), ..p.clone() } };
                let w = self.way(&p, lang, gen)?;
                ways.push((&x.voice, p, w));
            }
        }
        let mut made = Made { engine: ways.iter().find_map(|w| if let Way::Files(e) = w.2 { Some(e) } else { None }), ..Made::default() };
        let whole: usize = parts.iter().map(|x| x.text.len()).sum::<usize>().max(1);
        let (mut said, mut secs, mut first) = (0usize, 0.0f64, true);
        for (n, x) in parts.iter().enumerate() {
            let (_, p, way) = ways.iter().find(|w| w.0 == x.voice).unwrap();
            let together = match way { Way::Kokoro(who @ Speaker { model: None, .. }) if self.pauses(who)? => 220, Way::Files(_) => 240, _ => 0 };
            let pieces = clean::in_pieces(&clean::for_a_recording(&x.text, lang), together, false);
            if pieces.is_empty() {
                said += x.text.len();
                continue;
            }
            // what comes before it: a breath at the very beginning, its gap, or the wait for its time
            let wait = match x.at { Some((at, _)) => at - secs, None if first => 0.25, None => x.gap };
            if x.at.is_some() && wait < -0.25 {
                made.late = (made.late.0 + 1, made.late.1.max(-wait));
            }
            let mut s = wait.max(0.0);
            while s > 0.0 {
                out(&silence(s.min(5.0)))?;
                s -= 5.0;
            }
            secs += wait.max(0.0);
            first = false;
            if let Some(t) = &x.title {
                made.chapters.push((if made.chapters.is_empty() { 0.0 } else { secs }, t.clone()));
            }
            let chars: usize = pieces.iter().map(|q| q.text.len()).sum::<usize>().max(1);
            let mut here = 0;
            // (a subtitle has its time: one that takes longer is said a little faster)
            let mut held: Vec<u8> = Vec::new();
            for q in &pieces {
                if stop() { return Err(Not::Stopped) }
                let mut pcm = self.one(&q.text, way, p, lang)?;
                pcm.extend_from_slice(&silence(q.pause / p.speed.max(0.5)));
                here += q.text.len();
                if x.at.is_some() { held.extend_from_slice(&pcm); continue }
                out(&pcm)?;
                secs += long(&pcm);
                on(Far { secs, part: n, done: (said as f64 + x.text.len() as f64 * here as f64 / chars as f64) / whole as f64 });
            }
            if let Some((_, next)) = x.at {
                let room = next - secs;
                if room > 0.3 && long(&held) > room {
                    let p = Prefs { speed: p.speed * (long(&held) / room * 1.03).min(1.4), ..p.clone() };
                    held.clear();
                    for q in &pieces {
                        if stop() { return Err(Not::Stopped) }
                        held.extend_from_slice(&self.one(&q.text, way, &p, lang)?);
                        held.extend_from_slice(&silence(q.pause / p.speed.max(0.5) * 0.6));
                    }
                }
                out(&held)?;
                secs += long(&held);
                on(Far { secs, part: n, done: (said + x.text.len()) as f64 / whole as f64 });
            }
            said += x.text.len();
        }
        if first { return Err(Not::Failed("there is nothing in it to say".into())) }
        out(&silence(0.4))?;
        made.secs = secs + 0.4;
        Ok(made)
    }
}

/// How ffmpeg is told to make a kind of file, best first.
fn codecs(kind: &str) -> &'static [&'static [&'static str]] {
    match kind {
        "mp3" => &[&["-c:a", "libmp3lame", "-b:a", "64k", "-f", "mp3"], &["-c:a", "libshine", "-b:a", "64k", "-ar", "44100", "-f", "mp3"]],
        "m4a" | "m4b" => &[&["-c:a", "aac", "-b:a", "64k", "-f", "ipod"]],
        "ogg" => &[&["-c:a", "libopus", "-b:a", "32k", "-application", "voip", "-f", "ogg"], &["-c:a", "libvorbis", "-q:a", "3", "-f", "ogg"]],
        "opus" => &[&["-c:a", "libopus", "-b:a", "32k", "-application", "voip", "-f", "opus"]],
        "flac" => &[&["-c:a", "flac", "-f", "flac"]],
        _ => &[],
    }
}

fn ffmpeg(args: &[&str], input: Stdio) -> Command {
    let mut c = Command::new("ffmpeg");
    chuck_tools::tag(&mut c);
    c.args(["-nostdin", "-hide_banner", "-v", "error", "-y"]).args(args).stdin(input).stdout(Stdio::null()).stderr(Stdio::piped());
    c
}

/// A sound file on its way: named as wanted only once it is whole.
pub struct Out {
    to: PathBuf,
    tmp: PathBuf,
    made: Encoder,
    bytes: u64,
}

enum Encoder {
    Wav(std::fs::File),
    Ffmpeg(Child),
}

impl Out {
    /// Can this kind of file be made here? Why not, else.
    pub fn can(kind: &str) -> Result<(), String> {
        if !KINDS.contains(&kind) {
            return Err(format!("a .{kind} isn't made here: {}", KINDS.iter().map(|k| format!(".{k}")).collect::<Vec<_>>().join(", ")));
        }
        if kind == "wav" { return Ok(()) }
        if which("ffmpeg").is_none() {
            return Err(format!("a .{kind} takes ffmpeg, which isn't installed here: put it on, or make a .wav"));
        }
        Out::codec(kind).map(|_| ())
    }

    fn codec(kind: &str) -> Result<&'static [&'static str], String> {
        codecs(kind).iter().copied().find(|c| {
            let args = [&["-f", "lavfi", "-i", "anullsrc=r=24000:cl=mono", "-t", "0.1"], *c, &["/dev/null"]].concat();
            ffmpeg(&args, Stdio::null()).output().is_ok_and(|o| o.status.success())
        }).ok_or_else(|| format!("the ffmpeg here can't make a .{kind}: try another kind ({})", KINDS.join(", ")))
    }

    pub fn new(to: &Path) -> Result<Out, String> {
        let kind = to.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        Out::can(&kind)?;
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let tmp = to.with_file_name(format!(".{}.{}.part", to.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
        let made = if kind == "wav" {
            let mut f = std::fs::File::create(&tmp).map_err(|e| format!("{}: {e}", to.display()))?;
            f.write_all(&head(0)).map_err(|e| e.to_string())?;
            Encoder::Wav(f)
        } else {
            let t = tmp.display().to_string();
            let args = [&["-f", "s16le", "-ar", "24000", "-ac", "1", "-i", "pipe:0"], Out::codec(&kind)?, &[t.as_str()]].concat();
            // (it is fed through its stdin, so it isn't told to leave that alone)
            let mut c = ffmpeg(&args, Stdio::piped());
            Encoder::Ffmpeg(c.spawn().map_err(|e| format!("ffmpeg: {e}"))?)
        };
        Ok(Out { to: to.to_path_buf(), tmp, made, bytes: 0 })
    }

    /// It is to be called something else in the end.
    pub fn name(&mut self, to: &Path) {
        self.to = to.to_path_buf();
    }

    pub fn write(&mut self, pcm: &[u8]) -> Result<(), String> {
        self.bytes += pcm.len() as u64;
        match &mut self.made {
            Encoder::Wav(f) => f.write_all(pcm).map_err(|e| e.to_string()),
            Encoder::Ffmpeg(c) => match c.stdin.as_mut().map(|i| i.write_all(pcm)) {
                Some(Ok(())) => Ok(()),
                _ => Err(said(c)),
            },
        }
    }

    /// The whole of it is there: its title and its chapters go in, and it gets its name.
    pub fn finish(mut self, about: &[(&str, &str)], chapters: &[(f64, String)], secs: f64) -> Result<(), String> {
        match &mut self.made {
            Encoder::Wav(f) => {
                use std::io::Seek;
                f.rewind().and_then(|()| f.write_all(&head(self.bytes.min(u32::MAX as u64 - 40) as u32))).map_err(|e| e.to_string())?;
            }
            Encoder::Ffmpeg(c) => {
                drop(c.stdin.take());
                if !c.wait().is_ok_and(|s| s.success()) { return Err(said(c)) }
                self.tell(about, chapters, secs);
            }
        }
        std::fs::rename(&self.tmp, &self.to).map_err(|e| format!("{}: {e}", self.to.display()))
    }

    /// (it plays without them, too: one that can't be told stays as it is)
    fn tell(&self, about: &[(&str, &str)], chapters: &[(f64, String)], secs: f64) {
        let esc = |s: &str| s.chars().flat_map(|c| if matches!(c, '=' | ';' | '#' | '\\' | '\n') { vec!['\\', c] } else { vec![c] }).collect::<String>();
        let mut m = String::from(";FFMETADATA1\n");
        for (k, v) in about.iter().filter(|a| !a.1.is_empty()) {
            m += &format!("{k}={}\n", esc(v));
        }
        if chapters.len() > 1 {
            for (i, (at, t)) in chapters.iter().enumerate() {
                let end = chapters.get(i + 1).map_or(secs, |c| c.0);
                m += &format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={}\nEND={}\ntitle={}\n", (at * 1000.0) as u64, (end * 1000.0) as u64, esc(t));
            }
        }
        if !m.contains('=') { return }
        let kind = self.to.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let form = codecs(&kind).first().and_then(|c| c.last()).copied().unwrap_or("mp3");
        let (marks, new) = (self.tmp.with_extension("marks"), self.tmp.with_extension("told"));
        let s = |p: &Path| p.display().to_string();
        let (t, k, n) = (s(&self.tmp), s(&marks), s(&new));
        let args = ["-i", t.as_str(), "-f", "ffmetadata", "-i", k.as_str(), "-map", "0:a", "-map_metadata", "1", "-map_chapters", "1", "-c", "copy", "-f", form, n.as_str()];
        if std::fs::write(&marks, m).is_ok() && ffmpeg(&args, Stdio::null()).output().is_ok_and(|o| o.status.success()) && new.metadata().is_ok_and(|x| x.len() > 100) {
            let _ = std::fs::rename(&new, &self.tmp);
        }
        let _ = std::fs::remove_file(&marks);
        let _ = std::fs::remove_file(&new);
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        if let Encoder::Ffmpeg(c) = &mut self.made {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = std::fs::remove_file(&self.tmp);
    }
}

/// Why ffmpeg gave up.
fn said(c: &mut Child) -> String {
    drop(c.stdin.take());
    let mut t = String::new();
    if let Some(e) = c.stderr.as_mut() {
        let _ = e.take(4000).read_to_string(&mut t);
    }
    format!("ffmpeg gave up: {}", t.lines().last().filter(|l| !l.trim().is_empty()).unwrap_or("it didn't say why"))
}

fn head(n: u32) -> Vec<u8> {
    let r = KOKORO_RATE;
    let mut h = b"RIFF".to_vec();
    h.extend_from_slice(&(n + 36).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    h.extend_from_slice(&r.to_le_bytes());
    h.extend_from_slice(&(r * 2).to_le_bytes());
    h.extend_from_slice(b"\x02\0\x10\0data");
    h.extend_from_slice(&n.to_le_bytes());
    h
}

/// Say `text` through the speakers, to its end. -> how long that took.
pub fn aloud(text: &str, p: &Prefs, stop: &dyn Fn() -> bool) -> Result<Duration, Not> {
    let v = Voice::new();
    if let Some(why) = v.mute(p) { return Err(Not::Failed(why)) }
    let t0 = Instant::now();
    let g = v.speak(text, p);
    if g == 0 { return Err(Not::Failed("there is nothing in it to say".into())) }
    let stopped = AtomicBool::new(false);
    while v.speaking(g) {
        if stop() {
            stopped.store(true, Ordering::SeqCst);
            v.stop();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let trouble = v.trouble(g);
    v.shutdown();
    match trouble {
        _ if stopped.load(Ordering::SeqCst) => Err(Not::Stopped),
        Some(e) => Err(Not::Failed(e)),
        None => Ok(t0.elapsed()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whose_voice_is_meant() {
        for (n, v) in [("Heart", "af_heart"), ("am_michael", "am_michael"), ("michael", "am_michael"), ("British man", "bm_george"), ("a woman", "af_heart"), ("George, British", "bm_george"),
                       ("", DEFAULT_KOKORO_VOICE), ("Chuck", DEFAULT_KOKORO_VOICE), ("the storyteller Fable", "bm_fable"), ("male", "am_michael"), ("ranger", crate::speak::RANGER), ("the old Veteran", crate::veteran::VETERAN)] {
            assert_eq!(voice(n), Some(v), "{n}");
        }
        assert!(voice("Darth Vader").is_none() && voices().starts_with("Chuck (deep and steady), Ranger (a low, dry Texan), Veteran (an old soldier), Heart (the most natural)"));
    }

    #[test]
    fn a_wav_is_read_at_our_rate_and_written_whole() {
        // half a second at 12 kHz, in two channels: twice as many samples, one channel
        let mut b = b"RIFF\0\0\0\0WAVELIST\x02\0\0\0xxfmt \x10\0\0\0\x01\0\x02\0".to_vec();
        for n in [12_000u32, 48_000] { b.extend_from_slice(&n.to_le_bytes()) }
        b.extend_from_slice(b"\x04\0\x10\0data");
        b.extend_from_slice(&(6000u32 * 4).to_le_bytes());
        for i in 0..6000i16 { for _ in 0..2 { b.extend_from_slice(&i.to_le_bytes()) } }
        let pcm = wav(&b).unwrap();
        assert_eq!(pcm.len(), 24_000);
        assert_eq!((i16::from_le_bytes([pcm[200], pcm[201]]), i16::from_le_bytes([pcm[202], pcm[203]])), (50, 50));
        assert!((long(&pcm) - 0.5).abs() < 0.001 && wav(b"RIFFxxxx").is_none() && wav(b"").is_none());
        let mut whole = head(pcm.len() as u32);
        whole.extend_from_slice(&pcm);
        assert_eq!(wav(&whole).unwrap(), pcm);
    }
}
