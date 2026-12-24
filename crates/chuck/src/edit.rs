//! The line you type in a terminal: moving about in it, taking words out and
//! putting them back, what was typed before, and pastes, which are one thing
//! however many lines they have. Only the text and the keys; `tty` has the
//! terminal.

use unicode_width::UnicodeWidthChar;

/// A character, or a long paste kept as one thing (shown as "[pasted: 80 lines]").
#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Char(char),
    Pasted(String),
}

impl Bit {
    fn is_word(&self) -> bool {
        matches!(self, Bit::Char(c) if c.is_alphanumeric() || *c == '_')
    }

    /// As it is drawn.
    fn shown(&self) -> String {
        match self {
            Bit::Char('\t') => "    ".into(),
            Bit::Char(c) => c.to_string(),
            Bit::Pasted(t) => {
                let n = t.lines().count();
                if n > 1 { format!("[pasted: {n} lines]") } else { format!("[pasted: {} characters]", t.chars().count()) }
            }
        }
    }
}

/// How many columns a text takes; colours take none.
pub fn width(s: &str) -> usize {
    let (mut n, mut it) = (0, s.chars());
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            it.by_ref().skip(1).find(|c| ('@'..='~').contains(c));
        } else {
            n += c.width().unwrap_or(0);
        }
    }
    n
}

/// The words of what a program printed: no colours, nothing that moves the cursor.
pub fn plain(s: &str) -> String {
    let (mut o, mut it) = (String::new(), s.chars());
    while let Some(c) = it.next() {
        match c {
            '\u{1b}' if it.as_str().starts_with('[') => { it.by_ref().skip(1).find(|c| ('@'..='~').contains(c)); }
            '\t' => o.push(' '),
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o.trim().to_string()
}

/// What a key came to.
#[derive(Debug, PartialEq)]
pub enum Did {
    /// The text or the place in it.
    Changed,
    /// Return: this was said.
    Sent(String),
    /// Ctrl-D on an empty line.
    End,
    /// Ctrl-C.
    Stop,
    /// Ctrl-Z.
    Suspend,
    /// Ctrl-L.
    Clear,
    /// Tab.
    Complete,
}

/// What is drawn: the rows, and where the cursor is in them.
#[derive(Debug, PartialEq)]
pub struct Drawn {
    pub rows: Vec<String>,
    pub row: usize,
    pub col: usize,
}

#[derive(Default)]
pub struct Editor {
    text: Vec<Bit>,
    at: usize,
    taken: Vec<Bit>,
    /// Bytes that don't make a key yet.
    rest: Vec<u8>,
    /// Inside a paste.
    pasting: bool,
    /// This terminal says where a paste begins and ends.
    pub says_paste: bool,
    /// The last thing typed is last.
    pub before: Vec<String>,
    /// Where in `before` it is, and what was being typed.
    looking: Option<(usize, Vec<Bit>)>,
    /// The columns there are, and those the prompt takes (as last drawn).
    wide: (usize, usize),
}

const INDENT: usize = 2;
const PASTE_ENDS: &[u8] = b"\x1b[201~";

fn bits(t: &str) -> Vec<Bit> {
    // (a paste brings its own line ends, and must bring nothing that moves the cursor)
    let t: String = t.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    if t.lines().count() > 6 || t.chars().count() > 600 { vec![Bit::Pasted(t)] } else { t.chars().map(Bit::Char).collect() }
}

impl Editor {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// It is in the middle of a key (or a paste).
    pub fn waits(&self) -> bool {
        self.pasting || !self.rest.is_empty()
    }

    pub fn whole(&self) -> String {
        self.text.iter().map(|b| match b {
            Bit::Char(c) => c.to_string(),
            Bit::Pasted(t) => t.clone(),
        }).collect()
    }

    /// Put it away, for something else to be typed.
    pub fn take(&mut self) -> Vec<Bit> {
        (self.at, self.looking) = (0, None);
        std::mem::take(&mut self.text)
    }

    pub fn put(&mut self, t: Vec<Bit>) {
        (self.at, self.text, self.looking) = (t.len(), t, None);
    }

    /// Have this typed, whatever was.
    pub fn typed(&mut self, t: &str) {
        self.put(bits(t));
    }

    fn insert(&mut self, t: Vec<Bit>) {
        let n = t.len();
        self.text.splice(self.at..self.at, t);
        self.at += n;
    }

    /// This was typed. (A key or a letter may arrive in pieces.)
    pub fn more(&mut self, typed: &[u8]) {
        self.rest.extend_from_slice(typed);
    }

    /// What the next key of it came to. None: that was all, so far.
    pub fn next(&mut self) -> Option<Did> {
        loop {
            if self.pasting {
                let end = self.rest.windows(PASTE_ENDS.len()).position(|w| w == PASTE_ENDS)?;
                let t = self.rest.drain(..end + PASTE_ENDS.len()).take(end).collect::<Vec<u8>>();
                self.pasted(&t);
                return Some(Did::Changed);
            }
            let (key, n) = key(&self.rest)?;
            self.rest.drain(..n);
            if let Some(d) = self.press(key) {
                return Some(d);
            }
        }
    }

    /// Nothing more came: what is there of a key was all of it.
    pub fn settle(&mut self) {
        let t = std::mem::take(&mut self.rest);
        if self.pasting {
            self.pasted(&t);
        }
    }

    fn pasted(&mut self, t: &[u8]) {
        self.pasting = false;
        let t = String::from_utf8_lossy(t).into_owned();
        self.insert(bits(t.trim_end_matches(['\n', '\r'])));
    }

    fn press(&mut self, k: Key) -> Option<Did> {
        use Key::*;
        match k {
            // (a paste, from a terminal that doesn't say so; a key of its own right after it, like Ctrl-C, is no paste)
            Return if !self.says_paste && self.rest.first().is_some_and(|b| *b >= b' ' || matches!(b, b'\n' | b'\r' | b'\t')) => self.insert(vec![Bit::Char('\n')]),
            Return => {
                let t = self.whole().trim().to_string();
                self.take();
                return Some(Did::Sent(t));
            }
            Line => self.insert(vec![Bit::Char('\n')]),
            Letter(c) => self.insert(vec![Bit::Char(c)]),
            Paste => {
                (self.pasting, self.says_paste) = (true, true);
                return None;
            }
            Left => self.at = self.left(self.at),
            Right => self.at = self.right(self.at),
            WordLeft => self.at = self.word_left(),
            WordRight => self.at = self.word_right(),
            Home => self.at = self.text[..self.at].iter().rposition(|b| *b == Bit::Char('\n')).map_or(0, |i| i + 1),
            End => self.at = self.line_end(),
            Up => self.vertical(true),
            Down => self.vertical(false),
            Back => {
                let from = self.left(self.at);
                self.text.drain(from..self.at);
                self.at = from;
            }
            Delete => {
                let to = self.right(self.at);
                self.text.drain(self.at..to);
            }
            WordBack => self.cut(self.word_left(), self.at),
            WordDelete => self.cut(self.at, self.word_right()),
            CutBefore => self.cut(0, self.at),
            CutAfter => self.cut(self.at, self.line_end()),
            Yank => self.insert(self.taken.clone()),
            CtrlD if self.text.is_empty() => return Some(Did::End),
            CtrlD => return self.press(Delete),
            CtrlC => return Some(Did::Stop),
            CtrlZ => return Some(Did::Suspend),
            CtrlL => return Some(Did::Clear),
            Tab => return Some(Did::Complete),
            Unknown => return None,
        }
        Some(Did::Changed)
    }

    /// One letter back: with the accents on it, and an emoji of several parts as one.
    fn left(&self, mut i: usize) -> usize {
        while i > 0 {
            i -= 1;
            if !self.joined(i) {
                break;
            }
        }
        i
    }

    fn right(&self, mut i: usize) -> usize {
        while i < self.text.len() {
            i += 1;
            if !self.joined(i) {
                break;
            }
        }
        i
    }

    /// What is at `i` belongs to what is before it.
    fn joined(&self, i: usize) -> bool {
        let zero = |b: Option<&Bit>| matches!(b, Some(Bit::Char(c)) if !matches!(c, '\n' | '\t') && c.width() == Some(0));
        i > 0 && (zero(self.text.get(i)) || i < self.text.len() && self.text[i - 1] == Bit::Char('\u{200d}'))
    }

    fn word_left(&self) -> usize {
        let i = self.text[..self.at].iter().rposition(Bit::is_word).unwrap_or(0);
        self.text[..i].iter().rposition(|b| !b.is_word()).map_or(0, |i| i + 1)
    }

    fn word_right(&self) -> usize {
        let t = &self.text;
        let i = (self.at..t.len()).find(|i| t[*i].is_word()).unwrap_or(t.len());
        (i..t.len()).find(|i| !t[*i].is_word()).unwrap_or(t.len())
    }

    fn line_end(&self) -> usize {
        self.text[self.at..].iter().position(|b| *b == Bit::Char('\n')).map_or(self.text.len(), |i| self.at + i)
    }

    fn cut(&mut self, from: usize, to: usize) {
        if from < to {
            self.taken = self.text.drain(from..to).collect();
            self.at = from;
        }
    }

    /// A row up or down in it; past its first or last row, what was typed before or after.
    fn vertical(&mut self, up: bool) {
        let places = self.places();
        let (row, col) = places[self.at];
        let last = places.last().map_or(0, |p| p.0);
        if if up { row > 0 } else { row < last } {
            let to = if up { row - 1 } else { row + 1 };
            let in_row = || (0..places.len()).filter(|i| places[*i].0 == to && !self.joined(*i));
            if let Some(i) = in_row().rfind(|i| places[*i].1 <= col).or_else(|| in_row().next()) {
                self.at = i;
            }
            return;
        }
        let now = self.looking.as_ref().map_or(self.before.len(), |l| l.0);
        let to = if up { now.checked_sub(1) } else { Some(now + 1).filter(|t| *t <= self.before.len()) };
        let Some(to) = to else { return };
        let was = self.looking.take().map_or_else(|| self.text.clone(), |l| l.1);
        let t = if to == self.before.len() { was.clone() } else { bits(&self.before[to]) };
        (self.at, self.text) = (t.len(), t);
        if to < self.before.len() {
            self.looking = Some((to, was));
        }
    }

    /// Where each thing in it is drawn, and (last) where the next would be.
    fn places(&self) -> Vec<(usize, usize)> {
        let (cols, prompt) = self.wide;
        let cols = cols.max(INDENT + 4);
        let (mut row, mut col, mut at) = (0, prompt, Vec::with_capacity(self.text.len() + 1));
        for b in &self.text {
            if *b == Bit::Char('\n') {
                at.push((row, col));
                (row, col) = (row + 1, INDENT);
                continue;
            }
            let w = width(&b.shown()).min(cols - INDENT - 1);
            if col + w >= cols {
                (row, col) = (row + 1, INDENT);
            }
            at.push((row, col));
            col += w;
        }
        at.push((row, col));
        at
    }

    /// It, in a terminal of so many columns and rows, after `prompt`.
    pub fn draw(&mut self, prompt: &str, (cols, rows): (usize, usize), color: bool) -> Drawn {
        self.wide = (cols, width(prompt));
        let places = self.places();
        let mut out = vec![prompt.to_string()];
        for (b, (row, _)) in self.text.iter().zip(&places) {
            while out.len() <= *row {
                out.push(" ".repeat(INDENT));
            }
            match b {
                Bit::Char('\n') => {}
                Bit::Char(_) => out[*row].push_str(&b.shown()),
                Bit::Pasted(_) => {
                    let s: String = b.shown().chars().take(cols.saturating_sub(INDENT + 1).max(1)).collect();
                    out[*row].push_str(&if color { format!("\x1b[2m{s}\x1b[0m") } else { s });
                }
            }
        }
        let (row, col) = places[self.at];
        while out.len() <= places[places.len() - 1].0 {
            out.push(" ".repeat(INDENT));
        }
        // (more of it than the terminal has rows: the part the cursor is in)
        let room = rows.saturating_sub(1).max(1);
        let top = (row + 1).saturating_sub(room);
        let rows = out.into_iter().skip(top).take(room).collect();
        Drawn { rows, row: row - top, col }
    }

    /// Finish the name of a file after an @, of which `long` letters stand there. -> what to choose from
    fn name(&mut self, folder: &std::path::Path, long: usize, typed: &str) -> Vec<String> {
        use chuck_tools::named;
        let all = if typed.starts_with(['/', '~']) || typed.starts_with("..") { vec![] } else { named::names(folder, std::time::Duration::from_millis(900)) };
        let found = named::matching(&all, folder, typed, 41);
        let Some(first) = found.first() else { return vec![] };
        // (as far as they are all the same, when that is more than what is there)
        let same = found.iter().skip(1).fold(first.as_str(), |a, b| &a[..a.char_indices().zip(b.chars()).find(|((_, x), y)| x != y).map_or(a.len().min(b.len()), |((i, _), _)| i)]);
        let one = found.len() == 1;
        if !one && !(same.len() > typed.len() && same.to_lowercase().starts_with(&typed.to_lowercase())) {
            return found;
        }
        // (into a folder it goes on)
        let put = named::written(same);
        let put = if one && !same.ends_with('/') { put + " " } else { put.trim_end_matches('"').to_string() };
        self.text.drain(self.at - long..self.at);
        self.at -= long;
        self.insert(put.chars().filter(|c| !c.is_control()).map(Bit::Char).collect());
        vec![]
    }

    /// Finish what is being typed from what there is. -> what to choose from,
    /// when that doesn't say which.
    pub fn complete(&mut self, folder: &std::path::Path, commands: &[&str]) -> Vec<String> {
        let before: String = self.text[..self.at].iter().map(|b| if let Bit::Char(c) = b { *c } else { ' ' }).collect();
        if let Some((at, typed)) = chuck_tools::named::typing(&before, before.len()) {
            return self.name(folder, before[at..].chars().count(), typed);
        }
        let word = before.rsplit(char::is_whitespace).next().unwrap_or("").to_string();
        let mut found: Vec<String> = vec![];
        if before.starts_with('/') && before == word && !word[1..].contains('/') {
            found = commands.iter().filter(|c| c.starts_with(&word)).map(|c| format!("{c} ")).collect();
        }
        if found.is_empty() && !word.is_empty() {
            let (dir, name) = word.rsplit_once('/').map_or(("", word.as_str()), |(d, n)| (if d.is_empty() { "/" } else { d }, n));
            let at = chuck_sandbox::resolve(if dir.is_empty() { "." } else { dir }, folder).unwrap_or_else(|| folder.to_path_buf());
            for e in std::fs::read_dir(at).into_iter().flatten().flatten().take(5000) {
                let n = e.file_name().to_string_lossy().into_owned();
                if n.starts_with(name) && (name.starts_with('.') || !n.starts_with('.')) {
                    let head = &word[..word.len() - name.len()];
                    found.push(format!("{head}{n}{}", if e.path().is_dir() { "/" } else { " " }));
                }
            }
            found.sort();
        }
        let Some(first) = found.first() else { return vec![] };
        let same = found.iter().skip(1).fold(first.as_str(), |a, b| {
            &a[..a.char_indices().zip(b.chars()).find(|((_, x), y)| x != y).map_or(a.len().min(b.len()), |((i, _), _)| i)]
        });
        if same.len() > word.len() {
            self.insert(same[word.len()..].chars().filter(|c| !c.is_control()).map(Bit::Char).collect());
            return vec![];
        }
        if found.len() > 1 { found.iter().map(|f| f.trim_end().rsplit_once('/').filter(|(a, b)| !b.is_empty() && !a.is_empty()).map_or(f.trim_end(), |x| x.1).to_string()).collect() } else { vec![] }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Key {
    Letter(char), Return, Line, Paste, Tab, Left, Right, WordLeft, WordRight, Home, End, Up, Down, Back, Delete, WordBack, WordDelete,
    CutBefore, CutAfter, Yank, CtrlC, CtrlD, CtrlL, CtrlZ, Unknown,
}

/// The first key in what came, and how many bytes it is. None: not all of it is there.
fn key(b: &[u8]) -> Option<(Key, usize)> {
    use Key::*;
    let first = *b.first()?;
    let k = match first {
        0x1b => return escape(b),
        b'\r' => Return,
        b'\n' => Line,
        b'\t' => Tab,
        0x7f | 0x08 => Back,
        0x01 => Home,
        0x02 => Left,
        0x03 => CtrlC,
        0x04 => CtrlD,
        0x05 => End,
        0x06 => Right,
        0x0b => CutAfter,
        0x0c => CtrlL,
        0x0e => Down,
        0x10 => Up,
        0x15 => CutBefore,
        0x17 => WordBack,
        0x19 => Yank,
        0x1a => CtrlZ,
        0..=0x1f => Unknown,
        0x20..=0x7e => Letter(first as char),
        _ => {
            let n = match first {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => return Some((Unknown, 1)),
            };
            let part = &b[..b.len().min(n)];
            return match std::str::from_utf8(part) {
                Ok(s) => s.chars().next().map(|c| (if c.is_control() { Unknown } else { Letter(c) }, n)),
                Err(e) if e.error_len().is_none() && part.len() < n => None,
                Err(_) => Some((Unknown, 1)),
            };
        }
    };
    Some((k, 1))
}

fn escape(b: &[u8]) -> Option<(Key, usize)> {
    use Key::*;
    let k = match *b.get(1)? {
        b'[' => {
            if b.get(2) == Some(&b'[') {
                return b.get(3).map(|_| (Unknown, 4)); // (F1 to F5 on a Linux console)
            }
            let n = 2 + b[2..].iter().position(|c| (0x40..=0x7e).contains(c))?;
            let args = std::str::from_utf8(&b[2..n]).unwrap_or("");
            let word = args.ends_with(";5") || args.ends_with(";3");
            let k = match (b[n], args) {
                (b'A', _) => Up,
                (b'B', _) => Down,
                (b'C', _) => if word { WordRight } else { Right },
                (b'D', _) => if word { WordLeft } else { Left },
                (b'H', _) | (b'~', "1" | "7") => Home,
                (b'F', _) | (b'~', "4" | "8") => End,
                (b'~', "3") => Delete,
                (b'~', "3;5" | "3;3") => WordDelete,
                (b'~', "200") => Paste,
                // Return with Shift, Alt or Ctrl held, where the terminal can say so
                (b'~', a) if a.starts_with("27;") && a.ends_with(";13") => Line,
                (b'u', a) if a.starts_with("13;") => Line,
                _ => Unknown,
            };
            return Some((k, n + 1));
        }
        b'O' => match *b.get(2)? {
            b'A' => Up,
            b'B' => Down,
            b'C' => Right,
            b'D' => Left,
            b'H' => Home,
            b'F' => End,
            b'M' => Return,
            _ => Unknown,
        },
        b'\r' | b'\n' => return Some((Line, 2)),
        b'b' | b'B' => return Some((WordLeft, 2)),
        b'f' | b'F' => return Some((WordRight, 2)),
        b'd' | b'D' => return Some((WordDelete, 2)),
        0x7f | 0x08 => return Some((WordBack, 2)),
        0x1b => return Some((Unknown, 1)),
        _ => return Some((Unknown, 2)),
    };
    Some((k, 3))
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Editor {
        fn feed(&mut self, b: &[u8]) -> Vec<Did> {
            self.more(b);
            std::iter::from_fn(|| self.next()).collect()
        }
    }

    fn typed(keys: &str) -> Editor {
        let mut e = Editor::default();
        e.feed(keys.as_bytes());
        e
    }

    #[test]
    fn a_paste_is_one_thing_however_many_lines() {
        let log: String = (0..80).map(|i| format!("line {i}\r\n")).collect();
        let mut e = typed("why? ");
        assert_eq!(e.feed(format!("\x1b[200~{log}\x1b[201~").as_bytes()), [Did::Changed]);
        assert_eq!(e.draw("> ", (80, 24), false), Drawn { rows: vec!["> why? [pasted: 80 lines]".into()], row: 0, col: 25 });
        e.feed(b" see");
        let sent = e.feed(b"\r");
        let Did::Sent(t) = &sent[0] else { panic!("{sent:?}") };
        assert!(t.starts_with("why? line 0\nline 1\n") && t.ends_with("line 79 see"), "{t}");
        assert!(e.is_empty() && !e.waits());
        // in pieces, a short one, with a terminal's own codes in it
        assert_eq!(e.feed(b"\x1b[200~one\ntw"), []);
        assert!(e.waits());
        assert_eq!(e.feed(b"o\x1b[31m\x07\x1b[20"), []);
        assert_eq!(e.feed(b"1~\r"), [Did::Changed, Did::Sent("one\ntwo[31m".into())]);
        // a terminal that doesn't say what is pasted
        let did = typed("").feed(b"one\rtwo\rthree\r");
        assert_eq!(did.iter().filter(|d| **d != Did::Changed).collect::<Vec<_>>(), [&Did::Sent("one\ntwo\nthree".into())]);
        // one that never ends doesn't hold the keyboard
        assert_eq!(e.feed(b"\x1b[200~lost"), []);
        e.settle();
        assert_eq!((e.whole().as_str(), e.waits()), ("lost", false));
    }

    #[test]
    fn moving_and_taking_out() {
        for (keys, is) in [
            ("hello\x1b[D\x1b[D\x7fX", "heXlo"), ("one two three\x17", "one two "), ("one two\x1bb\x1bbX", "Xone two"), ("one two\x01\x1b[1;5C!", "one! two"),
            ("abc\x15", ""), ("abc def\x1bb\x0b\x19\x19", "abc defdef"), ("a\nb\x01X\x05Y", "a\nXbY"), ("abc\x01\x1b[3~\x04", "c"),
            ("e\u{301}x\x1b[D\x7f", "x"), ("a👨\u{200d}👩\u{200d}👧b\x1b[D\x7f", "ab"), ("ab\x1b[H1\x1b[F2\x1bOH0", "01ab2"),
            ("x\x1b[13;2uy\x1b\rz", "x\ny\nz"), ("é漢😀\x02\x02\x7f", "漢😀"), ("a\x1b[[Ab\x1b[15~c\x1b[?1;2cd", "abcd"), ("\x7f\x1b[D\x1b[C\x1b[3~\x17\x0b\x15\x19ok", "ok"),
        ] {
            assert_eq!(typed(keys).whole(), is, "{keys:?}");
            // one byte at a time comes to the same
            let mut e = Editor::default();
            keys.bytes().for_each(|b| drop(e.feed(&[b])));
            assert_eq!(e.whole(), is, "{keys:?} in pieces");
        }
        assert_eq!(typed("").feed(b"\x04\x03\x1a"), [Did::End, Did::Stop, Did::Suspend]);
    }

    #[test]
    fn what_was_typed_before_comes_back() {
        let mut e = typed("half");
        e.before = vec!["first".into(), "a\nb".into()];
        e.feed(b"\x1b[A");
        assert_eq!(e.whole(), "a\nb");
        e.feed(b"\x1b[A"); // (up a row in it first)
        assert_eq!(e.whole(), "a\nb");
        e.feed(b"\x1b[A\x1b[A\x1b[A");
        assert_eq!(e.whole(), "first");
        e.feed(b"\x1b[B\x1b[B\x1b[B");
        assert_eq!(e.whole(), "half");
    }

    #[test]
    fn it_fits_any_terminal() {
        let mut e = typed("abcdefghij漢字");
        assert_eq!(e.draw("> ", (10, 24), false), Drawn { rows: vec!["> abcdefg".into(), "  hij漢字".into()], row: 1, col: 9 });
        assert_eq!(e.draw("\x1b[1m> \x1b[0m", (80, 24), false).col, 16);
        let mut e = typed(&"x".repeat(5000));
        for size in [(80, 24), (20, 5), (3, 2), (1, 1), (0, 0)] {
            let d = e.draw("> ", size, false);
            assert!(d.rows.len() < size.1.max(2) && d.row < d.rows.len(), "{size:?}: {} rows, {}", d.rows.len(), d.row);
            assert!(size.0 < 6 || d.rows.iter().all(|r| width(r) < size.0) && d.col < size.0, "{size:?}");
        }
        assert_eq!(typed("a\n\n").draw("> ", (20, 9), false), Drawn { rows: vec!["> a".into(), "  ".into(), "  ".into()], row: 2, col: 2 });
    }

    #[test]
    fn tab_finishes_commands_and_paths() {
        let d = std::env::temp_dir().join(format!("chuck-tab-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src")).unwrap();
        for f in ["report-2025.pdf", "report-2026.pdf", ".hidden", "é.txt"] {
            std::fs::write(d.join(f), "").unwrap();
        }
        let all = ["/check", "/cd", "/model"];
        let tab = |t: &str| {
            let mut e = typed(t);
            let c = e.complete(&d, &all);
            (e.whole(), c)
        };
        assert_eq!(tab("/m"), ("/model ".into(), vec![]));
        assert_eq!(tab("/c").1, ["/check", "/cd"]);
        assert_eq!(tab("read re"), ("read report-202".into(), vec![]));
        assert_eq!(tab("read report-202").1, ["report-2025.pdf", "report-2026.pdf"]);
        assert_eq!(tab("in s"), ("in src/".into(), vec![]));
        assert_eq!(tab(&format!("{}/é", d.display())).0, format!("{}/é.txt ", d.display()));
        // after an @ every file of the folder, by any part of its name
        std::fs::write(d.join("src/main menu.rs"), "").unwrap();
        assert_eq!(tab("make @menu"), ("make @\"src/main menu.rs\" ".into(), vec![]));
        assert_eq!(tab("make @\"src/main m"), ("make @\"src/main menu.rs\" ".into(), vec![]));
        assert_eq!(tab("in @sr"), ("in @src/".into(), vec![]));
        assert_eq!(tab("see @re"), ("see @report-202".into(), vec![]));
        assert_eq!(tab("see @report-202").1.len(), 2);
        assert_eq!(tab("me@re"), ("me@re".into(), vec![]));
        assert_eq!((tab("nothing here zz"), tab("").0, tab("read ").0), (("nothing here zz".into(), vec![]), String::new(), "read ".into()));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn no_keys_can_break_it() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let parts: [&[u8]; 24] = [b"\x1b", b"[", b"200~", b"\x1b[200~", b"\x1b[201~", b"\x1b[A", b"\x1b[B", b"\x1b[D", b"\x1b[C", b"\x7f", b"\x17", b"\x15", b"\x0b", b"\x19",
                                  b"\n", b"word ", "漢".as_bytes(), "\u{200d}".as_bytes(), "e\u{301}".as_bytes(), b"\xe6\xbc", b"\xff", b"\t", b"\x1bd", b"\x01"];
        for _ in 0..3000 {
            let mut e = Editor { before: vec!["one".into(), "x\n".repeat(20)], ..Default::default() };
            for _ in 0..40 {
                e.feed(parts[next(parts.len())]);
                if next(9) == 0 {
                    e.settle();
                }
                let size = (next(30), next(6));
                let d = e.draw("> ", size, next(2) == 0);
                assert!(e.at <= e.text.len() && d.row < d.rows.len());
            }
        }
    }
}
