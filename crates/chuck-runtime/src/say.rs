//! ```say```: Chuck's voice in a file, made on this computer: an audiobook with its chapters, a voice-over at the times of
//! a film's subtitles, a talk between two. Without a file it is said aloud, here and now.

use crate::lead::LeadRun;
use crate::Event;
use chuck_core::evidence::clip;
use chuck_voice::record::{self, Far, Not, Out};
use chuck_voice::{hear, script, speak, tongue, veteran, voices};
use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// What was asked for.
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    /// The file to make (none: aloud).
    pub to: Option<String>,
    /// The file whose text it is.
    pub from: Option<String>,
    only: Option<(usize, usize)>,
    voice: Option<String>,
    /// (who, whose voice): a talk between several. Without a name: in the order they speak.
    cast: Vec<(String, String)>,
    language: Option<&'static str>,
    speed: Option<f64>,
    title: String,
    author: String,
    text: String,
    /// What it said that isn't understood.
    odd: Option<String>,
}

fn bare(s: &str) -> String {
    s.trim().trim_matches([',', ';', ' ']).trim_matches(['"', '\'', '`']).to_string()
}

/// `3-5`, `7`, `9-` (to the end).
fn range(s: &str) -> Option<(usize, usize)> {
    let s = s.trim().replace(['–', '—'], "-").replace(" to ", "-");
    let (a, b) = s.split_once('-').map_or((s.as_str(), None), |(a, b)| (a, Some(b)));
    let a: usize = a.trim().parse().ok().filter(|n| *n > 0)?;
    match b.map(str::trim) { None => Some((a, a)), Some("" | "end") => Some((a, usize::MAX)), Some(b) => b.parse().ok().filter(|b| *b >= a).map(|b| (a, b)) }
}

fn pace(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches(['x', '×']).to_lowercase();
    let n = match s.as_str() { "slow" | "slower" | "slowly" => 0.85, "very slow" => 0.75, "normal" => 1.0, "fast" | "faster" | "quick" => 1.15, "very fast" => 1.3,
        _ => match s.strip_suffix('%') { Some(p) => p.trim().parse::<f64>().ok()? / 100.0, None => s.parse().ok()? } };
    (0.4..=2.5).contains(&n).then(|| n.clamp(0.5, 2.0))
}

/// Where the name of a sound file ends that `s` begins with.
fn target(s: &str) -> Option<usize> {
    let low = s.to_ascii_lowercase();
    record::KINDS.iter().filter_map(|k| {
        let e = format!(".{k}");
        low.match_indices(&e).map(|(i, _)| i + e.len()).find(|i| *i > e.len() && low[*i..].chars().next().is_none_or(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ',' | ':')))
    }).min()
}

/// ```say talk.mp3 from notes.md 2-4 in german``` + lines `voice:`, `voices:`, `language:`, `speed:`, `title:` + the text.
pub fn asked(there: impl Fn(&str) -> bool, arg: &str, body: &str) -> Asked {
    let mut a = Asked::default();
    let mut rest = arg.trim();
    for p in ["file:", "to:", "to ", "into ", "aloud", "now"] {
        if let Some(r) = rest.strip_prefix(p).filter(|r| p.ends_with([':', ' ']) || r.is_empty() || r.starts_with([' ', ','])) {
            rest = r.trim();
        }
    }
    if let Some(end) = target(rest) {
        a.to = Some(bare(&rest[..end]));
        rest = rest[end..].trim_start_matches(['"', '\'', '`', ',', ':']).trim();
    }
    if let Some(r) = rest.strip_prefix("from ").or_else(|| rest.strip_prefix("from: ")) {
        let r = r.trim();
        let cuts = || r.match_indices(' ').map(|(i, _)| i);
        let cut = std::iter::once(r.len()).chain(cuts().collect::<Vec<_>>().into_iter().rev()).find(|i| there(&bare(&r[..*i])));
        let cut = cut.or_else(|| cuts().find(|i| Path::new(&bare(&r[..*i])).extension().is_some())).unwrap_or(r.len());
        a.from = Some(bare(&r[..cut]));
        rest = r[cut..].trim();
    }
    // (a short thing to say stands on the line itself)
    let words_only = a.to.is_none() && a.from.is_none() && !rest.is_empty() && body.trim().is_empty();
    if words_only {
        a.text = rest.trim_matches(['"', '“', '”']).to_string();
        return a;
    }
    let mut words: Vec<&str> = rest.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    while !words.is_empty() {
        let w = words.remove(0).trim_end_matches(':').to_lowercase();
        let next = words.first().copied();
        match w.as_str() {
            "in" | "language" | "lang" if next.is_some_and(|n| voices::called(n).is_some()) => a.language = voices::called(words.remove(0)),
            "voice" | "by" | "as" | "with" if next.is_some_and(|n| record::voice(n).is_some()) => a.voice = Some(words.remove(0).to_string()),
            "speed" | "at" if next.is_some_and(|n| pace(n).is_some()) => a.speed = pace(words.remove(0)),
            "chapters" | "chapter" | "pages" | "page" | "only" | "part" | "parts" if next.is_some_and(|n| range(n).is_some()) => a.only = range(words.remove(0)),
            "and" | "the" | "a" | "voice" | "with" => {}
            "slow" | "slowly" | "slower" | "fast" | "faster" => a.speed = pace(&w),
            w if range(w).is_some() => a.only = range(w),
            w if voices::called(w).is_some() => a.language = voices::called(w),
            w if a.to.is_none() && a.from.is_none() && w.contains('.') => a.to = Some(w.to_string()),
            w => a.odd = Some(w.to_string()),
        }
    }
    // lines that say how, then the text
    let mut lines = body.trim_start_matches('\n').lines().peekable();
    while let Some(l) = lines.peek() {
        let l = l.trim();
        if l == "---" {
            lines.next();
            continue;
        }
        let Some((k, v)) = l.split_once(':').map(|(k, v)| (k.trim().trim_start_matches("- ").to_lowercase(), v.trim())).filter(|x| !x.1.is_empty()) else { break };
        let known = match k.as_str() {
            "voices" | "speakers" | "cast" => { a.cast = people(v); true }
            "voice" if v.contains(['=', ',']) && people(v).len() > 1 => { a.cast = people(v); true }
            "voice" => { a.voice = Some(bare(v)); true }
            "language" | "lang" => { match voices::called(v) { Some(x) => a.language = Some(x), None if v.eq_ignore_ascii_case("auto") => {} None => a.odd = Some(l.to_string()) } true }
            "speed" | "pace" => { match pace(v) { Some(x) => a.speed = Some(x), None => a.odd = Some(l.to_string()) } true }
            "title" => { a.title = v.to_string(); true }
            "author" | "artist" => { a.author = v.to_string(); true }
            "chapters" | "pages" | "only" if range(v).is_some() => { a.only = range(v); true }
            "from" if a.from.is_none() && (there(&bare(v)) || Path::new(&bare(v)).extension().is_some()) => { a.from = Some(bare(v)); true }
            _ => false,
        };
        if !known { break }
        lines.next();
    }
    a.text = lines.collect::<Vec<_>>().join("\n").trim().to_string();
    a
}

/// `Anna = heart, Ben = michael`, `Anna: heart; Ben: michael`, or voices alone.
fn people(v: &str) -> Vec<(String, String)> {
    v.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()).map(|p| match p.split_once(['=', ':']) {
        Some((n, v)) => (bare(n), bare(v)),
        None => (String::new(), bare(p)),
    }).collect()
}

/// The text of a file, for an ear.
fn text_of(p: &Path, a: &Asked) -> Result<String, String> {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let t = match ext.as_str() {
        "pdf" => chuck_office::see::pdf_prose(p, a.only)?,
        "xlsx" | "xlsm" | "xls" | "ods" | "csv" | "tsv" => return Err(format!("{name} is a table, and nobody can follow one by ear: write what is to be said")),
        "html" | "htm" | "xhtml" => chuck_web::html::readable(&String::from_utf8_lossy(&std::fs::read(p).map_err(|e| format!("{name}: {e}"))?), usize::MAX),
        _ => match chuck_office::say(p) {
            Some(_) if matches!(ext.as_str(), "zip" | "jar" | "apk" | "cbz" | "whl" | "xpi") => return Err(format!("{name} holds other files: unpack it first")),
            Some(t) => t?,
            None => {
                let b = std::fs::read(p).map_err(|e| format!("{name}: {e}"))?;
                if b.contains(&0) && !b.starts_with(b"\xff\xfe") || crate::hear::sound(p) {
                    return Err(format!("{name} isn't a text"));
                }
                let t = String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect());
                // (a free book from Project Gutenberg: its licence is for reading)
                let from = t.find("*** START OF TH").and_then(|i| t[i..].find('\n').map(|n| i + n)).unwrap_or(0);
                let to = t.find("*** END OF TH").filter(|i| *i > from).unwrap_or(t.len());
                t[from..to].to_string()
            }
        },
    };
    if t.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
        return Err(format!("{name} has no text in it{}", if ext == "pdf" { ": its pages are pictures; ```look``` at them (or read them with OCR) and write the text yourself" } else { "" }));
    }
    Ok(t)
}

/// "3:12", or "2 h 14 min" once nobody counts seconds.
fn length(s: f64) -> String {
    if s < 3600.0 { hear::clock(s.round()) } else { format!("{} h {} min", s as u64 / 3600, s as u64 / 60 % 60) }
}

fn about(s: f64) -> String {
    match s as u64 { 0..=50 => "under a minute".into(), 51..=5399 => format!("about {} min", (s / 60.0).round().max(1.0)), _ => format!("about {:.1} h", s / 3600.0) }
}

/// The voices given to people whose voices nobody chose.
const ANY: &[&str] = &["af_heart", "am_michael", "bf_emma", "bm_george", "af_bella", "bm_fable", "af_sarah", "am_puck"];

impl LeadRun<'_> {
    pub(crate) fn say(&mut self, arg: &str, body: &str) -> (bool, String, String) {
        match self.said(arg, body) {
            Ok((sum, text)) => (true, sum, text),
            Err(e) => (false, clip(&e, 160), format!("[say: {e}]")),
        }
    }

    fn said(&mut self, arg: &str, body: &str) -> Result<(String, String), String> {
        const HOW: &str = "```say talk.mp3``` + the text, or ```say book.m4b from book.epub 3-5``` (chapters; pages of a PDF); optional first lines `voice: heart`, \
            `voices: Anna = heart, Ben = michael`, `language: german`, `speed: 1.1`, `title: …`";
        let root = self.root.clone();
        let whole = |n: &str| chuck_sandbox::resolve(n, &root).unwrap_or_else(|| root.join(n));
        let mut a = asked(|n| !n.is_empty() && whole(n).is_file(), arg, body);
        if let Some(o) = &a.odd {
            return Err(format!("\"{o}\" isn't understood. {HOW}"));
        }
        let mut notes: Vec<String> = Vec::new();
        let mut parts = Vec::new();
        let mut chapters: Vec<String> = Vec::new();
        let mut cast: Vec<(String, String)> = Vec::new();
        let voice = |v: &str| match record::voice(v) {
            Some(veteran::VETERAN) if !veteran::ready() => Err(format!("the Veteran isn't set up here yet (the user can: Settings › Voice, or `chuck voice install veteran`). The others are: {}", record::voices())),
            Some(v) => Ok(v),
            None => Err(format!("there is no voice called \"{v}\": {}", record::voices())),
        };
        let first = a.voice.as_deref().map(&voice).transpose()?;
        let mut text = a.text.clone();
        if let Some(f) = &a.from {
            let p = whole(f);
            if !p.is_file() { return Err(format!("no such file: {f}")) }
            if matches!(p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str(), "srt" | "vtt") {
                let t = std::fs::read(&p).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| format!("{f}: {e}"))?;
                parts = script::cues(&t);
                if parts.is_empty() { return Err(format!("{f} has nothing to say in it")) }
                text = parts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
            } else {
                text = text_of(&p, &a)?;
                if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { a.only = None }
            }
        } else if text.starts_with("WEBVTT") || text.contains(" --> ") && !script::cues(&text).is_empty() {
            parts = script::cues(&text);
        }
        if text.trim().is_empty() { return Err(format!("say what: {HOW}")) }
        let sample: String = text.chars().take(6000).collect();
        let lang = a.language.or_else(|| tongue::of(&sample).map(|x| x.0)).unwrap_or("en");
        if parts.is_empty() {
            let who = script::speakers(&text);
            for (i, (n, v)) in a.cast.iter().enumerate() {
                let n = if n.is_empty() { who.get(i).cloned().unwrap_or_default() } else { n.clone() };
                cast.push((n, voice(v)?.to_string()));
            }
            // (whoever has none gets one nobody else has)
            for n in &who {
                if !cast.iter().any(|c| c.0.eq_ignore_ascii_case(n)) {
                    let v = ANY.iter().find(|v| !cast.iter().any(|c| c.1 == **v)).unwrap_or(&ANY[0]);
                    cast.push((n.clone(), v.to_string()));
                }
            }
            chapters = script::titles(&text);
            if let Some((from, _)) = a.only.filter(|o| o.0 > chapters.len()) {
                return Err(format!("there is no chapter {from}: it has {}", listed(&chapters)));
            }
            parts = script::parts(&text, &cast, a.only);
            if let Some((from, to)) = a.only { chapters = chapters.into_iter().skip(from - 1).take(to.saturating_sub(from - 1)).collect() }
        }
        if !parts.iter().any(|p| p.text.chars().any(char::is_alphanumeric)) { return Err("there is nothing in it to say".into()) }
        let mut prefs = speak::Prefs::from(&chuck_store::Settings::load());
        if let Some(v) = first { prefs.kokoro_voice = v.into() }
        if a.to.is_some() || a.speed.is_some() { prefs.speed = a.speed.unwrap_or(1.0) }
        let (ctx, id) = (self.ctx, self.id);
        let stop = || ctx.stop.load(Ordering::Relaxed) || ctx.kernel.should_stop(id);
        let tell = |t: String| ctx.events.emit(Event::Output { id, chunk: format!("{t}\n") });
        let what = a.to.clone().unwrap_or_default();
        // where it goes is known before the work is done
        let to = match &a.to {
            Some(f) => {
                let p = self.place_for(f)?;
                Out::can(&p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase())?;
                Some(if self.spoken.contains(&p) { p } else { crate::make::unused(p) })
            }
            None => None,
        };
        ctx.events.emit(Event::Running { id, tool: "say".into(), cmd: what });
        if let Err(e) = self.voice_ready(lang, &prefs, &tell, &stop) {
            if stop() { return Err("stopped".into()) }
            // a plain voice is better than none, if that is said
            if !(speak::which("espeak-ng").is_some() || speak::which("piper").is_some()) { return Err(e) }
            notes.push(format!("read by a simpler voice, as {e}"));
        }
        let Some(to) = to else {
            let all = parts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("\n\n");
            return match record::aloud(&all, &prefs, &stop) {
                Ok(t) => Ok((length(t.as_secs_f64()), format!("[said aloud on this computer's speakers, {}{}]", length(t.as_secs_f64()), notes.iter().map(|n| format!("; {n}")).collect::<String>()))),
                Err(Not::Stopped) => Err("stopped".into()),
                Err(Not::Failed(e)) => Err(format!("{e} (into a file it can be said all the same: ```say talk.mp3```)")),
            };
        };
        let v = speak::Voice::new();
        let mut out = Out::new(&to)?;
        let mut show = Progress { began: Instant::now(), last: Instant::now(), part: usize::MAX, chapter: 0 };
        let long = text.len() > 4000;
        // (kept for when it is stopped on the way: what is there is worth something)
        let marks = RefCell::new((0.0, Vec::<(f64, String)>::new()));
        let titles: Vec<Option<&String>> = parts.iter().map(|p| p.title.as_ref()).collect();
        let r = v.record(&parts, &prefs, lang, &mut |b| out.write(b), &stop, &mut |f: Far| {
            let mut m = marks.borrow_mut();
            if show.part != f.part {
                if let Some(t) = titles[f.part] {
                    show.chapter += 1;
                    let at = m.0;
                    m.1.push((at, t.clone()));
                }
            }
            m.0 = f.secs;
            if long { show.tell(&f, titles.iter().flatten().count(), titles[f.part].map(|t| t.as_str()), &tell) }
            show.part = f.part;
        });
        v.shutdown();
        let short = |p: &Path| chuck_win::names::slashed(p.strip_prefix(&root).unwrap_or(p));
        let named = if a.title.is_empty() { a.from.as_deref().map(|f| Path::new(f).file_stem().unwrap_or_default().to_string_lossy().replace('_', " ")).unwrap_or_default() } else { a.title.clone() };
        let tags = [("title", named.as_str()), ("artist", a.author.as_str()), ("genre", if a.from.is_some() && !chapters.is_empty() { "Audiobook" } else { "" })];
        match r {
            Ok(m) => {
                out.finish(&tags, &m.chapters, m.secs)?;
                self.made_file();
                let check = if self.spoken.is_empty() { format!(". You can't hear it: ```hear {}``` writes down what is said in it, if it must be checked", short(&to)) } else { String::new() };
                self.spoken.push(to.clone());
                if let Some(e) = m.engine.filter(|_| notes.is_empty()) { notes.push(format!("read by {e}")) }
                if m.late.0 > 0 { notes.push(format!("{} didn't fit their time and begin late (by {:.1} s at most): shorten those lines", crate::mail::many(m.late.0, "subtitle"), m.late.1)) }
                if lang != "en" && cast.iter().any(|c| c.1 != cast[0].1) && voices::one_voice(lang) { notes.push(format!("there is one {} voice, so all of them sound alike", tongue::name(lang))) }
                else if cast.len() > 1 { notes.push(cast.iter().map(|c| format!("{}: {}", c.0, record::called(&c.1))).collect::<Vec<_>>().join(", ")) }
                if !m.chapters.is_empty() && !to.extension().is_some_and(|e| e == "wav") { notes.push(format!("{} to jump to", crate::mail::many(m.chapters.len(), "chapter"))) }
                let sum = [length(m.secs), if m.chapters.len() > 1 { crate::mail::many(m.chapters.len(), "chapter") } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
                Ok((sum, format!("[made {}: {}, {}{}{check}]", short(&to), length(m.secs), tongue::name(lang),
                    notes.iter().map(|n| format!("; {n}")).collect::<String>())))
            }
            Err(Not::Stopped) => {
                let (secs, marks) = marks.into_inner();
                if secs < 60.0 { return Err("stopped".into()) }
                let part = crate::make::unused(to.with_file_name(format!("{} (unfinished).{}", to.file_stem().unwrap_or_default().to_string_lossy(), to.extension().unwrap_or_default().to_string_lossy())));
                let n = marks.len();
                out.name(&part);
                out.finish(&tags, &marks, secs)?;
                Err(format!("stopped; the first {} are in {}{}", length(secs), short(&part), if n > 1 { format!(" (up to chapter {n})") } else { String::new() }))
            }
            Err(Not::Failed(e)) => Err(e),
        }
    }

    /// The voice is here, or is put here now.
    fn voice_ready(&self, lang: &str, prefs: &speak::Prefs, tell: &dyn Fn(String), stop: &dyn Fn() -> bool) -> Result<(), String> {
        let last = RefCell::new((String::new(), Instant::now()));
        let dir = speak::voice_dir();
        if !speak::kokoro_ready() && matches!(prefs.engine.as_str(), "auto" | "kokoro") {
            if let Some(f) = chuck_tools::path::room(&dir).filter(|f| *f < 900 << 20) {
                return Err(format!("the natural voice takes 900 MB on the disk while it is set up, and {} MB are free there", f >> 20));
            }
        }
        record::ready(lang, prefs, &|t| {
            let what = t.split(" — ").next().unwrap_or("").to_string();
            let mut l = last.borrow_mut();
            if l.0 != what || l.1.elapsed() > Duration::from_secs(5) {
                *l = (what, Instant::now());
                tell(t.to_string());
            }
        }, stop).map_err(|e| format!("the natural voice couldn't be set up ({e})"))
    }
}

/// Where a long one is, said now and then.
struct Progress {
    began: Instant,
    last: Instant,
    part: usize,
    chapter: usize,
}

impl Progress {
    fn tell(&mut self, f: &Far, chapters: usize, title: Option<&str>, tell: &dyn Fn(String)) {
        let new = title.filter(|_| self.part != f.part);
        if new.is_none() && self.last.elapsed() < Duration::from_secs(15) { return }
        self.last = Instant::now();
        let gone = self.began.elapsed().as_secs_f64();
        let left = if f.done > 0.01 && gone > 5.0 { format!(", {} to go", about(gone / f.done * (1.0 - f.done))) } else { String::new() };
        tell(match new {
            Some(t) if chapters > 1 => format!("{} of {chapters}: {t} ({} made{left})", self.chapter, length(f.secs)),
            _ => format!("{} made, {:.0}%{left}", length(f.secs), f.done * 100.0),
        });
    }
}

fn listed(c: &[String]) -> String {
    let some = c.iter().take(60).enumerate().map(|(i, t)| format!("{}. {}", i + 1, clip(t, 60))).collect::<Vec<_>>().join("; ");
    format!("{}: {some}{}", crate::mail::many(c.len(), "chapter"), if c.len() > 60 { "; …" } else { "" })
}

/// Is a file made by this call (else it is said aloud)?
pub fn into_a_file(arg: &str) -> bool {
    asked(|_| false, arg, "").to.is_some()
}

/// May this be read? The file whose text it is, for whoever checks that.
pub fn source(root: &Path, arg: &str, body: &str) -> Option<String> {
    asked(|n| !n.is_empty() && chuck_sandbox::resolve(n, root).unwrap_or_else(|| root.join(n)).is_file(), arg, body).from
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asked_in_many_ways() {
        let there = |n: &str| matches!(n, "My book.epub" | "notes.md" | "/x/film in english.srt");
        let f = |arg: &str, body: &str| asked(there, arg, body);
        assert_eq!(f("talk.mp3", "Hello: there.\nYou."), Asked { to: Some("talk.mp3".into()), text: "Hello: there.\nYou.".into(), ..Asked::default() });
        assert_eq!(f("\"My talk.mp3\"", "Hi").to.as_deref(), Some("My talk.mp3"));
        let a = f("out/book.m4b from My book.epub chapters 3-5 in german", "title: The Book\nauthor: A. B.\nvoice: Heart\nspeed: 110%");
        assert_eq!((a.to.as_deref(), a.from.as_deref(), a.only, a.language, a.title.as_str(), a.author.as_str(), a.voice.as_deref(), a.speed, a.odd), (Some("out/book.m4b"), Some("My book.epub"), Some((3, 5)), Some("de"), "The Book", "A. B.", Some("Heart"), Some(1.1), None));
        let a = f("dub.wav from /x/film in english.srt", "");
        assert_eq!((a.to.as_deref(), a.from.as_deref()), (Some("dub.wav"), Some("/x/film in english.srt")));
        assert_eq!(f("a.mp3 from gone.pdf 9-", ""), Asked { to: Some("a.mp3".into()), from: Some("gone.pdf".into()), only: Some((9, usize::MAX)), ..Asked::default() });
        let a = f("a.mp3", "voices: Anna = heart, Ben: michael\nlanguage: english\n\nAnna: Hi.\nBen: Hello.");
        assert_eq!((a.cast, a.language, a.text.as_str()), (vec![("Anna".to_string(), "heart".to_string()), ("Ben".into(), "michael".into())], Some("en"), "Anna: Hi.\nBen: Hello."));
        assert_eq!(f("a.mp3", "voices: heart, puck\nA: b").cast, [(String::new(), "heart".to_string()), (String::new(), "puck".into())]);
        assert_eq!(f("Dinner is ready!", "").text, "Dinner is ready!");
        assert_eq!((f("", "Good morning.").text, f("aloud", "Good morning.").text, f("aloud from notes.md", "").from), ("Good morning.".into(), "Good morning.".into(), Some("notes.md".into())));
        assert_eq!((f("talk.aac", "Hi").to.as_deref(), f("talk.mp3 loudly", "Hi").odd.as_deref(), f("a.mp3", "language: klingon\nHi").odd.as_deref()), (Some("talk.aac"), Some("loudly"), Some("language: klingon")));
        assert_eq!((range("3"), range("3–5"), range("5-3"), range("x")), (Some((3, 3)), Some((3, 5)), None, None));
        assert_eq!((length(64.6), length(8040.0), about(30.0), about(1500.0), about(9000.0)), ("1:05".into(), "2 h 14 min".into(), "under a minute".into(), "about 25 min".into(), "about 2.5 h".into()));
    }
}
