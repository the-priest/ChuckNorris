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
pub mod md;
pub mod num;
pub mod pdf;
mod parts;
pub mod pptx;
pub mod read;
mod rows;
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

/// What a file says, when it isn't plain text itself: an Office file, a PDF,
/// a book, an archive's list. None: it's none of these.
pub fn say(path: &Path) -> Option<Result<String, String>> {
    let e = ext(path);
    Some(match e.as_str() {
        e if read::can(e) => read::read(path),
        // (a form: what can be filled in comes first)
        "pdf" => see::pdf_text(path).map(|t| match pdf::fields(path) {
            Some(f) if t.is_empty() => f + "\n(its pages are pictures: what they say is seen with a look)\n",
            Some(f) => f + "\n" + &t,
            None => t,
        }),
        "doc" | "xls" | "ppt" | "rtf" | "dot" | "xlt" | "pps" | "wps" | "wpd" | "pages" => see::old_text(path),
        "zip" | "jar" | "apk" | "whl" | "xpi" | "cbz" => std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| zip::list(&b)).map(|l| {
            let sum: u64 = l.iter().map(|x| x.1).sum();
            format!("{} files, {} KB unpacked (unzip it to use them)\n{}", l.len(), sum.div_ceil(1024), l.iter().map(|(n, s)| format!("{s:>10}  {n}")).collect::<Vec<_>>().join("\n"))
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
            (b, [vec![format!("{n} slides")], said].concat().join("\n"))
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
    // SAFETY: both point to values of our own, and it writes nothing but the second.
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
