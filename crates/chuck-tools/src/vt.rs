//! What a person would see on the screen of a terminal: a program with a menu (an installer, `htop`, `nano`) doesn't write
//! lines one after the other, it goes about on the screen and draws. From everything it wrote, the screen as it is now.

/// As large as the terminal that commands get (see [`crate::run`]).
pub const ROWS: usize = 50;
pub const COLS: usize = 160;

#[derive(Clone, Copy, PartialEq)]
struct Cell {
    c: char,
    /// Drawn the other way round: how most programs show what is chosen.
    lit: bool,
}

const EMPTY: Cell = Cell { c: ' ', lit: false };

struct Screen {
    cells: Vec<Vec<Cell>>,
    other: Option<Vec<Vec<Cell>>>,
    row: usize,
    col: usize,
    kept: (usize, usize),
    lit: bool,
    lines: bool,
    top: usize,
    bottom: usize,
    /// It goes about on the screen, and doesn't only write.
    drives: bool,
    last: char,
}

impl Screen {
    fn new() -> Screen {
        Screen { cells: vec![vec![EMPTY; COLS]; ROWS], other: None, row: 0, col: 0, kept: (0, 0), lit: false, lines: false, top: 0, bottom: ROWS - 1, drives: false, last: ' ' }
    }

    fn down(&mut self) {
        if self.row == self.bottom {
            self.cells.remove(self.top);
            self.cells.insert(self.bottom, vec![EMPTY; COLS]);
        } else if self.row + 1 < ROWS {
            self.row += 1;
        }
    }

    fn up(&mut self) {
        if self.row == self.top {
            self.cells.remove(self.bottom);
            self.cells.insert(self.top, vec![EMPTY; COLS]);
        } else {
            self.row = self.row.saturating_sub(1);
        }
    }

    fn put(&mut self, c: char) {
        if self.col >= COLS {
            self.col = 0;
            self.down();
        }
        let c = if self.lines { match c { 'q' => '─', 'x' => '│', 'l' | 'k' | 'm' | 'j' | 't' | 'u' | 'v' | 'w' | 'n' => '+', 'a' => '▒', '~' => '·', c => c } } else { c };
        self.cells[self.row][self.col] = Cell { c, lit: self.lit };
        self.last = c;
        self.col += 1;
    }

    /// `ESC [ given kind`
    fn does(&mut self, given: &str, kind: char) {
        let private = given.starts_with(['?', '>', '=', '!']);
        let n: Vec<usize> = given.trim_start_matches(['?', '>', '=', '!']).split([';', ':']).map(|x| x.parse().unwrap_or(0)).collect();
        let one = n.first().copied().unwrap_or(0).clamp(1, 10_000);
        let second = n.get(1).copied().unwrap_or(0).max(1);
        match (private, kind) {
            (true, 'h' | 'l') if n.iter().any(|x| matches!(x, 47 | 1047 | 1049)) => {
                self.drives = kind == 'h';
                if kind == 'h' {
                    self.other = Some(std::mem::replace(&mut self.cells, vec![vec![EMPTY; COLS]; ROWS]));
                } else if let Some(was) = self.other.take() {
                    self.cells = was;
                }
            }
            (true, _) => {}
            (_, 'H' | 'f') => {
                (self.row, self.col) = ((one - 1).min(ROWS - 1), (second - 1).min(COLS - 1));
                self.drives = true;
            }
            (_, 'A') => self.row = self.row.saturating_sub(one),
            (_, 'B' | 'e') => self.row = (self.row + one).min(ROWS - 1),
            (_, 'C' | 'a') => self.col = (self.col + one).min(COLS - 1),
            (_, 'D') => self.col = self.col.saturating_sub(one),
            (_, 'E') => (self.row, self.col) = ((self.row + one).min(ROWS - 1), 0),
            (_, 'F') => (self.row, self.col) = (self.row.saturating_sub(one), 0),
            (_, 'G' | '`') => self.col = (one - 1).min(COLS - 1),
            (_, 'd') => (self.row, self.drives) = ((one - 1).min(ROWS - 1), true),
            (_, 'J') => {
                let how = n.first().copied().unwrap_or(0);
                let col = self.col.min(COLS);
                match how {
                    0 => { self.cells[self.row][col..].fill(EMPTY); for r in &mut self.cells[self.row + 1..] { r.fill(EMPTY) } }
                    1 => { for r in &mut self.cells[..self.row] { r.fill(EMPTY) } self.cells[self.row][..col].fill(EMPTY) }
                    _ => for r in &mut self.cells { r.fill(EMPTY) },
                }
            }
            (_, 'K') => {
                let col = self.col.min(COLS);
                match n.first().copied().unwrap_or(0) { 0 => self.cells[self.row][col..].fill(EMPTY), 1 => self.cells[self.row][..(col + 1).min(COLS)].fill(EMPTY), _ => self.cells[self.row].fill(EMPTY) }
            }
            (_, 'X') => { let col = self.col.min(COLS); self.cells[self.row][col..(col + one).min(COLS)].fill(EMPTY) }
            (_, 'P') => { let col = self.col.min(COLS - 1); let r = &mut self.cells[self.row]; for _ in 0..one.min(COLS) { r.remove(col); r.push(EMPTY) } }
            (_, '@') => { let col = self.col.min(COLS - 1); let r = &mut self.cells[self.row]; for _ in 0..one.min(COLS) { r.insert(col, EMPTY); r.pop(); } }
            (_, 'L') if (self.top..=self.bottom).contains(&self.row) => for _ in 0..one.min(ROWS) { self.cells.remove(self.bottom); self.cells.insert(self.row, vec![EMPTY; COLS]) },
            (_, 'M') if (self.top..=self.bottom).contains(&self.row) => for _ in 0..one.min(ROWS) { self.cells.remove(self.row); self.cells.insert(self.bottom, vec![EMPTY; COLS]) },
            (_, 'S') => for _ in 0..one.min(ROWS) { self.cells.remove(self.top); self.cells.insert(self.bottom, vec![EMPTY; COLS]) },
            (_, 'T') => for _ in 0..one.min(ROWS) { self.cells.remove(self.bottom); self.cells.insert(self.top, vec![EMPTY; COLS]) },
            (_, 'b') => { let c = self.last; for _ in 0..one.min(COLS) { self.put(c) } }
            (_, 'r') => {
                let end = n.get(1).copied().filter(|x| *x > 0).unwrap_or(ROWS).min(ROWS) - 1;
                if one - 1 < end { (self.top, self.bottom) = (one - 1, end) } else { (self.top, self.bottom) = (0, ROWS - 1) }
                (self.row, self.col) = (0, 0);
            }
            (_, 's') => self.kept = (self.row, self.col),
            (_, 'u') => (self.row, self.col) = self.kept,
            (_, 'm') => for x in &n { match x { 0 | 27 => self.lit = false, 7 => self.lit = true, _ => {} } },
            _ => {}
        }
    }

    fn told(&self) -> String {
        let lines: Vec<String> = self.cells.iter().map(|r| {
            let end = r.iter().rposition(|c| c.c != ' ' || c.lit).map_or(0, |i| i + 1);
            let (mut s, mut lit) = (String::new(), false);
            // (a whole line drawn the other way round is a heading or a bar; a part of one is what is chosen)
            for c in &r[..end] {
                if c.lit != lit { s.push(if c.lit { '«' } else { '»' }); lit = c.lit }
                s.push(c.c);
            }
            if lit { s.push('»') }
            s.trim_end().to_string()
        }).collect();
        let end = lines.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1);
        lines[..end].join("\n")
    }
}

/// The screen as it is now, from all that was written to the terminal. None: the program only writes, line after line, and
/// what it wrote is best read as it is.
pub fn screen(written: &str) -> Option<String> {
    if !written.contains("\x1b[") {
        return None;
    }
    let mut s = Screen::new();
    let mut it = written.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\x1b' => match it.next() {
                Some('[') => {
                    let mut given = String::new();
                    while let Some(&c) = it.peek() {
                        it.next();
                        if ('@'..='~').contains(&c) { s.does(&given, c); break }
                        if c == '\x1b' || given.len() > 64 { break }
                        given.push(c);
                    }
                }
                // (a title and its like: up to its end)
                Some(']' | 'P' | '_' | '^') => while let Some(c) = it.next() {
                    if c == '\x07' { break }
                    if c == '\x1b' { it.next(); break }
                },
                Some(set @ ('(' | ')' | '*' | '+')) => { let which = it.next(); if set == '(' { s.lines = which == Some('0') } }
                Some('7') => s.kept = (s.row, s.col),
                Some('8') => (s.row, s.col) = s.kept,
                Some('M') => s.up(),
                Some('D') => s.down(),
                Some('E') => { s.down(); s.col = 0 }
                Some('c') => s = Screen::new(),
                _ => {}
            },
            '\r' => s.col = 0,
            // (the terminal is set not to add a return to it; what writes lines means the beginning of the next)
            '\n' | '\x0b' | '\x0c' => { s.down(); if !s.drives { s.col = 0 } }
            '\x08' => s.col = s.col.min(COLS).saturating_sub(1),
            '\t' => s.col = ((s.col / 8 + 1) * 8).min(COLS - 1),
            '\x0e' => s.lines = true,
            '\x0f' => s.lines = false,
            c if c < ' ' || c == '\x7f' => {}
            c => s.put(c),
        }
    }
    s.drives.then(|| s.told())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_is_seen_as_it_stands_there() {
        assert!(screen("one\ntwo\n").is_none() && screen("\x1b[32mgreen\x1b[0m line\n").is_none(), "what only writes is read as it is");
        // as ncurses draws it: only what changes
        let first = "\x1b[?1049h\x1b[1;50r\x1b[H\x1b[2JPrinter setup\x1b[3;3H  colour: on\x1b[4;3H> SAVE\x1b[5;3H  paper: A4\x1b[9;1HUp and Down choose";
        assert_eq!(screen(first).unwrap(), "Printer setup\n\n    colour: on\n  > SAVE\n    paper: A4\n\n\n\nUp and Down choose");
        let then = format!("{first}\x1b[4;3H \x1b[5;3H>\x1b[5;12HA5\x1b[K\x1b[9;1HSaved.\x1b[K");
        assert_eq!(screen(&then).unwrap(), "Printer setup\n\n    colour: on\n    SAVE\n  > paper: A5\n\n\n\nSaved.");
        // what is chosen is drawn the other way round
        assert_eq!(screen("\x1b[H\x1b[J one \x1b[7mtwo\x1b[0m three\x1b[2;1H\x1b(0lqqk\x1b(B x").unwrap(), " one «two» three\n+──+ x");
        // left again: the lines from before are there
        assert!(screen("before\n\x1b[?1049h\x1b[Hmenu\x1b[?1049lafter\n").is_none());
    }

    #[test]
    fn it_scrolls_and_never_falls_over() {
        let all: String = (0..80).map(|i| format!("\x1b[50;1Hline {i}\n")).collect();
        let t = screen(&all).unwrap();
        assert!(t.contains("line 79") && !t.contains("line 20\n"), "{t}");
        let mut x = 7u32;
        for _ in 0..400 {
            let s: String = (0..300).map(|_| { x = x.wrapping_mul(1_103_515_245).wrapping_add(12345); let k = (x >> 16) as usize; ["\x1b[", "\x1b", "9", ";", "H", "J", "K", "L", "M", "P", "@", "r", "S", "T", "m", "b", "a", "ž", "\n", "\r", "\t", "\x08", "?1049h", "?1049l", "99999", "X", "\x1b]0;t", "\x07", "(0"][k % 29] }).collect();
            let _ = screen(&s);
        }
    }
}
