//! What has to be done by a program that is on the computer: a PDF's words
//! and pages (poppler), old Office files (LibreOffice), pictures of any kind
//! and films (whichever converter is there).

use crate::scratch::name as scratch;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Run a program to its end (or `secs`); what it wrote.
pub fn tool(cmd: &str, args: &[&str], secs: u64) -> Result<Vec<u8>, String> {
    let out = scratch("out")?;
    let err = scratch("err")?;
    let file = |p: &Path| std::fs::File::create(p).map(Stdio::from).map_err(|e| e.to_string());
    let r = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(file(&out)?).stderr(file(&err)?).spawn()
        .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { format!("{cmd} isn't installed") } else { format!("{cmd}: {e}") })
        .and_then(|mut c| {
            let t0 = Instant::now();
            loop {
                match c.try_wait() {
                    Ok(Some(s)) if s.success() => return std::fs::read(&out).map_err(|e| e.to_string()),
                    Ok(Some(_)) => {
                        let e = std::fs::read(&err).unwrap_or_default();
                        return Err(format!("{cmd}: {}", crate::cut(String::from_utf8_lossy(&e).trim(), 300)));
                    }
                    Ok(None) if t0.elapsed() > Duration::from_secs(secs) => {
                        let _ = c.kill();
                        let _ = c.wait();
                        return Err(format!("{cmd} didn't finish in {secs} s"));
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(if t0.elapsed().as_millis() < 200 { 4 } else { 30 })),
                    Err(e) => return Err(e.to_string()),
                }
            }
        });
    let _ = std::fs::remove_file(out);
    let _ = std::fs::remove_file(err);
    r
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap_or("")
}

pub const POPPLER: &str = "install poppler-utils (Arch: poppler)";

/// Ask poppler; a PDF too damaged for it is mended first.
fn poppler<T>(p: &Path, ask: impl Fn(&Path) -> Result<T, String>) -> Result<T, String> {
    let e = match ask(p) { Err(e) => e, r => return r };
    if e.contains("isn't installed") {
        return Err(format!("{e}: {POPPLER}"));
    }
    if e.contains("Incorrect password") {
        return Err(crate::lock::LOCKED.into());
    }
    if e.contains("didn't finish") {
        return Err(e);
    }
    let whole = crate::pdf::mended(p)?;
    let r = ask(&whole);
    let _ = std::fs::remove_file(whole);
    r.map_err(|_| e)
}

/// A PDF's words, page by page; empty when it is only pictures of pages.
pub fn pdf_text(p: &Path) -> Result<String, String> {
    let b = poppler(p, |p| tool("pdftotext", &["-layout", "-enc", "UTF-8", s(p), "-"], 60))?;
    let t = String::from_utf8_lossy(&b);
    let pages: Vec<&str> = t.trim_end_matches('\u{c}').split('\u{c}').collect();
    let words: usize = pages.iter().map(|p| p.chars().filter(|c| c.is_alphanumeric()).count()).sum();
    if words < 4 {
        return Ok(String::new());
    }
    let mut o = String::new();
    if words < 12 * pages.len() {
        o += "(few words for its pages: what they show is seen with a look)\n";
    }
    for (i, p) in pages.iter().enumerate() {
        if pages.len() > 1 {
            o += &format!("— page {} of {} —\n", i + 1, pages.len());
        }
        let mut gap = false;
        for l in p.lines().map(str::trim_end) {
            if l.is_empty() {
                gap = true;
                continue;
            }
            if gap && !o.ends_with("—\n") {
                o.push('\n');
            }
            gap = false;
            o += l;
            o.push('\n');
        }
    }
    Ok(o)
}

/// The words of a PDF in the order they are read, for an ear: columns one after the other, no running heads, no page
/// numbers, no words cut in two at a line's end. (`only`: these pages, from 1.)
pub fn pdf_prose(p: &Path, only: Option<(usize, usize)>) -> Result<String, String> {
    let (a, b) = only.map_or((1, usize::MAX), |(a, b)| (a.max(1), b));
    let (from, to) = (a.to_string(), b.min(1_000_000).to_string());
    let t = poppler(p, |p| tool("pdftotext", &["-enc", "UTF-8", "-f", &from, "-l", &to, s(p), "-"], 120))?;
    Ok(prose(&String::from_utf8_lossy(&t)))
}

fn prose(t: &str) -> String {
    let pages: Vec<Vec<&str>> = t.trim_end_matches('\u{c}').split('\u{c}').map(|p| p.lines().map(str::trim).collect()).collect();
    // what stands at the top or the foot of several pages is no part of the text
    let key = |l: &str| l.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect::<String>();
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let ends = |p: &[&str]| -> Vec<usize> {
        let full: Vec<usize> = (0..p.len()).filter(|i| !p[*i].is_empty()).collect();
        let mut e: Vec<usize> = full.iter().take(2).chain(full.iter().rev().take(2)).copied().collect();
        e.sort_unstable();
        e.dedup();
        e
    };
    for p in &pages {
        let mut k: Vec<String> = ends(p).into_iter().map(|i| key(p[i])).collect();
        k.sort_unstable();
        k.dedup();
        k.into_iter().for_each(|k| *seen.entry(k).or_default() += 1);
    }
    let number = |l: &str| l.len() < 24 && l.chars().any(|c| c.is_ascii_digit()) && l.split(|c: char| !c.is_alphanumeric()).all(|w| w.is_empty() || w.chars().all(|c| c.is_ascii_digit()) || matches!(w.to_lowercase().as_str(), "page" | "of" | "seite" | "von" | "stranica" | "p"));
    let mut lines: Vec<&str> = Vec::new();
    for p in &pages {
        // (one page number at each end: another number there is the text's)
        let mut off: Vec<usize> = Vec::new();
        let full: Vec<usize> = (0..p.len()).filter(|i| !p[*i].is_empty()).collect();
        for way in [full.clone(), full.iter().rev().copied().collect()] {
            let mut numbered = false;
            for i in way.into_iter().take(2) {
                let again = seen.get(&key(p[i])).copied().unwrap_or(0);
                let running = pages.len() > 2 && again > 1 && again * 3 >= pages.len() && !key(p[i]).is_empty();
                if !running && (numbered || !number(p[i])) { break }
                numbered |= number(p[i]);
                off.push(i);
            }
        }
        let kept: Vec<&str> = (0..p.len()).filter(|i| !off.contains(i)).map(|i| p[i]).collect();
        let from = kept.iter().position(|l| !l.is_empty()).unwrap_or(kept.len());
        while lines.last().is_some_and(|l| l.is_empty()) { lines.pop(); }
        // (a sentence goes on over the page)
        if lines.last().is_some_and(|l| l.ends_with(['.', '!', '?', ':', '”', '"', '»', '…'])) || kept.get(from).is_none_or(|l| !l.starts_with(char::is_lowercase)) { lines.push("") }
        lines.extend(&kept[from..]);
    }
    let all: std::collections::HashSet<&str> = t.split(|c: char| !(c.is_alphanumeric() || c == '-')).collect();
    let mut wide: Vec<usize> = lines.iter().map(|l| l.chars().count()).filter(|n| *n > 20).collect();
    wide.sort_unstable();
    let wide = wide.get(wide.len() * 3 / 4).copied().unwrap_or(0);
    let mut o = String::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        let next = lines.get(i + 1).copied().unwrap_or("");
        let cut = l.strip_suffix(['-', '\u{ad}', '‐']).filter(|b| b.ends_with(char::is_alphabetic) && next.starts_with(char::is_lowercase));
        match cut {
            Some(b) => {
                let (head, tail) = (b.rsplit(|c: char| !(c.is_alphanumeric() || c == '-')).next().unwrap_or(""), next.split(|c: char| !(c.is_alphanumeric() || c == '-')).next().unwrap_or(""));
                let hyphen = l.ends_with(['-', '‐']) && !all.contains(format!("{head}{tail}").as_str()) && (all.contains(format!("{head}-{tail}").as_str()) || head.contains('-'));
                o += b;
                if hyphen { o.push('-') }
            }
            None => {
                o += l;
                o.push('\n');
                // (a paragraph that ends short of the margin, with no space under it)
                if l.ends_with(['.', '!', '?', '”', '"', '»']) && l.chars().count() * 4 < wide * 3 && !next.is_empty() { o.push('\n') }
            }
        }
        i += 1;
    }
    o
}

/// A word on a page, and where it is: in points, from the top left corner.
#[derive(Clone)]
pub struct Word {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub t: String,
}

/// Every word on these pages of a PDF, with its place; (the pages before them are empty).
pub fn pdf_words(p: &Path, from: usize, to: usize) -> Result<Vec<Vec<Word>>, String> {
    let b = poppler(p, |p| tool("pdftotext", &["-bbox", "-enc", "UTF-8", "-f", &from.to_string(), "-l", &to.to_string(), s(p), "-"], 60))?;
    let mut o: Vec<Vec<Word>> = vec![vec![]; from.saturating_sub(1)];
    for l in String::from_utf8_lossy(&b).lines().map(str::trim_start) {
        if l.starts_with("<page ") {
            o.push(vec![]);
        } else if let (Some(w), Some(page)) = (l.strip_prefix("<word "), o.last_mut()) {
            let n = |k: &str| w.split_once(k).and_then(|(_, r)| r.split_once('"')).and_then(|(n, _)| n.parse::<f64>().ok()).unwrap_or(0.0);
            let t = w.split_once('>').and_then(|(_, t)| t.rsplit_once("</word>")).map(|(t, _)| crate::xml::unesc(t)).unwrap_or_default();
            page.push(Word { x0: n("xMin=\""), y0: n("yMin=\""), x1: n("xMax=\""), y1: n("yMax=\""), t: t.to_string() });
        }
    }
    Ok(o)
}

/// The words of a scan, where a reader of pictures (tesseract) is installed.
pub fn ocr(picture: &Path) -> Option<String> {
    #[cfg(windows)]
    if let Some(all) = chuck_win::read::words(picture) {
        let lines: Vec<String> = all.iter().map(|l| l.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ")).collect();
        return Some(lines.join("\n")).filter(|t| t.len() > 3);
    }
    let b = tool("tesseract", &[s(picture), "-", "-l", languages()?], 60).ok()?;
    Some(String::from_utf8_lossy(&b).trim().to_string()).filter(|t| t.len() > 3)
}

/// What the reader of pictures reads here: the user's language, and English. None: there is no reader.
fn languages() -> Option<&'static str> {
    static L: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let b = tool("tesseract", &["--list-langs"], 10).ok()?;
        let has: Vec<String> = String::from_utf8_lossy(&b).lines().skip(1).map(|l| l.trim().to_string()).collect();
        let user = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or_default();
        Some(wanted(&user, &has).join("+")).filter(|l| !l.is_empty())
    }).as_deref()
}

/// Of the languages it `has`, those for a user of `locale` (`de_AT.UTF-8`).
fn wanted<'a>(locale: &str, has: &'a [String]) -> Vec<&'a str> {
    const NAMES: &str = "de deu fr fra es spa it ita pt por nl nld pl pol cs ces sk slk sl slv hr hrv bs bos sr srp ru rus uk ukr bg bul mk mkd \
        sv swe da dan nb nor nn nor fi fin et est lv lav lt lit hu hun ro ron el ell tr tur ar ara he heb fa fas hi hin bn ben th tha vi vie id ind \
        ms msa ja jpn ko kor zh chi_sim ca cat eu eus gl glg is isl ga gle cy cym sq sqi ka kat hy hye az aze kk kaz";
    let short = locale.split(['_', '.', '@']).next().unwrap_or("");
    let names: Vec<&str> = NAMES.split_whitespace().collect();
    let own = if locale.starts_with("zh_TW") || locale.starts_with("zh_HK") { "chi_tra" } else { names.chunks(2).find(|c| c[0] == short).map_or("eng", |c| c[1]) };
    let mut out: Vec<&str> = has.iter().map(String::as_str).filter(|l| *l == own || *l == "eng").collect();
    out.sort_by_key(|l| *l != own);
    if out.is_empty() {
        out.extend(has.iter().map(String::as_str).find(|l| *l != "osd"));
    }
    out
}

/// Can words on pictures be read here (is tesseract installed)? On Windows that is Windows' own business.
pub fn reads_pictures() -> bool {
    #[cfg(windows)]
    if chuck_win::read::reads() {
        return true;
    }
    languages().is_some()
}

/// The words on a picture that is one column of lines, and where they stand.
pub fn places(picture: &Path) -> Option<Vec<Word>> {
    #[cfg(windows)]
    if let Some(all) = chuck_win::read::words(picture) {
        // (it doesn't say how sure it is: a lone sign is mostly an icon)
        return Some(all.into_iter().flatten().filter(|w| w.t.chars().any(char::is_alphanumeric))
            .map(|w| Word { x0: w.x, y0: w.y, x1: w.x + w.w, y1: w.y + w.h, t: w.t }).collect());
    }
    let b = tool("env", &["OMP_THREAD_LIMIT=1", "tesseract", s(picture), "-", "--psm", "6", "-l", languages()?, "tsv"], 15).ok()?;
    Some(surely(&String::from_utf8_lossy(&b)))
}

/// Of tesseract's table (level page block par line word left top width
/// height sureness text) the words it is sure enough of.
fn surely(tsv: &str) -> Vec<Word> {
    tsv.lines().filter_map(|l| {
        let c: Vec<&str> = l.splitn(12, '\t').collect();
        let n = |i: usize| c.get(i).and_then(|x| x.trim().parse::<f64>().ok()).unwrap_or(0.0);
        let t = c.get(11).map_or("", |t| t.trim());
        // (an icon is read as a sign or a letter: only what is surely one is taken)
        let needs = match t.chars().filter(|x| x.is_alphanumeric()).count() { 0 => return None, 1 => 80.0, 2 => 65.0, _ => 50.0 };
        (n(0) == 5.0 && n(10) >= needs).then(|| Word { x0: n(6), y0: n(7), x1: n(6) + n(8), y1: n(7) + n(9), t: t.to_string() })
    }).collect()
}

/// (pages, width, height in points)
pub fn pdf_info(p: &Path) -> Result<(usize, f64, f64), String> {
    let b = poppler(p, |p| tool("pdfinfo", &[s(p)], 20))?;
    let t = String::from_utf8_lossy(&b);
    let line = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
    let size = line("Page size:");
    let mut n = size.split_whitespace().filter_map(|w| w.parse::<f64>().ok());
    Ok((line("Pages:").parse().map_err(|_| "it isn't a PDF")?, n.next().unwrap_or(595.0), n.next().unwrap_or(842.0)))
}

/// One picture: width, height, and its bytes, red green blue.
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

/// The plainest picture file there is (P6).
fn ppm(b: &[u8]) -> Option<Image> {
    let (mut i, mut n) = (2, Vec::new());
    while n.len() < 3 {
        while b.get(i)?.is_ascii_whitespace() {
            i += 1;
        }
        if b[i] == b'#' {
            while *b.get(i)? != b'\n' {
                i += 1;
            }
            continue;
        }
        let from = i;
        while b.get(i)?.is_ascii_digit() {
            i += 1;
        }
        n.push(std::str::from_utf8(&b[from..i]).ok()?.parse::<usize>().ok()?);
    }
    let (w, h) = (n[0], n[1]);
    let rgb = b.get(i + 1..i + 1 + w.checked_mul(h)?.checked_mul(3)?)?.to_vec();
    (b.starts_with(b"P6") && n[2] == 255).then_some(Image { w, h, rgb })
}

pub fn png(i: &Image) -> Vec<u8> {
    use std::io::Write;
    let mut raw = Vec::with_capacity((i.w * 3 + 1) * i.h);
    for r in i.rgb.chunks(i.w * 3) {
        raw.push(0);
        raw.extend_from_slice(r);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    let _ = z.write_all(&raw);
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |k: &[u8], d: &[u8]| {
        o.extend((d.len() as u32).to_be_bytes());
        let mut c = flate2::Crc::new();
        c.update(k);
        c.update(d);
        o.extend_from_slice(k);
        o.extend_from_slice(d);
        o.extend(c.sum().to_be_bytes());
    };
    let mut head = Vec::new();
    head.extend((i.w as u32).to_be_bytes());
    head.extend((i.h as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &z.finish().unwrap_or_default());
    chunk(b"IEND", &[]);
    o
}

/// The largest side of what is shown (a model reads no more).
const SIDE: f64 = 1568.0;
/// The most pages in one picture.
pub const PAGES: usize = 12;

/// How many across, for `n` pages of this shape.
fn across(n: usize, w: f64, h: f64) -> usize {
    (1..=n.max(1)).max_by(|a, b| {
        let fit = |c: usize| {
            let rows = n.div_ceil(c) as f64;
            (SIDE / (c as f64 * w)).min(SIDE * 0.8 / (rows * h))
        };
        fit(*a).total_cmp(&fit(*b))
    }).unwrap_or(1)
}

/// Pages `from..=to` of a PDF side by side, as one PNG; (picture, first, last, how many there are)
pub fn pdf_look(p: &Path, from: usize, to: usize) -> Result<(Vec<u8>, usize, usize, usize), String> {
    let (all, w, h) = pdf_info(p)?;
    let from = from.clamp(1, all.max(1));
    let to = to.clamp(from, all.max(1)).min(from + PAGES - 1);
    let n = to - from + 1;
    let cols = across(n, w, h);
    let gap = 10;
    let cell = (SIDE / cols as f64 - gap as f64).min((SIDE / n.div_ceil(cols) as f64) * w / h).max(120.0) as usize;
    let out = scratch("pages")?;
    poppler(p, |p| tool("pdftoppm", &["-f", &from.to_string(), "-l", &to.to_string(), "-scale-to-x", &cell.to_string(), "-scale-to-y", "-1", "-cropbox", s(p), s(&out)], 60))?;
    let dir = out.parent().ok_or("no folder")?;
    let own = format!("{}-", out.file_name().and_then(|n| n.to_str()).unwrap_or(""));
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&own))).collect();
    files.sort();
    let ims: Vec<Image> = files.iter().filter_map(|f| {
        let i = std::fs::read(f).ok().and_then(|b| ppm(&b));
        let _ = std::fs::remove_file(f);
        i
    }).collect();
    if ims.is_empty() {
        return Err("its pages couldn't be drawn".into());
    }
    Ok((png(&sheet(&ims, cols, gap)), from, to, all))
}

fn sheet(ims: &[Image], cols: usize, gap: usize) -> Image {
    if let [one] = ims {
        return Image { w: one.w, h: one.h, rgb: one.rgb.clone() };
    }
    let (cw, ch) = (ims.iter().map(|i| i.w).max().unwrap_or(1), ims.iter().map(|i| i.h).max().unwrap_or(1));
    let (w, h) = (cols * (cw + gap) + gap, ims.len().div_ceil(cols) * (ch + gap) + gap);
    let mut rgb = vec![0x70; w * h * 3];
    for (k, i) in ims.iter().enumerate() {
        let (x, y) = (gap + (k % cols) * (cw + gap), gap + (k / cols) * (ch + gap));
        for r in 0..i.h {
            let to = ((y + r) * w + x) * 3;
            rgb[to..to + i.w * 3].copy_from_slice(&i.rgb[r * i.w * 3..(r + 1) * i.w * 3]);
        }
    }
    Image { w, h, rgb }
}

/// Any Office file in another format, made by LibreOffice. (With a profile
/// of its own: the user's, when it is open, would take the file and say nothing.)
pub fn convert(p: &Path, to: &str) -> Result<PathBuf, String> {
    let cmd = ["soffice", "libreoffice"].into_iter().find(|c| has(c)).ok_or("LibreOffice isn't installed")?;
    let dir = scratch("dir")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let home = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"))).unwrap_or(std::env::temp_dir()).join("chuck/office");
    // one at a time: two would share it
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _held = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let me = format!("-env:UserInstallation=file://{}", s(&home).replace(' ', "%20"));
    tool(cmd, &[&me, "--headless", "--norestore", "--convert-to", to, "--outdir", s(&dir), s(p)], 120)?;
    let made = std::fs::read_dir(&dir).ok().and_then(|mut d| d.next()).and_then(|e| e.ok()).map(|e| e.path());
    made.ok_or_else(|| "LibreOffice couldn't open it".to_string())
}

pub fn has(cmd: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
}

/// The words of a file in one of the old formats.
pub fn old_text(p: &Path, ext: &str) -> Result<String, String> {
    let to = match ext { "xls" | "xlt" => "xlsx", "ppt" | "pps" => "pptx", _ => "docx" };
    let made = convert(p, to).map_err(|e| format!("a .{ext} is read by LibreOffice: {e}"))?;
    let t = crate::read::read(&made);
    let _ = std::fs::remove_dir_all(made.parent().unwrap_or(&made));
    t
}

/// A picture of any kind as one a model can be shown: a PNG or JPEG that
/// isn't huge. None: it is that already.
pub fn small(p: &Path) -> Result<Option<Vec<u8>>, String> {
    let b = std::fs::read(p).map_err(|e| format!("couldn't open {}: {e}", p.display()))?;
    let known = crate::parts::picture(&b);
    if known.is_some_and(|(k, w, h)| k != "gif" && b.len() < 1_500_000 && w.max(h) <= 2600) {
        return Ok(None);
    }
    match drawn(p, 1568) {
        Ok(b) => Ok(Some(b)),
        Err(_) if known.is_some() && b.len() < 7_000_000 => Ok(None),
        Err(e) => Err(e),
    }
}

/// A picture of any kind as a PNG, as big as it is (up to what a page can show).
pub fn to_png(p: &Path) -> Result<Vec<u8>, String> {
    drawn(p, 3000)
}

fn drawn(p: &Path, side: usize) -> Result<Vec<u8>, String> {
    let out = scratch("png")?;
    let (i, o) = (s(p), s(&out));
    let (box_, side_) = (format!("{side}x{side}>"), side.to_string());
    let (side, fit) = (side_.as_str(), format!("scale='min({side},iw)':'min({side},ih)':force_original_aspect_ratio=decrease"));
    let svg = crate::ext(p).starts_with("svg");
    let tries: [(&str, Vec<&str>); 6] = [("rsvg-convert", vec!["-w", "1400", "-b", "white", "-o", o, i]), ("gdk-pixbuf-thumbnailer", vec!["-s", side, i, o]), ("ffmpeg", vec!["-v", "error", "-y", "-i", i, "-frames:v", "1", "-vf", &fit, o]),
        ("magick", vec![i, "-auto-orient", "-resize", &box_, o]), ("convert", vec![i, "-auto-orient", "-resize", &box_, o]), ("heif-convert", vec![i, o])];
    let mut why = String::new();
    for (cmd, args) in tries.iter().filter(|(c, _)| (svg || *c != "rsvg-convert") && has(c)) {
        match tool(cmd, args, 40) {
            Ok(_) => if let Ok(b) = std::fs::read(&out) {
                let _ = std::fs::remove_file(&out);
                if crate::parts::picture(&b).is_some() {
                    return Ok(b);
                }
            },
            Err(e) => why = e,
        }
    }
    let _ = std::fs::remove_file(&out);
    Err(if why.is_empty() { "nothing here can open that kind of picture (install imagemagick or ffmpeg)".into() } else { why })
}

/// A film as one picture: twelve moments of it, in order; and how long it is.
pub fn film(p: &Path) -> Result<(Vec<u8>, f64), String> {
    let b = tool("ffprobe", &["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", s(p)], 20)?;
    let secs: f64 = String::from_utf8_lossy(&b).trim().parse().unwrap_or(0.0);
    let out = scratch("png")?;
    let f = format!("fps={:.6},scale=384:-2,tile=4x3:padding=6", 12.0 / secs.max(0.5));
    tool("ffmpeg", &["-v", "error", "-y", "-i", s(p), "-vf", &f, "-frames:v", "1", s(&out)], 90)?;
    let b = std::fs::read(&out).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    Ok((b?, secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_on_a_picture_are_taken_when_they_are_sure() {
        let row = |x: u32, sure: f32, t: &str| format!("5\t1\t1\t1\t1\t1\t{x}\t10\t20\t12\t{sure}\t{t}\n");
        let t = ["level\tpage_num\tx\n4\t1\t1\t1\t1\t0\t0\t0\t9\t9\t-1\t\n".to_string(), row(5, 96.0, "Open"), row(30, 91.0, "©"), row(60, 50.0, "o"), row(90, 90.0, "7")].concat();
        let w = surely(&t);
        assert_eq!(w.iter().map(|w| (w.t.as_str(), w.x0, w.x1, w.y1)).collect::<Vec<_>>(), [("Open", 5.0, 25.0, 22.0), ("7", 90.0, 110.0, 22.0)]);
        let has: Vec<String> = ["deu", "eng", "fra", "osd"].map(String::from).to_vec();
        assert_eq!((wanted("de_AT.UTF-8", &has), wanted("C.UTF-8", &has), wanted("nl_NL", &has[2..])), (vec!["deu", "eng"], vec!["eng"], vec!["fra"]));
    }

    #[test]
    fn a_pdf_is_put_in_order_for_an_ear() {
        let page = |n: usize, body: &str| format!("The Long Report\n\n{body}\n\nPage {n} of 3\n\n\u{c}");
        let t = [page(1, "It began in the spring, when nobody was look-\ning at the well-\nknown river. Everybody\nslept."), page(2, "and nobody knew it. A looking glass, a well-known one, and here is a line of some length."), page(3, "The end of it.\n1984")].concat();
        assert_eq!(prose(&t).split("\n").filter(|l| !l.is_empty()).collect::<Vec<_>>(), ["It began in the spring, when nobody was looking at the well-known river. Everybody", "slept.", "and nobody knew it. A looking glass, a well-known one, and here is a line of some length.", "The end of it.", "1984"]);
    }

    #[test]
    fn a_picture_is_put_together() {
        let i = ppm(b"P6\n# made by hand\n2 1\n255\n\x01\x02\x03\x04\x05\x06").unwrap();
        assert_eq!((i.w, i.h, i.rgb.len()), (2, 1, 6));
        assert!(ppm(b"P6 9999999 9999999 255 x").is_none() && ppm(b"").is_none());
        let s = sheet(&[i, Image { w: 1, h: 2, rgb: vec![9; 6] }], 2, 1);
        assert_eq!((s.w, s.h, &s.rgb[(7 + 1) * 3..(7 + 1) * 3 + 6]), (7, 4, &[1u8, 2, 3, 4, 5, 6][..]));
        let p = png(&s);
        assert_eq!(crate::parts::picture(&p), Some(("png", 7, 4)));
        assert_eq!((across(1, 595.0, 842.0), across(6, 595.0, 842.0), across(6, 960.0, 540.0), across(2, 595.0, 842.0)), (1, 3, 2, 2));
    }

    #[test]
    fn a_program_that_isnt_there_or_hangs_is_said() {
        assert!(tool("no-such-program", &[], 1).unwrap_err().contains("isn't installed"));
        assert!(tool("sleep", &["5"], 0).unwrap_err().contains("didn't finish"));
        assert_eq!(tool("echo", &["hi"], 5).unwrap(), b"hi\n");
    }
}
