//! Letters in a PDF: Helvetica for what every reader has, a font of this
//! computer (only the letters used) for all others.

use super::{dict, name, number, Obj, Pdf};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Helvetica's widths, from the space to the tilde.
const WIDE: [u16; 95] = [278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584];

/// What Windows puts from 0x80 to 0x9f (a dot: nothing).
const HIGH: &str = "€.‚ƒ„…†‡ˆ‰Š‹Œ.Ž..‘’“”•–—˜™š›œ.žŸ";

fn win(c: char) -> Option<u8> {
    match c {
        ' '..='~' | '¡'..='ÿ' => Some(c as u32 as u8),
        '\u{a0}' | '\u{202f}' | '\u{2009}' => Some(b' '),
        '\u{2011}' | '\u{2212}' => Some(b'-'),
        c => HIGH.chars().position(|h| h == c).map(|i| 0x80 + i as u8),
    }
}

/// The letter an accent stands on, for its width.
fn plain(c: char) -> char {
    const FROM: &str = "ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖØÙÚÛÜÝàáâãäåçèéêëìíîïñòóôõöøùúûüýÿŠŽšžŸ";
    const TO: &str = "AAAAAACEEEEIIIINOOOOOOUUUUYaaaaaaceeeeiiiinoooooouuuuyySZszY";
    FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c)
}

/// Letters that join or run from right to left: they have to be set by a reader that knows how.
pub fn joined(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x590..=0x8ff | 0x900..=0x109f | 0x1780..=0x17ff | 0xfb1d..=0xfdff | 0xfe70..=0xfeff))
}

/// A font file: where its parts are, and what of it was used.
pub struct File {
    b: Vec<u8>,
    tables: BTreeMap<[u8; 4], (usize, usize)>,
    letters: BTreeMap<u32, u16>,
    em: f64,
    used: RefCell<BTreeMap<u16, char>>,
}

impl File {
    fn two(&self, at: usize) -> usize {
        self.b.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize)
    }

    fn four(&self, at: usize) -> usize {
        self.two(at) << 16 | self.two(at + 2)
    }

    fn open(b: Vec<u8>) -> Option<File> {
        let mut f = File { b, tables: BTreeMap::new(), letters: BTreeMap::new(), em: 1000.0, used: RefCell::default() };
        let at = if f.b.starts_with(b"ttcf") { f.four(12) } else { 0 };
        for i in 0..f.two(at + 4) {
            let e = at + 12 + i * 16;
            let k: [u8; 4] = f.b.get(e..e + 4)?.try_into().ok()?;
            let (from, long) = (f.four(e + 8), f.four(e + 12));
            f.b.get(from..from.checked_add(long)?)?;
            f.tables.insert(k, (from, long));
        }
        if [b"glyf", b"loca", b"hmtx", b"hhea", b"maxp", b"head", b"cmap"].iter().any(|k| !f.tables.contains_key(*k)) {
            return None;
        }
        let (head, cmap) = (f.tables[b"head"].0, f.tables[b"cmap"].0);
        f.em = (f.two(head + 18) as f64).max(16.0);
        let mut letters = BTreeMap::new();
        for i in 0..f.two(cmap + 2) {
            let e = cmap + 4 + i * 8;
            if !matches!((f.two(e), f.two(e + 2)), (0, _) | (3, 1) | (3, 10)) {
                continue;
            }
            let s = cmap + f.four(e + 4);
            match f.two(s) {
                4 => {
                    let n = f.two(s + 6) / 2;
                    for k in 0..n {
                        let (to, from) = (f.two(s + 14 + k * 2), f.two(s + 16 + n * 2 + k * 2));
                        let (add, at) = (f.two(s + 16 + n * 4 + k * 2), s + 16 + n * 6 + k * 2);
                        for c in from..=to.min(0xfffe) {
                            let g = match f.two(at) { 0 => (c + add) & 0xffff, r => match f.two(at + r + (c - from) * 2) { 0 => 0, g => (g + add) & 0xffff } };
                            if g > 0 {
                                letters.insert(c as u32, g as u16);
                            }
                        }
                    }
                }
                12 => for k in 0..f.four(s + 12).min(100_000) {
                    let g = s + 16 + k * 12;
                    let (from, to, first) = (f.four(g), f.four(g + 4), f.four(g + 8));
                    for c in from..=to.min(0x10ffff).min(from + 70_000) {
                        letters.insert(c as u32, (first + c - from) as u16);
                    }
                },
                _ => {}
            }
        }
        f.letters = letters;
        Some(f)
    }

    fn has(&self, s: &str) -> bool {
        s.chars().all(|c| c.is_whitespace() || self.letters.contains_key(&(c as u32)))
    }

    fn width(&self, g: u16) -> f64 {
        let n = self.two(self.tables[b"hhea"].0 + 34).max(1);
        self.two(self.tables[b"hmtx"].0 + (g as usize).min(n - 1) * 4) as f64 * 1000.0 / self.em
    }

    fn glyph(&self, g: u16) -> (usize, usize) {
        let (loca, long) = (self.tables[b"loca"].0, self.two(self.tables[b"head"].0 + 50) == 1);
        let at = |g: usize| if long { self.four(loca + g * 4) } else { self.two(loca + g * 2) * 2 };
        let (from, to) = (at(g as usize), at(g as usize + 1));
        let most = self.tables[b"glyf"].1;
        (from.min(most), to.clamp(from.min(most), most))
    }

    /// The font with only the letters used in it (the others are there, and empty).
    fn small(&self) -> Vec<u8> {
        let glyf = self.tables[b"glyf"].0;
        let mut keep: BTreeSet<u16> = self.used.borrow().keys().copied().chain([0]).collect();
        let mut todo: Vec<u16> = keep.iter().copied().collect();
        while let Some(g) = todo.pop() {
            let (from, to) = self.glyph(g);
            let mut at = glyf + from + 10;
            // one put together from others needs those, too
            if to > from && self.two(glyf + from) >= 0x8000 {
                while at + 4 <= glyf + to {
                    let (flags, part) = (self.two(at), self.two(at + 2) as u16);
                    if keep.insert(part) {
                        todo.push(part);
                    }
                    at += 4 + if flags & 1 != 0 { 4 } else { 2 } + if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
                    if flags & 0x20 == 0 {
                        break;
                    }
                }
            }
        }
        let names: Vec<&[u8; 4]> = [b"cvt ", b"fpgm", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp", b"prep"].into_iter().filter(|k| self.tables.contains_key(*k)).collect();
        let n = names.len() as u16;
        let two = (1u16..16).take_while(|i| 1u16 << i <= n).last().unwrap_or(0);
        let most = 16u16 << two;
        let mut o = [&[0, 1, 0, 0][..], &n.to_be_bytes(), &most.to_be_bytes(), &two.to_be_bytes(), &(n * 16 - most).to_be_bytes()].concat();
        let mut body: Vec<u8> = Vec::new();
        for k in names {
            let (from, long) = self.tables[k];
            let mut t = self.b[from..from + long].to_vec();
            if k == b"glyf" {
                let mut only = vec![0; long];
                for g in &keep {
                    let (a, z) = self.glyph(*g);
                    only[a..z].copy_from_slice(&t[a..z]);
                }
                t = only;
            }
            while !t.len().is_multiple_of(4) {
                t.push(0);
            }
            let sum = t.as_chunks::<4>().0.iter().fold(0u32, |s, c| s.wrapping_add(u32::from_be_bytes([c[0], c[1], c[2], c[3]])));
            o.extend(k);
            o.extend(sum.to_be_bytes());
            o.extend((12 + n as u32 * 16 + body.len() as u32).to_be_bytes());
            o.extend((long as u32).to_be_bytes());
            body.extend(t);
        }
        o.extend(body);
        o
    }
}

#[derive(Clone)]
pub struct Font {
    /// The thing it is in the PDF.
    pub at: u32,
    file: Option<Rc<File>>,
}

impl Font {
    /// How wide it is, set in one point.
    pub fn width(&self, s: &str) -> f64 {
        s.chars().map(|c| match &self.file {
            Some(f) => f.letters.get(&(c as u32)).map_or(278.0, |g| f.width(*g)),
            None => match plain(c) as u32 { c @ 32..=126 => WIDE[c as usize - 32] as f64, _ => match c { '—' | '…' | '™' | '‰' | 'Œ' | 'Æ' => 1000.0, '‘' | '’' | '‚' => 222.0, '“' | '”' | '„' | '·' => 333.0, _ => 556.0 } },
        }).sum::<f64>() / 1000.0
    }

    /// The words as this font's own string.
    pub fn show(&self, s: &str) -> String {
        match &self.file {
            Some(f) => {
                let mut used = f.used.borrow_mut();
                let g = s.chars().map(|c| {
                    let g = f.letters.get(&(c as u32)).copied().unwrap_or_else(|| f.letters.get(&32).copied().unwrap_or(0));
                    used.insert(g, c);
                    format!("{g:04X}")
                }).collect::<String>();
                format!("<{g}>")
            }
            None => String::from_utf8(super::string(&s.chars().filter_map(win).collect::<Vec<_>>())).unwrap_or_default(),
        }
    }
}

/// The fonts of one change.
#[derive(Default)]
pub struct Fonts {
    all: Vec<Font>,
}

impl Fonts {
    /// One that has all these letters.
    pub fn of(&mut self, pdf: &mut Pdf, s: &str) -> Result<Font, String> {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        let easy = s.chars().all(|c| win(c).is_some());
        if let Some(f) = self.all.iter().find(|f| match &f.file { Some(f) => !easy && f.has(&s), None => easy }) {
            return Ok(f.clone());
        }
        let file = if easy { None } else { Some(Rc::new(on_this_computer(&s).ok_or_else(|| format!("no font on this computer has all the letters of {s:?} (install fonts-noto or fonts-dejavu)"))?)) };
        self.all.push(Font { at: pdf.reserve(), file });
        Ok(self.all[self.all.len() - 1].clone())
    }

    /// Everything is written: the fonts themselves.
    pub fn finish(self, pdf: &mut Pdf) {
        for f in self.all {
            let Some(file) = &f.file else {
                pdf.put(f.at, Obj::Dict(dict! { "Type": name("Font"), "Subtype": name("Type1"), "BaseFont": name("Helvetica"), "Encoding": name("WinAnsiEncoding") }));
                continue;
            };
            let small = file.small();
            let n = |k: &[u8; 4], at: usize| file.two(file.tables[k].0 + at) as u16 as i16 as f64 * 1000.0 / file.em;
            let i = |x: f64| Obj::Int(x as i64);
            let own = name("CHUCKP+Letters");
            let data = pdf.stream(dict! { "Length1": Obj::Int(small.len() as i64) }, &small);
            let about = pdf.add(Obj::Dict(dict! { "Type": name("FontDescriptor"), "FontName": own.clone(), "Flags": Obj::Int(4), "ItalicAngle": Obj::Int(0), "StemV": Obj::Int(80),
                "FontBBox": Obj::Arr([36, 38, 40, 42].map(|at| i(n(b"head", at))).to_vec()), "Ascent": i(n(b"hhea", 4)), "Descent": i(n(b"hhea", 6)), "CapHeight": Obj::Int(700), "FontFile2": data }));
            let used = file.used.borrow();
            let wide = Obj::Arr(used.keys().flat_map(|g| [Obj::Int(*g as i64), Obj::Arr(vec![i(file.width(*g))])]).collect());
            let inner = pdf.add(Obj::Dict(dict! { "Type": name("Font"), "Subtype": name("CIDFontType2"), "BaseFont": own.clone(), "CIDToGIDMap": name("Identity"), "FontDescriptor": about, "W": wide,
                "CIDSystemInfo": Obj::Dict(dict! { "Registry": Obj::Str(b"Adobe".to_vec()), "Ordering": Obj::Str(b"Identity".to_vec()), "Supplement": Obj::Int(0) }) }));
            // (so that the words can be found and copied)
            let mut map = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Letters def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
            let list: Vec<(&u16, &char)> = used.iter().collect();
            for part in list.chunks(100) {
                map += &format!("{} beginbfchar\n", part.len());
                for (g, c) in part {
                    map += &format!("<{g:04X}> <{}>\n", c.encode_utf16(&mut [0; 2]).iter().map(|u| format!("{u:04X}")).collect::<String>());
                }
                map += "endbfchar\n";
            }
            map += "endcmap CMapName currentdict /CMap defineresource pop end end\n";
            let words = pdf.stream(vec![], map.as_bytes());
            pdf.put(f.at, Obj::Dict(dict! { "Type": name("Font"), "Subtype": name("Type0"), "BaseFont": own, "Encoding": name("Identity-H"), "DescendantFonts": Obj::Arr(vec![inner]), "ToUnicode": words }));
        }
    }
}

fn on_this_computer(s: &str) -> Option<File> {
    // (Windows has them all in two folders, and no program to ask: which letters one has is looked up in itself below)
    #[cfg(windows)]
    let list = [("WINDIR", "Fonts"), ("LOCALAPPDATA", "Microsoft/Windows/Fonts")].iter().filter_map(|(v, d)| std::fs::read_dir(std::path::Path::new(&std::env::var_os(v)?).join(d)).ok()).flatten().flatten()
        .map(|e| format!("{}|\n", e.path().display())).collect::<String>().into_bytes();
    #[cfg(unix)]
    let need: BTreeSet<u32> = s.chars().filter(|c| !c.is_whitespace()).map(|c| c as u32).collect();
    #[cfg(unix)]
    let set = need.iter().map(|c| format!("{c:x}")).collect::<Vec<_>>().join(" ");
    #[cfg(unix)]
    let list = crate::see::tool("fc-list", &[&format!(":charset={set}"), "file", "style"], 20).ok()?;
    let mut files: Vec<(usize, String)> = String::from_utf8_lossy(&list).lines().filter_map(|l| {
        // (there a name has a `:` in it, after its drive)
        let (f, rest) = l.split_once(if cfg!(windows) { '|' } else { ':' })?;
        let low = f.to_lowercase();
        if !low.ends_with(".ttf") && !low.ends_with(".ttc") {
            return None;
        }
        let good = ["liberationsans-regular", "arial.ttf", "dejavusans.ttf", "notosans-regular", "freesans.ttf", "sans"].iter().position(|g| low.contains(g)).unwrap_or(6);
        let odd = ["bold", "italic", "oblique", "light", "thin", "black", "condensed", "mono", "medium"].iter().any(|w| low.contains(w) || rest.to_lowercase().contains(w));
        Some((good + if odd { 10 } else { 0 }, f.to_string()))
    }).collect();
    files.sort();
    files.into_iter().take(20).find_map(|(_, f)| File::open(std::fs::read(f).ok()?).filter(|f| f.has(s)))
}

/// Words on one line, from here on: the way of the line and what is up are given, for a page that lies on its side.
pub fn line(f: &Font, called: &str, size: f64, colour: &str, along: (f64, f64), up: (f64, f64), at: (f64, f64), s: &str) -> String {
    format!("BT {colour} /{called} {} Tf {} Tm {} Tj ET\n", number(size), [along.0, along.1, up.0, up.1, at.0, at.1].map(number).join(" "), f.show(s))
}
