//! What a recording says, out of a text: its chapters, who speaks, where it rests; or a subtitle file's lines with their times.

use crate::clean::{re, sub, sub_with};
use crate::record::Part;
use fancy_regex::Regex;

macro_rules! rx {
    ($p:expr) => {{
        static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| re($p))
    }};
}

/// Lines that begin a chapter in a text that marks none: the word, its number, its name.
const CHAPTER: &str = concat!(r"(?i)^(?:(part|book|volume|teil|buch|band|partie|livre|tome|parte|libro|dio|knjiga)|(chapter|chap\.|act|scene|kapitel|chapitre|capítulo|capitolo|capitulo|poglavlje|hoofdstuk|rozdział|kapitola))",
    r"\s+(\d{1,3}|[ivxlc]{1,8}|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty(?:[- ]\w+)?|thirty(?:[- ]\w+)?)\b[\s.:–—-]*(.{0,80})$");
const LONE: &str = r"(?i)^(?:prologue|epilogue|preface|foreword|introduction|afterword|conclusion|appendix|abstract|vorwort|nachwort|einleitung|prolog|epilog|predgovor|pogovor|uvod|avant-propos|prefacio|prefazione)[.:]?$";
const CONTENTS: &str = r"(?i)^(?:table of )?contents\.?$|^(?:inhalt|inhaltsverzeichnis|table des matières|sommaire|índice|indice|sommario|sadržaj|inhoud|spis treści|obsah)\.?$";

enum Bit {
    Head(usize, String),
    Rest,
    Text(String),
}

/// `IV` -> 4.
fn roman(s: &str) -> Option<u32> {
    let v: Vec<u32> = s.chars().map(|c| Some(match c.to_ascii_uppercase() { 'I' => 1, 'V' => 5, 'X' => 10, 'L' => 50, 'C' => 100, _ => return None })).collect::<Option<_>>()?;
    let n = v.iter().enumerate().fold(0i64, |a, (i, x)| if v.get(i + 1).is_some_and(|y| y > x) { a - *x as i64 } else { a + *x as i64 });
    (!v.is_empty() && n > 0).then_some(n as u32)
}

/// A heading as it is said: no shouting, "Chapter IV" with its number.
pub fn heading(t: &str) -> String {
    let t = t.trim().trim_end_matches('#').trim();
    let t = sub(rx!(r"[*_`]+"), t, "");
    let loud = t.chars().filter(|c| c.is_uppercase()).count() > 3 && !t.chars().any(char::is_lowercase);
    let small = ["OF", "THE", "AND", "A", "AN", "IN", "ON", "TO", "FOR", "AT", "BY", "WITH", "FROM", "OR"];
    let mut out: Vec<String> = Vec::new();
    for (i, w) in t.split_whitespace().enumerate() {
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
        let after = i > 0 && rx!(r"(?i)^(?:chapter|part|book|volume|act|scene|section|kapitel|teil|chapitre|partie|parte|poglavlje|dio)$").is_match(out[i - 1].as_str()).unwrap_or(false);
        let alone = t.split_whitespace().count() == 1;
        out.push(match roman(bare).filter(|_| (after || alone) && bare.chars().all(char::is_uppercase)) {
            Some(n) => w.replacen(bare, &n.to_string(), 1),
            None if !loud || ["DNA", "RNA", "USA", "EU", "UK", "UN", "AI", "NASA", "NATO", "HIV", "AIDS"].contains(&bare) || !bare.contains(|c: char| "AEIOUYÄÖÜÉÈÁÍÓÚ".contains(c)) => w.to_string(),
            None if small.contains(&bare) && i > 0 => w.to_lowercase(),
            None => {
                let mut up = true;
                w.chars().map(|c| { let r = if up { c.to_string() } else { c.to_lowercase().collect() }; if c.is_alphabetic() { up = false } else if c != '\'' && c != '’' { up = true } r }).collect()
            }
        });
    }
    out.join(" ")
}

/// Line by line: what is a heading, a rest, text.
fn bits(text: &str) -> Vec<Bit> {
    let text = sub(rx!(r"(?ms)^[ \t]*(`{3,}|~{3,}).*?(?:^[ \t]*\1[ \t]*$|\z)"), &text.replace("\r\n", "\n").replace(['\r', '\u{c}'], "\n").replace(['\u{feff}', '\u{200b}'], ""), "\n");
    let marked = text.lines().any(|l| rx!(r"^#{1,6}\s+\S").is_match(l).unwrap_or(false));
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let empty = |i: Option<usize>| i.is_none_or(|i| lines.get(i).is_none_or(|l| l.is_empty()));
    let mut out: Vec<Bit> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        let lone = !marked && l.chars().count() < 90 && empty(i.checked_sub(1)) && empty(Some(i + 1));
        if let Some(c) = rx!(r"^(#{1,6})\s+(\S.*)$").captures(l).ok().flatten() {
            out.push(Bit::Head(c[1].len(), heading(&c[2])));
        } else if rx!(r"^(?:[*_\-•·~=#⁂❦]\s*){1,9}$|^\\newpage$").is_match(l).unwrap_or(false) {
            out.push(Bit::Rest);
        } else if let Some(c) = lone.then(|| rx!(CHAPTER).captures(l).ok().flatten()).flatten().filter(|c| !c.get(4).is_some_and(|x| x.as_str().starts_with(char::is_lowercase))) {
            let mut t = heading(l.trim_end_matches(['.', ':', '-', '—', ' ']));
            // (its name stands on the line below)
            let below = (i + 1..lines.len()).find(|j| !lines[*j].is_empty());
            if let Some(j) = below.filter(|j| c.get(4).is_none_or(|x| x.as_str().is_empty()) && empty(Some(j + 1))) {
                let n = lines[j];
                if n.chars().count() < 70 && !n.ends_with(['.', '!', '?', ',', ';', ':', '”', '"', '…']) && !rx!(CHAPTER).is_match(n).unwrap_or(false) && n.starts_with(|c: char| c.is_uppercase() || c.is_numeric()) {
                    t += &format!(": {}", heading(n));
                    i = j;
                }
            }
            out.push(Bit::Head(if c.get(1).is_some() { 1 } else { 2 }, t));
        } else if lone && rx!(LONE).is_match(l).unwrap_or(false) || lone && rx!(CONTENTS).is_match(l).unwrap_or(false) {
            out.push(Bit::Head(2, heading(l)));
        } else {
            match out.last_mut() {
                Some(Bit::Text(t)) => { t.push('\n'); t.push_str(lines[i]) }
                _ if l.is_empty() => {}
                _ => out.push(Bit::Text(l.into())),
            }
        }
        i += 1;
    }
    out
}

/// One chapter: its title, its text with the rests in it.
#[derive(Default)]
struct Chapter {
    title: String,
    bits: Vec<Bit>,
}

impl Chapter {
    fn silent(&self) -> bool {
        !self.bits.iter().any(|b| matches!(b, Bit::Text(t) if t.chars().any(char::is_alphanumeric)))
    }
}

fn chapters(text: &str) -> Vec<Chapter> {
    let bits = bits(text);
    let count = |l: usize| bits.iter().filter(|b| matches!(b, Bit::Head(n, _) if *n == l)).count();
    let level = (1..=6).find(|l| count(*l) > 1).or_else(|| (1..=6).find(|l| count(*l) > 0)).unwrap_or(1);
    let mut out = vec![Chapter::default()];
    for b in bits {
        match b {
            Bit::Head(n, t) if n <= level => out.push(Chapter { title: t, bits: vec![] }),
            b => out.last_mut().unwrap().bits.push(b),
        }
    }
    let bare = |a: &str| a.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let begins = |whole: &str, with: &str| bare(whole).strip_prefix(&bare(with)).is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_digit()));
    // a list of what is in it is for the eye: its own page, or titles alone that come again
    let titles: Vec<(String, bool)> = out.iter().map(|c| (c.title.clone(), c.silent())).collect();
    let mut i = 0;
    out.retain(|c| {
        i += 1;
        if c.title.is_empty() { return !c.silent() }
        let again = titles[i..].iter().any(|t| begins(&t.0, &c.title));
        !(c.silent() && again || rx!(CONTENTS).is_match(&c.title).unwrap_or(false))
    });
    // a title with nothing under it goes before the next one
    let mut k = 0;
    while k + 1 < out.len() {
        if out[k].silent() {
            let t = out.remove(k).title;
            let end = if t.ends_with(['.', '!', '?', ':']) { "" } else { "." };
            out[k].title = format!("{t}{end} {}", out[k].title);
        } else {
            k += 1;
        }
    }
    out
}

/// The chapters of a text, by their titles.
pub fn titles(text: &str) -> Vec<String> {
    chapters(text).into_iter().map(|c| if c.title.is_empty() { "(the beginning)".into() } else { c.title }).collect()
}

const TURN: &str = r"^[*_]{0,3}(\p{L}[\p{L}\p{N} .'’-]{0,28}?)[*_]{0,3}\s*(?:\([^)\n]{0,40}\)\s*)?[:：][*_]{0,3}\s+(?=\S)";

/// Who speaks in a text that is written as a talk ("Anna: …", line for line). Empty: it isn't one.
pub fn speakers(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let mut who: Vec<(String, usize)> = Vec::new();
    for name in lines.iter().filter_map(|l| rx!(TURN).captures(l).ok().flatten()?.get(1).map(|m| m.as_str())) {
        match who.iter_mut().find(|w| w.0.eq_ignore_ascii_case(name)) { Some(w) => w.1 += 1, None => who.push((name.to_string(), 1)) }
    }
    let turns: usize = who.iter().map(|w| w.1).sum();
    let talk = (2..=8).contains(&who.len()) && turns >= 4 && turns * 10 >= lines.len() * 6 && who.iter().filter(|w| w.1 > 1).count() >= 2;
    if talk { who.into_iter().map(|w| w.0).collect() } else { vec![] }
}

/// The parts of a recording of `text`. `cast`: whose voice reads the lines that begin with a name; `only`: these chapters, from 1.
pub fn parts(text: &str, cast: &[(String, String)], only: Option<(usize, usize)>) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let all = chapters(text);
    let (from, to) = only.unwrap_or((1, usize::MAX));
    let several = all.len() > 1;
    for c in all.into_iter().skip(from.max(1) - 1).take(to.saturating_sub(from.max(1) - 1)) {
        let mut gap = if out.is_empty() { 0.0 } else { 1.8 };
        let mut mark = several.then(|| if c.title.is_empty() { "Beginning".to_string() } else { c.title.clone() });
        let mut push = |voice: &str, text: String, gap: f64, mark: &mut Option<String>| {
            if text.chars().any(char::is_alphanumeric) {
                out.push(Part { voice: voice.into(), text, title: mark.take(), gap, at: None });
                return true;
            }
            false
        };
        if !c.title.is_empty() && push("", format!("# {}", c.title), gap, &mut mark) {
            gap = 0.8;
        }
        let mut voice = String::new();
        for b in c.bits {
            match b {
                Bit::Head(_, t) => if push("", format!("# {t}"), gap.max(1.1), &mut mark) { gap = 0.6 },
                Bit::Rest => gap = gap.max(1.4),
                Bit::Text(t) => {
                    let mut held = String::new();
                    for l in t.lines() {
                        let turn = rx!(TURN).captures(l).ok().flatten().and_then(|m| cast.iter().find(|x| x.0.eq_ignore_ascii_case(m[1].trim())).map(|x| (x.1.clone(), m[0].len())));
                        if let Some((v, n)) = turn {
                            if push(&voice, std::mem::take(&mut held), gap, &mut mark) { gap = 0.35 }
                            voice = v;
                            // (how it is said is for an actor: "(laughs)")
                            held = sub(rx!(r"^\s*[(\[][^)\]\n]{1,40}[)\]]\s*"), &l[n..], "");
                        } else {
                            held.push('\n');
                            held.push_str(l);
                        }
                    }
                    if push(&voice, held, gap, &mut mark) { gap = 0.8 }
                }
            }
        }
    }
    out
}

/// `01:02:03,450` in seconds.
fn stamp(s: &str) -> Option<f64> {
    let s = s.split_whitespace().next()?.replace(',', ".");
    s.split(':').try_fold(0.0, |a, x| x.parse::<f64>().ok().map(|x| a * 60.0 + x))
}

/// The lines of a subtitle file (.srt, .vtt), each at its time. What is no speech is left out; a sentence over several of them is said in one go.
pub fn cues(text: &str) -> Vec<Part> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n").replace('\u{feff}', "");
    let lines: Vec<&str> = text.lines().collect();
    let mut got: Vec<(f64, f64, String)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let Some((a, b)) = l.split_once("-->").and_then(|(a, b)| Some((stamp(a)?, stamp(b)?))) else { continue };
        let words = lines[i + 1..].iter().take_while(|l| !l.trim().is_empty() && !l.contains("-->")).map(|l| l.trim()).collect::<Vec<_>>().join("\n");
        let t = sub(rx!(r"<[^>\n]*>|\{\\[^}\n]*\}"), &words, "");
        let t = sub_with(rx!(r"[\[(（][^\])）]*[\])）]|♪[^♪]*♪?|♫[^♫]*♫?"), &t, |_| String::new());
        let t = sub(rx!(r"(?m)^\s*(?:[-–—]\s*)?(?:[A-Z][A-Z .'-]{1,24}:\s+)?"), &t, "").split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.chars().any(char::is_alphanumeric) { continue }
        match got.last_mut() {
            Some(p) if !p.2.ends_with(['.', '!', '?', '…', '"', '”', ':', '。', '！', '？']) && a - p.1 < 0.4 && b - p.0 < 14.0 => { p.1 = b; p.2 += " "; p.2 += &t }
            _ => got.push((a, b, t)),
        }
    }
    let next: Vec<f64> = (0..got.len()).map(|i| got.get(i + 1).map_or(got[i].1 + 3.0, |n| n.0)).collect();
    got.into_iter().zip(next).map(|((a, _, t), n)| Part { text: t, at: Some((a, n)), ..Part::default() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(p: &[Part]) -> Vec<String> {
        p.iter().map(|p| format!("{}{}{}|{}", p.title.as_ref().map(|t| format!("[{t}]")).unwrap_or_default(), if p.voice.is_empty() { String::new() } else { format!("<{}>", p.voice) }, p.gap, p.text.trim().replace('\n', "/"))).collect()
    }

    #[test]
    fn a_book_has_its_chapters() {
        let t = "# The Lighthouse\n\nby Somebody\n\n## Contents\n\n- One\n- Two\n\n## Chapter I\n\nIt was dark.\n\n* * *\n\nLater it wasn't.\n\n### A note\n\nShort.\n\n## Chapter II: THE DOOR\n\nIt opened.\n```\ncode\n```\n";
        assert_eq!(show(&parts(t, &[], None)), ["[The Lighthouse]0|# The Lighthouse", "0.8|by Somebody", "[Chapter 1]1.8|# Chapter 1", "0.8|It was dark.", "1.4|Later it wasn't.", "1.1|# A note", "0.6|Short.",
            "[Chapter 2: THE DOOR]1.8|# Chapter 2: THE DOOR", "0.8|It opened."]);
        assert_eq!(titles(t), ["The Lighthouse", "Chapter 1", "Chapter 2: THE DOOR"]);
        assert_eq!(show(&parts(t, &[], Some((3, 9)))), ["[Chapter 2: THE DOOR]0|# Chapter 2: THE DOOR", "0.8|It opened."]);
        assert_eq!(show(&parts("Just this.\nAnd that.", &[], None)), ["0|Just this./And that."]);
    }

    #[test]
    fn a_plain_text_too() {
        let t = "THE BOOK\n\nCONTENTS\n\nCHAPTER I\n\nCHAPTER II\n\nCHAPTER I\n\nTHE OLD MAN OF THE SEA\n\nHe was an old man\nwho fished alone.\n\nChapter one of his life was over, he said.\n\nCHAPTER II\n\nHe slept.\n\nEPILOGUE\n\nThe end.\n";
        assert_eq!(titles(t), ["(the beginning)", "Chapter 1: The Old Man of the Sea", "Chapter 2", "Epilogue"]);
        assert_eq!((heading("CHAPTER XIV. DOWN THE RABBIT-HOLE"), heading("DNA AND RNA IN USE"), heading("I"), heading("I am here"), heading("Part iv")), ("Chapter 14. Down the Rabbit-Hole".into(), "DNA and RNA in Use".into(), "1".into(), "I am here".into(), "Part iv".into()));
    }

    #[test]
    fn a_talk_has_its_voices() {
        let t = "# Coffee\n\n**Anna:** Do you drink it?\nBen: (laughs) Every day.\nAnd at night.\n\nAnna: Why?\nBen: Because: it's good.\n";
        assert_eq!(speakers(t), ["Anna", "Ben"]);
        let cast = [("anna".to_string(), "af_heart".to_string()), ("Ben".into(), "am_puck".into())];
        assert_eq!(show(&parts(t, &cast, None)), ["0|# Coffee", "<af_heart>0.8|Do you drink it?", "<am_puck>0.35|Every day./And at night.", "<af_heart>0.35|Why?", "<am_puck>0.35|Because: it's good."]);
        assert!(speakers("Note: this is it.\nIt goes on here.\nAnd on.\nWarning: mind the gap.\n").is_empty());
    }

    #[test]
    fn subtitles_keep_their_times() {
        let t = "\u{feff}1\r\n00:00:01,000 --> 00:00:02,500\r\n<i>We went to</i>\r\nthe shop\r\n\r\n2\r\n00:00:02,600 --> 00:00:04,000\r\nyesterday.\r\n\r\n3\r\n00:00:05,000 --> 00:00:06,000\r\n[door slams]\r\n\r\n4\r\n00:01:07,000 --> 00:01:08,000\r\n- Who's there?\r\n- ANNA: Me.\r\n";
        let p = cues(t);
        assert_eq!(p.iter().map(|p| (p.at.unwrap(), p.text.as_str())).collect::<Vec<_>>(), [((1.0, 67.0), "We went to the shop yesterday."), ((67.0, 71.0), "Who's there? Me.")]);
        assert_eq!(cues("WEBVTT\n\n00:01.500 --> 00:02.000 align:start\nHi.\n")[0].at, Some((1.5, 5.0)));
        assert!(cues("nothing").is_empty());
    }
}
