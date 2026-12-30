//! chuck-office — Word, Excel, PowerPoint and PDF without any of them:
//! written from plain text, read as plain text, and changed in place.

#![allow(clippy::type_complexity, clippy::too_many_arguments, clippy::needless_range_loop)]

pub mod chart;
pub mod docx;
pub mod edit;
pub mod formula;
mod functions;
pub mod html;
pub mod like;
pub mod lock;
pub mod md;
pub mod num;
pub mod pdf;
mod parts;
pub mod pptx;
pub mod read;
mod rows;
pub mod scratch;
pub mod see;
pub mod xlsx;
pub mod xml;
pub mod zip;

use std::path::Path;

pub fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// Files that are written from plain text here.
pub fn made(ext: &str) -> bool {
    matches!(ext, "docx" | "xlsx" | "pptx" | "pdf" | "odt" | "ods" | "odp" | "doc" | "xls" | "ppt" | "rtf" | "epub")
}

/// What an Office file really is, whatever its name says: an export named
/// .xls is often a new file, a web page or a plain list, a .docx an old one.
fn really(path: &Path, named: String) -> String {
    use std::io::Read;
    if !read::can(&named) && !matches!(named.as_str(), "pdf" | "doc" | "xls" | "ppt" | "rtf" | "dot" | "xlt" | "pps") || named == "epub" {
        return named;
    }
    let mut b = Vec::new();
    if std::fs::File::open(path).and_then(|f| f.take(4096).read_to_end(&mut b)).is_err() || b.is_empty() {
        return named;
    }
    let whole = || std::fs::read(path).unwrap_or_default();
    let kind = if b.starts_with(b"PK\x03\x04") {
        let names: Vec<String> = zip::list(&whole()).map(|l| l.into_iter().map(|x| x.0).collect()).unwrap_or_default();
        let has = |p: &str| names.iter().any(|n| n.starts_with(p));
        if has("word/") { "docx" } else if has("xl/") { "xlsx" } else if has("ppt/") { "pptx" } else { return if read::can(&named) { named } else { "zip".into() } }
    } else if b.starts_with(&lock::OLD) {
        let b = whole();
        match lock::old_kind(&b) {
            Some(k) => k,
            // (a locked new file: what it says of itself is its name)
            None if lock::is(&b) && !read::can(&named) => match &named[..1] { "d" => "docx", "p" => "pptx", _ => "xlsx" },
            None => return named,
        }
    } else if b.windows(5).take(1024).any(|w| w == b"%PDF-") {
        "pdf"
    } else if b.starts_with(b"{\\rtf") {
        "rtf"
    } else if !b.contains(&0) || b.starts_with(b"\xff\xfe") {
        // (a table in a web page: LibreOffice makes a sheet of it, else it is read as it is written)
        let page = String::from_utf8_lossy(&b).to_lowercase();
        if named == "pdf" { return named }
        if (page.contains("<table") || page.contains("<html")) && see::has("soffice") { "xls" } else { "txt" }
    } else { return named };
    // (what differs only by what else the file may hold stays what it is called)
    if read::can(&named) && named[..2] == kind[..2] && kind.ends_with('x') { named } else { kind.into() }
}

/// What a file says, when it isn't plain text itself: an Office file, a PDF,
/// a book, an archive's list. None: it's none of these.
pub fn say(path: &Path) -> Option<Result<String, String>> {
    let e = really(path, ext(path));
    Some(match e.as_str() {
        e if read::can(e) => std::fs::read(path).map_err(|x| format!("couldn't open {}: {x}", path.display())).and_then(|b| read::text(&b, e)),
        // (a form: what can be filled in comes first)
        "pdf" => see::pdf_text(path).map(|t| match pdf::fields(path) {
            Some(f) if t.is_empty() => f + "\n(its pages are pictures: what they say is seen with a look)\n",
            Some(f) => f + "\n" + &t,
            None => t,
        }),
        "doc" | "xls" | "ppt" | "rtf" | "dot" | "xlt" | "pps" | "wps" | "wpd" | "pages" => see::old_text(path, &e),
        "zip" | "jar" | "apk" | "whl" | "xpi" | "cbz" => std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| zip::list(&b)).map(|l| {
            let sum: u64 = l.iter().map(|x| x.1).sum();
            format!("{}, {} KB unpacked (unzip it to use {})\n{}", match l.len() { 1 => "1 file".to_string(), n => format!("{n} files") }, sum.div_ceil(1024), if l.len() == 1 { "it" } else { "them" }, l.iter().map(|(n, s)| format!("{s:>10}  {n}")).collect::<Vec<_>>().join("\n"))
        }),
        _ => return None,
    })
}

/// Write a Word, Excel or PowerPoint file from plain text, and say what came
/// of it. (A PDF is printed from [`html::make`]'s page by a browser.)
pub fn write(path: &Path, src: &str) -> Result<String, String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let (bytes, said) = match ext(path).as_str() {
        "docx" => {
            let d = md::parse(src);
            if d.blocks.is_empty() {
                return Err("there is nothing in it: write the document as Markdown".into());
            }
            let (b, missing) = docx::make(&d, dir);
            (b, missing.iter().map(|p| format!("couldn't open the picture {p}")).collect::<Vec<_>>().join("\n"))
        }
        "xlsx" => {
            let (b, seen) = xlsx::make(src)?;
            (b, seen)
        }
        "pptx" => {
            let (b, n, said) = pptx::make(&md::parse(src), dir)?;
            (b, [vec![format!("{n} slide{}", if n == 1 { "" } else { "s" })], said].concat().join("\n"))
        }
        // the others: made as one of these, then turned into it
        e @ ("odt" | "doc" | "rtf" | "epub" | "ods" | "xls" | "odp" | "ppt") => {
            let own = match e { "ods" | "xls" => "xlsx", "odp" | "ppt" => "pptx", _ => "docx" };
            let tmp = path.with_file_name(format!(".chuck-{}.{own}", std::process::id()));
            let r = write(&tmp, src).and_then(|said| Ok((see::convert(&tmp, e).map_err(|w| format!("a .{e} is made by LibreOffice: {w} (a .{own} needs nothing)"))?, said)));
            let _ = std::fs::remove_file(&tmp);
            let (made, said) = r?;
            let b = std::fs::read(&made).map_err(|e| e.to_string());
            let _ = std::fs::remove_dir_all(made.parent().unwrap_or(&made));
            (b?, said)
        }
        e => return Err(format!("no .{e} is written here")),
    };
    zip::replace(path, &bytes)?;
    Ok(said)
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.into() } else { s.chars().take(n).collect::<String>() + "…" }
}

/// A number without its fraction, as far as anything here counts (a file can
/// say 1e308).
pub(crate) fn whole(v: f64) -> i64 {
    v.floor().clamp(-1e12, 1e12) as i64
}

/// Days since 1899-12-30: how a spreadsheet keeps a date.
pub fn serial(y: i64, m: i64, d: i64) -> f64 {
    let [y, m, d] = [y, m, d].map(|n| n.clamp(-1 << 30, 1 << 30));
    // (months past the year's end run on into the next)
    let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468 + 25_569) as f64
}

pub fn civil(serial: f64) -> (i64, i64, i64) {
    let z = whole(serial) - 25_569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// A date as its cell shows it.
pub fn day(v: f64, format: &str) -> String {
    let (y, m, d) = civil(v);
    let s = if format.starts_with("dd") { format!("{d:02}.{m:02}.{y}") } else { format!("{y}-{m:02}-{d:02}") };
    let mins = ((v - v.floor()) * 1440.0).round() as i64;
    if format.contains("hh") { format!("{s} {:02}:{:02}", mins / 60 % 24, mins % 60) } else { s }
}

/// The date and time where this computer is, as a sheet counts them.
fn here() -> f64 {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as libc::time_t;
    #[cfg(windows)]
    let at = s as f64 + chuck_win::ahead() as f64;
    // SAFETY: both point to values of our own, and it writes nothing but the second.
    #[cfg(unix)]
    let at = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&s, &mut tm);
        s as f64 + tm.tm_gmtoff as f64
    };
    (at / 86_400.0 * 1e5).floor() / 1e5 + 25_569.0
}

fn now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (y, m, d) = civil((s / 86400) as f64 + 25_569.0);
    format!("{y}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600 % 24, s / 60 % 60, s % 60)
}

/// White or near-black, whichever is read on this colour.
fn ink_on(rgb: &str) -> &'static str {
    let c = |i: usize| u32::from_str_radix(rgb.get(i..i + 2).unwrap_or("0"), 16).unwrap_or(0) as f64 / 255.0;
    let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    if 0.2126 * lin(c(0)) + 0.7152 * lin(c(2)) + 0.0722 * lin(c(4)) > 0.3 { "111111" } else { "FFFFFF" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_what_is_in_it_whatever_its_name() {
        let dir = std::env::temp_dir().join(format!("chuck-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sheet = make(&dir.join("a.xlsx"), "# S\nName,Euro\nAna,5\n");
        let put = |name: &str, b: &[u8]| { let p = dir.join(name); std::fs::write(&p, b).unwrap(); say(&p) };
        // a new file under an old name, a list called Excel, a PDF called Word
        assert!(put("new.xls", &sheet).unwrap().unwrap().contains("| Ana | 5 |"));
        let list = put("list.xls", b"Name\tEuro\nAna\t5\n");
        assert!(list.is_none() || list.unwrap().unwrap().contains("Ana\t5"));
        assert_eq!(really(&dir.join("new.xls"), "xls".into()), "xlsx");
        std::fs::write(dir.join("b.docx"), b"%PDF-1.7\n").unwrap();
        assert_eq!(really(&dir.join("b.docx"), "docx".into()), "pdf");
        // and what is right stays right
        std::fs::write(dir.join("c.xlsx"), &sheet).unwrap();
        assert_eq!(really(&dir.join("c.xlsx"), "xlsx".into()), "xlsx");
        assert_eq!(really(&dir.join("c.xlsm"), "xlsm".into()), "xlsm");
        std::fs::remove_dir_all(&dir).ok();
    }

    fn make(p: &Path, text: &str) -> Vec<u8> {
        write(p, text).unwrap();
        std::fs::read(p).unwrap()
    }

    #[test]
    fn days_are_counted_as_a_spreadsheet_does() {
        assert_eq!((serial(1900, 3, 1), serial(2026, 12, 22), serial(1970, 1, 1), serial(2026, 14, 1)), (61.0, 46378.0, 25569.0, serial(2027, 2, 1)));
        for v in [1.0, 60.0, 25569.0, 46378.0, 73050.0] {
            let (y, m, d) = civil(v);
            assert_eq!(serial(y, m, d), v);
        }
        assert_eq!((day(46378.5, "yyyy-mm-dd hh:mm"), day(46378.0, "dd.mm.yyyy")), ("2026-12-22 12:00".into(), "22.12.2026".into()));
        assert_eq!((ink_on("1F4E79"), ink_on("FFD54A")), ("FFFFFF", "111111"));
    }
}
