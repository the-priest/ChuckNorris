//! The least of SQLite that reads somebody else's file: every row of a table,
//! the newest state (what is still in the write-ahead log too), nothing
//! locked and nothing written. Mail programs keep their calendars so.

use std::collections::HashMap;
use std::fs::File;
#[cfg(windows)]
use chuck_win::fs::FileExt;
#[cfg(unix)]
use std::os::unix::fs::FileExt;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Cell {
    pub fn int(&self) -> Option<i64> {
        match self {
            Cell::Int(i) => Some(*i),
            Cell::Real(r) => Some(*r as i64),
            Cell::Text(t) => t.trim().parse().ok(),
            _ => None,
        }
    }

    /// Its text (nothing for what has none).
    pub fn text(&self) -> String {
        match self {
            Cell::Text(t) => t.clone(),
            Cell::Blob(b) => String::from_utf8_lossy(b).into_owned(),
            Cell::Int(i) => i.to_string(),
            Cell::Real(r) => r.to_string(),
            Cell::Null => String::new(),
        }
    }
}

/// A row, by the names of its columns.
pub struct Row<'a> {
    names: &'a [String],
    cells: Vec<Cell>,
}

impl Row<'_> {
    pub fn get(&self, name: &str) -> &Cell {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(name)).and_then(|i| self.cells.get(i)).unwrap_or(&Cell::Null)
    }
}

pub struct Db {
    file: File,
    size: usize,
    /// What a page has for its rows (some keep a few bytes at its end).
    usable: usize,
    encoding: u32,
    /// Pages that are newer in the log: number → where.
    newer: HashMap<u32, u64>,
    log: Option<File>,
}

/// How deep a tree can be, and how long a chain: a damaged file must not lead in circles.
const DEEPEST: usize = 40;

fn be32(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}

fn be16(b: &[u8], at: usize) -> Option<usize> {
    b.get(at..at + 2).map(|x| usize::from(u16::from_be_bytes([x[0], x[1]])))
}

fn varint(b: &[u8], at: &mut usize) -> Option<i64> {
    let mut v = 0u64;
    for i in 0..9 {
        let c = *b.get(*at)?;
        *at += 1;
        if i == 8 {
            return Some(((v << 8) | u64::from(c)) as i64);
        }
        v = (v << 7) | u64::from(c & 0x7f);
        if c & 0x80 == 0 {
            break;
        }
    }
    Some(v as i64)
}

impl Db {
    pub fn open(path: &Path) -> Option<Db> {
        let file = File::open(path).ok()?;
        let mut head = [0u8; 100];
        file.read_exact_at(&mut head, 0).ok()?;
        if &head[..16] != b"SQLite format 3\0" {
            return None;
        }
        let size = match be16(&head, 16)? { 1 => 65536, n => n };
        if size < 512 || !size.is_power_of_two() {
            return None;
        }
        let mut db = Db { file, size, usable: size - usize::from(head[20]), encoding: be32(&head, 56)?, newer: HashMap::new(), log: None };
        db.read_log(path);
        Some(db)
    }

    /// What was written last may still be in the log beside it.
    fn read_log(&mut self, path: &Path) {
        let mut name = path.as_os_str().to_owned();
        name.push("-wal");
        let Ok(log) = File::open(name) else { return };
        let mut head = [0u8; 32];
        if log.read_exact_at(&mut head, 0).is_err() || !matches!(be32(&head, 0), Some(0x377f_0682 | 0x377f_0683)) || be32(&head, 8) != Some(self.size as u32) {
            return;
        }
        let (mut at, mut waits) = (32u64, HashMap::new());
        loop {
            let mut f = [0u8; 24];
            // (what an older round left behind has other salts)
            if log.read_exact_at(&mut f, at).is_err() || f[8..16] != head[16..24] {
                break;
            }
            waits.insert(be32(&f, 0).unwrap_or(0), at + 24);
            if be32(&f, 4) != Some(0) {
                self.newer.extend(waits.drain()); // (a write that was finished)
            }
            at += 24 + self.size as u64;
        }
        self.log = Some(log);
    }

    fn page(&self, n: u32) -> Option<Vec<u8>> {
        let mut b = vec![0u8; self.size];
        match (self.newer.get(&n), &self.log) {
            (Some(at), Some(log)) => log.read_exact_at(&mut b, *at).ok()?,
            _ => self.file.read_exact_at(&mut b, u64::from(n.checked_sub(1)?) * self.size as u64).ok()?,
        }
        Some(b)
    }

    /// Each record of the table that begins at this page.
    fn walk(&self, page: u32, deep: usize, each: &mut dyn FnMut(i64, Vec<Cell>)) -> Option<()> {
        let b = (deep < DEEPEST).then(|| self.page(page))??;
        let h = if page == 1 { 100 } else { 0 };
        let cells = be16(&b, h + 3)?;
        match b.get(h)? {
            5 => {
                for i in 0..cells {
                    let at = be16(&b, h + 12 + i * 2)?;
                    self.walk(be32(&b, at)?, deep + 1, each);
                }
                self.walk(be32(&b, h + 8)?, deep + 1, each)
            }
            13 => {
                for i in 0..cells {
                    let mut at = be16(&b, h + 8 + i * 2)?;
                    let (Some(len), Some(id)) = (varint(&b, &mut at), varint(&b, &mut at)) else { continue };
                    if let Some(cells) = self.payload(&b, at, len as usize).and_then(|p| self.record(&p)) {
                        each(id, cells);
                    }
                }
                Some(())
            }
            _ => None,
        }
    }

    /// A record's bytes, fetched together when it goes on in other pages.
    fn payload(&self, b: &[u8], at: usize, len: usize) -> Option<Vec<u8>> {
        let most = self.usable - 35;
        if len <= most {
            return b.get(at..at + len).map(<[u8]>::to_vec);
        }
        if len > 1 << 30 {
            return None;
        }
        let least = (self.usable - 12) * 32 / 255 - 23;
        let k = least + (len - least) % (self.usable - 4);
        let here = if k <= most { k } else { least };
        let mut out = b.get(at..at + here)?.to_vec();
        let mut next = be32(b, at + here)?;
        while next != 0 && out.len() < len {
            let p = self.page(next)?;
            let n = (len - out.len()).min(self.usable - 4);
            out.extend_from_slice(p.get(4..4 + n)?);
            next = be32(&p, 0)?;
        }
        (out.len() == len).then_some(out)
    }

    fn record(&self, p: &[u8]) -> Option<Vec<Cell>> {
        let mut at = 0;
        let head = varint(p, &mut at)? as usize;
        let mut data = head;
        let mut out = Vec::new();
        while at < head {
            let kind = varint(p, &mut at)?;
            let n = match kind {
                0 | 8 | 9 => 0,
                1..=4 => kind as usize,
                5 => 6,
                6 | 7 => 8,
                12.. => ((kind - 12) / 2) as usize,
                _ => return None,
            };
            let x = p.get(data..data.checked_add(n)?)?;
            data += n;
            out.push(match kind {
                0 => Cell::Null,
                8 => Cell::Int(0),
                9 => Cell::Int(1),
                7 => Cell::Real(f64::from_be_bytes(x.try_into().ok()?)),
                1..=6 => Cell::Int(x.iter().enumerate().fold(0i64, |v, (i, c)| if i == 0 { i64::from(*c as i8) } else { (v << 8) | i64::from(*c) })),
                k if k % 2 == 0 => Cell::Blob(x.to_vec()),
                _ => Cell::Text(match self.encoding {
                    2 => String::from_utf16_lossy(&x.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
                    3 => String::from_utf16_lossy(&x.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
                    _ => String::from_utf8_lossy(x).into_owned(),
                }),
            });
        }
        Some(out)
    }

    /// What is in the file: each table with its columns, how many rows it
    /// has and the first few of them; what else there is, as it was made.
    pub fn told(&self) -> String {
        const ROWS: usize = 5;
        let short = |s: &str, n: usize| { let s = s.split_whitespace().collect::<Vec<_>>().join(" "); if s.chars().count() > n { s.chars().take(n).collect::<String>() + "…" } else { s } };
        let (mut tables, mut rest) = (Vec::new(), Vec::new());
        self.walk(1, 0, &mut |_, c| {
            if let [Cell::Text(kind), Cell::Text(name), _, _, sql, ..] = &c[..] {
                if name.starts_with("sqlite_") { return }
                if kind == "table" { tables.push((name.clone(), sql.text())) } else if let Cell::Text(s) = sql { rest.push(short(s, 400)) }
            }
        });
        let mut out = format!("An SQLite database with {} table{}\n", tables.len(), if tables.len() == 1 { "" } else { "s" });
        for (name, sql) in tables {
            let (mut n, mut first, mut names) = (0usize, Vec::new(), Vec::new());
            let there = self.rows(&name, |r| {
                n += 1;
                if n <= ROWS {
                    names = r.names.to_vec();
                    first.push(r.cells.iter().map(|c| match c {
                        Cell::Null => "NULL".into(),
                        Cell::Blob(b) => format!("({} bytes)", b.len()),
                        c => short(&c.text(), 60),
                    }).collect::<Vec<_>>().join(" | "));
                }
            });
            // (a table that lies in another kind of tree, or is no table of its own)
            let count = if there && (n > 0 || !sql.to_uppercase().contains("WITHOUT ROWID") && !sql.to_uppercase().contains("VIRTUAL TABLE")) { format!("{n} row{}", if n == 1 { "" } else { "s" }) } else { "its rows aren't shown".into() };
            out.push_str(&format!("\n{name}: {count}\n  {}\n", short(&sql, 1500)));
            if !first.is_empty() {
                out.push_str(&format!("  {}\n", names.join(" | ")));
                first.iter().for_each(|f| out.push_str(&format!("  {f}\n")));
                if n > ROWS { out.push_str("  …\n"); }
            }
        }
        if !rest.is_empty() {
            out.push_str(&format!("\nAlso in it:\n  {}\n", rest.join("\n  ")));
        }
        out
    }

    /// Every row of a table. False: there is no such table.
    pub fn rows(&self, table: &str, mut each: impl FnMut(&Row)) -> bool {
        let mut found = None;
        self.walk(1, 0, &mut |_, c| {
            if let [Cell::Text(kind), Cell::Text(name), _, Cell::Int(root), Cell::Text(sql), ..] = &c[..] {
                if kind == "table" && name.eq_ignore_ascii_case(table) {
                    found = Some((*root as u32, sql.clone()));
                }
            }
        });
        let Some((root, sql)) = found else { return false };
        let (names, own) = columns(&sql);
        let mut row = Row { names: &names, cells: Vec::new() };
        self.walk(root, 0, &mut |id, cells| {
            row.cells = cells;
            // (the column that is the row's own number is kept as nothing)
            if let Some(c) = own.and_then(|i| row.cells.get_mut(i)).filter(|c| **c == Cell::Null) {
                *c = Cell::Int(id);
            }
            each(&row);
        });
        true
    }
}

/// A table's columns, from how it was made, and which one is the row's number.
fn columns(sql: &str) -> (Vec<String>, Option<usize>) {
    let inside = sql.find('(').and_then(|a| sql.rfind(')').and_then(|b| sql.get(a + 1..b))).unwrap_or("");
    let (mut parts, mut deep, mut quote, mut from) = (Vec::new(), 0, None, 0);
    for (i, c) in inside.char_indices() {
        match (quote, c) {
            (Some(q), _) => if c == q { quote = None },
            (None, '"' | '\'' | '`') => quote = Some(c),
            (None, '[') => quote = Some(']'),
            (None, '(') => deep += 1,
            (None, ')') => deep -= 1,
            (None, ',') if deep == 0 => {
                parts.push(&inside[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&inside[from..]);
    let mut own = None;
    let mut names = Vec::new();
    for p in parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        let name = match p.chars().next() {
            Some(q @ ('"' | '`' | '\'')) => p[1..].split(q).next().unwrap_or("").to_string(),
            Some('[') => p[1..].split(']').next().unwrap_or("").to_string(),
            _ => p.split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("").to_string(),
        };
        let up = p.to_uppercase();
        if ["PRIMARY", "UNIQUE", "CHECK", "FOREIGN", "CONSTRAINT"].iter().any(|k| name.eq_ignore_ascii_case(k)) && !p.starts_with(['"', '`', '[']) {
            continue;
        }
        if up.contains("INTEGER PRIMARY KEY") {
            own = Some(names.len());
        }
        names.push(name);
    }
    (names, own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_of_a_table_are_known_from_how_it_was_made() {
        let (n, own) = columns("CREATE TABLE \"a b\" (id INTEGER PRIMARY KEY, \"two, x\" TEXT DEFAULT 'a,b', price DECIMAL(10,2), [three] BLOB, UNIQUE (id, three), CHECK (id > 0))");
        assert_eq!((n.join("|").as_str(), own), ("id|two, x|price|three", Some(0)));
    }

    /// Against SQLite itself (through Python), where there is one.
    #[test]
    fn every_row_is_read_as_sqlite_reads_it() {
        let d = std::env::temp_dir().join(format!("chuck-db-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.db");
        let made = std::process::Command::new("python3").args(["-I", "-c", r#"
import sqlite3, sys, os
p = sys.argv[1]
c = sqlite3.connect(p); c.execute('PRAGMA page_size=1024'); c.execute('PRAGMA journal_mode=WAL'); c.execute('PRAGMA wal_autocheckpoint=0')
c.execute('CREATE TABLE t (id INTEGER PRIMARY KEY, n INTEGER, r REAL, s TEXT, b BLOB)')
for i in range(3000):
    c.execute('INSERT INTO t VALUES (?,?,?,?,?)', (i + 1, (-1) ** i * i ** 5, i / 7, 'zeile %d ü' % i * (i % 90), b'\0\1' * (i % 1500 if i % 100 == 0 else 3)))
c.commit(); c.execute('PRAGMA wal_checkpoint(TRUNCATE)')
c.execute("ALTER TABLE t ADD COLUMN later TEXT")
c.execute("UPDATE t SET s='changed since', later='x' WHERE id=2"); c.execute('DELETE FROM t WHERE id=3'); c.commit()
c.execute("UPDATE t SET s='never finished' WHERE id=4")
print(c.execute('SELECT count(*), sum(n), sum(length(b)) FROM t').fetchone()); sys.stdout.flush()
os._exit(0)
"#]).arg(&p).output();
        let Ok(made) = made.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()) else { return };
        if made.is_empty() {
            return; // (no Python with SQLite here)
        }
        assert!(p.with_extension("db-wal").exists(), "the log is still there: {made}");
        let db = Db::open(&p).unwrap();
        let (mut count, mut n, mut b, mut two, mut four) = (0, 0i128, 0, String::new(), String::new());
        assert!(db.rows("t", |r| {
            count += 1;
            n += i128::from(r.get("n").int().unwrap());
            b += match r.get("b") { Cell::Blob(b) => b.len(), _ => 0 };
            let id = r.get("ID").int().unwrap();
            let i = id - 1;
            // (a whole number is kept as one, also in such a column)
            assert_eq!(match r.get("r") { Cell::Real(x) => *x, x => x.int().unwrap() as f64 }, i as f64 / 7.0);
            match id {
                2 => two = format!("{} {}", r.get("s").text(), r.get("later").text()),
                4 => four = r.get("s").text(),
                _ => assert_eq!(r.get("s").text(), format!("zeile {i} ü").repeat(i as usize % 90)),
            }
        }));
        assert_eq!(format!("({count}, {n}, {b})"), made);
        assert_eq!(two, "changed since x");
        assert!(!four.contains("never"), "{four}");
        assert!(!db.rows("nope", |_| {}));
        let told = db.told();
        assert!(told.starts_with("An SQLite database with 1 table\n\nt: 2999 rows\n  CREATE TABLE t (id INTEGER PRIMARY KEY,") && told.contains("\n  id | n | r | s | b | later\n  1 | 0 | ")
            && told.contains("2 | -1 | 0.14") && told.contains("changed since | (6 bytes) | x\n") && told.ends_with("  …\n"), "{told}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
