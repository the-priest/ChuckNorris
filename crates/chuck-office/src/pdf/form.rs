//! The fields of a PDF form: which there are, said so that it's clear what
//! belongs in them, and filling them so that every reader shows it.

use super::font::{self, Fonts};
use super::{cut, dict, get, image, name, number, set, Dict, Obj, Pdf};
use crate::see::Word;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Text,
    Check,
    Radio,
    Push,
    /// One of a list; true: anything else may be typed, too.
    Choice(bool),
    Sign,
}

pub struct Field {
    /// The things it is made of (one, unless whoever made it gave several the same name).
    pub nums: Vec<u32>,
    pub full: String,
    /// As much of the name as tells it from the others.
    pub short: String,
    pub kind: Kind,
    flags: i64,
    most: Option<usize>,
    /// What may be chosen: as it is kept, and as it is shown.
    pub options: Vec<(String, String)>,
    pub value: String,
    pub says: String,
    pub widgets: Vec<u32>,
    pub page: usize,
    looks: String,
    side: i64,
}

impl Field {
    /// It has to be filled in.
    pub fn needed(&self) -> bool {
        self.flags & 2 != 0
    }
}

fn text(o: &Obj) -> String {
    match o { Obj::Str(s) => super::from_text(s), Obj::Name(n) => super::from_text(&n.chars().map(|c| c as u32 as u8).collect::<Vec<_>>()), _ => String::new() }
}

/// x, y (the lower left corner), width, height.
pub fn rect(pdf: &Pdf, d: &Dict) -> Option<[f64; 4]> {
    let [a, b, c, e] = pdf.nums(d, "Rect")[..] else { return None };
    Some([a.min(c), b.min(e), (c - a).abs(), (e - b).abs()])
}

/// The states a button can be in, besides off.
fn states(pdf: &Pdf, w: u32) -> Vec<String> {
    let o = pdf.fetch(w);
    let Some(d) = o.dict() else { return vec![] };
    pdf.sub(&pdf.sub(d, "AP"), "N").into_iter().map(|(k, _)| k).filter(|k| k != "Off").collect()
}

/// Every field, with what the pages say about each (that is looked up where it's needed).
pub fn told(pdf: &Pdf, path: &Path) -> Vec<Field> {
    let l = all(pdf, &[]);
    let need = |f: &&Field| f.page > 0 && f.kind != Kind::Push && (f.says.is_empty() || f.kind == Kind::Radio);
    let pages = || l.iter().filter(need).map(|f| f.page);
    match (pages().min(), pages().max()) {
        (Some(a), Some(b)) => crate::see::pdf_words(path, a, b).map(|w| all(pdf, &w)).unwrap_or(l),
        _ => l,
    }
}

/// The fields; (`words`: those printed on the pages, as far as they are known)
pub fn all(pdf: &Pdf, words: &[Vec<Word>]) -> Vec<Field> {
    let (_, root) = pdf.root();
    let form = pdf.sub(&root, "AcroForm");
    let pages = pdf.pages();
    let mut on: HashMap<u32, usize> = HashMap::new();
    let mut spread = Vec::new();
    for (i, (_, p)) in pages.iter().enumerate() {
        for a in pdf.get(p, "Annots").arr().into_iter().flatten() {
            if let Obj::Ref(n) = a {
                on.entry(*n).or_insert(i + 1);
                spread.push(*n);
            }
        }
    }
    let mut out: Vec<Field> = Vec::new();
    let mut been = HashSet::new();
    let top: Vec<Obj> = pdf.get(&form, "Fields").arr().cloned().unwrap_or_default();
    let known: HashSet<u32> = top.iter().filter_map(|o| match o { Obj::Ref(n) => Some(*n), _ => None }).collect();
    // (fields that only their page knows of are met with, too)
    let lost = spread.into_iter().filter(|n| !known.contains(n)).map(Obj::Ref);
    let mut todo: Vec<(Obj, String, Dict)> = top.into_iter().chain(lost).map(|o| (o, String::new(), Dict::new())).collect();
    todo.reverse();
    while let Some((o, above, from)) = todo.pop() {
        let Obj::Ref(n) = o else { continue };
        if !been.insert(n) || out.len() > 5000 {
            continue;
        }
        let o = pdf.fetch(n);
        let Some(d) = o.dict() else { continue };
        let mut has = from;
        for k in ["FT", "Ff", "V", "DA", "Q", "MaxLen", "Opt", "TU"] {
            if let Some(v) = get(d, k) {
                set(&mut has, k, v.clone());
            }
        }
        let own = text(&pdf.get(d, "T"));
        let full = match (above.is_empty(), own.is_empty()) { (true, _) => own.clone(), (_, true) => above.clone(), _ => format!("{above}.{own}") };
        let kids: Vec<Obj> = pdf.get(d, "Kids").arr().cloned().unwrap_or_default();
        let named = kids.iter().any(|k| pdf.see(k).dict().is_some_and(|k| get(k, "T").is_some()));
        if named {
            todo.extend(kids.into_iter().rev().map(|k| (k, full.clone(), has.clone())));
            continue;
        }
        let widgets: Vec<u32> = if kids.is_empty() { vec![n] } else { kids.iter().filter_map(|k| match k { Obj::Ref(n) => Some(*n), _ => None }).collect() };
        been.extend(&widgets);
        let flags = pdf.get(&has, "Ff").int().unwrap_or(0);
        let kind = match pdf.get(&has, "FT").name() {
            Some("Tx") => Kind::Text,
            Some("Btn") if flags & 1 << 16 != 0 => Kind::Push,
            Some("Btn") if flags & 1 << 15 != 0 => Kind::Radio,
            Some("Btn") => Kind::Check,
            Some("Ch") => Kind::Choice(flags & 1 << 17 != 0 && flags & 1 << 18 != 0),
            Some("Sig") => Kind::Sign,
            _ => continue,
        };
        if full.is_empty() {
            continue;
        }
        let opt = pdf.get(&has, "Opt");
        let mut options: Vec<(String, String)> = opt.arr().into_iter().flatten().map(|o| match &*pdf.see(o) {
            Obj::Arr(p) if p.len() > 1 => (text(&pdf.see(&p[0])), text(&pdf.see(&p[1]))),
            o => (text(o), text(o)),
        }).collect();
        let v = pdf.get(&has, "V");
        let mut value = match &*v { Obj::Arr(a) => a.iter().map(|o| text(&pdf.see(o))).collect::<Vec<_>>().join("; "), Obj::Dict(_) => "signed".into(), v => text(v).replace("\r\n", "\n").replace('\r', "\n") };
        if matches!(kind, Kind::Check | Kind::Radio) {
            let names = std::mem::take(&mut options);
            for w in &widgets {
                for s in states(pdf, *w) {
                    if !options.iter().any(|o| o.0 == s) {
                        let shown = s.parse::<usize>().ok().and_then(|i| names.get(i)).map_or_else(|| s.clone(), |n| n.1.clone());
                        options.push((s, shown));
                    }
                }
            }
            let is = widgets.iter().find_map(|w| pdf.fetch(*w).dict().and_then(|d| pdf.get(d, "AS").name().map(String::from)).filter(|s| s != "Off"));
            value = is.or(Some(value).filter(|v| v != "Off")).unwrap_or_default();
            value = options.iter().find(|o| o.0 == value).map_or(value, |o| o.1.clone());
        } else if let Kind::Choice(_) = kind {
            value = options.iter().find(|o| o.0 == value).map_or(value, |o| o.1.clone());
        }
        // (several of one name are one field)
        if let Some(f) = out.iter_mut().find(|f| f.full == full && f.kind == kind) {
            f.nums.push(n);
            f.widgets.extend(widgets);
            for o in options {
                if !f.options.contains(&o) {
                    f.options.push(o);
                }
            }
            if f.value.is_empty() {
                f.value = value;
            }
            continue;
        }
        let page = widgets.iter().find_map(|w| on.get(w)).copied().unwrap_or(0);
        // (what it is for, where that is more than its name once again)
        let says = text(&pdf.get(&has, "TU")).split_whitespace().collect::<Vec<_>>().join(" ");
        let says = if own.trim_end_matches(|c: char| matches!(c, '[' | ']') || c.is_ascii_digit()) == says { String::new() } else { says };
        out.push(Field { nums: vec![n], short: full.clone(), full, kind, flags, most: pdf.get(&has, "MaxLen").int().and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0), options, value,
                         says, widgets, page, looks: match text(&pdf.get(&has, "DA")) { s if s.is_empty() => text(&pdf.get(&form, "DA")), s => s }, side: pdf.get(&has, "Q").int().or(pdf.get(&form, "Q").int()).unwrap_or(0) });
    }
    // (in the order they are read, not the order they were made in)
    let at = |f: &Field| f.widgets.first().and_then(|w| pdf.fetch(*w).dict().and_then(|d| rect(pdf, d))).map_or((0, 0), |r| ((-r[1] / 6.0) as i64, r[0] as i64));
    out.sort_by_key(|f| (if f.page == 0 { usize::MAX } else { f.page }, at(f)));
    // as much of the end of a name is enough as no other ends with
    let ends = |f: &str, n: usize| { let p: Vec<&str> = f.split('.').collect(); p[p.len().saturating_sub(n)..].join(".") };
    for n in 1..8 {
        let mut many: HashMap<String, usize> = HashMap::new();
        for f in &out {
            *many.entry(ends(&f.full, n)).or_default() += 1;
        }
        for f in out.iter_mut().filter(|f| f.short == f.full) {
            let short = ends(&f.full, n);
            if many[&short] == 1 {
                f.short = short;
            }
        }
    }
    // What is printed beside a field says what it is for. (What stands in a field is its
    // value, or a hint: "MM"; ticks say nothing.)
    let mut boxes: Vec<Vec<[f64; 4]>> = vec![vec![]; pages.len()];
    let mut values: Vec<Vec<([f64; 4], String)>> = vec![vec![]; pages.len()];
    for f in &out {
        let own = f.options.iter().map(|o| o.1.as_str()).chain([f.value.as_str()]).collect::<Vec<_>>().join(" ");
        for w in &f.widgets {
            if let (Some(p), Some(r)) = (on.get(w), pdf.fetch(*w).dict().and_then(|d| rect(pdf, d))) {
                let r = super::edit::seen(pdf, &pages[p - 1].1, r);
                boxes[p - 1].push(r);
                values[p - 1].push((r, own.clone()));
            }
        }
    }
    let within = |w: &Word, r: &[f64; 4]| {
        let (x, y) = ((w.x0 + w.x1) / 2.0, (w.y0 + w.y1) / 2.0);
        x > r[0] && x < r[2] && y > r[1] && y < r[3]
    };
    let printed: Vec<Vec<Word>> = words.iter().zip(&boxes).map(|(l, b)| {
        l.iter().filter(|w| w.t.chars().any(|c| c.is_alphanumeric() || c.is_ascii()) && !b.iter().any(|r| within(w, r))).cloned().collect()
    }).collect();
    for f in out.iter_mut().filter(|f| f.says.is_empty() && f.page > 0) {
        let Some(on) = printed.get(f.page - 1) else { continue };
        let Some(d) = pdf.fetch(f.widgets[0]).dict().cloned() else { continue };
        let Some(r) = rect(pdf, &d) else { continue };
        let r = super::edit::seen(pdf, &pages[f.page - 1].1, r);
        f.says = beside(on, &boxes[f.page - 1], r, if f.kind == Kind::Check || f.kind == Kind::Radio && f.widgets.len() < 2 { Of::Tick } else { Of::Field });
        let hint: Vec<&str> = words.get(f.page - 1).into_iter().flatten().filter(|w| within(w, &r) && w.t.chars().any(char::is_alphanumeric)
            && !values[f.page - 1].iter().any(|(b, v)| within(w, b) && v.contains(w.t.as_str()))).take(8).map(|w| w.t.as_str()).collect();
        if !hint.is_empty() && f.kind == Kind::Text {
            f.says = format!("{} [{}]", f.says, hint.join(" ")).trim().into();
        }
    }
    // each of several buttons is told by what stands beside it
    // (unless it says so itself: "1" and "2" say nothing)
    let mute = |o: &(String, String)| o.0 == o.1 || o.1.chars().filter(|c| c.is_alphabetic()).count() < 2;
    for f in out.iter_mut().filter(|f| f.kind == Kind::Radio && f.page > 0 && f.options.iter().all(mute)) {
        for w in &f.widgets {
            let Some(d) = pdf.fetch(*w).dict().cloned() else { continue };
            let page = on.get(w).copied().unwrap_or(f.page);
            let (Some(r), Some(on), [s]) = (rect(pdf, &d), printed.get(page - 1), &states(pdf, *w)[..]) else { continue };
            let by = beside(on, &[], super::edit::seen(pdf, &pages[page - 1].1, r), Of::Button);
            if let Some(o) = f.options.iter_mut().find(|o| o.0 == *s).filter(|_| !by.is_empty()) {
                if f.value == o.1 {
                    f.value = by.clone();
                }
                o.1 = by;
            }
        }
    }
    out
}

/// What the words beside a place are wanted for.
#[derive(Clone, Copy, PartialEq)]
enum Of {
    Field,
    Tick,
    /// One of several buttons (it has a name of its own already).
    Button,
}

/// The words that belong to a place on the page: before it, else above it; to
/// a box to tick, those that stand nearer, after it or before.
fn beside(words: &[Word], fields: &[[f64; 4]], [x0, y0, x1, y1]: [f64; 4], of: Of) -> String {
    let line = |w: &&Word| (w.y0 + w.y1) / 2.0 > y0 - 2.0 && (w.y0 + w.y1) / 2.0 < y1 + 2.0;
    // (`off`: how far off the first word may stand) -> the words, and how far off they are
    let run = |mut l: Vec<&Word>, back: bool, off: f64| -> Option<(String, f64)> {
        l.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        if back {
            l.reverse();
        }
        let mut o: Vec<&Word> = Vec::new();
        for w in l.into_iter().skip_while(|w| !w.t.chars().any(char::is_alphanumeric)) {
            // (up to a gap: beyond it is another field's)
            let near = o.last().map_or(if back { x0 - w.x1 } else { w.x0 - x1 } < off, |p| if back { p.x0 - w.x1 } else { w.x0 - p.x1 } < (w.y1 - w.y0) * 0.9);
            if !near || o.len() >= 12 {
                break;
            }
            o.push(w);
        }
        // (other fields between it and this one: a row of them)
        let first = o.first().map_or(x0, |w| w.x1);
        let gap = o.first().map_or(0.0, |w| if back { x0 - w.x1 } else { w.x0 - x1 });
        let row = if back { fields.iter().filter(|r| r[0] > first - 3.0 && r[2] <= x0 + 3.0 && r[1] < (y0 + y1) / 2.0 && r[3] > (y0 + y1) / 2.0).count() } else { 0 };
        if back {
            o.reverse();
        }
        let t = o.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ");
        let t = t.trim_matches(|c: char| matches!(c, '_' | '.' | ':' | '*' | ',') || c.is_whitespace());
        (!t.is_empty()).then(|| (if row > 0 { format!("{t} (field {} after it)", row + 1) } else { t.to_string() }, gap))
    };
    let before = |off: f64| run(words.iter().filter(line).filter(|w| w.x1 <= x0 + 3.0).collect(), true, off);
    let after = || run(words.iter().filter(line).filter(|w| w.x0 >= x1 - 3.0).collect(), false, 40.0);
    // the phrase that stands over it: all of it, though only a part may be straight above
    let above = || {
        let over = |w: &&Word| w.x1 > x0 && w.x0 < x1;
        let near = || words.iter().filter(|w| w.y1 <= y0 + 3.0 && y0 - w.y1 < 16.0);
        let last = near().filter(over).map(|w| w.y1).fold(0.0, f64::max);
        let mut l: Vec<&Word> = near().filter(|w| (last - w.y1).abs() < 4.0).collect();
        l.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        let mut from = l.iter().position(over)?;
        while from > 0 && l[from].x0 - l[from - 1].x1 < (l[from].y1 - l[from].y0) * 0.9 {
            from -= 1;
        }
        run(l.split_off(from), false, f64::MAX)
    };
    let found = match of {
        Of::Field => before(260.0).or_else(above).or_else(after),
        Of::Tick | Of::Button => match (after(), before(if of == Of::Tick { 260.0 } else { 40.0 })) {
            (Some(a), Some(b)) => Some(if b.1 < a.1 * 0.6 { b } else { a }),
            (a, b) => a.or(b).or_else(|| above().filter(|_| of == Of::Tick)),
        },
    };
    found.or_else(|| before(600.0).filter(|_| of != Of::Button)).map(|f| f.0).unwrap_or_default()
}

/// How a field is listed.
fn said(f: &Field) -> String {
    let what = match f.kind {
        Kind::Check if f.options.len() < 2 => format!("{} [yes | no]", if f.value.is_empty() { "no" } else { "yes" }),
        Kind::Check | Kind::Radio | Kind::Choice(_) => {
            let o: Vec<&str> = f.options.iter().take(40).map(|o| o.1.as_str()).filter(|o| !o.trim().is_empty()).collect();
            format!("{:?} [{}{}]", f.value, o.join(" | "), if f.options.len() > 40 { " | …" } else if f.kind == Kind::Choice(true) { " | or anything else" } else { "" })
        }
        Kind::Sign => if f.value.is_empty() { "[a signature: a picture of one can be put there]".into() } else { "signed".into() },
        Kind::Push => "[a button; a picture can be put there]".into(),
        Kind::Text => format!("{:?}{}{}", f.value, f.most.map(|n| format!(" (at most {n} letters)")).unwrap_or_default(), if f.flags & 1 << 12 != 0 { " (several lines)" } else { "" }),
    };
    let says = f.says.trim_end_matches(':');
    let must = if f.flags & 2 != 0 { " (needed)" } else { "" };
    format!("p{} {}{} = {what}{must}", f.page, f.short, if says.is_empty() || says.eq_ignore_ascii_case(&f.short) { String::new() } else { format!(" «{}»", crate::cut(says, 90)) })
}

/// The fields of a form, one to a line. None: it has none.
pub fn fields(path: &Path) -> Option<String> {
    let b = std::fs::read(path).ok()?;
    // (most have none: seen without taking them apart)
    let pdf = Pdf::read(b).ok()?;
    let (_, root) = pdf.root();
    let form = pdf.sub(&root, "AcroForm");
    if form.is_empty() {
        return None;
    }
    let l = told(&pdf, path);
    if l.is_empty() {
        return get(&form, "XFA").map(|_| "(A form of Adobe's own kind, XFA: only Adobe Reader shows and fills it.)".into());
    }
    let mut o = String::from("— a form: ```edit``` it with lines `name = value` —\n");
    for f in l.iter().take(400).filter(|f| f.kind != Kind::Push) {
        o += &said(f);
        o.push('\n');
    }
    if l.len() > 400 {
        o += &format!("(and {} more)\n", l.len() - 400);
    }
    Some(o)
}

/// The field meant by a name: its own, or the words beside it.
pub fn meant<'a>(l: &'a [Field], n: &str) -> Result<&'a Field, String> {
    let same = |a: &str, b: &str| {
        let f = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '*' | '"' | '«' | '»' | '`')).to_lowercase();
        !a.trim().is_empty() && f(a) == f(b)
    };
    if let Some(f) = l.iter().find(|f| f.full == n.trim()).or_else(|| l.iter().find(|f| f.short == n.trim())) {
        return Ok(f);
    }
    let end = format!(".{}", n.trim());
    if let [f] = l.iter().filter(|f| f.full.ends_with(&end)).collect::<Vec<_>>()[..] {
        return Ok(f);
    }
    let hits: Vec<&Field> = l.iter().filter(|f| same(&f.full, n) || same(&f.short, n) || same(&f.says, n)).collect();
    match hits[..] {
        [f] => Ok(f),
        [] if l.is_empty() => Err(format!("it has no form fields, so {n:?} can't be filled in (words are put on a page with `page 1 after \"Name:\" = …`)")),
        [] => Err(format!("there is no field {n:?}; there are: {}", l.iter().filter(|f| f.kind != Kind::Push).take(60).map(|f| f.short.as_str()).collect::<Vec<_>>().join(", "))),
        _ => Err(format!("{n:?} is said of several fields: {}", hits.iter().map(|f| f.short.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// The size and colour said for a field's letters.
fn letters(da: &str) -> (f64, String) {
    let t: Vec<&str> = da.split_whitespace().collect();
    let size = t.iter().position(|w| *w == "Tf").and_then(|i| t.get(i.checked_sub(1)?)).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let colour = t.iter().rposition(|w| matches!(*w, "g" | "rg" | "k")).and_then(|i| {
        let n = match t[i] { "g" => 1, "rg" => 3, _ => 4 };
        t.get(i.checked_sub(n)?..=i).map(|s| s.join(" "))
    });
    (size, colour.filter(|c| c.split(' ').rev().skip(1).all(|n| n.parse::<f64>().is_ok())).unwrap_or("0 g".into()))
}

fn colour(c: &[f64], end: [&str; 3]) -> Option<String> {
    let op = match c.len() { 1 => end[0], 3 => end[1], 4 => end[2], _ => return None };
    Some(format!("{} {op}\n", c.iter().map(|n| number(*n)).collect::<Vec<_>>().join(" ")))
}

/// Broken into lines no wider than this.
fn lines(f: &font::Font, s: &str, size: f64, wide: f64) -> Vec<String> {
    let mut o = Vec::new();
    for l in s.split('\n') {
        let mut now = String::new();
        for w in l.split_inclusive(' ') {
            if !now.is_empty() && f.width(&(now.clone() + w.trim_end())) * size > wide {
                o.push(std::mem::take(&mut now).trim_end().to_string());
            }
            now += w;
            // (one word wider than the field)
            while f.width(now.trim_end()) * size > wide && now.chars().count() > 1 {
                let keep = (1..now.chars().count()).take_while(|n| f.width(&now.chars().take(*n).collect::<String>()) * size <= wide).last().unwrap_or(1);
                let rest = now.chars().skip(keep).collect();
                o.push(now.chars().take(keep).collect());
                now = rest;
            }
        }
        o.push(now.trim_end().to_string());
    }
    o
}

/// The frame of a field: what is behind its words, its size inside, and how it is turned.
struct Frame {
    behind: String,
    w: f64,
    h: f64,
    edge: f64,
    matrix: Option<[f64; 6]>,
}

fn frame(pdf: &Pdf, d: &Dict) -> Frame {
    let [_, _, w, h] = rect(pdf, d).unwrap_or([0.0; 4]);
    let mk = pdf.sub(d, "MK");
    let (bg, bc) = (colour(&pdf.nums(&mk, "BG"), ["g", "rg", "k"]), colour(&pdf.nums(&mk, "BC"), ["G", "RG", "K"]));
    let wide = pdf.get(&pdf.sub(d, "BS"), "W").num().or(pdf.nums(d, "Border").get(2).copied()).unwrap_or(1.0).clamp(0.0, 12.0);
    let edge = if bc.is_some() { wide } else { 0.0 };
    let (w, h, matrix) = match pdf.get(&mk, "R").int().unwrap_or(0).rem_euclid(360) {
        90 => (h, w, Some([0.0, 1.0, -1.0, 0.0, w, 0.0])),
        180 => (w, h, Some([-1.0, 0.0, 0.0, -1.0, w, h])),
        270 => (h, w, Some([0.0, -1.0, 1.0, 0.0, 0.0, h])),
        _ => (w, h, None),
    };
    let mut behind = String::new();
    if let Some(c) = bg {
        behind += &format!("q {c}0 0 {} {} re f Q\n", number(w), number(h));
    }
    if let Some(c) = bc.filter(|_| edge > 0.0) {
        behind += &format!("q {c}{} w {} {} {} {} re S Q\n", number(edge), number(edge / 2.0), number(edge / 2.0), number(w - edge), number(h - edge));
    }
    Frame { behind, w, h, edge, matrix }
}

impl Frame {
    /// The finished look, as a thing in the file.
    fn done(&self, pdf: &mut Pdf, inside: &str, with: Dict) -> Obj {
        let mut d = dict! { "Type": name("XObject"), "Subtype": name("Form"), "BBox": Obj::Arr(vec![Obj::Int(0), Obj::Int(0), Obj::Real(self.w), Obj::Real(self.h)]), "Resources": Obj::Dict(with) };
        if let Some(m) = self.matrix {
            d.push(("Matrix".into(), Obj::Arr(m.map(Obj::Real).to_vec())));
        }
        pdf.stream(d, format!("{}{inside}", self.behind).as_bytes())
    }
}

fn change(pdf: &mut Pdf, n: u32, f: impl FnOnce(&mut Dict)) {
    if let Some(mut d) = pdf.fetch(n).dict().cloned() {
        f(&mut d);
        pdf.put(n, Obj::Dict(d));
    }
}

/// Words in a field. -> (how they look, whether some of them can't be seen)
fn written(pdf: &mut Pdf, fonts: &mut Fonts, d: &Dict, f: &Field, s: &str) -> Result<(Obj, bool), String> {
    let font = fonts.of(pdf, s)?;
    let own = text(&pdf.get(d, "DA"));
    let (size, ink) = letters(if own.is_empty() { &f.looks } else { &own });
    let fr = frame(pdf, d);
    let pad = (2.0 * fr.edge).max(2.0);
    let room = (fr.w - 2.0 * pad).max(1.0);
    let high = (fr.h - 2.0 * fr.edge).max(1.0);
    let side = |w: f64| match f.side { 1 => (fr.w - w) / 2.0, 2 => fr.w - pad - w, _ => pad };
    let s = if f.flags & 1 << 13 != 0 { "*".repeat(s.chars().count()) } else { s.replace('\t', " ") };
    let mut t = format!("/Tx BMC\nq {} {} {} {} re W n\n", number(fr.edge), number(fr.edge), number(fr.w - 2.0 * fr.edge), number(high));
    let mut put = |x: f64, y: f64, size: f64, s: &str| t += &font::line(&font, "F", size, &ink, (1.0, 0.0), (0.0, 1.0), (x, y), s);
    let mut lost = false;
    if f.kind == Kind::Text && f.flags & 1 << 12 != 0 {
        let most = if size > 0.0 { size } else { 11.0f64.min(high) };
        let mut at = most;
        // (smaller until it fits, as long as it can be read)
        while at > most.min(5.0) && lines(&font, &s, at, room).len() as f64 * at * 1.15 > high - pad {
            at -= 0.5;
        }
        let l = lines(&font, &s, at, room);
        lost = l.len() as f64 * at * 1.15 > high + at * 0.3;
        for (i, l) in l.iter().enumerate() {
            put(side(font.width(l) * at), fr.h - pad - at * 0.85 - i as f64 * at * 1.15, at, l);
        }
    } else if let (true, Some(n)) = (f.flags & 1 << 24 != 0, f.most) {
        // a box for every letter
        let cell = fr.w / n as f64;
        let at = if size > 0.0 { size } else { (high * 0.75).min(cell * 1.3).clamp(4.0, 14.0) };
        for (i, c) in s.chars().enumerate() {
            let c = c.to_string();
            put(cell * (i as f64 + 0.5) - font.width(&c) * at / 2.0, (fr.h - at * 0.72) / 2.0, at, &c);
        }
    } else {
        let s = s.replace('\n', " ");
        let wide = font.width(&s).max(0.01);
        let most = if size > 0.0 { size } else { (high * 0.72).clamp(4.0, 12.0) };
        let at = most.min(room / wide).max(most.min(5.0));
        lost = wide * at > room + 1.0;
        put(side(wide * at), (fr.h - at * 0.72) / 2.0, at, &s);
    }
    t += "Q\nEMC\n";
    Ok((fr.done(pdf, &t, dict! { "Font": Obj::Dict(dict! { "F": Obj::Ref(font.at) }) }), lost))
}

/// The lines of a list, from the one that is chosen on.
fn listed(pdf: &mut Pdf, fonts: &mut Fonts, d: &Dict, f: &Field, chosen: &[usize]) -> Result<Obj, String> {
    let fr = frame(pdf, d);
    let (size, ink) = letters(&f.looks);
    let size = if size > 0.0 { size } else { 11.0 };
    let step = size * 1.15;
    let many = ((fr.h - 2.0 * fr.edge) / step).floor().max(1.0) as usize;
    let from = chosen.first().copied().unwrap_or(0).saturating_sub(many.saturating_sub(1)).min(f.options.len());
    let shown: Vec<(usize, &str)> = f.options.iter().enumerate().skip(from).take(many + 1).map(|(i, o)| (i, o.1.as_str())).collect();
    let font = fonts.of(pdf, &shown.iter().map(|s| s.1).collect::<String>())?;
    let mut t = format!("/Tx BMC\nq {} {} {} {} re W n\n", number(fr.edge), number(fr.edge), number(fr.w - 2.0 * fr.edge), number(fr.h - 2.0 * fr.edge));
    for (k, (i, s)) in shown.iter().enumerate() {
        let y = fr.h - fr.edge - step * (k + 1) as f64;
        if chosen.contains(i) {
            t += &format!("0.6 0.757 0.855 rg {} {} {} {} re f\n", number(fr.edge), number(y), number(fr.w - 2.0 * fr.edge), number(step));
        }
        t += &font::line(&font, "F", size, &ink, (1.0, 0.0), (0.0, 1.0), (fr.edge + 2.0, y + size * 0.27), s);
    }
    t += "Q\nEMC\n";
    Ok(fr.done(pdf, &t, dict! { "Font": Obj::Dict(dict! { "F": Obj::Ref(font.at) }) }))
}

fn looks(n: Obj) -> Obj {
    Obj::Dict(dict! { "N": n })
}

/// Fill a field in. -> what there is to say about it.
pub fn fill(pdf: &mut Pdf, fonts: &mut Fonts, f: &Field, to: &str, find: &dyn Fn(&str) -> Option<std::path::PathBuf>) -> Result<String, String> {
    let low = to.trim().to_lowercase();
    match f.kind {
        Kind::Sign | Kind::Push => {
            let p = find(to).filter(|_| image::is(to)).ok_or_else(|| format!("{} takes a picture (a PNG or JPEG that is there), not {to:?}", f.short))?;
            let pic = image::put(pdf, &p)?;
            for w in &f.widgets {
                let Some(d) = pdf.fetch(*w).dict().cloned() else { continue };
                let fr = frame(pdf, &d);
                let by = ((fr.w - 2.0) / pic.w).min((fr.h - 2.0) / pic.h).max(0.0);
                let (iw, ih) = (pic.w * by, pic.h * by);
                let t = image::draw(&pic, "P", [iw, 0.0, 0.0, ih, (fr.w - iw) / 2.0, (fr.h - ih) / 2.0]);
                let n = fr.done(pdf, &t, dict! { "XObject": Obj::Dict(dict! { "P": pic.at.clone() }) });
                change(pdf, *w, |d| set(d, "AP", looks(n)));
            }
            Ok(if f.kind == Kind::Sign { " (a picture of a signature; it isn't signed with a certificate)".into() } else { String::new() })
        }
        Kind::Check | Kind::Radio => {
            let off = matches!(low.as_str(), "" | "no" | "off" | "false" | "none" | "0" | "[ ]" | "unchecked" | "leave empty");
            let hit = f.options.iter().find(|o| o.0 == to.trim()).or_else(|| f.options.iter().find(|o| o.1.to_lowercase() == low || o.0.to_lowercase() == low));
            let yes = matches!(low.as_str(), "yes" | "x" | "on" | "true" | "1" | "✓" | "✗" | "✔" | "[x]" | "checked" | "tick");
            let state = match hit {
                Some(o) => o.0.clone(),
                None if off => "Off".into(),
                None if yes && f.options.len() < 2 => f.options.first().map_or("Yes".into(), |o| o.0.clone()),
                None => return Err(format!("{} is one of: {}", f.short, f.options.iter().map(|o| o.1.as_str()).chain(["no"]).collect::<Vec<_>>().join(" | "))),
            };
            for n in &f.nums {
                change(pdf, *n, |d| set(d, "V", name(&state)));
            }
            for w in &f.widgets {
                let has = states(pdf, *w);
                let Some(d) = pdf.fetch(*w).dict().cloned() else { continue };
                if has.is_empty() && state != "Off" {
                    // (one that was never given a look: a tick)
                    let fr = frame(pdf, &d);
                    let at = |x: f64, y: f64| format!("{} {}", number(fr.w * x), number(fr.h * y));
                    let tick = format!("q 0 G {} w 1 J 1 j {} m {} l {} l S Q\n", number(fr.h.min(fr.w) * 0.12), at(0.22, 0.52), at(0.42, 0.26), at(0.8, 0.78));
                    let (on, no) = (fr.done(pdf, &tick, vec![]), fr.done(pdf, "", vec![]));
                    change(pdf, *w, |d| set(d, "AP", looks(Obj::Dict(vec![(state.clone(), on), ("Off".into(), no)]))));
                }
                let here = has.is_empty() || has.contains(&state);
                change(pdf, *w, |d| set(d, "AS", name(if here { &state } else { "Off" })));
            }
            Ok(String::new())
        }
        Kind::Choice(free) => {
            let several = f.flags & 1 << 21 != 0;
            let mut chosen = Vec::new();
            for part in if several && to.contains(';') { to.split(';').map(str::trim).collect::<Vec<_>>() } else { vec![to.trim()] } {
                let l = part.to_lowercase();
                match f.options.iter().position(|o| o.1 == part || o.0 == part).or_else(|| f.options.iter().position(|o| o.1.to_lowercase() == l || o.0.to_lowercase() == l)) {
                    Some(i) => chosen.push(i),
                    None if part.is_empty() || free => {}
                    None => return Err(format!("{} is one of: {}", f.short, f.options.iter().take(80).map(|o| o.1.as_str()).collect::<Vec<_>>().join(" | "))),
                }
            }
            let kept: Vec<Obj> = if chosen.is_empty() { vec![Obj::Str(super::to_text(to.trim()))] } else { chosen.iter().map(|i| Obj::Str(super::to_text(&f.options[*i].0))).collect() };
            for n in &f.nums {
                change(pdf, *n, |d| {
                    cut(d, "I");
                    set(d, "V", if kept.len() > 1 { Obj::Arr(kept.clone()) } else { kept[0].clone() });
                });
            }
            let shown = chosen.first().map_or(to.trim(), |i| f.options[*i].1.as_str()).to_string();
            for w in &f.widgets {
                let Some(d) = pdf.fetch(*w).dict().cloned() else { continue };
                let n = if f.flags & 1 << 17 != 0 { written(pdf, fonts, &d, f, &shown)?.0 } else { listed(pdf, fonts, &d, f, &chosen)? };
                change(pdf, *w, |d| set(d, "AP", looks(n)));
            }
            Ok(String::new())
        }
        Kind::Text => {
            let to = to.trim_end();
            let to = if f.flags & 1 << 12 != 0 { to.replace("\\n", "\n") } else { to.to_string() };
            if let Some(n) = f.most.filter(|n| to.chars().count() > *n) {
                return Err(format!("{} takes at most {n} letters, and this is {}", f.short, to.chars().count()));
            }
            let v = Obj::Str(super::to_text(&to));
            for n in &f.nums {
                change(pdf, *n, |d| {
                    cut(d, "RV");
                    set(d, "V", v.clone());
                });
            }
            if font::joined(&to) {
                for w in &f.widgets {
                    change(pdf, *w, |d| cut(d, "AP"));
                }
                let (n, mut root) = pdf.root();
                let mut form = pdf.sub(&root, "AcroForm");
                set(&mut form, "NeedAppearances", Obj::Bool(true));
                set(&mut root, "AcroForm", Obj::Dict(form));
                pdf.put(n, Obj::Dict(root));
                return Ok(" (a script whose letters join: the PDF reader sets it)".into());
            }
            let mut said = "";
            for w in &f.widgets {
                let Some(d) = pdf.fetch(*w).dict().cloned() else { continue };
                let (n, lost) = written(pdf, fonts, &d, f, &to)?;
                change(pdf, *w, |d| set(d, "AP", looks(n)));
                if lost {
                    said = " (longer than its field: the end of it can't be seen; say it shorter)";
                }
            }
            Ok(said.into())
        }
    }
}
