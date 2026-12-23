//! Changing a PDF, said in lines: a field filled in, words or a picture put
//! on a page (a signature), pages taken out, turned, put in order, added from
//! other files. All of it is worked out first; if a line is wrong nothing is written.

use super::font::{self, Font, Fonts};
use super::form::{self, Field, Kind};
use super::{cut, dict, get, image, name, number, set, Dict, Obj, Pdf};
use crate::see::Word;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn can(ext: &str) -> bool {
    ext == "pdf"
}

/// What came of it, and the pages to look at.
pub struct Edited {
    pub said: String,
    pub pages: Option<(usize, usize)>,
}

/// How a page is seen: its box in its own measure, and its quarter turns.
struct View {
    b: [f64; 4],
    turned: i64,
}

impl View {
    fn of(pdf: &Pdf, page: &Dict) -> View {
        let side = |k: &str| match pdf.nums(page, k)[..] { [a, b, c, d] if a != c && b != d => Some([a.min(c), b.min(d), a.max(c), b.max(d)]), _ => None };
        View { b: side("MediaBox").unwrap_or([0.0, 0.0, 612.0, 792.0]), turned: pdf.get(page, "Rotate").int().unwrap_or(0).rem_euclid(360) / 90 }
    }

    /// Only the part of it that is shown.
    fn cropped(pdf: &Pdf, page: &Dict) -> View {
        let v = View::of(pdf, page);
        let b = match pdf.nums(page, "CropBox")[..] {
            [a, b, c, d] => [a.min(c).max(v.b[0]), b.min(d).max(v.b[1]), a.max(c).min(v.b[2]), b.max(d).min(v.b[3])],
            _ => v.b,
        };
        if b[2] - b[0] > 1.0 && b[3] - b[1] > 1.0 { View { b, ..v } } else { v }
    }

    fn size(&self) -> (f64, f64) {
        let (w, h) = (self.b[2] - self.b[0], self.b[3] - self.b[1]);
        if self.turned % 2 == 1 { (h, w) } else { (w, h) }
    }

    /// From what is seen (from the top left corner) to the page's own measure.
    fn own(&self, u: f64, v: f64) -> (f64, f64) {
        let [x0, y0, x1, y1] = self.b;
        match self.turned { 1 => (x0 + v, y0 + u), 2 => (x1 - u, y0 + v), 3 => (x1 - v, y1 - u), _ => (x0 + u, y1 - v) }
    }

    /// Which way a line runs, and which way is up.
    fn ways(&self) -> ((f64, f64), (f64, f64)) {
        match self.turned { 1 => ((0.0, 1.0), (-1.0, 0.0)), 2 => ((-1.0, 0.0), (0.0, -1.0)), 3 => ((0.0, -1.0), (1.0, 0.0)), _ => ((1.0, 0.0), (0.0, 1.0)) }
    }
}

/// Where a thing on a page is seen: left, top, right, bottom.
pub fn seen(pdf: &Pdf, page: &Dict, [x, y, w, h]: [f64; 4]) -> [f64; 4] {
    let v = View::of(pdf, page);
    let [x0, y0, x1, y1] = v.b;
    let at = |x: f64, y: f64| match v.turned { 1 => (y - y0, x - x0), 2 => (x1 - x, y - y0), 3 => (y1 - y, x1 - x), _ => (x - x0, y1 - y) };
    let (a, b) = (at(x, y), at(x + w, y + h));
    [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
}

// ── what a line says ─────────────────────────────────────────────────────

#[derive(Debug, PartialEq)]
enum Do {
    Field(String, String),
    Mark { page: String, place: Place, size: Option<f64>, room: Option<(f64, f64)>, what: String },
    Keep(String),
    Drop(String),
    Turn(String, i64),
    Add { file: String, pages: String, at: Option<(bool, String)> },
    Flatten,
}

#[derive(Debug, PartialEq)]
enum Place {
    At(f64, f64),
    /// after, under, above or over these words (which of them, when they are there more than once)
    By(char, String, Option<usize>),
}

/// The rest of a line that begins with one of these words.
fn past<'a>(s: &'a str, words: &[&str]) -> Option<&'a str> {
    let (w, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
    words.iter().any(|x| x.eq_ignore_ascii_case(w)).then_some(rest.trim_start())
}

const OPEN: [(char, char); 5] = [('"', '"'), ('“', '”'), ('«', '»'), ('\'', '\''), ('`', '`')];

/// What stands in quotes at the beginning, and what comes after.
fn quoted(s: &str) -> Option<(&str, &str)> {
    let c = s.chars().next()?;
    let end = OPEN.iter().find(|o| o.0 == c)?.1;
    let inner = &s[c.len_utf8()..];
    let to = inner.find(end)?;
    Some((&inner[..to], inner[to + end.len_utf8()..].trim_start()))
}

fn plain(s: &str) -> &str {
    let t = s.trim();
    match quoted(t) { Some((q, "")) => q, _ => t }
}

/// Is it a way to say pages: `3`, `2-5`, `1, 4-`, `last`, `all`?
fn pages_said(s: &str) -> bool {
    !s.is_empty() && s.chars().any(|c| c.is_ascii_digit() || c == 'l') && (matches!(s, "last" | "all") || s.replace("last", "9").chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '–' | ',' | ' ')))
}

fn pages_of(s: &str, all: usize) -> Result<Vec<usize>, String> {
    let s = s.trim().to_lowercase().replace('–', "-");
    if s.is_empty() || s == "all" {
        return Ok((1..=all).collect());
    }
    let n = |t: &str, or: usize| -> Result<usize, String> {
        match t.trim() { "" => Ok(or), "last" => Ok(all), t => t.parse().map_err(|_| format!("{t:?} is no page")) }
    };
    let mut o = Vec::new();
    for p in s.split([',', ';']).flat_map(|p| if p.contains('-') { vec![p] } else { p.split_whitespace().collect() }).filter(|p| !p.trim().is_empty()) {
        let (a, b) = match p.split_once('-') { Some((a, b)) => (n(a, 1)?, n(b, all)?), None => (n(p, 1)?, n(p, 1)?) };
        for x in [a, b] {
            if x < 1 || x > all {
                return Err(format!("there is no page {x}: it has {all}"));
            }
        }
        if a <= b { o.extend(a..=b) } else { o.extend((b..=a).rev()) }
    }
    Ok(o)
}

/// `1-3, 7`
fn listed(l: &[usize]) -> String {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for n in l {
        match runs.last_mut() {
            Some(r) if r.1 + 1 == *n => r.1 = *n,
            _ => runs.push((*n, *n)),
        }
    }
    runs.iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(", ")
}

/// A line that is about pages, not about a field. None: it isn't one.
fn command(l: &str) -> Option<Result<Do, String>> {
    if l.eq_ignore_ascii_case("flatten") {
        return Some(Ok(Do::Flatten));
    }
    let pages = |r: &str| past(r, &["page", "pages"]).unwrap_or(r).trim().to_lowercase();
    if let Some(p) = past(l, &["keep", "only"]).map(pages).filter(|p| pages_said(p)) {
        return Some(Ok(Do::Keep(p)));
    }
    if let Some(p) = past(l, &["delete", "remove", "drop"]).map(pages).filter(|p| pages_said(p)) {
        return Some(Ok(Do::Drop(p)));
    }
    if let Some(r) = past(l, &["rotate", "turn"]) {
        let r = pages(r);
        let (p, way) = r.rsplit_once(' ').unwrap_or(("", &r));
        let by = match way.trim_end_matches('°') { "right" | "90" => 1, "left" | "270" | "-90" => 3, "180" | "around" | "over" | "down" => 2, _ => 0 };
        let p = p.trim().trim_end_matches("upside").trim_end_matches(" to the").trim_end_matches(" by").trim();
        if by > 0 && (p.is_empty() || pages_said(p)) {
            return Some(Ok(Do::Turn(p.into(), by)));
        }
    }
    if let Some(r) = past(l, &["add", "insert", "append"]) {
        let low = r.to_lowercase();
        let place = [(" before page ", true), (" after page ", false)].into_iter().find_map(|(w, b)| low.rfind(w).map(|i| (i, i + w.len(), b)));
        let (r, at) = match place { Some((i, j, b)) if r.is_char_boundary(i) && r.is_char_boundary(j) => (&r[..i], Some((b, low[j..].trim().to_string()))), _ => (r, None) };
        let (file, pages) = match quoted(r) {
            Some((f, rest)) => (f, rest.to_string()),
            // (a name may have spaces in it: the pages come after its ending)
            None => {
                let low = r.to_lowercase();
                let end = [".pdf", ".png", ".jpg", ".jpeg", ".webp", ".heic", ".tif", ".tiff", ".gif", ".bmp"].iter().filter_map(|e| low.rfind(e).map(|i| i + e.len())).max()?;
                (r.get(..end)?, r.get(end..)?.to_string())
            }
        };
        let p = pages.trim().trim_start_matches([':', ',']).trim().to_lowercase();
        let p = past(&p, &["page", "pages"]).map(String::from).unwrap_or(p);
        if !p.is_empty() && !pages_said(&p) {
            return Some(Err(format!("{p:?} aren't pages (`add {file} 2-5`)")));
        }
        return Some(Ok(Do::Add { file: file.trim().into(), pages: p, at }));
    }
    let r = past(l, &["page"])?;
    let (page, r) = r.split_once(char::is_whitespace)?;
    if !pages_said(&page.to_lowercase()) {
        return None;
    }
    let (way, r) = r.trim_start().split_once(char::is_whitespace)?;
    let r = r.trim_start();
    let how = "`page 2 after \"Signature:\" = signature.png`, or `under`, `above`, `over \"…\"`, `at 72,140`";
    let (place, mut r) = match way.to_lowercase().as_str() {
        "at" => {
            let one = |r: &str| -> Option<(f64, usize)> {
                let from = r.find(|c: char| !matches!(c, ',' | ' ' | 'x' | '('))?;
                let to = r[from..].find(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(r.len(), |i| from + i);
                Some((r[from..to].parse().ok()?, to))
            };
            let Some((x, a)) = one(r) else { return Some(Err(format!("where on the page? {how}"))) };
            let Some((y, b)) = one(&r[a..]) else { return Some(Err(format!("where on the page? {how}"))) };
            (Place::At(x, y), r[a + b..].trim_start_matches(')'))
        }
        w @ ("after" | "right" | "under" | "below" | "above" | "over" | "on") => {
            let r = past(r, &["of"]).unwrap_or(r);
            let (q, r) = match quoted(r) { Some(q) => q, None => return Some(Err(format!("the words on the page go in quotes: {how}"))) };
            let to = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
            // (`after "Name:" 2`: the second one)
            let which = r[..to].parse::<usize>().ok().filter(|_| !r[to..].starts_with('x'));
            let way = match w { "after" | "right" => 'r', "under" | "below" => 'u', "above" => 'a', _ => 'o' };
            (Place::By(way, q.into(), which), if which.is_some() { &r[to..] } else { r })
        }
        _ => return None,
    };
    let (mut size, mut room) = (None, None);
    loop {
        r = r.trim_start();
        if let Some(what) = r.strip_prefix(['=', ':']) {
            let what = plain(what).replace("\\n", "\n");
            if what.is_empty() {
                return Some(Err(format!("nothing to put there: {how}")));
            }
            return Some(Ok(Do::Mark { page: page.to_lowercase(), place, size, room, what }));
        }
        let (w, rest) = match r.split_once(|c: char| c.is_whitespace() || c == '=') { Some((w, _)) => (w, &r[w.len()..]), None => return Some(Err(format!("nothing to put there: {how}"))) };
        if w.eq_ignore_ascii_case("size") {
            let rest = rest.trim_start();
            let to = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
            size = rest[..to].parse().ok();
            r = &rest[to..];
        } else if let Some((a, b)) = w.split_once(['x', '×']).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))) {
            (room, r) = (Some((a, b)), rest);
        } else {
            return Some(Err(format!("{w:?} isn't understood there: {how}")));
        }
    }
}

/// The lines, each with what it asks for.
fn read(body: &str, fields: &[Field]) -> Result<Vec<Do>, Vec<String>> {
    let (mut o, mut wrong): (Vec<Do>, Vec<String>) = (vec![], vec![]);
    let named = |n: &str| fields.iter().any(|f| f.full == n || f.short == n);
    for l in body.lines() {
        let t = l.trim().trim_start_matches("- ");
        if t.is_empty() {
            continue;
        }
        // a field's own name comes first, whatever it looks like (and it may have a = in it)
        let own = t.match_indices('=').map(|(i, _)| i).find(|i| named(plain(&t[..*i])));
        if let Some(i) = own {
            o.push(Do::Field(plain(&t[..i]).into(), plain(&t[i + 1..]).into()));
            continue;
        }
        match (command(t), t.split_once(" = ").or_else(|| t.split_once('='))) {
            (Some(Ok(d)), _) => o.push(d),
            (Some(Err(e)), _) => wrong.push(format!("{t}: {e}")),
            (None, Some((n, v))) => o.push(Do::Field(plain(n).into(), plain(v).into())),
            // (the next line of a longer text)
            (None, None) => match o.last_mut() {
                Some(Do::Field(_, v)) => *v += &format!("\n{t}"),
                _ => wrong.push(format!("{t:?} isn't understood")),
            },
        }
    }
    if wrong.is_empty() { Ok(o) } else { Err(wrong) }
}

/// What can be done to a PDF, and how it is said.
pub const HOW: &str = "a PDF is changed with lines: `field name = value` for a form (```read``` it: its fields are listed), `page 2 after \"Signature:\" = signature.png` or `= some words` \
(also under, above, over \"…\", at 72,140 in points from the top left; `size 11`, `120x40`), `delete page 3`, `keep pages 1-4`, `rotate page 2 right`, `add other.pdf 2-5 after page 1`, \
`add photo.jpg`, `flatten`. The words that are printed on a page aren't changed: change the document it was made from, or ```write``` it anew";

// ── doing it ─────────────────────────────────────────────────────────────

/// What is put on one page.
#[derive(Default)]
struct Marks {
    draw: String,
    fonts: Dict,
    pictures: Dict,
}

/// Words found on a page.
struct Spot {
    /// left, top, right, bottom
    at: [f64; 4],
    /// Nothing else stands beside them: "Date", not "Date of birth".
    alone: bool,
    /// Them and what stands around them.
    around: String,
}

/// Where words are on a page: all the places.
fn places(words: &[Word], q: &str) -> Vec<Spot> {
    let flat = |s: &str| s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ").chars().collect::<Vec<char>>();
    let q = flat(q);
    // every letter, with the word it is in and how far into it
    let mut letters: Vec<(char, usize, usize, usize)> = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let t = flat(&w.t);
        letters.extend(t.iter().enumerate().map(|(k, c)| (*c, i, k, t.len())));
        letters.push((' ', i, t.len(), t.len()));
    }
    // the next word (or the one before) where it belongs to the same phrase
    let next = |i: usize, back: bool| -> Option<usize> {
        let n = if back { i.checked_sub(1)? } else { i + 1 };
        let (w, v) = (&words[i], words.get(n)?);
        let gap = if back { w.x0 - v.x1 } else { v.x0 - w.x1 };
        let high = w.y1 - w.y0;
        ((w.y0 - v.y0).abs() < high * 0.5 && gap > -high && gap < high * 0.9 && v.t.chars().any(char::is_alphanumeric)).then_some(n)
    };
    let mut o: Vec<Spot> = Vec::new();
    let mut k = 0;
    while !q.is_empty() && k + q.len() <= letters.len() {
        if !q.iter().zip(&letters[k..]).all(|(a, b)| *a == b.0) {
            k += 1;
            continue;
        }
        let x = |(_, i, k, n): (char, usize, usize, usize), end: usize| {
            let w = &words[i];
            w.x0 + (w.x1 - w.x0) * (k + end) as f64 / n.max(1) as f64
        };
        let (a, z) = (letters[k], letters[k + q.len() - 1]);
        let last = &words[z.1];
        // (over two lines: where it ends is what counts)
        let same = (words[a.1].y0 - last.y0).abs() < (last.y1 - last.y0) * 0.5;
        let (mut from, mut to) = (a.1, z.1);
        for _ in 0..3 {
            from = next(from, true).unwrap_or(from);
            to = next(to, false).unwrap_or(to);
        }
        o.push(Spot {
            at: [if same { x(a, 0) } else { last.x0 }, last.y0, x(z, 1), last.y1],
            alone: (from, to) == (a.1, z.1),
            around: words[from..=to].iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" "),
        });
        k += q.len();
    }
    o
}

struct Work<'a> {
    pdf: Pdf,
    fonts: Fonts,
    marks: BTreeMap<usize, Marks>,
    pages: Vec<(u32, Dict)>,
    words: Result<Vec<Vec<Word>>, String>,
    find: &'a dyn Fn(&str) -> Option<PathBuf>,
}

impl Work<'_> {
    fn mark(&mut self, n: usize, place: &Place, size: Option<f64>, room: Option<(f64, f64)>, what: &str) -> Result<String, String> {
        let page = &self.pages[n - 1].1;
        // (words are measured from the whole sheet, a place that is said from what is shown of it)
        let view = if matches!(place, Place::At(..)) { View::cropped(&self.pdf, page) } else { View::of(&self.pdf, page) };
        let (wide, high) = view.size();
        // the box of the words it goes by, and where it begins
        let (way, by) = match place {
            Place::At(x, y) => ('t', [*x, *y, *x, *y]),
            Place::By(way, q, which) => {
                let on = self.words.as_ref().map_err(|e| format!("the words on its pages can't be found: {e}. Say where with `at x,y`"))?.get(n - 1).map(Vec::as_slice).unwrap_or_default();
                if on.is_empty() {
                    return Err(format!("no words can be read on page {n} (a scan?): say where with `at x,y` (points from the top left; the page is {wide:.0} by {high:.0}), and ```look``` at it"));
                }
                let l = places(on, q);
                let at = match (l.len(), which) {
                    (0, _) => return Err(format!("{q:?} isn't on page {n}")),
                    (1, None) => 0,
                    (m, Some(k)) if (1..=m).contains(k) => k - 1,
                    // ("Date" is the one that stands by itself, not the one of "Date of birth")
                    (_, None) if l.iter().filter(|s| s.alone).count() == 1 => l.iter().position(|s| s.alone).unwrap_or(0),
                    (m, _) => {
                        let each = l.iter().take(12).enumerate().map(|(i, s)| format!("{} is {:?} at {:.0},{:.0}", i + 1, s.around, s.at[0], s.at[1])).collect::<Vec<_>>();
                        return Err(format!("{q:?} is on page {n} {m} times: say which, `after {q:?} 2` ({}{})", each.join(", "), if m > 12 { ", …" } else { "" }));
                    }
                };
                (*way, l[at].at)
            }
        };
        let line = (by[3] - by[1]).max(1.0);
        let marks = self.marks.entry(n).or_default();
        let (along, up) = view.ways();
        if image::is(what) {
            let p = (self.find)(what).ok_or_else(|| format!("there is no picture {what}"))?;
            let pic = image::put(&mut self.pdf, &p)?;
            let shape = pic.w / pic.h;
            let (w, h) = match (room, way) {
                (Some((w, h)), _) => if w / h > shape { (h * shape, h) } else { (w, w / shape) },
                (None, 't') => { let w = (pic.w * 0.75).min(200.0).min(wide - by[0] - 10.0).max(10.0); (w, w / shape) }
                _ => { let h = (line * 2.6).clamp(26.0, 60.0); if h * shape > 170.0 { (170.0, 170.0 / shape) } else { (h * shape, h) } }
            };
            // its lower left corner, as seen
            let (u, v) = match way { 't' => (by[0], by[1] + h), 'r' => (by[2] + 5.0, by[3] + h * 0.12), 'u' => (by[0], by[3] + h + 3.0), 'a' => (by[0], by[1] - 2.0), _ => ((by[0] + by[2] - w) / 2.0, (by[1] + by[3] + h) / 2.0) };
            let at = view.own(u, v);
            let called = format!("CkP{}", marks.pictures.len());
            marks.draw += &image::draw(&pic, &called, [along.0 * w, along.1 * w, up.0 * h, up.1 * h, at.0, at.1]);
            marks.pictures.push((called, pic.at));
            let off = u < -1.0 || v > high + 1.0 || u + w > wide + 1.0 || v - h < -1.0;
            return Ok(if off { " (part of it is off the page)".into() } else { String::new() });
        }
        if font::joined(what) {
            return Err("letters of a script that joins them or runs from right to left can't be put on a page here: ```write``` the document anew".into());
        }
        let font: Font = self.fonts.of(&mut self.pdf, what)?;
        // (the box of a word is a little lower than its size, and about a fifth of it is under the line)
        let size = size.unwrap_or(if way == 't' { 11.0 } else { (line / 0.94).clamp(7.0, 16.0) });
        let lines: Vec<&str> = what.lines().collect();
        let widest = lines.iter().map(|l| font.width(l) * size).fold(0.0, f64::max);
        let (u, v) = match way {
            't' => (by[0], by[1] + size * 0.8),
            'r' => (by[2] + size * 0.4, by[3] - line * 0.225),
            'u' => (by[0], by[3] + size * 1.05),
            'a' => (by[0], by[1] - size * 0.35 - (lines.len() - 1) as f64 * size * 1.2),
            _ => ((by[0] + by[2] - widest) / 2.0, (by[1] + by[3]) / 2.0 + size * 0.36),
        };
        let called = format!("CkF{}", font.at);
        for (i, l) in lines.iter().enumerate() {
            marks.draw += &font::line(&font, &called, size, "0 g", along, up, view.own(u, v + i as f64 * size * 1.2), l);
        }
        set(&mut marks.fonts, &called, Obj::Ref(font.at));
        Ok(if u + widest > wide { " (it runs over the right edge of the page: say it shorter, or `size 8`)".into() } else { String::new() })
    }

    /// What was put on the pages becomes part of them.
    fn draw(&mut self) {
        for (n, m) in std::mem::take(&mut self.marks) {
            let (num, has) = self.pages[n - 1].clone();
            let mut d = self.pdf.fetch(num).dict().cloned().unwrap_or_default();
            let mut res = self.pdf.sub(&has, "Resources");
            for (k, more) in [("Font", m.fonts), ("XObject", m.pictures)] {
                if !more.is_empty() {
                    let mut all = self.pdf.sub(&res, k);
                    more.into_iter().for_each(|(k, v)| set(&mut all, &k, v));
                    set(&mut res, k, Obj::Dict(all));
                }
            }
            let before = match get(&d, "Contents") {
                Some(Obj::Arr(a)) => a.clone(),
                Some(o @ Obj::Ref(_)) => match &*self.pdf.see(o) { Obj::Arr(a) => a.clone(), Obj::Null => vec![], _ => vec![o.clone()] },
                _ => vec![],
            };
            // (whatever the page did to its measure and colours is undone first)
            let open = self.pdf.stream(vec![], b"q\n");
            let own = self.pdf.stream(vec![], format!("\nQ\n{}", m.draw).as_bytes());
            set(&mut d, "Contents", Obj::Arr([vec![open], before, vec![own]].concat()));
            set(&mut d, "Resources", Obj::Dict(res));
            self.pdf.put(num, Obj::Dict(d));
        }
    }

    /// The fields become plain drawing: nobody changes them any more.
    fn flatten(&mut self) {
        for (i, (num, d)) in self.pdf.pages().into_iter().enumerate() {
            let list: Vec<Obj> = self.pdf.get(&d, "Annots").arr().cloned().unwrap_or_default();
            let mut keep = Vec::new();
            for a in list {
                let w = self.pdf.see(&a);
                let Some(w) = w.dict().filter(|w| self.pdf.get(w, "Subtype").name() == Some("Widget")) else {
                    keep.push(a);
                    continue;
                };
                let hidden = self.pdf.get(w, "F").int().unwrap_or(0) & (2 | 32) != 0;
                let looks = self.pdf.sub(w, "AP");
                let mut n = get(&looks, "N").cloned().unwrap_or(Obj::Null);
                if let Obj::Dict(states) = &*self.pdf.see(&n) {
                    n = self.pdf.get(w, "AS").name().and_then(|s| get(states, s)).cloned().unwrap_or(Obj::Null);
                }
                let (Obj::Stream(f, _), false, Some([x, y, wide, high])) = (&*self.pdf.see(&n), hidden, form::rect(&self.pdf, w)) else { continue };
                // from its own measure to its place on the page
                let b = match self.pdf.nums(f, "BBox")[..] { [a, b, c, d] => [a, b, c, d], _ => [0.0, 0.0, wide, high] };
                let m = match self.pdf.nums(f, "Matrix")[..] { [a, b, c, d, e, f] => [a, b, c, d, e, f], _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] };
                let at = [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])].map(|(x, y)| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]));
                let low = at.iter().fold((f64::MAX, f64::MAX), |l, p| (l.0.min(p.0), l.1.min(p.1)));
                let top = at.iter().fold((f64::MIN, f64::MIN), |l, p| (l.0.max(p.0), l.1.max(p.1)));
                let (sx, sy) = (wide / (top.0 - low.0).max(0.001), high / (top.1 - low.1).max(0.001));
                let marks = self.marks.entry(i + 1).or_default();
                let called = format!("CkW{}", marks.pictures.len());
                marks.draw += &format!("q {} cm /{called} Do Q\n", [sx, 0.0, 0.0, sy, x - low.0 * sx, y - low.1 * sy].map(number).join(" "));
                marks.pictures.push((called, n));
            }
            let mut own = self.pdf.fetch(num).dict().cloned().unwrap_or_default();
            if keep.is_empty() { cut(&mut own, "Annots") } else { set(&mut own, "Annots", Obj::Arr(keep)) }
            self.pdf.put(num, Obj::Dict(own));
        }
        self.pages = self.pdf.pages();
        let (n, mut root) = self.pdf.root();
        cut(&mut root, "AcroForm");
        self.pdf.put(n, Obj::Dict(root));
        self.draw();
    }
}

/// What is taken over from another file, and the numbers it has here.
struct Taking<'a> {
    from: &'a Pdf,
    pages: HashMap<u32, Dict>,
    nums: HashMap<u32, u32>,
    todo: Vec<u32>,
}

impl Taking<'_> {
    fn number(&mut self, pdf: &mut Pdf, n: u32) -> u32 {
        if let Some(m) = self.nums.get(&n) {
            return *m;
        }
        let m = pdf.reserve();
        self.nums.insert(n, m);
        self.todo.push(n);
        m
    }

    /// The same thing, with the numbers it has here.
    fn moved(&mut self, pdf: &mut Pdf, o: &Obj) -> Obj {
        match o {
            Obj::Ref(n) => {
                // (the way up to all the other pages isn't taken)
                let new = !self.nums.contains_key(n);
                if new && (self.pages.contains_key(n) || { let is = self.from.fetch(*n); *is == Obj::Null || is.dict().is_some_and(|d| get(d, "Type").and_then(Obj::name) == Some("Pages")) }) {
                    return Obj::Null;
                }
                Obj::Ref(self.number(pdf, *n))
            }
            Obj::Arr(a) => Obj::Arr(a.iter().map(|o| self.moved(pdf, o)).collect()),
            Obj::Dict(d) => Obj::Dict(self.pairs(pdf, d)),
            Obj::Stream(d, raw) => Obj::Stream(self.pairs(pdf, d), raw.clone()),
            o => o.clone(),
        }
    }

    fn pairs(&mut self, pdf: &mut Pdf, d: &Dict) -> Dict {
        d.iter().map(|(k, o)| (k.clone(), self.moved(pdf, o))).collect()
    }

    /// All that what was taken needs.
    fn rest(&mut self, pdf: &mut Pdf) {
        while let Some(n) = self.todo.pop() {
            let o = match self.pages.get(&n) {
                Some(d) => Obj::Dict(d.iter().filter(|(k, _)| k != "Parent").cloned().collect()),
                None => (*self.from.fetch(n)).clone(),
            };
            let o = self.moved(pdf, &o);
            pdf.put(self.nums[&n], o);
        }
    }
}

/// Pages of another file, with all that belongs to them. -> their numbers here
fn bring(pdf: &mut Pdf, other: &Pdf, which: &[usize]) -> Vec<u32> {
    let pages = other.pages();
    let mut t = Taking { from: other, pages: pages.iter().cloned().collect(), nums: HashMap::new(), todo: vec![] };
    let out: Vec<u32> = which.iter().map(|w| t.number(pdf, pages[w - 1].0)).collect();
    t.rest(pdf);
    let theirs = other.sub(&other.root().1, "AcroForm");
    layers(pdf, other, &t.nums);
    // their fields stay fields: those that came along, under a name nobody has yet
    let fields: Vec<u32> = other.get(&theirs, "Fields").arr().into_iter().flatten().filter_map(|o| match o { Obj::Ref(n) => t.nums.get(n).copied(), _ => None }).collect();
    if !fields.is_empty() {
        let (n, mut root) = pdf.root();
        let mut form = pdf.sub(&root, "AcroForm");
        let mut list = pdf.get(&form, "Fields").arr().cloned().unwrap_or_default();
        let title = |pdf: &Pdf, o: &Obj| pdf.see(o).dict().map(|d| match &*pdf.get(d, "T") { Obj::Str(s) => super::from_text(s), _ => String::new() }).unwrap_or_default();
        let mut used: BTreeSet<String> = list.iter().map(|o| title(pdf, o)).collect();
        for f in fields {
            let own = title(pdf, &Obj::Ref(f));
            if used.contains(&own) {
                let new = (2..).map(|i| format!("{own}_{i}")).find(|n| !used.contains(n)).unwrap_or_default();
                if let Some(mut d) = pdf.fetch(f).dict().cloned() {
                    set(&mut d, "T", Obj::Str(super::to_text(&new)));
                    pdf.put(f, Obj::Dict(d));
                }
                used.insert(new);
            } else {
                used.insert(own);
            }
            list.push(Obj::Ref(f));
        }
        let mut res = pdf.sub(&form, "DR");
        let mut fonts = pdf.sub(&res, "Font");
        for (k, v) in other.sub(&other.sub(&theirs, "DR"), "Font") {
            if get(&fonts, &k).is_none() {
                fonts.push((k, t.moved(pdf, &v)));
            }
        }
        t.rest(pdf);
        set(&mut res, "Font", Obj::Dict(fonts));
        set(&mut form, "DR", Obj::Dict(res));
        set(&mut form, "Fields", Obj::Arr(list));
        if get(&form, "DA").is_none() {
            form.push(("DA".into(), Obj::Str(b"/Helv 0 Tf 0 g".to_vec())));
        }
        set(&mut root, "AcroForm", Obj::Dict(form));
        pdf.put(n, Obj::Dict(root));
    }
    out
}

/// The layers that came along with pages: those that were hidden stay hidden.
fn layers(pdf: &mut Pdf, other: &Pdf, nums: &HashMap<u32, u32>) {
    let theirs = other.sub(&other.root().1, "OCProperties");
    let here = |d: &Dict, k: &str| -> Vec<Obj> {
        other.get(d, k).arr().into_iter().flatten().filter_map(|o| match o { Obj::Ref(n) => nums.get(n).map(|n| Obj::Ref(*n)), _ => None }).collect()
    };
    let came = here(&theirs, "OCGs");
    if came.is_empty() {
        return;
    }
    let how = other.sub(&theirs, "D");
    let (on, off) = (here(&how, "ON"), here(&how, "OFF"));
    let none = other.get(&how, "BaseState").name() == Some("OFF");
    let hidden = |o: &Obj| if none { !on.contains(o) } else { off.contains(o) };
    let (n, mut root) = pdf.root();
    let mut ours = pdf.sub(&root, "OCProperties");
    let mut how = pdf.sub(&ours, "D");
    let more = |pdf: &Pdf, d: &mut Dict, k: &str, l: Vec<Obj>| {
        let mut all = pdf.get(d, k).arr().cloned().unwrap_or_default();
        all.extend(l);
        set(d, k, Obj::Arr(all));
    };
    more(pdf, &mut how, "OFF", came.iter().filter(|o| hidden(o)).cloned().collect());
    more(pdf, &mut how, "ON", came.iter().filter(|o| !hidden(o)).cloned().collect());
    more(pdf, &mut ours, "OCGs", came);
    set(&mut ours, "D", Obj::Dict(how));
    set(&mut root, "OCProperties", Obj::Dict(ours));
    pdf.put(n, Obj::Dict(root));
}

/// A photo or a scan as a page of its own.
fn sheet(pdf: &mut Pdf, p: &Path) -> Result<u32, String> {
    let pic = image::put(pdf, p)?;
    let (w, h) = if pic.w > pic.h { (842.0, 842.0 * pic.h / pic.w) } else { (595.0f64.min(842.0 * pic.w / pic.h), 0.0) };
    let h = if h > 0.0 { h } else { w * pic.h / pic.w };
    let t = pdf.stream(vec![], image::draw(&pic, "P", [w, 0.0, 0.0, h, 0.0, 0.0]).as_bytes());
    let page = pdf.add(Obj::Dict(dict! { "Type": name("Page"), "MediaBox": Obj::Arr(vec![Obj::Int(0), Obj::Int(0), Obj::Real(w), Obj::Real(h)]), "Contents": t,
        "Resources": Obj::Dict(dict! { "XObject": Obj::Dict(dict! { "P": pic.at }) }) }));
    Ok(match page { Obj::Ref(n) => n, _ => 0 })
}

/// A page that is there twice becomes two, so that one can be changed without the other.
fn apart(pdf: &mut Pdf) {
    let pages = pdf.pages();
    let mut been = HashSet::new();
    let order: Vec<u32> = pages.iter().map(|(n, d)| if been.insert(*n) { *n } else {
        let mut d = d.clone();
        cut(&mut d, "Annots");
        match pdf.add(Obj::Dict(d)) { Obj::Ref(m) => m, _ => *n }
    }).collect();
    if been.len() < pages.len() {
        arrange(pdf, &order);
    }
}

/// The pages in this order, and no others.
fn arrange(pdf: &mut Pdf, order: &[u32]) {
    let now = pdf.pages();
    let (mut out, stay): (HashSet<u32>, HashSet<u32>) = (HashSet::new(), order.iter().copied().collect());
    let has: HashMap<u32, &Dict> = now.iter().map(|(n, d)| (*n, d)).collect();
    for (n, d) in now.iter().filter(|p| !stay.contains(&p.0)) {
        out.insert(*n);
        // (its fields go with it)
        for a in pdf.get(d, "Annots").arr().into_iter().flatten() {
            if let Obj::Ref(a) = a {
                out.insert(*a);
            }
        }
    }
    let top = pdf.reserve();
    for n in order {
        let mut d = has.get(n).map(|d| (*d).clone()).or_else(|| pdf.fetch(*n).dict().cloned()).unwrap_or_default();
        set(&mut d, "Parent", Obj::Ref(top));
        pdf.put(*n, Obj::Dict(d));
    }
    pdf.put(top, Obj::Dict(dict! { "Type": name("Pages"), "Count": Obj::Int(order.len() as i64), "Kids": Obj::Arr(order.iter().map(|n| Obj::Ref(*n)).collect()) }));
    let (r, mut root) = pdf.root();
    set(&mut root, "Pages", Obj::Ref(top));
    // a field none of whose places is left is left out, too
    let mut form = pdf.sub(&root, "AcroForm");
    if !out.is_empty() && !form.is_empty() {
        fn left(pdf: &mut Pdf, o: &Obj, out: &HashSet<u32>, depth: usize) -> bool {
            let Obj::Ref(n) = o else { return true };
            if out.contains(n) || depth > 40 {
                return false;
            }
            let o = pdf.fetch(*n);
            let Some(d) = o.dict() else { return false };
            let Some(kids) = pdf.get(d, "Kids").arr().cloned() else { return true };
            let stay: Vec<Obj> = kids.iter().filter(|k| left(pdf, k, out, depth + 1)).cloned().collect();
            if stay.len() < kids.len() {
                let mut d = d.clone();
                set(&mut d, "Kids", Obj::Arr(stay.clone()));
                pdf.put(*n, Obj::Dict(d));
            }
            !stay.is_empty()
        }
        let list = pdf.get(&form, "Fields").arr().cloned().unwrap_or_default();
        let stay = list.into_iter().filter(|f| left(pdf, f, &out, 0)).collect();
        set(&mut form, "Fields", Obj::Arr(stay));
        set(&mut root, "AcroForm", Obj::Dict(form));
    }
    pdf.put(r, Obj::Dict(root));
    pdf.gone = out;
}

/// Change the file as the lines say. (`find`: where a file named in them is)
pub fn edit(path: &Path, body: &str, find: &dyn Fn(&str) -> Option<PathBuf>) -> Result<Edited, String> {
    let b = std::fs::read(path).map_err(|e| format!("couldn't open {}: {e}", path.display()))?;
    let mut pdf = Pdf::read(b)?;
    apart(&mut pdf);
    let mut fields = form::all(&pdf, &[]);
    let pages = pdf.pages();
    let all = pages.len();
    let todo = read(body, &fields).map_err(|w| if w.iter().any(|w| w.ends_with("understood")) { format!("{}\n({HOW})", w.join("\n")) } else { w.join("\n") })?;
    if todo.is_empty() {
        return Err(format!("nothing to change was said: {HOW}"));
    }
    // a field (or one of its buttons) that is meant by what is printed beside it, and words to go by: the pages are read for those only
    if todo.iter().any(|d| matches!(d, Do::Field(n, _) if form::meant(&fields, n).map_or(true, |f| f.kind == Kind::Radio))) {
        fields = form::told(&pdf, path);
    }
    let by: Vec<usize> = todo.iter().filter_map(|d| match d { Do::Mark { page, place: Place::By(..), .. } => pages_of(page, all).ok(), _ => None }).flatten().collect();
    let words = match (by.iter().min(), by.iter().max()) { (Some(a), Some(b)) => crate::see::pdf_words(path, *a, *b), _ => Ok(vec![]) };
    let mut w = Work { pdf, fonts: Fonts::default(), marks: BTreeMap::new(), pages, words, find };
    let (mut said, mut wrong, mut filled, mut changed): (Vec<String>, Vec<String>, HashSet<u32>, BTreeSet<usize>) = Default::default();
    // what is to come of the pages: the old ones by their numbers now, new ones among them
    // (each with the page it goes before (true) or after; none: at the end)
    type More = Vec<(Option<(bool, usize)>, Vec<u32>)>;
    let (mut keep, mut drop, mut more, mut flat): (Option<Vec<usize>>, BTreeSet<usize>, More, bool) = (None, BTreeSet::new(), vec![], false);
    for d in &todo {
        let r: Result<String, String> = (|| Ok(match d {
            Do::Field(n, v) => {
                let f = form::meant(&fields, n)?;
                let more = form::fill(&mut w.pdf, &mut w.fonts, f, v, find)?;
                filled.insert(f.nums[0]);
                changed.insert(f.page.max(1));
                format!("{} = {}{more}", f.short, if v.is_empty() { "(empty)" } else { v })
            }
            Do::Mark { page, place, size, room, what } => {
                // (those that came out alike in one line)
                let mut o: Vec<(String, Vec<usize>)> = Vec::new();
                for n in pages_of(page, all)? {
                    let more = w.mark(n, place, *size, *room, what)?;
                    changed.insert(n);
                    match o.iter_mut().find(|x| x.0 == more) {
                        Some(x) => x.1.push(n),
                        None => o.push((more, vec![n])),
                    }
                }
                o.iter().map(|(more, l)| format!("page {}: {what}{more}", listed(l))).collect::<Vec<_>>().join("\n")
            }
            Do::Keep(p) => {
                let l = pages_of(p, all)?;
                let mut been = HashSet::new();
                let l: Vec<usize> = l.into_iter().filter(|n| been.insert(*n)).collect();
                let s = format!("kept {} of {all} pages", l.len());
                keep = Some(l);
                s
            }
            Do::Drop(p) => {
                let l = pages_of(p, all)?;
                drop.extend(&l);
                format!("took out page {}", listed(&l))
            }
            Do::Turn(p, by) => {
                let l = pages_of(p, all)?;
                for n in &l {
                    let (num, has) = w.pages[n - 1].clone();
                    let now = w.pdf.get(&has, "Rotate").int().unwrap_or(0);
                    if let Some(mut d) = w.pdf.fetch(num).dict().cloned() {
                        set(&mut d, "Rotate", Obj::Int((now + by * 90).rem_euclid(360)));
                        w.pdf.put(num, Obj::Dict(d));
                    }
                }
                changed.extend(&l);
                format!("turned {} page{}", l.len(), if l.len() == 1 { "" } else { "s" })
            }
            Do::Add { file, pages, at } => {
                let p = find(file).ok_or_else(|| format!("there is no file {file}"))?;
                let at = match at { None => None, Some((before, n)) => Some((*before, pages_of(n, all)?.first().copied().unwrap_or(all))) };
                let new = if image::is(file) { vec![sheet(&mut w.pdf, &p)?] } else {
                    let other = Pdf::read(std::fs::read(&p).map_err(|e| format!("couldn't open {file}: {e}"))?).map_err(|e| format!("{file}: {e}"))?;
                    let which = pages_of(pages, other.pages().len())?;
                    let mut been = HashSet::new();
                    bring(&mut w.pdf, &other, &which.into_iter().filter(|n| been.insert(*n)).collect::<Vec<_>>())
                };
                let s = format!("added {} page{} of {file}", new.len(), if new.len() == 1 { "" } else { "s" });
                more.push((at, new));
                s
            }
            Do::Flatten => {
                flat = true;
                "its fields are part of the page now, and can't be changed any more".into()
            }
        }))();
        match r {
            Ok(s) => said.push(s),
            Err(e) => wrong.push(e),
        }
    }
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    w.draw();
    if !filled.is_empty() {
        // (Adobe's own second copy of the form would show the old values)
        let (n, mut root) = w.pdf.root();
        let mut form = w.pdf.sub(&root, "AcroForm");
        if get(&form, "XFA").is_some() {
            cut(&mut form, "XFA");
            set(&mut root, "AcroForm", Obj::Dict(form));
            w.pdf.put(n, Obj::Dict(root));
        }
    }
    if flat {
        w.flatten();
    }
    w.fonts.finish(&mut w.pdf);
    let moved = keep.is_some() || !drop.is_empty() || !more.is_empty();
    if moved {
        let old = keep.unwrap_or_else(|| (1..=all).collect());
        let mut order: Vec<u32> = Vec::new();
        for n in old {
            let by = |before: bool| more.iter().filter(move |m| m.0 == Some((before, n))).flat_map(|m| m.1.iter().copied());
            order.extend(by(true));
            if !drop.contains(&n) {
                order.push(w.pages[n - 1].0);
            }
            order.extend(by(false));
        }
        // (and what goes by a page that isn't kept)
        let there: HashSet<u32> = order.iter().copied().collect();
        let rest: Vec<u32> = more.iter().flat_map(|m| m.1.iter().copied()).filter(|n| !there.contains(n)).collect();
        order.extend(rest);
        if order.is_empty() {
            return Err("no page would be left".into());
        }
        arrange(&mut w.pdf, &order);
        said.push(format!("it has {} page{} now", order.len(), if order.len() == 1 { "" } else { "s" }));
    }
    let count = w.pdf.pages().len();
    let out = w.pdf.save();
    // (what was made is read once more before it takes the old one's place)
    let again = Pdf::read(out.clone()).map_err(|e| format!("this PDF can't be changed here: {e}"))?;
    if again.pages().len() != count {
        return Err("this PDF can't be changed here: its pages would get lost".into());
    }
    crate::zip::replace(path, &out)?;
    if w.pdf.shut {
        said.push("(it was protected against changes; as it is now it isn't)".into());
    }
    if fields.iter().any(|f| f.kind == Kind::Sign && !f.value.is_empty()) {
        said.push("(!) it was signed with a certificate: that signature is for the file as it was, so readers will show it as changed since, or as not valid".into());
    }
    let empty: Vec<&str> = fields.iter().filter(|f| f.value.is_empty() && !filled.contains(&f.nums[0]) && f.needed() && f.kind != Kind::Push).map(|f| f.short.as_str()).collect();
    if !empty.is_empty() && !filled.is_empty() {
        said.push(format!("still empty, and needed: {}", empty.join(", ")));
    }
    let look = changed.first().zip(changed.last()).filter(|_| !moved).map(|(a, b)| (*a, *b));
    Ok(Edited { said: said.join("\n"), pages: look })
}
