//! What is said in a recording or a film, written down on this machine: with
//! the time of every word, who speaks if that's wanted, and as subtitles.
//! `hear.py` runs in the voice environment for one recording and ends, so
//! the model's gigabyte of memory is only held while it listens.

use crate::speak::{sidecar, voice_dir, voice_python};
use serde_json::{json, Value};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

const SCRIPT: &str = include_str!("hear.py");

/// The speech models, each for the languages it is best at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// Twenty-five European languages, fast.
    Parakeet,
    /// Chinese, Cantonese, Japanese, Korean.
    Sense,
    /// Nearly a hundred languages; it finds out which. Slower.
    Whisper,
}

const EUROPE: &[&str] = &["bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt", "pl", "pt", "ro", "sk", "sl", "es", "sv", "ru", "uk"];

/// (code, its name in English) of what Whisper knows.
const LANGUAGES: &str = "en english,zh chinese,de german,es spanish,ru russian,ko korean,fr french,ja japanese,pt portuguese,tr turkish,pl polish,ca catalan,nl dutch,ar arabic,\
    sv swedish,it italian,id indonesian,hi hindi,fi finnish,vi vietnamese,he hebrew,uk ukrainian,el greek,ms malay,cs czech,ro romanian,da danish,hu hungarian,ta tamil,no norwegian,\
    th thai,ur urdu,hr croatian,bg bulgarian,lt lithuanian,la latin,mi maori,ml malayalam,cy welsh,sk slovak,te telugu,fa persian,lv latvian,bn bengali,sr serbian,az azerbaijani,\
    sl slovenian,kn kannada,et estonian,mk macedonian,br breton,eu basque,is icelandic,hy armenian,ne nepali,mn mongolian,bs bosnian,kk kazakh,sq albanian,sw swahili,gl galician,\
    mr marathi,pa punjabi,si sinhala,km khmer,sn shona,yo yoruba,so somali,af afrikaans,oc occitan,ka georgian,be belarusian,tg tajik,sd sindhi,gu gujarati,am amharic,yi yiddish,\
    lo lao,uz uzbek,fo faroese,ps pashto,tk turkmen,nn nynorsk,mt maltese,sa sanskrit,lb luxembourgish,my myanmar,bo tibetan,tl tagalog,mg malagasy,as assamese,tt tatar,\
    haw hawaiian,ln lingala,ha hausa,ba bashkir,jw javanese,su sundanese,yue cantonese,\
    zh mandarin,fa farsi,my burmese,tl filipino,es castilian,nl flemish,no bokmål,ro moldovan,de deutsch,es español,fr français,hr hrvatski,sr srpski,bs bosanski,it italiano,pt português,\
    pl polski,nl nederlands,tr türkçe,sl slovenščina,cs čeština,sv svenska,da dansk,no norsk,fi suomi,hu magyar,ro română,uk українська,ru русский";

/// The code for a language given by name or code ("German", "de", "de-AT").
pub fn language(said: &str) -> Option<&'static str> {
    let said = said.trim().trim_matches(['"', '\'', '.']).to_lowercase();
    let short = said.split(['-', '_']).next().unwrap_or("");
    let all = || LANGUAGES.split(',').filter_map(|l| l.trim().split_once(' '));
    all().find(|(c, n)| *c == said || *n == said).or_else(|| all().find(|(c, _)| *c == short)).map(|(c, _)| c)
}

/// The English name of a language code.
pub fn name(code: &str) -> &str {
    LANGUAGES.split(',').filter_map(|l| l.trim().split_once(' ')).find(|(c, _)| *c == code).map_or(code, |(_, n)| n)
}

impl Model {
    pub fn of(language: Option<&str>) -> Model {
        match language {
            None => Model::Parakeet,
            Some(l) if EUROPE.contains(&l) => Model::Parakeet,
            Some("zh" | "yue" | "ja" | "ko") => Model::Sense,
            Some(_) => Model::Whisper,
        }
    }

    pub fn knows(self) -> &'static str {
        match self {
            Model::Parakeet => "European languages",
            Model::Sense => "Chinese, Japanese and Korean",
            Model::Whisper => "all other languages",
        }
    }

    pub(crate) fn dir(self) -> PathBuf {
        voice_dir().join("stt").join(match self { Model::Parakeet => "parakeet-v3", Model::Sense => "sense-voice", Model::Whisper => "whisper-turbo" })
    }

    pub(crate) fn files(self) -> &'static [&'static str] {
        match self {
            Model::Parakeet => &["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"],
            Model::Sense => &["model.int8.onnx", "tokens.txt"],
            Model::Whisper => &["turbo-encoder.int8.onnx", "turbo-decoder.int8.onnx", "turbo-tokens.txt"],
        }
    }

    pub(crate) fn url(self) -> &'static str {
        match self {
            Model::Parakeet => "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2",
            Model::Sense => "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2024-07-17.tar.bz2",
            Model::Whisper => "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-whisper-turbo.tar.bz2",
        }
    }

    fn word(self) -> &'static str {
        match self { Model::Parakeet => "parakeet", Model::Sense => "sense", Model::Whisper => "whisper" }
    }

    /// Is all there that this takes?
    pub fn ready(self, speakers: bool) -> bool {
        voice_python().is_some() && voice_dir().join("stt/silero_vad.onnx").exists() && self.files().iter().all(|f| self.dir().join(f).exists())
            && (!speakers || speaker_files().iter().all(|f| f.exists()))
    }
}

/// What cuts a talk into turns, and what tells the voices apart.
pub(crate) fn speaker_files() -> [PathBuf; 2] {
    let d = voice_dir().join("stt");
    [d.join("speakers/model.onnx"), d.join("voices.onnx")]
}

/// One stretch of speech.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub from: f64,
    pub to: f64,
    /// ("": somebody spoke, and it couldn't be made out)
    pub text: String,
    /// When each word begins (none: the model doesn't say).
    pub words: Vec<(f64, String)>,
    /// Which speaker, from 0.
    pub who: Option<usize>,
    /// The model wasn't sure of it.
    pub unsure: bool,
}

/// A whole recording.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    pub said: Vec<Said>,
    pub secs: f64,
    pub speakers: usize,
    /// The language it was found to be in, where the model says.
    pub language: Option<&'static str>,
}

/// What is wanted of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Want {
    /// A code from [`language`]; None: found out.
    pub language: Option<&'static str>,
    /// Tell the speakers apart; Some(0): however many they are.
    pub speakers: Option<usize>,
}

/// Why there is no transcript.
#[derive(Clone, Debug, PartialEq)]
pub enum Not {
    /// The model doesn't know this language.
    Foreign,
    Stopped,
    Failed(String),
}

/// How sure (log) of the words of one stretch a good transcript is.
const SURE: f64 = -0.45;

/// What is said in `file`. `on`: each stretch as it is heard, and how far it is (seconds).
pub fn hear(file: &Path, m: Model, want: &Want, stop: &dyn Fn() -> bool, on: &mut dyn FnMut(Option<&Said>, f64)) -> Result<Talk, Not> {
    let bad = |e: String| Not::Failed(e);
    let py = voice_python().ok_or_else(|| bad("the voice's Python environment isn't set up".into()))?;
    let script = sidecar("hear.py", SCRIPT).map_err(|e| bad(e.to_string()))?;
    let [parts, voices] = speaker_files();
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let ask = json!({"file": file, "model": m.dir(), "kind": m.word(), "language": want.language.unwrap_or(""), "vad": voice_dir().join("stt/silero_vad.onnx"),
        // (all but one: the computer stays usable)
        "threads": cores.saturating_sub(1).clamp(1, 8), "watch": m == Model::Parakeet && want.language.is_none(),
        "speakers": want.speakers.map(|n| json!({"count": n, "segmentation": parts, "embedding": voices}))});
    let mut c = std::process::Command::new(py);
    chuck_tools::tag(&mut c);
    c.arg("-I").arg(script).arg(ask.to_string()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).current_dir("/");
    use std::os::unix::process::CommandExt;
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let mut child = c.spawn().map_err(|e| bad(e.to_string()))?;
    let guard = chuck_tools::Service::register(child.id() as i32);
    let (tx, rx) = std::sync::mpsc::channel();
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let reader = std::thread::spawn(move || {
        for l in out.into_iter().flat_map(|o| std::io::BufReader::new(o).lines()).map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let errors = std::thread::spawn(move || {
        let mut t = String::new();
        for l in err.into_iter().flat_map(|e| std::io::BufReader::new(e).lines()).map_while(Result::ok).filter(|l| !l.trim().is_empty()).take(200) {
            t = l;
        }
        t
    });
    let mut talk = Talk::default();
    let mut turns: Vec<(f64, f64, usize)> = Vec::new();
    let mut end: Option<Result<(), Not>> = None;
    loop {
        if stop() {
            end = Some(Err(Not::Stopped));
            break;
        }
        let line = match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(l) => l,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let num = |k: &str| v[k].as_f64().unwrap_or(0.0);
        match v["event"].as_str().unwrap_or("") {
            "said" => {
                let words = v["words"].as_array().into_iter().flatten().filter_map(|w| Some((w[0].as_f64()?, w[1].as_str()?.to_string()))).collect();
                let s = Said { from: num("from"), to: num("to"), text: v["text"].as_str().unwrap_or("").to_string(), words, who: None,
                               unsure: v["sure"].as_f64().is_some_and(|p| p < SURE) };
                on(Some(&s), s.to);
                talk.language = talk.language.or(v["lang"].as_str().filter(|l| !l.is_empty()).and_then(language));
                talk.said.push(s);
            }
            "at" => on(None, num("s")),
            "who" => {
                turns = v["turns"].as_array().into_iter().flatten().filter_map(|t| Some((t[0].as_f64()?, t[1].as_f64()?, t[2].as_u64()? as usize))).collect();
            }
            "foreign" => end = Some(Err(Not::Foreign)),
            "error" => end = Some(Err(bad(v["error"].as_str().unwrap_or("?").to_string()))),
            "done" => {
                talk.secs = num("s");
                end = Some(Ok(()));
            }
            _ => {}
        }
    }
    unsafe {
        libc::killpg(child.id() as i32, libc::SIGKILL);
    }
    let _ = child.wait();
    drop(guard);
    let _ = reader.join();
    let said = errors.join().unwrap_or_default();
    match end {
        Some(Ok(())) => {}
        Some(Err(e)) => return Err(e),
        // (killed: most often the memory ran out)
        None => return Err(bad(if said.is_empty() { "it stopped by itself: perhaps too little memory is free (it takes 1 to 2 GB)".into() } else { said })),
    }
    if want.speakers.is_some() {
        talk = by_speaker(talk, &turns);
    }
    Ok(talk)
}

/// The stretches cut where another begins to speak; speakers numbered as they come.
pub fn by_speaker(talk: Talk, turns: &[(f64, f64, usize)]) -> Talk {
    let at = |t: f64| {
        let off = |x: &(f64, f64, usize)| (x.0 - t).max(t - x.1).max(0.0);
        turns.iter().min_by(|a, b| off(a).total_cmp(&off(b))).map(|x| x.2)
    };
    let mut names: Vec<usize> = Vec::new();
    let mut said: Vec<Said> = Vec::new();
    for s in talk.said {
        if s.words.is_empty() {
            let who = at((s.from + s.to) / 2.0);
            said.push(Said { who, ..s });
            continue;
        }
        let first = said.len();
        for sentence in sentences(&s) {
            // (when a word ends isn't known: where the next begins, or soon after)
            let ends = |i: usize| s.words.get(i + 1).map_or(s.to, |n| n.0).min(s.words[i].0 + 0.6);
            let mut parts: Vec<(std::ops::Range<usize>, Option<usize>)> = Vec::new();
            for i in sentence.clone() {
                let who = at((s.words[i].0 + ends(i)) / 2.0);
                match parts.last_mut() {
                    Some((r, w)) if *w == who => r.end = i + 1,
                    _ => parts.push((i..i + 1, who)),
                }
            }
            // a sentence is one person's, unless two really share it
            let long = |r: &std::ops::Range<usize>| r.clone().map(|i| ends(i) - s.words[i].0).sum::<f64>();
            let of = |who: Option<usize>| parts.iter().filter(|p| p.1 == who).map(|p| long(&p.0)).sum::<f64>();
            let most = parts.iter().map(|p| p.1).max_by(|a, b| of(*a).total_cmp(&of(*b))).flatten();
            if of(most) >= 0.6 * long(&sentence) {
                parts = vec![(sentence, most)];
            }
            for (r, who) in parts {
                if said.len() == first || said.last().is_some_and(|l| l.who != who) {
                    said.push(Said { from: s.words[r.start].0, who, unsure: s.unsure, ..Said::default() });
                }
                let l = said.last_mut().expect("just pushed");
                l.to = ends(r.end - 1);
                l.words.extend(s.words[r].iter().cloned());
            }
        }
        for l in &mut said[first..] {
            l.text = joined(l.words.iter().map(|w| w.1.as_str()));
        }
        if let [only] = &mut said[first..] {
            (only.from, only.to, only.text) = (s.from, s.to, s.text);
        }
    }
    for s in &mut said {
        s.who = s.who.map(|w| names.iter().position(|n| *n == w).unwrap_or_else(|| {
            names.push(w);
            names.len() - 1
        }));
    }
    Talk { said, speakers: names.len(), ..talk }
}

fn over(w: &str) -> bool {
    w.ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

/// Which words make a sentence: up to a full stop, or a pause.
fn sentences(s: &Said) -> Vec<std::ops::Range<usize>> {
    let (mut out, mut from) = (Vec::new(), 0);
    for i in 0..s.words.len() {
        if i + 1 == s.words.len() || over(&s.words[i].1) || s.words[i + 1].0 - s.words[i].0 > 1.2 {
            out.push(from..i + 1);
            from = i + 1;
        }
    }
    out
}

/// A letter written without spaces around it (Chinese, Japanese).
fn whole(c: char) -> bool {
    matches!(c, '\u{3001}'..='\u{9fff}' | '\u{ff01}'..='\u{ff60}')
}

fn joined<'a>(words: impl Iterator<Item = &'a str>) -> String {
    words.fold(String::new(), |mut t, w| {
        if !(t.is_empty() || t.ends_with(whole) && w.starts_with(whole)) {
            t.push(' ');
        }
        t + w
    })
}

/// 0:05, 12:34, 1:02:03
pub fn clock(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

impl Talk {
    /// To be read: a paragraph for what one person says in one go, each with its time.
    pub fn text(&self, names: &[String]) -> String {
        let mut out: Vec<(f64, f64, Option<usize>, String)> = Vec::new();
        for s in &self.said {
            let t = match () {
                () if s.text.is_empty() => "(someone speaks: not made out)".to_string(),
                () if s.unsure => format!("{} (?)", s.text),
                () => s.text.clone(),
            };
            match out.last_mut() {
                Some((from, to, who, p)) if *who == s.who && s.from - *to < 2.0 && p.len() < 600 && s.from - *from < 60.0 => {
                    *p = joined([p.as_str(), &t].into_iter());
                    *to = s.to;
                }
                _ => out.push((s.from, s.to, s.who, t)),
            }
        }
        out.iter().map(|(from, _, who, t)| {
            let who = who.filter(|_| self.speakers > 1).map(|w| names.get(w).filter(|n| !n.is_empty()).map_or(format!("Speaker {}: ", w + 1), |n| format!("{n}: "))).unwrap_or_default();
            format!("[{}] {who}{t}\n", clock(*from))
        }).collect()
    }

    /// As subtitles: (from, to, one or two lines), short enough to be read in time.
    pub fn cues(&self) -> Vec<(f64, f64, String)> {
        let mut out: Vec<(f64, f64, String)> = Vec::new();
        for s in self.said.iter().filter(|s| !s.text.is_empty()) {
            let words = if s.words.is_empty() { spread(s) } else { s.words.clone() };
            let mut cue: Vec<&str> = Vec::new();
            let mut from = s.from;
            for (i, (at, w)) in words.iter().enumerate() {
                if cue.is_empty() {
                    from = *at;
                }
                cue.push(w);
                let next = words.get(i + 1);
                let to = next.map_or(s.to, |n| n.0);
                let text = joined(cue.iter().copied());
                let room = if text.chars().any(whole) { 2 * 18 } else { 2 * 42 };
                let end = over(w);
                let full = next.is_some_and(|n| joined([text.as_str(), &n.1].into_iter()).chars().count() > room) || to - from > 6.0
                    || end && (to - from > 1.2 || next.is_some_and(|n| n.0 - at > 0.8))
                    || w.ends_with([',', ';', ':', '，', '、']) && text.chars().count() > room * 6 / 10;
                if full || next.is_none() {
                    // it stays while the words are said, not through the pause after them
                    let last = at + 0.4 + 0.07 * w.chars().count() as f64;
                    out.push((from, to.min(last.max(from + 1.0)), two_lines(&text)));
                    cue.clear();
                }
            }
        }
        // at least a second each, where the next leaves room
        for i in 0..out.len() {
            let next = out.get(i + 1).map_or(f64::MAX, |n| n.0);
            let least = out[i].0 + (out[i].2.chars().count() as f64 / 20.0).clamp(1.0, 5.0);
            out[i].1 = out[i].1.max(least).min(next - 0.02).max(out[i].0 + 0.2);
        }
        out
    }

    pub fn srt(&self) -> String {
        self.cues().iter().enumerate().map(|(i, (a, b, t))| format!("{}\n{} --> {}\n{t}\n\n", i + 1, stamp(*a, ','), stamp(*b, ','))).collect()
    }

    pub fn vtt(&self) -> String {
        let cues: String = self.cues().iter().map(|(a, b, t)| format!("{} --> {}\n{}\n\n", stamp(*a, '.'), stamp(*b, '.'), t.replace('&', "&amp;").replace('<', "&lt;"))).collect();
        format!("WEBVTT\n\n{cues}")
    }

    pub fn to_json(&self) -> Value {
        json!({"secs": self.secs, "speakers": self.speakers, "language": self.language, "said": self.said.iter().map(|s| json!([s.from, s.to, s.text, s.words, s.who, s.unsure])).collect::<Vec<_>>()})
    }

    pub fn from_json(v: &Value) -> Option<Talk> {
        let said = v["said"].as_array()?.iter().map(|s| Some(Said {
            from: s[0].as_f64()?, to: s[1].as_f64()?, text: s[2].as_str()?.into(),
            words: s[3].as_array()?.iter().map(|w| Some((w[0].as_f64()?, w[1].as_str()?.to_string()))).collect::<Option<_>>()?,
            who: s[4].as_u64().map(|n| n as usize), unsure: s[5].as_bool()?,
        })).collect::<Option<Vec<_>>>()?;
        Some(Talk { said, secs: v["secs"].as_f64()?, speakers: v["speakers"].as_u64()? as usize, language: v["language"].as_str().and_then(language) })
    }
}

/// Words without a time of their own: spread by their length.
fn spread(s: &Said) -> Vec<(f64, String)> {
    let words: Vec<String> = if s.text.contains(' ') || !s.text.chars().any(whole) { s.text.split_whitespace().map(String::from).collect() }
        else { s.text.chars().map(String::from).collect() };
    let all: usize = words.iter().map(|w| w.chars().count() + 1).sum();
    let mut done = 0;
    words.into_iter().map(|w| {
        let at = s.from + (s.to - s.from) * done as f64 / all.max(1) as f64;
        done += w.chars().count() + 1;
        (at, w)
    }).collect()
}

/// One line, or two of about the same length.
fn two_lines(t: &str) -> String {
    let n = t.chars().count();
    let most = if t.chars().any(whole) { 18 } else { 42 };
    if n <= most {
        return t.to_string();
    }
    let gap = |(i, c): &(usize, char)| (*c == ' ').then_some((*i, 1)).or_else(|| whole(*c).then_some((*i + c.len_utf8(), 0)));
    let chars: Vec<(usize, char)> = t.char_indices().collect();
    let best = chars.iter().enumerate().filter_map(|(k, c)| gap(c).map(|g| (k.abs_diff(n / 2), g))).min_by_key(|(d, _)| *d);
    match best {
        Some((_, (at, skip))) if at + skip < t.len() => format!("{}\n{}", &t[..at], &t[at + skip..]),
        _ => t.to_string(),
    }
}

fn stamp(s: f64, dot: char) -> String {
    let ms = (s.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}{dot}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(from: f64, to: f64, words: &[(f64, &str)]) -> Said {
        Said { from, to, text: joined(words.iter().map(|w| w.1)), words: words.iter().map(|w| (w.0, w.1.to_string())).collect(), ..Said::default() }
    }

    #[test]
    fn a_language_by_name_or_code_finds_its_model() {
        for (said, code, m) in [("German", "de", Model::Parakeet), ("de-AT", "de", Model::Parakeet), ("hrvatski", "hr", Model::Parakeet), ("Japanese", "ja", Model::Sense),
                                ("yue", "yue", Model::Sense), ("Turkish", "tr", Model::Whisper), ("serbian", "sr", Model::Whisper)] {
            let l = language(said).unwrap();
            assert_eq!((l, Model::of(Some(l))), (code, m), "{said}");
        }
        assert_eq!((language("klingon"), language(""), name("hr"), Model::of(None)), (None, None, "croatian", Model::Parakeet));
        assert!(EUROPE.iter().all(|e| language(e) == Some(e) && name(e) != *e));
    }

    #[test]
    fn who_says_what() {
        let t = Talk { secs: 9.0, language: Some("en"), speakers: 0, said: vec![
            said(0.0, 4.0, &[(0.1, "Are"), (0.4, "you"), (0.7, "ready?"), (1.6, "Yes,"), (2.0, "let's"), (2.4, "go.")]),
            said(5.0, 8.0, &[(5.0, "Then"), (5.4, "we"), (5.8, "hm"), (6.2, "begin"), (6.6, "now.")])] };
        // (the turns are never cut exactly between two words)
        let t = by_speaker(t, &[(0.0, 1.05, 7), (1.15, 2.9, 2), (5.0, 5.7, 7), (5.8, 5.9, 2), (5.95, 6.5, 7), (6.55, 9.0, 2)]);
        assert_eq!(t.speakers, 2);
        assert_eq!(t.text(&[]), "[0:00] Speaker 1: Are you ready?\n[0:01] Speaker 2: Yes, let's go.\n[0:05] Speaker 1: Then we hm begin now.\n");
        assert_eq!(t.text(&["Anna".into(), String::new()]), "[0:00] Anna: Are you ready?\n[0:01] Speaker 2: Yes, let's go.\n[0:05] Anna: Then we hm begin now.\n");
        assert_eq!(Talk::from_json(&t.to_json()), Some(t));
    }

    #[test]
    fn a_text_says_what_it_isnt_sure_of() {
        let mut a = said(0.0, 2.0, &[(0.0, "Hello.")]);
        a.unsure = true;
        let t = Talk { said: vec![a, Said { from: 65.0, to: 68.0, ..Said::default() }, said(68.5, 70.0, &[(68.5, "Good.")])], secs: 3700.0, ..Talk::default() };
        assert_eq!(t.text(&[]), "[0:00] Hello. (?)\n[1:05] (someone speaks: not made out) Good.\n");
        assert_eq!(clock(3723.9), "1:02:03");
    }

    #[test]
    fn subtitles_can_be_read_in_time() {
        let words: Vec<(f64, String)> = "Ask not what your country can do for you, ask what you can do for your country, and then sit down and write it all on one long line. Good."
            .split(' ').enumerate().map(|(i, w)| (i as f64 * 0.35, w.to_string())).collect();
        let text = joined(words.iter().map(|w| w.1.as_str()));
        let t = Talk { said: vec![Said { from: 0.0, to: 11.0, text: text.clone(), words, ..Said::default() },
                                  Said { from: 20.0, to: 24.0, text: "うちの中学は弁当制で、持っていけない場合は50円の学校販売のパンを買う。".into(), ..Said::default() }], secs: 30.0, ..Talk::default() };
        let c = t.cues();
        for (i, (a, b, x)) in c.iter().enumerate() {
            assert!(b > a && b - a < 7.0 && x.lines().count() <= 2 && x.lines().all(|l| l.chars().count() <= 48), "{c:?}");
            assert!(c.get(i + 1).is_none_or(|n| n.0 >= *b), "{c:?}");
        }
        assert_eq!(joined(c.iter().filter(|c| c.0 < 19.0).flat_map(|c| c.2.split_whitespace())), text);
        assert!(c.last().unwrap().1 <= 25.0, "{c:?}");
        let srt = t.srt();
        assert!(srt.starts_with("1\n00:00:00,000 --> 00:00:0") && t.vtt().starts_with("WEBVTT\n\n00:00:00.000 --> "), "{srt}");
    }
}
