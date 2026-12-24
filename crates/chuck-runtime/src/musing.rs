//! Reads what an AI thinks while it thinks it. A thought has all the time it
//! wants: no clock ends it, and no length. Two things do, because nothing
//! comes of them any more: going round in circles (the same words, the same
//! passage in slightly other words, or a list that only counts up), and
//! writing what is no language at all. Where it was still making sense is
//! kept, and it goes on from there.
//!
//! Weighing the same question twice, drafting a file again, a table, a list
//! in thirty languages, a page of numbers: that is work, and left alone.

use std::collections::{HashMap, HashSet, VecDeque};

/// Why a thought ends, and from where on it was worth nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Lost {
    /// Round in circles: where that began, and what came back.
    Circle { at: usize, what: String },
    /// No language, and no code either.
    Garbage { at: usize, what: String },
}

impl Lost {
    pub fn at(&self) -> usize {
        match self { Lost::Circle { at, .. } | Lost::Garbage { at, .. } => *at }
    }
}

/// How many words in a row make a passage.
const RUN: usize = 8;
/// A passage said again counts once in so many words: a table and a refrain say the same all the time.
const NEAR: usize = 40;
/// What is judged at a time.
const PAGE: usize = 2000;
/// Words to a sample that is held against what a language looks like.
const SAMPLE: usize = 400;

#[derive(Default)]
pub struct Watch {
    /// All of the thought.
    pub text: String,
    /// How far it has been read.
    read: usize,
    looked: usize,
    words: usize,
    /// Where the last passage nobody had read yet ended.
    fresh: usize,
    run: VecDeque<u64>,
    run_numbers: VecDeque<bool>,
    /// Passage -> (how often it came back, the word where that was counted last)
    seen: HashMap<u64, (u16, usize)>,
    /// The last page, word by word: (how often its passage had been there before, where it is, whether the word is a new one)
    page: VecDeque<(u16, usize, bool)>,
    /// How many of its passages were there three times before, and eight; how many of its words are new.
    often: [usize; 3],
    known: HashSet<u64>,
    sample: Sample,
    /// Samples in a row that were no language, and where the first began.
    bad: (u8, usize),
}

#[derive(Default)]
struct Sample {
    from: usize,
    counts: HashMap<u64, u16>,
    n: usize,
    /// Words with nothing but a space before them; those that changed the alphabet there.
    plain: usize,
    switched: usize,
    alphabets: [usize; 12],
    numbers: usize,
    last: usize,
    bytes: usize,
    broken: usize,
}

fn hash(s: impl Iterator<Item = char>) -> u64 {
    s.flat_map(char::to_lowercase).fold(0xcbf2_9ce4_8422_2325, |h, c| (h ^ c as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Which alphabet a letter is of (0: none, or a digit).
fn alphabet(c: char) -> usize {
    match c as u32 {
        0x41..=0x5a | 0x61..=0x7a | 0xc0..=0x24f | 0x1e00..=0x1eff => 1,
        0x370..=0x3ff | 0x1f00..=0x1fff => 2,
        0x400..=0x52f => 3,
        0x530..=0x58f | 0x10a0..=0x10ff | 0x1200..=0x139f => 4,
        0x590..=0x5ff => 5,
        0x600..=0x77f | 0x8a0..=0x8ff | 0xfb50..=0xfdff | 0xfe70..=0xfefe => 6,
        0x900..=0xdff => 7,
        0xe00..=0xfff | 0x1780..=0x17ff => 8,
        0x1100..=0x11ff | 0xac00..=0xd7af => 9,
        // (Chinese, and Japanese with it: one text)
        0x3040..=0x30ff | 0x3400..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x3ffff => 10,
        _ if c.is_alphabetic() => 11,
        _ => 0,
    }
}

impl Watch {
    /// More of the thought. Some: here it stopped being one.
    pub fn more(&mut self, piece: &str) -> Option<Lost> {
        self.text.push_str(piece);
        if self.text.len() < self.looked + 1024 {
            return None;
        }
        self.looked = self.text.len();
        self.look()
    }

    fn look(&mut self) -> Option<Lost> {
        if let Some(c) = crate::loops::thought(&self.text) {
            return Some(Lost::Circle { at: c.at, what: c.shown() });
        }
        // (the last word may still be on its way)
        let end = self.text.char_indices().rfind(|(_, c)| !c.is_alphanumeric() || alphabet(*c) == 10).map_or(0, |(i, c)| i + c.len_utf8()).max(self.read);
        let text = std::mem::take(&mut self.text);
        // (and one that never ends is none)
        let endless = text.len() - end > 12_000;
        let found = self.read_on(&text, end).or_else(|| endless.then(|| Lost::Garbage { at: end, what: text[end..].chars().take(60).collect::<String>() + "…" }));
        self.text = text;
        found.or_else(|| self.counting())
    }

    fn read_on(&mut self, text: &str, end: usize) -> Option<Lost> {
        let (mut at, mut found) = (self.read, None);
        let mut gap = at;
        while at < end && found.is_none() {
            let c = text[at..].chars().next()?;
            let kind = alphabet(c);
            // a word: letters and digits together, or one sign of a script that writes without spaces
            let len = if kind == 10 { c.len_utf8() } else {
                text[at..end].char_indices().find(|(_, c)| !(c.is_alphanumeric() || matches!(c, '_' | '\'' | '\u{300}'..='\u{36f}' | '\u{900}'..='\u{e7f}')) || alphabet(*c) == 10).map_or(end - at, |(i, _)| i)
            };
            if len == 0 {
                self.sample.broken += usize::from(c == '\u{fffd}' || c.is_control() && !matches!(c, '\n' | '\t' | '\r') || ('\u{e000}'..='\u{f8ff}').contains(&c));
                at += c.len_utf8();
                continue;
            }
            found = self.word(&text[at..at + len], &text[gap..at], at, kind);
            at += len;
            gap = at;
        }
        self.read = gap;
        // (nonsense is judged by the page: it begins with the last new paragraph of the first bad one)
        let found = found.map(|(from, circle)| match (circle, text[from..].char_indices().nth(6 * SAMPLE)) {
            (false, end) => (text[from..end.map_or(text.len(), |e| from + e.0)].rfind("\n\n").map_or(from, |i| from + i + 2), false),
            _ => (from, circle),
        });
        let what = |from: usize| text[from..].split_whitespace().take(24).collect::<Vec<_>>().join(" ");
        found.map(|(at, circle)| if circle { Lost::Circle { at, what: chuck_core::evidence::clip(&what(at), 200) } } else { Lost::Garbage { at, what: chuck_core::evidence::clip(&what(at), 200) } })
    }

    /// (where it went wrong, whether by going round)
    fn word(&mut self, w: &str, gap: &str, at: usize, kind: usize) -> Option<(usize, bool)> {
        let h = hash(w.chars());
        self.words += 1;
        self.run.push_back(h);
        if self.run.len() > RUN {
            self.run.pop_front();
        }
        let mut back = 0;
        // (rows of numbers look alike by nature)
        self.run_numbers.push_back(!w.contains(char::is_alphabetic));
        if self.run_numbers.len() > RUN {
            self.run_numbers.pop_front();
        }
        if self.run.len() == RUN && self.run_numbers.iter().filter(|n| **n).count() * 5 < RUN * 2 {
            let k = self.run.iter().fold(7u64, |a, b| (a.rotate_left(5) ^ b).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let now = self.words;
            let fresh = &mut self.fresh;
            let e = self.seen.entry(k).or_insert_with(|| { *fresh = at; (0, now) });
            if self.words - e.1 >= NEAR {
                *e = (e.0.saturating_add(1), self.words);
            }
            back = e.0;
        }
        // (a number is no new thought: who counts goes round, too)
        let new = !w.contains(|c: char| c.is_ascii_digit()) && self.known.insert(h);
        self.page.push_back((back, at, new));
        // the same passage for the fourth time, or for the ninth
        let of = |n: u16, new: bool| [usize::from(n >= 3), usize::from(n >= 8), usize::from(new)];
        let count = |o: &mut [usize; 3], x: [usize; 3], more: bool| for (o, x) in o.iter_mut().zip(x) { if more { *o += x } else { *o -= x } };
        count(&mut self.often, of(back, new), true);
        if self.page.len() > PAGE {
            let (n, _, new) = self.page.pop_front()?;
            count(&mut self.often, of(n, new), false);
        }
        // (one pattern filled in with other names each time is work: tests, records, a list of calls)
        if self.page.len() == PAGE && self.often[2] * 100 < PAGE && (self.often[0] * 10 >= PAGE * 8 || self.often[1] * 10 >= PAGE * 5) {
            // it began where the first of this page came round again
            return Some((self.page.iter().find(|(n, ..)| *n >= 3).map_or(at, |p| p.1).min(self.fresh), true));
        }
        self.sampled(h, w, gap, at, kind)
    }

    fn sampled(&mut self, h: u64, w: &str, gap: &str, at: usize, kind: usize) -> Option<(usize, bool)> {
        let s = &mut self.sample;
        if s.n == 0 {
            s.from = at;
        }
        s.n += 1;
        s.bytes += w.len();
        *s.counts.entry(h).or_default() += 1;
        s.alphabets[kind] += 1;
        s.numbers += usize::from(kind == 0 || w.contains(|c: char| c.is_ascii_digit()));
        let plain = gap == " " || gap.is_empty();
        s.plain += usize::from(plain);
        if kind > 0 {
            s.switched += usize::from(plain && s.last > 0 && kind != s.last);
            s.last = kind;
        }
        // (few words of endless length fill a sample too)
        if s.n < SAMPLE && !(s.bytes > 6000 && s.bytes > s.n * 60) {
            return None;
        }
        let s = std::mem::take(&mut self.sample);
        let mut counts: Vec<u16> = s.counts.values().copied().collect();
        counts.sort_unstable_by(|a, b| b.cmp(a));
        // every language, and every program, leans on a few words; nonsense doesn't
        let top: usize = counts.iter().take(10).map(|n| usize::from(*n)).sum();
        let many = s.alphabets[1..].iter().filter(|n| **n * 33 >= s.n).count();
        let bad = s.broken * 12 >= s.n
            || many >= 4 && s.switched * 4 >= s.n
            // (Chinese is counted by its signs, and has thousands)
            || s.n >= SAMPLE && top * 100 < s.n * 8 && s.plain * 10 >= s.n * 7 && s.alphabets[10] * 5 < s.n && s.numbers * 5 < s.n * 2
            || s.bytes > s.n * 60;
        self.bad = match (bad, self.bad.0) {
            (false, _) => (0, 0),
            (true, 0) => (1, s.from),
            (true, n) => (n + 1, self.bad.1),
        };
        (self.bad.0 >= 3).then_some((self.bad.1, false))
    }

    /// "Step 811: check the next one", "Step 812: check the next one"…
    fn counting(&self) -> Option<Lost> {
        const LINES: usize = 300;
        let shape = |l: &str| {
            let mut out = String::new();
            for c in l.trim().chars() {
                if !c.is_ascii_digit() { out.push(c) } else if !out.ends_with('#') { out.push('#') }
            }
            out
        };
        // (a row of data or a line of a program isn't said, it is made)
        let speaks = |s: &str| s.contains('#') && !s.ends_with([';', '{', '}', ',', ')', ']', '>']) && s.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() >= 3).count() >= 3;
        let lines: Vec<&str> = self.text.lines().rev().skip(1).filter(|l| !l.trim().is_empty()).take(LINES).collect();
        if lines.len() < LINES {
            return None;
        }
        let mut shapes: HashMap<String, usize> = HashMap::new();
        for l in &lines {
            *shapes.entry(shape(l)).or_default() += 1;
            if shapes.len() > 12 {
                return None;
            }
        }
        let mut top: Vec<(&String, &usize)> = shapes.iter().filter(|(s, _)| speaks(s)).collect();
        top.sort_by(|a, b| b.1.cmp(a.1));
        let same: usize = top.iter().take(3).map(|x| x.1).sum();
        if same * 20 < LINES * 19 {
            return None;
        }
        // back to where it began to count, and a few of them stay
        let is: Vec<&String> = top.iter().take(3).map(|x| x.0).collect();
        let mut at = self.text.len();
        let mut end = self.text.len();
        for l in self.text.split_inclusive('\n').rev() {
            end -= l.len();
            if !l.trim().is_empty() {
                if !is.contains(&&shape(l)) && at < self.text.len() {
                    break;
                }
                at = end;
            }
        }
        let some = self.text[at..].split_inclusive('\n').take(4).map(str::len).sum::<usize>();
        Some(Lost::Circle { at: at + some, what: chuck_core::evidence::clip(lines[0].trim(), 200) })
    }

    /// What it had worked out before it got lost there (or until now): the end of it, which is as far as it had come.
    pub fn sound(&self, lost: Option<&Lost>) -> &str {
        self.text[..lost.map_or(self.text.len(), |l| l.at().min(self.text.len()))].trim()
    }
}

/// A long thought, short enough to be read again: how it began, and most of all what it had come to.
pub fn gist(t: &str, most: usize) -> String {
    let t = t.trim();
    if t.len() <= most {
        return t.to_string();
    }
    let near = |mut i: usize| { while !t.is_char_boundary(i) { i += 1 } i };
    let (head, from) = (near(most / 6), near(t.len() - most * 5 / 6));
    // (cut where a paragraph ends, or at least a line)
    let head = t[..head].rfind("\n\n").or_else(|| t[..head].rfind('\n')).filter(|i| *i > head / 2).unwrap_or(head);
    let from = t[from..].find("\n\n").or_else(|| t[from..].find('\n')).filter(|i| *i < most / 4).map_or(from, |i| from + i);
    format!("{}\n\n[…]\n\n{}", t[..head].trim_end(), t[from..].trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gist_of_a_thought_is_its_beginning_and_what_it_came_to() {
        let t = (0..4000).map(|i| format!("Paragraph {i} says something, and that is that.\n\n")).collect::<String>();
        let g = gist(&t, 30_000);
        assert!(g.len() < 30_100 && g.starts_with("Paragraph 0 says") && g.ends_with("Paragraph 3999 says something, and that is that."), "{}", g.len());
        assert!(g.contains("that is that.\n\n[…]\n\nParagraph"));
        assert_eq!(gist(" short ", 100), "short");
        assert!(gist(&"漢字".repeat(9000), 10_000).len() < 10_100);
    }

    /// Fed as it comes over the line, a few letters at a time.
    fn think(t: &str) -> (Option<Lost>, usize, String) {
        let mut w = Watch::default();
        let c: Vec<char> = t.chars().collect();
        for (i, p) in c.chunks(7).enumerate() {
            if let Some(l) = w.more(&p.iter().collect::<String>()) {
                let sound = w.sound(Some(&l)).to_string();
                return (Some(l), i * 7, sound);
            }
        }
        (None, c.len(), String::new())
    }

    const GOOD: &str = "The lake is drawn as one big plane, and its colour comes from how deep it is there. First I need the height of the ground \
        under every point, so the shader can mix from the shore to the deep. The rod is a chain of twelve joints; the line hangs from its tip and pulls \
        on the last of them. When a fish bites, the pull goes up in jerks, and the player has to give line or it snaps at four kilos.\n\n";

    #[test]
    fn a_long_thought_is_left_alone_whatever_it_is_about() {
        // everything ever written about this program, its own source, and tables of numbers, each as one thought
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut all: Vec<(String, String)> = Vec::new();
        let mut dirs = vec![root.join("docs"), root.join("crates"), root.join("skills")];
        while let Some(d) = dirs.pop() {
            for p in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()) {
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| ["md", "rs", "py", "sh", "toml"].iter().any(|k| x == *k)) {
                    all.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap_or_default()));
                }
            }
        }
        all.sort();
        all.push(("the changelog".into(), std::fs::read_to_string(root.join("CHANGELOG.md")).unwrap_or_default().chars().take(400_000).collect()));
        assert!(all.len() > 200);
        // (a thought that long has many matters in it: they are read one after the other, too)
        let mut together = String::new();
        for (name, t) in &all {
            if t.len() < 600_000 {
                assert_eq!(think(t).0, None, "{name}");
            }
            if together.len() < 1_500_000 {
                together.push_str(t);
            }
        }
        assert_eq!(think(&together).0, None);
    }

    #[test]
    fn work_that_looks_alike_is_no_circle() {
        // a file drafted, looked over, and drafted again with changes
        let draft = |k: usize| (0..120).map(|i| format!("  function part{i}(x, y) {{ return this.at(x + {}, y) * {i}; }}\n", if i % 9 == k { k + 5 } else { 1 })).collect::<String>();
        let drafts = (0..3).map(|k| format!("Draft {k}, now with what was missing:\n{}\nThat still lacks something in part {k}.\n", draft(k))).collect::<String>();
        assert_eq!(think(&drafts).0, None);
        // a map of a level, drawn twice
        let grid = (0..60).map(|r| (0..40).map(|c| if (r * 7 + c * 3) % 11 == 0 { "1, " } else { "0, " }).collect::<String>() + "\n").collect::<String>();
        assert_eq!(think(&format!("{GOOD}{grid}\nThe same with a door:\n{grid}")).0, None);
        // a sum worked through line by line, a list of names, words in many languages
        let sum = (1..400).map(|i| format!("{i}. {} + {} = {}, carry {}\n", i * 37, i * 91, i * 128, i % 10)).collect::<String>();
        assert_eq!(think(&sum).0, None);
        let names = (0..3000u64).map(|i| format!("{}{}", ["Mar", "Lu", "Ka", "Be", "To", "Iv"][(i % 6) as usize], hash(i.to_string().chars()) % 100_000)).collect::<Vec<_>>();
        assert_eq!(think(&names.join(", ")).0, None);
        assert_eq!(think(&names.join("\n")).0, None);
        let tongues = [("Arabic", "مرحبا بك"), ("Hebrew", "ברוך הבא"), ("Greek", "καλώς ήρθατε"), ("Russian", "добро пожаловать"), ("Hindi", "स्वागत है"), ("Thai", "ยินดีต้อนรับ"), ("Korean", "환영합니다"), ("Chinese", "欢迎"), ("English", "welcome")];
        let table = (0..120).map(|i| format!("Key {i}:\n{}", tongues.iter().map(|(n, w)| format!("  {n}: \"{w} {}\"\n", i * 3)).collect::<String>())).collect::<String>();
        assert_eq!(think(&table).0, None);
        // a thought in Chinese with the names of functions in it
        let signs: Vec<char> = "的一是不了在人有我他这个们中来上大为和国地到以说时要就出会可也你对生能而子那得于着下自之年过发后作里用道行所然家种事成方多经么去法学如都同现当没动面起看定天分还进好小部其些主样理心她本前开但因只从想实".chars().collect();
        let mut at = 7usize;
        let mut sign = || { at = at.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff; let r = (at >> 8) % 10_000; signs[r * r / 10_000 * signs.len() / 10_000] };
        let long = (0..900).map(|i| format!("{} {} {}，{}。{}", (0..9).map(|_| sign()).collect::<String>(), ["render", "state", "update()"][i % 3], (0..7).map(|_| sign()).collect::<String>(),
            (0..11).map(|_| sign()).collect::<String>(), if i % 7 == 0 { "\n\n" } else { "" })).collect::<String>();
        assert_eq!(think(&long).0, None);
        // coming back to one question a few times is how it is settled
        let weighing = (0..12).map(|i| format!("Wait, what about the line in case {i}? {GOOD}So for {} metres of line and wind {i} the pull is {}. That holds.\n", i * 11, i * 17)).take(3).collect::<String>();
        assert_eq!(think(&weighing).0, None);
    }

    #[test]
    fn going_round_in_circles_is_noticed_and_what_was_good_is_kept() {
        let before = format!("{GOOD}So the rod comes first.\n\n");
        // the same words again and again; the same page again and again; the same thought in slightly other words
        let page = (0..40).map(|i| format!("Then I look at point {i} of the plan, which is about the {} of the boat and the water around it. ", ["bow", "keel", "oar", "rope", "deck"][i % 5])).collect::<String>();
        let other = |i: usize| format!("{} maybe the reel should turn the other way, so that the line comes in when the wheel goes down. But then the drag is wrong {}. \
            Let me think about the reel again. ", ["Hmm,", "Wait,", "Actually,", "But no,", "OK so"][i % 5], ["once more", "again", "there", "as well"][i % 4]);
        let cases: Vec<(&str, String)> = vec![
            ("words", "But wait, is that right? ".repeat(400)),
            ("pages", page.repeat(9)),
            ("nearly the same", (0..200).map(other).collect()),
            ("counting", (1..900).map(|i| format!("Step {i}: check the next fish in the lake.\n")).collect()),
            ("counting in pairs", (1..900).map(|i| format!("Fish {i}: is it in the lake?\nYes, fish {i} is in the lake.\n\n")).collect()),
        ];
        for (name, more) in cases {
            let (lost, after, sound) = think(&format!("{before}{more}"));
            let Some(Lost::Circle { what, .. }) = &lost else { panic!("{name}: {lost:?}") };
            assert!(!what.is_empty() && what.len() < 260, "{name}: {what}");
            assert!(after < before.len() + 40_000, "{name}: only after {after}");
            assert!(sound.starts_with("The lake is drawn") && sound.contains("So the rod comes first."), "{name}: {sound}");
            assert!(sound.len() < before.len() + 16_000, "{name}: {} letters kept", sound.len());
        }
    }

    #[test]
    fn what_is_no_language_is_noticed_too() {
        let mut d = 88172645463325252u64;
        let mut dice = move |n: usize| { d ^= d << 13; d ^= d >> 7; d ^= d << 17; (d % n as u64) as usize };
        let bits = ["ing", "tor", "ви", "ση", "الم", "浩荡", "ป", "ment", ".set", "ност", "ة", "kar", "글", "ध्य", "ex", "qu", "ло", "ία", "น้ำ", "שלו", "pre", "ist", "하", "को", "ura", "zz", "от", "και", "في"];
        let salad: String = (0..9000).map(|_| format!("{}{} ", bits[dice(bits.len())], if dice(3) == 0 { bits[dice(bits.len())] } else { "" })).collect();
        let words: String = (0..9000).map(|_| (0..2 + dice(3)).map(|_| bits[[0, 1, 7, 11, 14, 15, 20, 21, 24][dice(9)]]).collect::<String>() + ["", "", "x7"][dice(3)] + ["um", "ax", "olf", "ib", "etr", "y"][dice(6)] + " ").collect();
        let endless: String = (0..60_000).map(|_| char::from(b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"[dice(62)])).collect();
        for (name, more) in [("alphabets", salad), ("words", words), ("no words", endless), ("broken", "a \u{fffd}\u{fffd} b \u{fffd} c ".repeat(9) + &(0..5000).map(|i| format!("\u{fffd}{i} x{i}\u{fffd} ")).collect::<String>())] {
            let (lost, after, sound) = think(&format!("{}So the rod comes first.\n\n{more}", GOOD.repeat(2)));
            let Some(l) = &lost else { panic!("{name}") };
            assert!(after < 40_000, "{name}: only after {after}");
            assert!(sound.contains("So the rod comes first.") && sound.len() < 6_000 || matches!(l, Lost::Circle { .. }), "{name}: {} {l:?}", sound.len());
        }
    }
}
