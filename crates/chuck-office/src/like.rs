//! The same document with other words: a translation, a text said better. The
//! new text is given line for line the way the old one reads; each paragraph,
//! item and cell takes its new words and keeps its look.

use crate::edit::{differs, paras, set, Steps};
use crate::md::{inline, plain, Span};
use crate::xml::{attr, bits, esc, Bit};
use crate::zip::Entry;
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

/// Which files can be filled anew.
pub fn can(ext: &str) -> bool {
    matches!(ext, "docx" | "docm" | "dotx" | "pptx" | "pptm" | "ppsx" | "odt" | "odp")
}

/// One line of a text, or one cell of a table's row.
#[derive(Clone, Debug)]
struct Unit {
    /// heading, item, row, note, edge of the page, paragraph
    kind: &'static str,
    /// As it is written, and without what only marks its kind (`# `, `- `, `3. `).
    raw: String,
    cut: String,
}

fn units(text: &str, slides: bool) -> Vec<Unit> {
    static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(#{1,6}) +|([-*•]|\d{1,3}[.)]) +|(\[(?:header|footer)\]) *|(\[\^\d+\]:) *)").expect("a fixed pattern"));
    static SLIDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,2} Slide\b.*$").expect("a fixed pattern"));
    let mut out = Vec::new();
    let all: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // (a line between | and | is a table's only when there is a table: its second line is the rule)
    let mut table = false;
    for (i, l) in all.iter().copied().enumerate() {
        table = crate::rows::is(l) && (table || all.get(i + 1).is_some_and(|n| crate::rows::is(n) && crate::rows::cells(n).is_empty()));
        if l.is_empty() || l == "---" || l.starts_with("(comment: ") || slides && SLIDE.is_match(l) {
            continue;
        }
        if table {
            for c in crate::rows::cells(l) {
                out.extend(c.split("<br>").map(str::trim).filter(|p| !p.is_empty()).map(|p| Unit { kind: "row", raw: p.into(), cut: p.into() }));
            }
            continue;
        }
        let own = if slides { l.strip_prefix("Notes: ").unwrap_or(l) } else { l };
        let (kind, cut) = match MARK.captures(own) {
            Some(c) => (if c.get(1).is_some() { "heading" } else if c.get(2).is_some() { "item" } else if c.get(3).is_some() { "header or footer" } else { "footnote" }, own[c[0].len()..].trim()),
            None => ("paragraph", own),
        };
        out.push(Unit { kind, raw: l.into(), cut: cut.into() });
    }
    out
}

fn key(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Marks that stand for something that isn't text: a picture, a note's number.
static THING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\^\d+\]|\[picture(?::[^\]]*)?\]").expect("a fixed pattern"));

/// Does this unit say what this line of the document says? With its mark or
/// without; the marks for bold and the like aside.
fn says(u: &Unit, line: &str) -> Option<bool> {
    let line = key(line);
    let is = |s: &str| { let s = THING.replace_all(s, ""); key(&s) == line || key(&plain(&inline(&s))) == line };
    if is(&u.cut) { Some(true) } else if is(&u.raw) { Some(false) } else { None }
}

struct Slot {
    file: usize,
    para: usize,
    lines: Vec<String>,
    old: Vec<String>,
    new: Vec<String>,
}

/// The document `like`, saying `text`. -> its bytes, and what became of it.
pub fn fill(like: &Path, text: &str) -> Result<(Vec<u8>, String), String> {
    let ext = crate::ext(like);
    let b = std::fs::read(like).map_err(|e| format!("couldn't open {}: {e}", like.display()))?;
    let was = crate::read::text(&b, &ext)?;
    let slides = ext.starts_with('p') || ext == "odp";
    let (old, new) = (units(&was, slides), units(text, slides));
    if old.is_empty() {
        return Err(format!("{} has no text to replace", like.display()));
    }
    if old.len() != new.len() {
        let apart = (0..old.len().min(new.len())).find(|i| (old[*i].kind == "row") != (new[*i].kind == "row") || (old[*i].kind == "heading") != (new[*i].kind == "heading"));
        let what = |u: Option<&Unit>| u.map_or("nothing more".to_string(), |u| format!("“{}” ({})", crate::cut(&u.raw, 60), u.kind));
        let i = apart.unwrap_or(old.len().min(new.len()));
        return Err(format!("the old text has {} lines and cells, the new one {}: they have to go together one by one, as ```read``` shows them. At the latest they part here: {} there, {} in yours",
            old.len(), new.len(), what(old.get(i)), what(new.get(i))));
    }
    let mut files = crate::zip::unpack(&b)?;
    let order = order(&files, &ext);
    let mut slots: Vec<Slot> = Vec::new();
    for fi in order {
        let x = String::from_utf8_lossy(&files[fi].data).into_owned();
        for (pi, p) in paras(&x, &ext).iter().enumerate() {
            let lines: Vec<String> = p.text.lines().map(key).filter(|l| !l.is_empty()).collect();
            if !lines.is_empty() {
                slots.push(Slot { file: fi, para: pi, lines, old: vec![], new: vec![] });
            }
        }
    }
    let (mut lost, mut same, mut done) = (Vec::new(), Vec::new(), 0);
    let (mut i, mut at) = (0, 0);
    while i < old.len() {
        let fits = |s: &Slot| s.old.is_empty() && i + s.lines.len() <= old.len() && s.lines.iter().zip(&old[i..]).all(|(l, u)| says(u, l).is_some());
        let Some(k) = (at..slots.len()).find(|k| fits(&slots[*k])).or_else(|| (0..at).find(|k| fits(&slots[*k]))) else {
            lost.push(old[i].raw.clone());
            i += 1;
            continue;
        };
        let n = slots[k].lines.len();
        for j in i..i + n {
            let cut = says(&old[j], &slots[k].lines[j - i]) == Some(true);
            let (a, b) = if cut { (&old[j].cut, &new[j].cut) } else { (&old[j].raw, &new[j].raw) };
            slots[k].old.push(a.clone());
            slots[k].new.push(b.clone());
            if a != b { done += 1 } else if a.chars().filter(|c| c.is_alphabetic()).count() > 3 { same.push(a.clone()) }
        }
        i += n;
        at = k + 1;
    }
    // (the header of the first page says the same as the others')
    for k in 0..slots.len() {
        if slots[k].old.is_empty() {
            if let Some(t) = slots.iter().find(|t| !t.old.is_empty() && t.lines == slots[k].lines && edge(&files[t.file].name)).filter(|_| edge(&files[slots[k].file].name)) {
                (slots[k].old, slots[k].new) = (t.old.clone(), t.new.clone());
            }
        }
    }
    let mut by: HashMap<usize, Vec<&Slot>> = HashMap::new();
    slots.iter().filter(|s| !s.old.is_empty() && s.old != s.new).for_each(|s| by.entry(s.file).or_default().push(s));
    for (fi, s) in by {
        let x = String::from_utf8_lossy(&files[fi].data).into_owned();
        files[fi].data = say(&x, &s, &ext).into_bytes();
    }
    let speaks = tongue(&plain_text(&new)).filter(|t| Some(*t) != tongue(&plain_text(&old)));
    if let Some(t) = speaks {
        files.iter_mut().filter(|f| f.name.ends_with(".xml")).for_each(|f| spoken(f, t));
    }
    let mut said = vec![format!("the layout of {}, with {done} of its {} lines and cells changed", like.file_name().unwrap_or_default().to_string_lossy(), old.len())];
    let some = |v: &[String]| v.iter().take(12).map(|s| format!("“{}”", crate::cut(s, 50))).collect::<Vec<_>>().join(", ") + if v.len() > 12 { ", …" } else { "" };
    if !same.is_empty() && done > 0 {
        said.push(format!("as before (right for names, else forgotten?): {}", some(&same)));
    }
    if !lost.is_empty() {
        said.push(format!("NOT changed, as they stand in a place that can't be reached this way: {}", some(&lost)));
    }
    if let Some(t) = speaks {
        said.push(format!("its language for the spelling check is {t} now"));
    }
    Ok((crate::zip::pack(&files), said.join("\n")))
}

fn edge(name: &str) -> bool {
    name.starts_with("word/header") || name.starts_with("word/footer")
}

fn plain_text(u: &[Unit]) -> String {
    u.iter().map(|u| plain(&inline(&u.cut))).collect::<Vec<_>>().join("\n")
}

/// The files that hold words, in the order they are read in.
fn order(files: &[Entry], ext: &str) -> Vec<usize> {
    let find = |n: &str| files.iter().position(|f| f.name == n);
    if ext.starts_with("od") {
        return ["content.xml", "styles.xml"].iter().filter_map(|n| find(n)).collect();
    }
    if ext.starts_with('p') {
        let map: HashMap<String, Vec<u8>> = files.iter().filter(|f| f.name.ends_with(".xml") || f.name.ends_with(".rels")).map(|f| (f.name.clone(), f.data.clone())).collect();
        return crate::read::slides(&map).into_iter().flat_map(|(s, n)| [find(&s), n.and_then(|n| find(&n))]).flatten().collect();
    }
    let mut v: Vec<usize> = (0..files.len()).filter(|i| { let n = &files[*i].name; n.ends_with(".xml") && (n == "word/document.xml" || n == "word/footnotes.xml" || edge(n)) }).collect();
    v.sort_by_key(|i| { let n = files[*i].name.as_str(); (if n.contains("document") { 0 } else if n.contains("footnotes") { 1 } else if n.contains("header") { 2 } else { 3 }, n) });
    v
}

/// The paragraphs of one file with their new words.
fn say(x: &str, slots: &[&Slot], ext: &str) -> String {
    let ps = paras(x, ext);
    let (mut steps, mut anew): (HashMap<usize, Steps>, Vec<(usize, usize, String)>) = Default::default();
    for s in slots {
        let p = &ps[s.para];
        // line by line: what is blank between them stays
        let (mut at, mut all) = (0, Steps::new());
        for (l, (old, new)) in p.text.split('\n').filter(|l| !l.trim().is_empty()).zip(s.old.iter().zip(&s.new)) {
            let i = at + p.text[at..].find(l).unwrap_or(0);
            at = i + l.len();
            if let Some(st) = columns(l, old, new) {
                all.extend(st.into_iter().map(|(a, b, n)| (a + i, b + i, n)));
                continue;
            }
            let st = match by_look(l, old, new) {
                Some(st) => st,
                None if s.new.len() == 1 && ext.starts_with("do") => match rebuilt(&x[p.from..p.to], new) {
                    Some(n) => {
                        anew.push((p.from, p.to, n));
                        continue;
                    }
                    None => whole(l, new),
                },
                None => whole(l, new),
            };
            all.extend(st.into_iter().map(|(a, b, n)| (a + i, b + i, n)));
        }
        if !all.is_empty() {
            steps.insert(s.para, all);
        }
    }
    // (from the last to the first, so that places stay true; a paragraph made anew isn't among the others)
    let mut out = set(x, &steps, ext, &mut anew);
    anew.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (from, to, n) in anew {
        out.replace_range(from..to, &n);
    }
    out
}

/// What stands side by side with tabs between: each column its own words, the
/// tabs left (three blanks in the new text are one, too).
fn columns(l: &str, old: &str, new: &str) -> Option<Steps> {
    static GAP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\t+| {3,}").expect("a fixed pattern"));
    if !l.trim().contains('\t') {
        return None;
    }
    let cut = |s: &'static LazyLock<Regex>, t: &str| s.split(t).map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect::<Vec<_>>();
    let is: Vec<&str> = l.split('\t').filter(|p| !p.trim().is_empty()).collect();
    let (o, n) = (cut(&GAP, old), cut(&GAP, new));
    if is.len() != o.len() || o.len() != n.len() {
        return None;
    }
    let (mut at, mut out) = (0, Steps::new());
    for (c, (o, n)) in is.into_iter().zip(o.iter().zip(&n)) {
        let i = at + l[at..].find(c)?;
        at = i + c.len();
        out.extend(by_look(c, o, n).unwrap_or_else(|| whole(c, n)).into_iter().map(|(a, b, w)| (a + i, b + i, w)));
    }
    Some(out)
}

/// A paragraph's words all at once, what is around them left.
fn whole(text: &str, new: &str) -> Steps {
    let (a, b) = (text.len() - text.trim_start().len(), text.trim_end().len());
    let new = THING.replace_all(new, "");
    differs(&text[a..b], plain(&inline(&new)).trim()).into_iter().map(|(s, e, n)| (s + a, e + a, n)).collect()
}

type Look = (bool, bool, bool, bool);

fn look(s: &Span) -> Look {
    (s.bold, s.italic, s.under, s.link.is_some())
}

/// Each part against its own when both have the same parts: bold words
/// against bold ones, what stands before a footnote against that.
fn by_look(text: &str, old: &str, new: &str) -> Option<Steps> {
    let parts = |s: &str| -> Vec<Vec<Span>> { THING.split(s).map(inline).collect() };
    let (a, b) = (parts(old), parts(new));
    let shape = |v: &[Vec<Span>]| v.iter().map(|s| s.iter().filter(|s| !s.text.trim().is_empty()).map(look).collect::<Vec<Look>>()).collect::<Vec<_>>();
    if shape(&a) != shape(&b) {
        // (nothing set apart in either: one plain text for another)
        let flat = |v: &[Vec<Span>]| v.iter().flatten().all(|s| look(s) == look(&Span::default()));
        return (flat(&a) && flat(&b)).then(|| whole(text, new));
    }
    let (mut at, mut out) = (0, Steps::new());
    let real = |v: Vec<Vec<Span>>| v.into_iter().flatten().filter(|s| !s.text.trim().is_empty()).collect::<Vec<_>>();
    for (x, y) in real(a).iter().zip(&real(b)) {
        // (what is blank around a part stays where it is in the document)
        let (o, n) = (x.text.trim(), y.text.trim());
        let i = at + text[at..].find(o)?;
        out.extend(differs(o, n).into_iter().map(|(s, e, w)| (i + s, i + e, w)));
        at = i + o.len();
        let gap = |s: &str| s.ends_with(char::is_whitespace);
        // … unless there is one now and there was none
        if gap(&y.text) != gap(&x.text) && at < text.len() {
            let after = text[at..].len() - text[at..].trim_start_matches(' ').len();
            out.push(if gap(&y.text) { (at, at, " ".into()) } else { (at, at + after, String::new()) });
        }
        if y.text.starts_with(char::is_whitespace) != x.text.starts_with(char::is_whitespace) && i > 0 {
            let before = text[..i].len() - text[..i].trim_end_matches(' ').len();
            let k = out.iter().position(|s| s.0 >= i).unwrap_or(out.len());
            out.insert(k, if y.text.starts_with(char::is_whitespace) { (i, i, " ".into()) } else { (i - before, i, String::new()) });
        }
    }
    Some(out)
}

/// A Word paragraph whose bold words stand elsewhere now: its runs written
/// anew, each looking like the one of its kind that was there. Not when it
/// holds more than words.
fn rebuilt(p: &str, new: &str) -> Option<String> {
    if ["<w:hyperlink", "<w:fld", "<w:instrText", "<w:drawing", "<w:pict", "<w:object", "Reference", "<w:comment", "<w:ins ", "<w:del ", "<w:sdt", "<w:bookmark", "<w:sym"].iter().any(|t| p.contains(t)) {
        return None;
    }
    let mut runs: Vec<(usize, usize, String, usize)> = Vec::new();
    let (mut from, mut pr, mut n) = (None, None, 0);
    let mut it = bits(p);
    let mut look_of = String::new();
    while let Some(b) = it.next() {
        match b {
            Bit::Open { name: "w:r", empty: false, .. } => (from, look_of, n) = (Some(it.at), String::new(), 0),
            Bit::Open { name: "w:rPr", empty: false, .. } if from.is_some() => pr = Some(it.at),
            Bit::Close("w:rPr") => if let Some(a) = pr.take() { look_of = p[a..it.end].to_string() },
            Bit::Text(t) => n += t.trim().len(),
            Bit::Close("w:r") => if let Some(a) = from.take() { runs.push((a, it.end, std::mem::take(&mut look_of), n)) },
            _ => {}
        }
    }
    let has = |pr: &str, tag: &str| bits(pr).any(|b| matches!(b, Bit::Open { name, attrs, .. } if name == tag && !matches!(attr(attrs, "w:val").as_deref(), Some("0" | "false" | "none"))));
    let of = |pr: &str| (has(pr, "w:b"), has(pr, "w:i"), has(pr, "w:u"));
    let usual = runs.iter().filter(|r| of(&r.2) == (false, false, false)).max_by_key(|r| r.3).map(|r| r.2.clone()).unwrap_or_default();
    let mut out = String::new();
    for s in inline(new) {
        let want = (s.bold, s.italic, s.under);
        let pr = runs.iter().find(|r| of(&r.2) == want && r.3 > 0).map(|r| r.2.clone()).unwrap_or_else(|| {
            let own = format!("{}{}", if s.bold { "<w:b/>" } else { "" }, if s.italic { "<w:i/>" } else { "" });
            let line = if s.under { "<w:u w:val=\"single\"/>" } else { "" };
            if usual.is_empty() { return format!("<w:rPr>{own}{line}</w:rPr>") }
            // (fonts come before bold, and bold before the rest)
            let at = usual.find("<w:rFonts").and_then(|i| usual[i..].find('>').map(|j| i + j + 1)).unwrap_or("<w:rPr>".len());
            format!("{}{own}{}{line}</w:rPr>", &usual[..at], &usual[at..usual.len() - "</w:rPr>".len()])
        });
        let t = esc(&s.text).replace('\n', "</w:t><w:br/><w:t xml:space=\"preserve\">").replace('\t', "</w:t><w:tab/><w:t xml:space=\"preserve\">");
        out += &format!("<w:r>{pr}<w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    }
    let (a, b) = (runs.first()?.0, runs.last()?.1);
    Some(format!("{}{out}{}", &p[..a], &p[b..]))
}

/// The language a text is in, by its small words or its letters.
pub fn tongue(t: &str) -> Option<&'static str> {
    const WORDS: &[(&str, &[&str])] = &[
        ("en", &["the", "and", "of", "to", "is", "in", "for", "with", "that", "be", "are", "on", "or", "by", "this", "from", "an", "at", "as", "not"]),
        ("de", &["der", "die", "das", "und", "ist", "von", "zu", "mit", "den", "nicht", "ein", "eine", "für", "auf", "im", "des", "dem", "wird", "sind", "oder"]),
        ("fr", &["le", "la", "les", "et", "des", "est", "une", "du", "pour", "dans", "que", "qui", "au", "avec", "sur", "par", "ne", "pas", "ce", "sont"]),
        ("es", &["el", "los", "las", "y", "del", "es", "una", "para", "que", "con", "por", "en", "se", "su", "al", "lo", "como", "más", "un", "está"]),
        ("it", &["il", "di", "che", "è", "della", "per", "una", "del", "sono", "con", "non", "gli", "nel", "alla", "dei", "le", "e", "un", "si", "da"]),
        ("pt", &["o", "os", "as", "e", "do", "da", "dos", "é", "uma", "para", "com", "não", "em", "no", "na", "que", "por", "ao", "um", "são"]),
        ("nl", &["de", "het", "een", "en", "van", "is", "op", "te", "dat", "voor", "met", "niet", "zijn", "aan", "door", "wordt", "bij", "ook", "naar", "of"]),
        ("pl", &["i", "w", "na", "się", "nie", "jest", "do", "że", "z", "oraz", "dla", "od", "przez", "są", "lub", "to", "po", "który", "o", "ze"]),
        ("hr", &["i", "je", "u", "na", "se", "da", "za", "su", "od", "ne", "ili", "koji", "s", "iz", "te", "kao", "po", "nije", "će", "o"]),
        ("cs", &["a", "je", "v", "na", "se", "že", "z", "s", "do", "pro", "není", "nebo", "který", "jsou", "o", "od", "k", "za", "po", "bude"]),
        ("sv", &["och", "att", "det", "som", "en", "är", "på", "för", "av", "med", "den", "inte", "ett", "till", "om", "har", "eller", "från", "ska", "i"]),
        ("tr", &["ve", "bir", "bu", "için", "ile", "olarak", "da", "de", "olan", "veya", "daha", "en", "çok", "gibi", "kadar", "sonra", "her", "ne", "ki", "ise"]),
    ];
    let letters = t.chars().filter(|c| c.is_alphabetic()).count();
    if letters < 60 {
        return None;
    }
    let of = |f: fn(char) -> bool| t.chars().filter(|c| f(*c)).count() * 3 > letters;
    for (code, f) in [("ja", (|c| matches!(c, '\u{3040}'..='\u{30ff}')) as fn(char) -> bool), ("ko", |c| matches!(c, '\u{ac00}'..='\u{d7a3}')), ("zh", |c| matches!(c, '\u{4e00}'..='\u{9fff}')),
        ("ar", |c| matches!(c, '\u{600}'..='\u{6ff}')), ("he", |c| matches!(c, '\u{590}'..='\u{5ff}')), ("el", |c| matches!(c, '\u{370}'..='\u{3ff}'))] {
        if of(f) {
            return Some(code);
        }
    }
    if of(|c| matches!(c, '\u{400}'..='\u{4ff}')) {
        return Some(if t.contains(['ї', 'є', 'ґ', 'Ї', 'Є']) { "uk" } else if t.contains(['ы', 'э']) { "ru" } else { return None });
    }
    let low = t.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).collect();
    let mut n: Vec<(usize, &str)> = WORDS.iter().map(|(c, l)| (words.iter().filter(|w| l.contains(w)).count(), *c)).collect();
    n.sort_by_key(|n| std::cmp::Reverse(n.0));
    (n[0].0 >= 5 && n[0].0 * 2 > n[1].0 * 3 && n[0].0 * 12 > words.len()).then_some(n[0].1)
}

/// The language set in the file, for the spelling check: the one it is in now.
fn spoken(f: &mut Entry, to: &str) {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(<w:(?:lang|themeFontLang)\b[^>]*?\bw:val=")[a-zA-Z-]+(")"#).expect("a fixed pattern"));
    static SLIDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(<a:(?:rPr|endParaRPr|defRPr)\b[^>]*?\blang=")[a-zA-Z-]+(")"#).expect("a fixed pattern"));
    static ODF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"fo:language="[a-z]{2,3}" fo:country="[A-Z]{2}""#).expect("a fixed pattern"));
    let land = match to { "en" => "GB", "cs" => "CZ", "sv" => "SE", "ja" => "JP", "ko" => "KR", "zh" => "CN", "ar" => "SA", "he" => "IL", "el" => "GR", "uk" => "UA", _ => "" };
    let land = if land.is_empty() { to.to_uppercase() } else { land.to_string() };
    let x = String::from_utf8_lossy(&f.data);
    let full = format!("${{1}}{to}-{land}${{2}}");
    let y = if f.name.starts_with("word/") { WORD.replace_all(&x, full.as_str()) } else if f.name.starts_with("ppt/") { SLIDE.replace_all(&x, full.as_str()) }
        else { ODF.replace_all(&x, format!("fo:language=\"{to}\" fo:country=\"{land}\"").as_str()) };
    if y != x {
        f.data = y.into_owned().into_bytes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("chuck-like-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    #[test]
    fn a_translation_keeps_the_layout() {
        let f = at("a.docx");
        crate::write(&f, "---\nfooter: Vertrag 7\n---\n# Mietvertrag\n\nDie Fläche beträgt **61,5 m²**. Eine Abweichung *begründet nichts*.\n\n- Küche\n- Bad\n\n| Posten | Betrag |\n|---|---|\n| Miete | 745,00 € |\n\nJa\n\n1. Februar ist der Beginn, und das ist mit der Frau und dem Mann von der Bank für die Wohnung so abgemacht und nicht anders zu lesen.\n\nJa\n").unwrap();
        let was = crate::read::read(&f).unwrap();
        assert!(was.contains("- Küche\n- Bad"), "{was}");
        let en = was.replace("Mietvertrag", "Rental contract").replace("Die Fläche beträgt **61,5 m²**. Eine Abweichung *begründet nichts*.", "**61.5 m²** is its size. A difference *has no effect*.")
            .replace("Küche", "Kitchen").replace("Bad", "Bathroom").replace("| Posten | Betrag |", "| Item | Amount |").replace("| Miete | 745,00 € |", "| Rent | €745.00 |").replacen("Ja", "Yes", 1).replace("\nJa", "\nYes indeed")
            .replace("Februar ist der Beginn, und das ist mit der Frau und dem Mann von der Bank für die Wohnung so abgemacht und nicht anders zu lesen.", "February is the start, and that is what is agreed with the woman and the man from the bank for the flat, not to be read in any other way.")
            .replace("Vertrag 7", "Contract 7");
        let (b, said) = fill(&f, &en).unwrap();
        let now = crate::read::text(&b, "docx").unwrap();
        assert_eq!(now.trim(), en.trim(), "{said}");
        assert!(said.contains("language for the spelling check is en"), "{said}");
        assert!(!said.contains("NOT changed"), "{said}");
    }

    #[test]
    fn lines_to_sign_on_stay_where_they_are() {
        let f = at("d.docx");
        crate::write(&f, "Köln, ____________<br><br>________<br>Vermieter\n").unwrap();
        let (b, _) = fill(&f, "Cologne, ____________\n________\nLandlord").unwrap();
        std::fs::write(&f, b).unwrap();
        let x = crate::zip::unpack(&std::fs::read(&f).unwrap()).unwrap().into_iter().find(|f| f.name == "word/document.xml").unwrap();
        assert_eq!(paras(&String::from_utf8_lossy(&x.data), "docx")[0].text, "Cologne, ____________\n\n________\nLandlord");
    }

    #[test]
    fn what_stands_side_by_side_stays_so() {
        let put = |l: &str, o: &str, n: &str| { let mut t = l.to_string(); for (a, b, w) in columns(l, o, n).unwrap().into_iter().rev() { t.replace_range(a..b, &w) } t };
        assert_eq!(put("\tVermieter\t\t\tMieterin ", "Vermieter\t\t\tMieterin", "Landlord\t\t\tTenant"), "\tLandlord\t\t\tTenant ");
        assert_eq!(put("Vermieter\t\tDie Mieterin", "Vermieter\t\tDie Mieterin", "Landlord      The tenant"), "Landlord\t\tThe tenant");
        assert!(columns("a\tb", "a\tb", "x").is_none() && columns("a b", "a b", "x y").is_none());
    }

    #[test]
    fn a_line_too_few_says_where() {
        let f = at("b.docx");
        crate::write(&f, "# A\n\nOne.\n\nTwo.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n").unwrap();
        let e = fill(&f, "# B\n\nEins.\n\n| x | y |\n|---|---|\n| 1 | 2 |\n").unwrap_err();
        assert!(e.contains("7 lines and cells, the new one 6") && e.contains("“Two.” (paragraph) there, “x” (row) in yours"), "{e}");
    }

    #[test]
    fn slides_say_something_else() {
        let f = at("c.pptx");
        crate::write(&f, "# Bericht\n\n## Ziele\n\n- Mehr Umsatz\n- **Weniger** Kosten\n\nNotes: Kurz halten\n").unwrap();
        let was = crate::read::read(&f).unwrap();
        let en = was.replace("Bericht", "Report").replace("Ziele", "Goals").replace("Mehr Umsatz", "More sales").replace("**Weniger** Kosten", "**Lower** costs").replace("Weniger Kosten", "Lower costs").replace("Kurz halten", "Keep it short");
        let (b, said) = fill(&f, &en).unwrap();
        assert_eq!(crate::read::text(&b, "pptx").unwrap().trim(), en.trim(), "{said}\n{was}");
    }

    #[test]
    fn the_language_of_a_text() {
        assert_eq!(tongue("Die Miete ist monatlich im Voraus auf das Konto des Vermieters zu zahlen, und die Kaution ist nicht für den Alltag."), Some("de"));
        assert_eq!(tongue("The rent is to be paid monthly in advance to the account of the landlord, and the deposit is not for everyday use."), Some("en"));
        assert_eq!(tongue("Weber & Sohn GmbH"), None);
        assert_eq!(tongue("Договор аренды заключается между арендодателем и арендатором, которые обязуются соблюдать условия. Это важный документ."), Some("ru"));
    }
}
