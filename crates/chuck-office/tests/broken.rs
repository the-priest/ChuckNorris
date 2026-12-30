//! Any text can be made into a file, and any file can be read: words written
//! at random come out as sound Office files, and files damaged at random (or
//! made to do harm) are read as far as they go, or refused, soon and in words.
//!
//! `CHUCK_BROKEN=5000` for a long run, `CHUCK_BROKEN_KEEP=<folder>` keeps the
//! files it makes.

use chuck_office::{edit, md, read, xml, zip};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::time::Duration;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.roll(of.len())]
    }
}

fn many(usual: u64) -> u64 {
    std::env::var("CHUCK_BROKEN").ok().and_then(|n| n.parse().ok()).unwrap_or(usual)
}

const WORDS: &[&str] = &[
    "# Title\n", "## Part é\n", "###### deep\n", "---\n", "---\ntitle: A & <B>\nauthor: \"x\"\ntoc: true\n---\n", "| a | b |\n|---|--:|\n| 1 | 2 |\n",
    "|---|\n", "| x |\n", "||\n", "- one\n", "  - two\n", "    - three\n", "1. first\n", "- [ ] do\n", "- [x] done\n", "> said\n", "```\ncode <&>\n```\n", "```chart bar\nA, 1\nB, 2\n```\n",
    "```chart pie\n,\n```\n", "```chart line\nx,y,z\n1,2,3\n4,nan,-1e308\n```\n", "```chart\n", "**bold**", "*it*", "~~no~~", "`c`", "[a](https://x.org/?a=1&b=2)", "[](", "![p](none.png)",
    "![](/dev/null)", "\n", "\n\n", " ", "\t", "\r\n", "\u{0}", "\u{7}", "\u{b}", "\u{fffe}", "\u{200f}", "日本語", "👩‍👩‍👧", "Ａ", "\\", "\\*", "<br>", "&amp;", "&#x1F600;", "]]>", "<!--", "\"", "'",
    "$x^2$", "- ", "* ", "+ ", "1) ", "> > ", "::: note\n", ":::\n", "Notes: say this\n", "---\n\n# Slide\n", "word ", "longlonglonglonglonglonglonglonglong",
];

const CELLS: &[&str] = &[
    "# Sheet\n", "# S/h:e*e?t[1]\n", "# Sheet\n", "# '\n", "a,b,c\n", "1,2,3\n", ",", ",,,,\n", "\"q\"\"uo,te\"", "\"", "=A1", "=SUM(A1:B9)", "=SUM(A:A)", "=1/0", "=A1:A3", "=B2*", "=((((1", "=))", "=-",
    "=IF(A1>1,\"y\",\"n\")", "=VLOOKUP(1,A1:B3,2,0)", "=XLOOKUP(1,A:A,B:B)", "=FILTER(A1:A9,A1:A9>1)", "=SORT(UNIQUE(A1:A9))", "=INDEX(A1:C3,2,2)", "=OFFSET(A1,1,1)", "=REPT(\"x\",99999999)", "=2^9999", "=SEQUENCE(99999,99999)",
    "=TEXT(A1,\"0.00%\")", "=TEXT(-1,\"yyyy-mm-dd\")", "=DATE(99999,99,99)", "=EOMONTH(A1,-9999999)", "=NETWORKDAYS(1,9999999)", "=LET(x,1,x+1)", "=LAMBDA(x,x)(1)", "=A1048577", "=XFE1", "=$A$1", "='Sh eet'!A1", "=Nope!A1", "=#REF!", "=PMT(0,0,0)",
    "=LEFT(\"é\",-1)", "=MID(\"héé\",2,99)", "=FIND(\"\",\"\")", "=ROUND(1.5,99)", "=MOD(5,0)", "=LARGE(A1:A9,0)", "=TEXTJOIN(\",\",1,A1:A9)", "=SUBTOTAL(9,A1:A3)", "=COUNTIF(A1:A9,\">1\")", "=SUMIFS(A1:A9,B1:B9,\"*\")", "=foo(1)", "=A1&\"<&>\"",
    "12.5%", "€1.234,56", "2026-12-23", "31/12/2026", "1e999", "-0", "0012", "+1", "TRUE", "@SUM(1)", "\n", "\n\n", "\t", "\u{0}", "\u{1f}", "日本", "👍", "chart: bar A1:B3\n", "widths: 10,,x\n", "```chart bar\nA1:B9\n```\n", "| a | b |\n|---|---|\n| 1 | =A1 |\n",
];

fn text(d: &mut Dice, of: &[&str], most: usize) -> String {
    let mut s = String::new();
    for _ in 0..d.roll(most) + 1 {
        let w = d.one(of);
        let again = if d.roll(14) == 0 { d.roll(60) + 1 } else { 1 };
        s.push_str(&w.repeat(again));
    }
    s
}

/// Every part of it that is XML is sound: tags closed in order, nothing
/// XML can't hold, no `&` or `<` left as they are.
fn sound(b: &[u8]) -> Result<(), String> {
    let parts = zip::unpack(b)?;
    for e in parts.iter().filter(|e| e.name.ends_with(".xml") || e.name.ends_with(".rels")) {
        let x = std::str::from_utf8(&e.data).map_err(|_| format!("{}: not UTF-8", e.name))?;
        let bad = |w: String| Err(format!("{}: {w}", e.name));
        if let Some(c) = x.chars().find(|c| (*c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') || matches!(c, '\u{fffe}' | '\u{ffff}')) {
            return bad(format!("{c:?} in it"));
        }
        let refs = |t: &str| t.split('&').skip(1).all(|r| ["amp;", "lt;", "gt;", "quot;", "apos;", "#"].iter().any(|k| r.starts_with(k)));
        let mut open: Vec<&str> = Vec::new();
        for bit in xml::bits(x) {
            match bit {
                xml::Bit::Open { name, attrs, empty } => {
                    if attrs.contains('<') || !refs(attrs) {
                        return bad(format!("<{name}{attrs}>"));
                    }
                    let mut keys: Vec<&str> = attrs.split('"').step_by(2).map(|k| k.trim().trim_end_matches('=')).filter(|k| !k.is_empty()).collect();
                    let n = keys.len();
                    keys.sort_unstable();
                    keys.dedup();
                    if keys.len() != n {
                        return bad(format!("<{name}{attrs}>: an attribute twice"));
                    }
                    if !empty {
                        open.push(name);
                    }
                }
                xml::Bit::Close(n) if open.pop() == Some(n) => {}
                xml::Bit::Close(n) => return bad(format!("</{n}> closes nothing")),
                xml::Bit::Text(t) if !refs(t) => return bad(format!("{t:?}")),
                xml::Bit::Text(_) => {}
            }
        }
        if !open.is_empty() {
            return bad(format!("{open:?} never closed"));
        }
    }
    Ok(())
}

fn folder() -> (PathBuf, bool) {
    match std::env::var_os("CHUCK_BROKEN_KEEP") {
        Some(d) => (d.into(), true),
        None => (std::env::temp_dir().join(format!("chuck-broken-{}-{:?}", std::process::id(), std::thread::current().id())), false),
    }
}

/// How long this thread has worked: what other programs take of a busy computer isn't in it.
#[cfg(windows)]
fn worked() -> Duration {
    chuck_win::worked()
}

#[cfg(unix)]
fn worked() -> Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: fills a struct of our own
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

fn soon<T>(what: &str, of: &str, f: impl FnOnce() -> T) -> T {
    let t0 = worked();
    let r = catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| panic!("{what} died of {}: {of}", of.len()));
    let took = worked() - t0;
    assert!(took.as_secs() < 10, "{what} took {took:?} for: {of}");
    r
}

#[test]
fn whatever_is_written_makes_a_sound_file_that_reads_back() {
    let (dir, keep) = folder();
    std::fs::create_dir_all(&dir).unwrap();
    for (ext, of) in [("docx", WORDS), ("pptx", WORDS), ("xlsx", CELLS)] {
        for seed in 1..=many(150) {
            let mut d = Dice(seed * 7919 + ext.len() as u64);
            let src = text(&mut d, of, 40);
            let shown = format!("(seed {seed}) {src:?}");
            let p = dir.join(format!("{seed}.{ext}"));
            if let Err(why) = soon("write", &shown, || chuck_office::write(&p, &src)) {
                assert!(!why.is_empty() && !p.exists(), "{shown}");
                continue;
            }
            let b = std::fs::read(&p).unwrap();
            sound(&b).unwrap_or_else(|why| panic!("{ext} isn't sound: {why}\n{shown}"));
            let said = soon("read", &shown, || read::text(&b, ext)).unwrap_or_else(|why| panic!("{ext} doesn't read back: {why}\n{shown}"));
            // one word of it changed: still sound
            if let Some(w) = said.split_whitespace().find(|w| w.len() > 3 && w.chars().all(char::is_alphanumeric)) {
                let pair = vec![(w.to_string(), "<new & \"odd\">\u{1}".to_string())];
                if soon("edit", &shown, || edit::edit(&p, &pair)).is_ok() {
                    sound(&std::fs::read(&p).unwrap()).unwrap_or_else(|why| panic!("{ext} isn't sound once edited ({w}): {why}\n{shown}"));
                }
            }
        }
    }
    if !keep {
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn a_damaged_file_is_read_as_far_as_it_goes_or_refused() {
    let doc = "---\ntitle: T\n---\n# One\n\nSome **bold** words, [a link](https://x.org).\n\n- a\n  - b\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```chart bar\nA, 1\nB, 2\n```\n";
    let dir = std::env::temp_dir().join(format!("chuck-damaged-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let whole: Vec<(&str, Vec<u8>)> = [("docx", doc), ("pptx", doc), ("xlsx", "# S\na,b\n1,=A2*2\n2026-01-01,=SUM(A2:B3)\n\n# T\nx\n=S!A2\n")].map(|(ext, src)| {
        let p = dir.join(format!("whole.{ext}"));
        chuck_office::write(&p, src).unwrap();
        (ext, std::fs::read(&p).unwrap())
    }).into();
    const ODD: &[&str] = &["<", ">", "\"", "&", "</w:p>", "<w:p>", "</a:t>", "<row r=\"99999999999\">", " r=\"ZZZZ9999999\"", " r=\"\"", " s=\"99999\"", " t=\"s\"", "<v>99999999</v>", "-1", "99999999999999999999", "é", "\u{0}", "/", "<!--", "<![CDATA[", "=", "rId1", "rId99", " count=\"4294967295\"", " min=\"1\" max=\"16384\""];
    for (ext, b) in &whole {
        for seed in 1..=many(400) {
            let mut d = Dice(seed * 104_729 + ext.len() as u64 * 31 + ext.as_bytes()[0] as u64);
            let bad: Vec<u8> = if d.roll(3) == 0 {
                // the file itself: bytes changed, cut short
                let mut b = b.clone();
                for _ in 0..d.roll(12) + 1 {
                    let at = d.roll(b.len());
                    b[at] = d.roll(256) as u8;
                }
                if d.roll(3) == 0 { b.truncate(d.roll(b.len())); }
                b
            } else {
                // what is in it: pieces taken out, doubled, put in
                let mut parts = zip::unpack(b).unwrap();
                for _ in 0..d.roll(5) + 1 {
                    let k = d.roll(parts.len());
                    let e = &mut parts[k];
                    let mut x = String::from_utf8_lossy(&e.data).into_owned();
                    let edge = |x: &str, i: usize| (0..=i.min(x.len())).rev().find(|i| x.is_char_boundary(*i)).unwrap();
                    let (a, len) = (edge(&x, d.roll(x.len() + 1)), d.roll(80));
                    let z = edge(&x, a + len);
                    match d.roll(5) {
                        0 => x.replace_range(a..z.max(a), ""),
                        1 => { let bit = x[a..z.max(a)].to_string(); x.insert_str(a, &bit.repeat(d.roll(5) + 1)) }
                        2 | 3 => x.insert_str(a, d.one(ODD)),
                        _ if d.roll(4) == 0 => { parts.remove(k); if parts.is_empty() { break; } continue }
                        _ => x.truncate(a),
                    }
                    e.data = x.into_bytes();
                }
                zip::pack(&parts)
            };
            let shown = format!("{ext}, seed {seed}");
            let p = dir.join(format!("bad.{ext}"));
            std::fs::write(&p, &bad).unwrap();
            if let Err(why) = soon("read", &shown, || read::read(&p)) {
                assert!(why.len() > 5, "{shown}: {why:?}");
            }
            let pair = if *ext == "xlsx" { vec![(String::new(), "B2 = 42\nZ99 = =A2*2\n".to_string())] } else { vec![("bold".to_string(), "plain".to_string())] };
            let _ = soon("edit", &shown, || edit::edit(&p, &pair));
            assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().starts_with('.')), "{shown}: a half-made file was left");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_small_file_that_holds_far_too_much_is_refused() {
    // 600 MB of nothing, in 600 KB
    let e = zip::Entry { name: "word/document.xml".into(), data: vec![b' '; 300 << 20] };
    let twice = zip::pack(&[zip::Entry { name: "a".into(), data: e.data.clone() }, e]);
    assert!(twice.len() < 2 << 20);
    assert!(zip::unpack(&twice).is_err_and(|w| w.contains("refused")));
    // tags in tags in tags
    let deep = format!("<w:document><w:body>{}deep{}</w:body></w:document>", "<w:tbl><w:tr><w:tc><w:p><w:r><w:t>".repeat(60_000), "</w:t></w:r></w:p></w:tc></w:tr></w:tbl>".repeat(60_000));
    let b = zip::pack(&[zip::Entry { name: "word/document.xml".into(), data: deep.into_bytes() }]);
    let _ = soon("read", "tables 60000 deep", || read::text(&b, "docx"));
    let _ = soon("parse", "quotes 60000 deep", || md::parse(&format!("{} x\n", ">".repeat(60_000))));
    let _ = soon("parse", "lists 5000 deep", || md::parse(&(0..5000).map(|i| format!("{}- x\n", " ".repeat(i * 2))).collect::<String>()));
    let _ = soon("inline", "stars", || md::inline(&"*a **b ".repeat(4_000)));
    for of in ["[", "[a](", "[a](b) *c* ", "*a `b ", "_a **b ~~c ", "`` ` "] {
        let _ = soon("inline", of, || md::inline(&of.repeat(20_000)));
    }
}
