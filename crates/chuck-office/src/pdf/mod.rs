//! A PDF as the things it is made of: read (a damaged or protected one
//! too), changed, and written back. A change is added at the end of the file
//! and leaves the rest of it byte for byte; when pages were taken out it is
//! written anew, with nothing of them left inside.

mod crypt;
mod edit;
mod font;
mod form;
mod image;

pub use edit::{can, edit, Edited, HOW};
pub use form::fields;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::rc::Rc;

pub(crate) type Dict = Vec<(String, Obj)>;

/// (A name is kept byte for byte, each as the character of that number.)
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Obj {
    Null,
    Bool(bool),
    Int(i64),
    Real(f64),
    Str(Vec<u8>),
    Name(String),
    Arr(Vec<Obj>),
    Dict(Dict),
    Stream(Dict, Rc<Vec<u8>>),
    Ref(u32),
}

pub(crate) fn get<'a>(d: &'a Dict, k: &str) -> Option<&'a Obj> {
    d.iter().find(|(n, _)| n == k).map(|(_, o)| o)
}

pub(crate) fn set(d: &mut Dict, k: &str, v: Obj) {
    match d.iter_mut().find(|(n, _)| n == k) {
        Some((_, o)) => *o = v,
        None => d.push((k.into(), v)),
    }
}

pub(crate) fn cut(d: &mut Dict, k: &str) {
    d.retain(|(n, _)| n != k);
}

pub(crate) fn name(s: &str) -> Obj {
    Obj::Name(s.into())
}

/// A dictionary, written out.
macro_rules! dict {
    ($($k:literal: $v:expr),* $(,)?) => { vec![$(($k.to_string(), $v)),*] };
}
pub(crate) use dict;

impl Obj {
    pub fn dict(&self) -> Option<&Dict> {
        match self { Obj::Dict(d) | Obj::Stream(d, _) => Some(d), _ => None }
    }
    pub fn name(&self) -> Option<&str> {
        match self { Obj::Name(n) => Some(n), _ => None }
    }
    pub fn num(&self) -> Option<f64> {
        match self { Obj::Int(i) => Some(*i as f64), Obj::Real(r) if r.is_finite() => Some(*r), _ => None }
    }
    pub fn int(&self) -> Option<i64> {
        self.num().map(|n| n as i64)
    }
    pub fn arr(&self) -> Option<&Vec<Obj>> {
        match self { Obj::Arr(a) => Some(a), _ => None }
    }
}

// ── reading ──────────────────────────────────────────────────────────────

struct Lex<'a> {
    b: &'a [u8],
    at: usize,
}

fn space(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}

fn delim(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

impl Lex<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.at).copied()
    }

    fn skip(&mut self) {
        while let Some(c) = self.peek() {
            if c == b'%' {
                while self.peek().is_some_and(|c| c != 10 && c != 13) {
                    self.at += 1;
                }
            } else if space(c) {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    /// The next thing is this word: gone past.
    fn word(&mut self, w: &str) -> bool {
        self.skip();
        let yes = self.b[self.at.min(self.b.len())..].starts_with(w.as_bytes());
        if yes {
            self.at += w.len();
        }
        yes
    }

    fn uint(&mut self) -> Option<u64> {
        self.skip();
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        std::str::from_utf8(self.b.get(from..self.at)?).ok()?.parse().ok()
    }

    fn obj(&mut self, depth: usize) -> Option<Obj> {
        self.skip();
        if depth > 60 {
            return None;
        }
        let c = self.peek()?;
        match c {
            b'/' => {
                self.at += 1;
                let mut n = String::new();
                while let Some(c) = self.peek().filter(|c| !space(*c) && !delim(*c)) {
                    self.at += 1;
                    let hex = |b: Option<&u8>| b.and_then(|b| (*b as char).to_digit(16));
                    match (c, hex(self.b.get(self.at)), hex(self.b.get(self.at + 1))) {
                        (b'#', Some(a), Some(b)) => {
                            n.push((a * 16 + b) as u8 as char);
                            self.at += 2;
                        }
                        _ => n.push(c as char),
                    }
                }
                Some(Obj::Name(n))
            }
            b'(' => Some(Obj::Str(self.string())),
            b'<' if self.b.get(self.at + 1) == Some(&b'<') => {
                self.at += 2;
                let mut d = Dict::new();
                loop {
                    self.skip();
                    if self.word(">>") {
                        break;
                    }
                    match self.obj(depth + 1)? {
                        Obj::Name(k) => {
                            let v = if self.b[self.at..].starts_with(b">>") { Obj::Null } else { self.obj(depth + 1)? };
                            set(&mut d, &k, v);
                        }
                        // (something stray in it: gone past)
                        _ => continue,
                    }
                }
                Some(Obj::Dict(d))
            }
            b'<' => {
                self.at += 1;
                let mut digits = Vec::new();
                while let Some(c) = self.peek() {
                    self.at += 1;
                    match (c as char).to_digit(16) {
                        Some(d) => digits.push(d as u8),
                        None if c == b'>' => break,
                        None => {}
                    }
                }
                Some(Obj::Str(digits.chunks(2).map(|p| p[0] * 16 + p.get(1).copied().unwrap_or(0)).collect()))
            }
            b'[' => {
                self.at += 1;
                let mut a = Vec::new();
                while !self.word("]") {
                    a.push(self.obj(depth + 1)?);
                }
                Some(Obj::Arr(a))
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => {
                let from = self.at;
                self.at += 1;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == b'.' || c == b'-') {
                    self.at += 1;
                }
                let t = std::str::from_utf8(&self.b[from..self.at]).ok()?;
                if let Ok(i) = t.trim_start_matches('+').parse::<i64>() {
                    // `12 0 R`: a thing further off
                    let after = self.at;
                    if c.is_ascii_digit() && self.uint().is_some() && self.word("R") && self.peek().is_none_or(|c| space(c) || delim(c)) {
                        return Some(u32::try_from(i).map_or(Obj::Null, Obj::Ref));
                    }
                    self.at = after;
                    return Some(Obj::Int(i));
                }
                // (`--5` and `1.2-3` are met with, and read as other programs do)
                let t = t.trim_start_matches(['+', '-']).split('-').next().unwrap_or("");
                let n = t.parse::<f64>().unwrap_or(0.0);
                Some(Obj::Real(if c == b'-' { -n } else { n }))
            }
            _ if self.word("true") => Some(Obj::Bool(true)),
            _ if self.word("false") => Some(Obj::Bool(false)),
            _ if self.word("null") => Some(Obj::Null),
            _ => None,
        }
    }

    fn string(&mut self) -> Vec<u8> {
        self.at += 1;
        let (mut o, mut open) = (Vec::new(), 1);
        while let Some(c) = self.peek() {
            self.at += 1;
            match c {
                b'(' => open += 1,
                b')' => {
                    open -= 1;
                    if open == 0 {
                        break;
                    }
                }
                b'\\' => {
                    let Some(e) = self.peek() else { break };
                    self.at += 1;
                    match e {
                        b'n' => o.push(10),
                        b'r' => o.push(13),
                        b't' => o.push(9),
                        b'b' => o.push(8),
                        b'f' => o.push(12),
                        b'0'..=b'7' => {
                            let mut n = (e - b'0') as u32;
                            for _ in 0..2 {
                                if let Some(d) = self.peek().filter(|d| (b'0'..=b'7').contains(d)) {
                                    n = n * 8 + (d - b'0') as u32;
                                    self.at += 1;
                                }
                            }
                            o.push(n as u8);
                        }
                        13 => {
                            if self.peek() == Some(10) {
                                self.at += 1;
                            }
                        }
                        10 => {}
                        e => o.push(e),
                    }
                    continue;
                }
                _ => {}
            }
            o.push(c);
        }
        o
    }
}

#[derive(Clone, Copy)]
enum At {
    Byte(usize),
    /// In another one: a packed stream of them.
    In(u32),
}

pub(crate) struct Pdf {
    b: Vec<u8>,
    at: HashMap<u32, At>,
    gens: HashMap<u32, u16>,
    pub trailer: Dict,
    key: Option<crypt::Key>,
    /// It was protected (what is written isn't).
    pub shut: bool,
    kept: RefCell<HashMap<u32, Rc<Obj>>>,
    /// What was changed, and what is new.
    new: BTreeMap<u32, Obj>,
    next: u32,
    /// Where its table begins; None: it had to be found out, or has none.
    table: Option<usize>,
    /// Its table is a stream itself (PDF 1.5 on).
    packed: bool,
    /// Taken out: nothing of these is written again.
    pub gone: HashSet<u32>,
}

/// The number of a thing, as far as the format goes (and a good deal beyond).
fn number_of(n: u64) -> Option<u32> {
    u32::try_from(n).ok().filter(|n| *n <= 50_000_000)
}

fn find(b: &[u8], what: &[u8], from: usize) -> Option<usize> {
    b.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from)
}

/// The most one stream may come to.
const MOST: u64 = 256 << 20;

fn inflate(raw: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    // (a damaged end: what came before it counts)
    let _ = flate2::read::ZlibDecoder::new(raw).take(MOST).read_to_end(&mut o);
    if o.is_empty() && raw.len() > 2 {
        let _ = flate2::read::DeflateDecoder::new(&raw[2..]).take(MOST).read_to_end(&mut o);
    }
    o
}

/// Rows whose bytes are told by their neighbours (PNG's way).
pub(crate) fn unfilter(d: &[u8], row: usize, bpp: usize) -> Vec<u8> {
    let mut o: Vec<u8> = Vec::with_capacity(d.len());
    let mut up = vec![0u8; row];
    for r in d.chunks(row + 1) {
        let mut line = r[1..].to_vec();
        line.resize(row, 0);
        for i in 0..row {
            let a = if i >= bpp { line[i - bpp] } else { 0 } as i32;
            let (b, c) = (up[i] as i32, if i >= bpp { up[i - bpp] } else { 0 } as i32);
            let add = match r[0] {
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (x, y, z) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if x <= y && x <= z { a } else if y <= z { b } else { c }
                }
                _ => 0,
            };
            line[i] = line[i].wrapping_add(add as u8);
        }
        o.extend_from_slice(&line);
        up = line;
    }
    o
}

pub(crate) fn deflate(d: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    let _ = z.write_all(d);
    z.finish().unwrap_or_default()
}

/// A damaged PDF, whole again, in a file of its own.
pub(crate) fn mended(p: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let mut pdf = Pdf::read(std::fs::read(p).map_err(|e| format!("couldn't open {}: {e}", p.display()))?)?;
    pdf.table = None;
    let to = crate::scratch::name("pdf")?;
    std::fs::write(&to, pdf.save()).map_err(|e| e.to_string())?;
    Ok(to)
}

impl Pdf {
    pub fn read(b: Vec<u8>) -> Result<Pdf, String> {
        Pdf::read_with(b, None)
    }

    /// The same for one that asks for a password.
    pub fn read_with(b: Vec<u8>, password: Option<&str>) -> Result<Pdf, String> {
        let Some(head) = find(&b[..b.len().min(2048)], b"%PDF-", 0) else {
            let page = String::from_utf8_lossy(&b[..b.len().min(300)]).to_lowercase();
            return Err(if b.is_empty() { "it is empty" } else if page.contains("<html") || page.contains("<!doctype") { "it isn't a PDF but a web page (the site may have asked for a sign-in)" } else { "it isn't a PDF" }.into());
        };
        let b = if head > 0 { b[head..].to_vec() } else { b };
        let mut p = Pdf { b, at: HashMap::new(), gens: HashMap::new(), trailer: Dict::new(), key: None, shut: false, kept: RefCell::default(), new: BTreeMap::new(),
                          next: 1, table: None, packed: false, gone: HashSet::new() };
        if !p.follow() || !p.sound() {
            p.search();
        }
        if let Some(e) = get(&p.trailer, "Encrypt").cloned() {
            let e = p.see(&e);
            let id = get(&p.trailer, "ID").map(|i| p.see(i)).and_then(|i| i.arr().and_then(|a| a.first().cloned()));
            let id = match id { Some(Obj::Str(s)) => s, _ => vec![] };
            let e: Dict = e.dict().ok_or("its protection can't be read")?.iter().map(|(k, v)| (k.clone(), (*p.see(v)).clone())).collect();
            p.key = Some(crypt::Key::open(&e, &id, password.unwrap_or(""))?);
            p.shut = true;
            p.kept.borrow_mut().clear();
        }
        p.next = p.at.keys().max().copied().unwrap_or(0) + 1;
        if p.pages().is_empty() {
            let whole = p.b[p.b.len().saturating_sub(2048)..].windows(5).any(|w| w == b"%%EOF");
            return Err(if whole { "no page can be found in it" } else { "its end is missing: a download that broke off? Get it once more" }.into());
        }
        Ok(p)
    }

    /// The tables, from the newest to the oldest. False: they don't hold together.
    fn follow(&mut self) -> bool {
        let tail = self.b.len().saturating_sub(4096);
        let Some(at) = self.b[tail..].windows(9).rposition(|w| w == b"startxref") else { return false };
        let Some(mut at) = (Lex { b: &self.b, at: tail + at + 9 }).uint().map(|n| n as usize) else { return false };
        self.table = Some(at);
        let mut been = HashSet::new();
        let mut more = Vec::new();
        loop {
            if !been.insert(at) || at >= self.b.len() {
                return false;
            }
            let Some(t) = self.one_table(at) else { return false };
            if been.len() == 1 {
                self.packed = get(&t, "Type").is_some();
            }
            for (k, v) in &t {
                if get(&self.trailer, k).is_none() {
                    self.trailer.push((k.clone(), v.clone()));
                }
            }
            more.extend(get(&t, "Prev").and_then(Obj::int));
            // (one that has both kinds: the hidden half is read first)
            more.extend(get(&t, "XRefStm").and_then(Obj::int));
            match more.pop() {
                Some(n) => at = n.max(0) as usize,
                None => break,
            }
        }
        for k in ["Type", "W", "Index", "Length", "Filter", "DecodeParms", "Prev", "XRefStm"] {
            cut(&mut self.trailer, k);
        }
        true
    }

    fn one_table(&mut self, at: usize) -> Option<Dict> {
        let b = std::mem::take(&mut self.b);
        let mut l = Lex { b: &b, at };
        let mut found = Vec::new();
        let r = if l.word("xref") {
            (|| {
                while !l.word("trailer") {
                    let (first, n) = (l.uint()?, l.uint()?);
                    for i in 0..n {
                        let (at, gen) = (l.uint()?, l.uint()?);
                        if l.word("n") {
                            found.push((first.saturating_add(i), gen as u16, Some(At::Byte(at as usize))));
                        } else if l.word("f") {
                            found.push((first.saturating_add(i), gen as u16, None));
                        } else {
                            return None;
                        }
                    }
                }
                match l.obj(0)? { Obj::Dict(d) => Some(d), _ => None }
            })()
        } else {
            self.b = b;
            let r = self.indirect(at).and_then(|(.., o)| match o { Obj::Stream(d, raw) => self.decode(&d, &raw).ok().map(|t| (d, t)), _ => None });
            let r = r.and_then(|(d, t)| {
                let w: Vec<usize> = get(&d, "W")?.arr()?.iter().map(|n| n.int().unwrap_or(0).clamp(0, 8) as usize).collect();
                let [a, b, c] = w[..] else { return None };
                let size = get(&d, "Size").and_then(Obj::int).unwrap_or(0);
                let index = get(&d, "Index").and_then(|i| i.arr()).map(|a| a.iter().filter_map(Obj::int).collect()).unwrap_or_else(|| vec![0, size]);
                let mut rows = t.chunks_exact((a + b + c).max(1));
                for p in index.chunks(2) {
                    for i in 0..p.get(1).copied().unwrap_or(0) {
                        let Some(r) = rows.next() else { break };
                        let n = |r: &[u8]| r.iter().fold(0u64, |s, x| s << 8 | *x as u64);
                        let (kind, x, y) = (if a == 0 { 1 } else { n(&r[..a]) }, n(&r[a..a + b]), n(&r[a + b..]));
                        let num = p[0].saturating_add(i) as u64;
                        match kind {
                            1 => found.push((num, y as u16, Some(At::Byte(x as usize)))),
                            2 => found.push((num, 0, Some(At::In(x as u32)))),
                            _ => found.push((num, 0, None)),
                        }
                    }
                }
                Some(d)
            });
            self.keep(found);
            return r;
        };
        self.b = b;
        self.keep(found);
        r
    }

    fn keep(&mut self, found: Vec<(u64, u16, Option<At>)>) {
        for (n, gen, at) in found {
            let Some(n) = number_of(n) else { continue };
            if let std::collections::hash_map::Entry::Vacant(e) = self.gens.entry(n) {
                e.insert(gen);
                if let Some(at) = at {
                    self.at.insert(n, at);
                }
            }
        }
    }

    /// Every thing is where the table says, and the pages are there.
    fn sound(&self) -> bool {
        self.at.iter().all(|(n, at)| match at {
            At::Byte(b) => (Lex { b: &self.b, at: *b }).uint() == Some(*n as u64),
            At::In(s) => matches!(self.at.get(s), Some(At::Byte(_))),
        }) && get(&self.trailer, "Root").is_some_and(|r| self.see(r).dict().is_some_and(|d| get(d, "Pages").is_some()))
    }

    /// The tables are missing or wrong: the whole file is searched instead.
    fn search(&mut self) {
        (self.table, self.packed) = (None, false);
        self.at.clear();
        self.gens.clear();
        self.kept.borrow_mut().clear();
        let old = std::mem::take(&mut self.trailer);
        let mut i = 0;
        let mut packs = Vec::new();
        let mut root = None;
        while let Some(at) = find(&self.b, b"obj", i) {
            i = at + 3;
            // `12 0 obj`: back over the two numbers
            let mut k = at;
            let mut back = |digits: bool| {
                let to = k;
                while k > 0 && if digits { self.b[k - 1].is_ascii_digit() } else { space(self.b[k - 1]) } {
                    k -= 1;
                }
                (k, to)
            };
            back(false);
            let gen = back(true);
            let gap = back(false);
            let num = back(true);
            let n = |(a, z): (usize, usize)| std::str::from_utf8(&self.b[a..z]).ok().and_then(|s| s.parse::<u32>().ok());
            let (Some(num_n), Some(gen_n), true) = (n(num).and_then(|n| number_of(n.into())), n(gen), gap.0 < gap.1) else { continue };
            self.at.insert(num_n, At::Byte(num.0));
            self.gens.insert(num_n, gen_n as u16);
            let mut l = Lex { b: &self.b, at: i };
            if let Some(Obj::Dict(d)) = l.obj(0) {
                match get(&d, "Type").and_then(Obj::name) {
                    Some("ObjStm") => packs.push(num_n),
                    Some("Catalog") => root = Some(num_n),
                    Some("XRef") => for (k, v) in &d {
                        if matches!(k.as_str(), "Root" | "Info" | "ID" | "Encrypt") {
                            set(&mut self.trailer, k, v.clone());
                        }
                    },
                    _ => {}
                }
                if l.word("stream") {
                    i = l.at;
                    i = find(&self.b, b"endstream", i).unwrap_or(i);
                }
            }
        }
        let mut i = 0;
        while let Some(at) = find(&self.b, b"trailer", i) {
            i = at + 7;
            if let Some(Obj::Dict(d)) = (Lex { b: &self.b, at: i }).obj(0) {
                for (k, v) in d {
                    if k != "Prev" && k != "XRefStm" {
                        set(&mut self.trailer, &k, v);
                    }
                }
            }
        }
        for (k, v) in old {
            if get(&self.trailer, &k).is_none() {
                self.trailer.push((k, v));
            }
        }
        // (packed ones of a protected file can't be looked into yet)
        if get(&self.trailer, "Encrypt").is_none() {
            for s in packs {
                let inside = self.inside(s).map(|(l, _)| l).unwrap_or_default();
                for (n, _) in inside {
                    if number_of(n.into()).is_some() && !matches!(self.at.get(&n), Some(At::Byte(_))) {
                        self.at.insert(n, At::In(s));
                        self.gens.insert(n, 0);
                    }
                }
            }
        }
        if !get(&self.trailer, "Root").is_some_and(|r| self.see(r).dict().is_some_and(|d| get(d, "Pages").is_some())) {
            let root = root.or_else(|| self.at.keys().copied().find(|n| self.fetch(*n).dict().is_some_and(|d| get(d, "Type").and_then(Obj::name) == Some("Catalog"))));
            if let Some(r) = root {
                set(&mut self.trailer, "Root", Obj::Ref(r));
            }
        }
    }

    /// The thing that begins here: its number, its generation, itself.
    fn indirect(&self, at: usize) -> Option<(u32, u16, Obj)> {
        let mut l = Lex { b: &self.b, at };
        let (n, g) = (l.uint()? as u32, l.uint()? as u16);
        if !l.word("obj") {
            return None;
        }
        let o = l.obj(0).unwrap_or(Obj::Null);
        let Obj::Dict(d) = o else { return Some((n, g, o)) };
        if !l.word("stream") {
            return Some((n, g, Obj::Dict(d)));
        }
        if l.peek() == Some(13) {
            l.at += 1;
        }
        if l.peek() == Some(10) {
            l.at += 1;
        }
        let from = l.at;
        let long = match get(&d, "Length") {
            Some(Obj::Int(i)) => Some(*i),
            // (a number elsewhere: read there, without going round in circles)
            Some(Obj::Ref(r)) if *r != n => match self.at.get(r) {
                Some(At::Byte(at)) => {
                    let mut l = Lex { b: &self.b, at: *at };
                    (l.uint().is_some() && l.uint().is_some() && l.word("obj")).then(|| l.uint()).flatten().map(|n| n as i64)
                }
                _ => None,
            },
            _ => None,
        };
        let to = long.and_then(|n| from.checked_add(usize::try_from(n).ok()?)).filter(|t| *t <= self.b.len() && (Lex { b: &self.b, at: *t }).word("endstream"));
        let to = to.unwrap_or_else(|| {
            let mut e = find(&self.b, b"endstream", from).unwrap_or(self.b.len());
            for c in [10, 13] {
                if e > from && self.b[e - 1] == c {
                    e -= 1;
                }
            }
            e
        });
        Some((n, g, Obj::Stream(d, Rc::new(self.b[from..to].to_vec()))))
    }

    /// The packed things in a stream of them: (number, where), and their text.
    fn inside(&self, s: u32) -> Option<(Vec<(u32, usize)>, Vec<u8>)> {
        let o = self.fetch(s);
        let Obj::Stream(d, raw) = &*o else { return None };
        let t = self.decode(d, raw).ok()?;
        let (n, first) = (self.see(get(d, "N")?).int()?, self.see(get(d, "First")?).int()? as usize);
        let mut l = Lex { b: &t, at: 0 };
        let mut list = Vec::new();
        for _ in 0..n {
            let (Some(n), Some(at)) = (l.uint(), l.uint()) else { break };
            list.push((n as u32, first.saturating_add(at as usize)));
        }
        Some((list, t))
    }

    /// The thing with this number, as it is now.
    pub fn fetch(&self, n: u32) -> Rc<Obj> {
        if let Some(o) = self.new.get(&n) {
            return Rc::new(o.clone());
        }
        if let Some(o) = self.kept.borrow().get(&n) {
            return o.clone();
        }
        // (whoever asks for it while it is being read gets nothing, not a circle)
        self.kept.borrow_mut().insert(n, Rc::new(Obj::Null));
        let o = match self.at.get(&n) {
            Some(At::Byte(at)) => self.indirect(*at).filter(|(m, ..)| *m == n).map(|(_, g, mut o)| {
                if let Some(k) = &self.key {
                    k.unlock(&mut o, n, g);
                }
                o
            }),
            Some(At::In(s)) => {
                if let Some((list, t)) = self.inside(*s) {
                    // (all of them at once: the next one asked for is most likely in here, too)
                    let mut kept = self.kept.borrow_mut();
                    for (m, at) in list {
                        if matches!(self.at.get(&m), Some(At::In(x)) if x == s) {
                            let o = (Lex { b: &t, at }).obj(0).unwrap_or(Obj::Null);
                            kept.insert(m, Rc::new(o));
                        }
                    }
                }
                return self.kept.borrow().get(&n).cloned().unwrap_or_else(|| Rc::new(Obj::Null));
            }
            None => None,
        };
        let o = Rc::new(o.unwrap_or(Obj::Null));
        self.kept.borrow_mut().insert(n, o.clone());
        o
    }

    /// What it is, wherever it is written.
    pub fn see(&self, o: &Obj) -> Rc<Obj> {
        let mut o = Rc::new(o.clone());
        for _ in 0..20 {
            match *o {
                Obj::Ref(n) => o = self.fetch(n),
                _ => return o,
            }
        }
        Rc::new(Obj::Null)
    }

    pub fn get(&self, d: &Dict, k: &str) -> Rc<Obj> {
        get(d, k).map_or_else(|| Rc::new(Obj::Null), |o| self.see(o))
    }

    pub fn sub(&self, d: &Dict, k: &str) -> Dict {
        self.get(d, k).dict().cloned().unwrap_or_default()
    }

    pub fn nums(&self, d: &Dict, k: &str) -> Vec<f64> {
        self.get(d, k).arr().map(|a| a.iter().filter_map(|n| self.see(n).num()).collect()).unwrap_or_default()
    }

    /// What a stream holds.
    pub fn decode(&self, d: &Dict, raw: &[u8]) -> Result<Vec<u8>, String> {
        let list = |k: &str| -> Vec<Rc<Obj>> {
            match &*self.get(d, k) { Obj::Null => vec![], Obj::Arr(a) => a.iter().map(|o| self.see(o)).collect(), o => vec![Rc::new(o.clone())] }
        };
        let (filters, parms) = (list("Filter"), list("DecodeParms"));
        let mut t = raw.to_vec();
        for (i, f) in filters.iter().enumerate() {
            match f.name() {
                Some("FlateDecode" | "Fl") => t = inflate(&t),
                f => return Err(format!("a stream packed with {}", f.unwrap_or("?"))),
            }
            let none = Dict::new();
            let p = parms.get(i).and_then(|p| p.dict()).unwrap_or(&none);
            let n = |k: &str, or: i64| self.get(p, k).int().unwrap_or(or).clamp(1, 1 << 20) as usize;
            if n("Predictor", 1) >= 10 {
                let bits = n("Colors", 1) * n("BitsPerComponent", 8);
                t = unfilter(&t, (bits * n("Columns", 1)).div_ceil(8), bits.div_ceil(8));
            }
        }
        Ok(t)
    }

    pub fn root(&self) -> (u32, Dict) {
        match get(&self.trailer, "Root") {
            Some(Obj::Ref(n)) => (*n, self.fetch(*n).dict().cloned().unwrap_or_default()),
            _ => (0, Dict::new()),
        }
    }

    /// Its pages in order: their numbers, and what each is (with what it has from the ones above it).
    pub fn pages(&self) -> Vec<(u32, Dict)> {
        let (_, root) = self.root();
        let (mut out, mut been) = (Vec::new(), HashSet::new());
        let mut todo: Vec<(Obj, Dict)> = get(&root, "Pages").cloned().map(|p| (p, Dict::new())).into_iter().collect();
        while let Some((o, from)) = todo.pop() {
            let Obj::Ref(n) = o else { continue };
            if self.gone.contains(&n) || out.len() > 100_000 {
                continue;
            }
            let o = self.fetch(n);
            let Some(d) = o.dict() else { continue };
            // (a page may be there twice; a group of them may not, or it would never end)
            if get(d, "Kids").is_some() && !been.insert(n) {
                continue;
            }
            let mut has = from;
            for k in ["Resources", "MediaBox", "CropBox", "Rotate"] {
                if let Some(v) = get(d, k).filter(|v| **v != Obj::Null) {
                    set(&mut has, k, v.clone());
                }
            }
            if let Some(kids) = self.get(d, "Kids").arr() {
                todo.extend(kids.iter().rev().map(|k| (k.clone(), has.clone())));
            } else {
                let mut d = d.clone();
                for (k, v) in has {
                    set(&mut d, &k, v);
                }
                out.push((n, d));
            }
        }
        out
    }

    // ── changing ─────────────────────────────────────────────────────────

    /// A number for something new.
    pub fn reserve(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    pub fn put(&mut self, n: u32, o: Obj) {
        self.new.insert(n, o);
    }

    pub fn add(&mut self, o: Obj) -> Obj {
        let n = self.reserve();
        self.put(n, o);
        Obj::Ref(n)
    }

    /// A stream with this in it, packed.
    pub fn stream(&mut self, mut d: Dict, t: &[u8]) -> Obj {
        set(&mut d, "Filter", name("FlateDecode"));
        self.add(Obj::Stream(d, Rc::new(deflate(t))))
    }

    // ── writing ──────────────────────────────────────────────────────────

    pub fn save(&self) -> Vec<u8> {
        if let (Some(prev), None, true) = (self.table, &self.key, self.gone.is_empty()) {
            return self.save_after(prev);
        }
        self.anew(None)
    }

    /// The file with a password on it.
    pub fn save_locked(&self, password: &str) -> Result<Vec<u8>, String> {
        crypt::Key::new(password).map(|k| self.anew(Some(k)))
    }

    /// The whole file written anew: only what can be reached from the top.
    fn anew(&self, lock: Option<(crypt::Key, Dict)>) -> Vec<u8> {
        let mut order = Vec::new();
        let mut nums: HashMap<u32, u32> = HashMap::new();
        let mut todo: Vec<Obj> = ["Info", "Root"].iter().filter_map(|k| get(&self.trailer, k).cloned()).collect();
        while let Some(o) = todo.pop() {
            match o {
                Obj::Ref(n) if !self.gone.contains(&n) && !nums.contains_key(&n) => {
                    let o = self.fetch(n);
                    nums.insert(n, order.len() as u32 + 1);
                    order.push(n);
                    match &*o {
                        Obj::Null | Obj::Bool(_) | Obj::Int(_) | Obj::Real(_) | Obj::Str(_) | Obj::Name(_) => {}
                        o => todo.push(o.clone()),
                    }
                }
                Obj::Arr(a) => todo.extend(a),
                Obj::Dict(d) | Obj::Stream(d, _) => todo.extend(d.into_iter().rev().map(|(_, v)| v)),
                _ => {}
            }
        }
        let to = |n: u32| nums.get(&n).map(|n| (*n, 0));
        let mut out = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let (mut at, mut many) = (Vec::new(), 0);
        for n in &order {
            at.push(out.len());
            out.extend(format!("{} 0 obj\n", at.len()).as_bytes());
            match &lock {
                None => write(&self.fetch(*n), &mut out, &to),
                Some((k, _)) => {
                    let mut o = (*self.fetch(*n)).clone();
                    k.lock(&mut o, &mut many);
                    write(&o, &mut out, &to);
                }
            }
            out.extend(b"\nendobj\n");
        }
        let start = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).as_bytes());
        for a in &at {
            out.extend(format!("{a:010} 00000 n \n").as_bytes());
        }
        let mut t: Dict = dict! { "Size": Obj::Int(at.len() as i64 + 1) };
        t.extend(self.trailer.iter().filter(|(k, _)| matches!(k.as_str(), "Root" | "Info" | "ID")).cloned());
        if let Some((_, e)) = lock {
            t.push(("Encrypt".into(), Obj::Dict(e)));
            if get(&t, "ID").is_none() {
                let id = Obj::Str(self.b.len().to_le_bytes().repeat(2));
                t.push(("ID".into(), Obj::Arr(vec![id.clone(), id])));
            }
        }
        out.extend(b"trailer\n");
        write(&Obj::Dict(t), &mut out, &to);
        out.extend(format!("\nstartxref\n{start}\n%%EOF\n").as_bytes());
        out
    }

    /// The file as it is, and after it what is new.
    fn save_after(&self, prev: usize) -> Vec<u8> {
        let mut out = self.b.clone();
        if self.new.is_empty() {
            return out;
        }
        if !out.ends_with(b"\n") {
            out.push(b'\n');
        }
        let gen = |n: u32| if self.at.contains_key(&n) { self.gens.get(&n).copied().unwrap_or(0) } else { 0 };
        let to = |n: u32| Some((n, gen(n)));
        let mut at: Vec<(u32, usize)> = Vec::new();
        for (n, o) in &self.new {
            at.push((*n, out.len()));
            out.extend(format!("{n} {} obj\n", gen(*n)).as_bytes());
            write(o, &mut out, &to);
            out.extend(b"\nendobj\n");
        }
        let start = out.len();
        let mut t: Dict = self.trailer.iter().filter(|(k, _)| matches!(k.as_str(), "Root" | "Info" | "ID")).cloned().collect();
        set(&mut t, "Prev", Obj::Int(prev as i64));
        if self.packed {
            at.push((self.next, start));
        }
        let mut runs: Vec<Vec<(u32, usize)>> = Vec::new();
        for a in at {
            match runs.last_mut() {
                Some(r) if r.last().is_some_and(|l| l.0 + 1 == a.0) => r.push(a),
                _ => runs.push(vec![a]),
            }
        }
        if self.packed {
            let mut rows = Vec::new();
            for (n, at) in runs.iter().flatten() {
                rows.push(1);
                rows.extend((*at as u32).to_be_bytes());
                rows.extend(gen(*n).to_be_bytes());
            }
            set(&mut t, "Type", name("XRef"));
            set(&mut t, "Size", Obj::Int(self.next as i64 + 1));
            set(&mut t, "W", Obj::Arr(vec![Obj::Int(1), Obj::Int(4), Obj::Int(2)]));
            set(&mut t, "Index", Obj::Arr(runs.iter().flat_map(|r| [Obj::Int(r[0].0 as i64), Obj::Int(r.len() as i64)]).collect()));
            out.extend(format!("{} 0 obj\n", self.next).as_bytes());
            write(&Obj::Stream(t, Rc::new(rows)), &mut out, &to);
            out.extend(b"\nendobj");
        } else {
            // (some want the first line of every table to be this one)
            out.extend(b"xref\n0 1\n0000000000 65535 f \n");
            for r in &runs {
                out.extend(format!("{} {}\n", r[0].0, r.len()).as_bytes());
                for (n, at) in r {
                    out.extend(format!("{at:010} {:05} n \n", gen(*n)).as_bytes());
                }
            }
            set(&mut t, "Size", Obj::Int(self.next as i64));
            out.extend(b"trailer\n");
            write(&Obj::Dict(t), &mut out, &to);
        }
        out.extend(format!("\nstartxref\n{start}\n%%EOF\n").as_bytes());
        out
    }
}

/// `to`: the number and generation a thing is written with; None: it is gone.
fn write(o: &Obj, out: &mut Vec<u8>, to: &dyn Fn(u32) -> Option<(u32, u16)>) {
    let pairs = |d: &Dict, out: &mut Vec<u8>| {
        out.extend(b"<<");
        for (k, v) in d {
            write_name(k, out);
            out.push(b' ');
            write(v, out, to);
        }
        out.extend(b">>");
    };
    match o {
        Obj::Null => out.extend(b"null"),
        Obj::Bool(b) => out.extend(if *b { &b"true"[..] } else { b"false" }),
        Obj::Int(i) => out.extend(i.to_string().as_bytes()),
        Obj::Real(r) => out.extend(number(*r).as_bytes()),
        Obj::Str(s) => out.extend(string(s)),
        Obj::Name(n) => write_name(n, out),
        Obj::Arr(a) => {
            out.push(b'[');
            for (i, v) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b' ');
                }
                write(v, out, to);
            }
            out.push(b']');
        }
        Obj::Dict(d) => pairs(d, out),
        Obj::Stream(d, raw) => {
            let mut d = d.clone();
            set(&mut d, "Length", Obj::Int(raw.len() as i64));
            pairs(&d, out);
            out.extend(b"\nstream\n");
            out.extend_from_slice(raw);
            out.extend(b"\nendstream");
        }
        Obj::Ref(n) => match to(*n) {
            Some((n, g)) => out.extend(format!("{n} {g} R").as_bytes()),
            None => out.extend(b"null"),
        },
    }
}

pub(crate) fn number(r: f64) -> String {
    let s = format!("{r:.5}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.into() }
}

fn write_name(n: &str, out: &mut Vec<u8>) {
    out.push(b'/');
    for c in n.chars() {
        let c = c as u32 as u8;
        if (33..127).contains(&c) && !delim(c) && c != b'#' {
            out.push(c);
        } else {
            out.extend(format!("#{c:02X}").as_bytes());
        }
    }
}

/// Bytes as a string in a PDF.
pub(crate) fn string(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len() + 2);
    if s.iter().filter(|c| !(32..127).contains(*c)).count() * 3 > s.len() {
        o.push(b'<');
        o.extend(s.iter().flat_map(|c| format!("{c:02X}").into_bytes()));
        o.push(b'>');
        return o;
    }
    o.push(b'(');
    for c in s {
        match c {
            b'(' | b')' | b'\\' => o.extend([b'\\', *c]),
            32..=126 => o.push(*c),
            c => o.extend(format!("\\{c:03o}").as_bytes()),
        }
    }
    o.push(b')');
    o
}

/// What the bytes 0x18-0x1f and 0x80-0x9e stand for in a PDF's own strings.
const DOC: [(u8, &str); 2] = [(0x18, "˘ˇˆ˙˝˛˚˜"), (0x80, "•†‡…—–ƒ⁄‹›−‰„“”‘’‚™ﬁﬂŁŒŠŸŽıłœšž")];

/// Words as a PDF keeps them.
pub(crate) fn from_text(b: &[u8]) -> String {
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|p| f([p[0], p[1]])).collect::<Vec<_>>());
    if let Some(b) = b.strip_prefix(b"\xfe\xff") {
        return wide(b, u16::from_be_bytes);
    }
    if let Some(b) = b.strip_prefix(b"\xff\xfe") {
        return wide(b, u16::from_le_bytes);
    }
    if let Some(b) = b.strip_prefix(b"\xef\xbb\xbf") {
        return String::from_utf8_lossy(b).into_owned();
    }
    b.iter().map(|c| DOC.iter().find_map(|(from, s)| s.chars().nth(c.checked_sub(*from)? as usize)).unwrap_or(if *c == 0xa0 { '€' } else { *c as char })).collect()
}

pub(crate) fn to_text(s: &str) -> Vec<u8> {
    let one = |c: char| match c {
        '\n' => Some(b'\r'),
        '\t' | ' '..='~' | '¡'..='ÿ' => Some(c as u32 as u8),
        c => DOC.iter().find_map(|(from, s)| s.chars().position(|x| x == c).map(|i| from + i as u8)),
    };
    s.chars().map(one).collect::<Option<Vec<u8>>>()
        .unwrap_or_else(|| [0xfe, 0xff].into_iter().chain(s.replace('\n', "\r").encode_utf16().flat_map(u16::to_be_bytes)).collect())
}
