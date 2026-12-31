//! Documents: made from Markdown, changed in place, and looked at as they
//! come out (what the AI made is shown to it, page by page).

use chuck_win::names::Real;
use crate::agent::Ctx;
use chuck_core::AgentId;
use chuck_office::{ext, see};
use chuck_sandbox::Access;
use std::path::{Path, PathBuf};

/// Is this written as a document, not as the text it is given?
pub fn is(path: &str) -> bool {
    chuck_office::made(&ext(Path::new(path)))
}

/// Can it be changed in place?
pub fn editable(path: &str) -> bool {
    let e = ext(Path::new(path));
    chuck_office::edit::can(&e) || chuck_office::pdf::can(&e)
}

/// Change a document in place. -> (its change, what came of it, the pages of a PDF to look at)
pub type Changed = (chuck_tools::Change, String, Option<(usize, usize)>);
pub fn edit(dir: &Path, rel: &str, root: &Path, body: &str, access: Access) -> Result<Changed, String> {
    if !chuck_office::pdf::can(&ext(Path::new(rel))) {
        return chuck_tools::edit_office(dir, rel, body).map(|(c, s)| (c, s, None)).map_err(|e| e.to_string());
    }
    // a signature, a file to add: named from the project's folder, or from where the PDF is
    let own = chuck_tools::safe(dir, rel).map_err(|e| e.to_string())?.parent().unwrap_or(dir).to_path_buf();
    let find = |n: &str| {
        let n = n.trim().strip_prefix("file://").unwrap_or(n.trim());
        let p = [place(root, n), own.join(n)].into_iter().find(|p| p.is_file())?.real().ok()?;
        let inside = access.full() || root.real().is_ok_and(|r| p.starts_with(r));
        (inside && !chuck_sandbox::secret_path(&p)).then_some(p)
    };
    chuck_tools::edit_pdf(dir, rel, body, &find).map(|(c, e)| (c, e.said, e.pages)).map_err(|e| e.to_string())
}

/// Write a document from Markdown (a PDF: or from HTML). -> (its change, what came of it)
pub fn write(dir: &Path, rel: &str, body: &str, access: Access) -> Result<(chuck_tools::Change, String), String> {
    let p = chuck_tools::fs::writable(dir, rel).map_err(|e| e.to_string())?;
    if p.is_dir() {
        return Err(format!("{rel} is a folder"));
    }
    if body.trim().is_empty() {
        return Err("there is nothing in it".into());
    }
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("couldn't make its folder: {e}"))?;
    }
    if !access.full() {
        // in a restricted folder a document shows the folder's own pictures only
        let root = dir.real().unwrap_or_else(|_| dir.to_path_buf());
        if let Some(out) = pictures(body).into_iter().find(|f| {
            let f = p.parent().unwrap_or(dir).join(f.strip_prefix("file://").unwrap_or(f));
            f.real().is_ok_and(|f| !f.starts_with(&root) || chuck_sandbox::secret_path(&f))
        }) {
            return Err(format!("the picture {out} is outside this folder, which has restricted access"));
        }
    }
    let before = p.is_file().then(|| chuck_office::say(&p).and_then(|t| t.ok()).unwrap_or_default());
    let said = if ext(&p) == "pdf" { pdf(&p, body, dir, access)? } else { chuck_office::write(&p, body)? };
    let after = chuck_office::say(&p).and_then(|t| t.ok()).unwrap_or_default();
    let root = dir.real().unwrap_or_else(|_| dir.to_path_buf());
    let rel = chuck_win::names::slashed(p.strip_prefix(&root).unwrap_or(&p));
    Ok((chuck_tools::Change { rel, path: p, before, after: Some(after), note: None }, said))
}

/// Write a document that looks like another one and says something else.
/// -> (its change, what came of it)
pub fn fill(dir: &Path, rel: &str, like: &Path, body: &str) -> Result<(chuck_tools::Change, String), String> {
    let p = chuck_tools::fs::writable(dir, rel).map_err(|e| e.to_string())?;
    if !like.is_file() {
        return Err(format!("there is no file {}", like.display()));
    }
    let (bytes, said) = chuck_office::like::fill(like, body)?;
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("couldn't make its folder: {e}"))?;
    }
    let before = p.is_file().then(|| chuck_office::say(&p).and_then(|t| t.ok()).unwrap_or_default());
    if ext(&p) == "pdf" {
        // (printed by LibreOffice: a browser doesn't know the layout)
        let tmp = p.with_file_name(format!(".chuck-{}.{}", std::process::id(), ext(like)));
        std::fs::write(&tmp, bytes).map_err(|e| format!("couldn't write there: {e}"))?;
        let r = see::convert(&tmp, "pdf");
        let _ = std::fs::remove_file(&tmp);
        let out = r?;
        let done = std::fs::copy(&out, &p).map_err(|e| e.to_string());
        let _ = std::fs::remove_dir_all(out.parent().unwrap_or(&out));
        done?;
    } else {
        chuck_office::zip::replace(&p, &bytes)?;
    }
    let after = chuck_office::say(&p).and_then(|t| t.ok()).unwrap_or_default();
    let root = dir.real().unwrap_or_else(|_| dir.to_path_buf());
    let rel = chuck_win::names::slashed(p.strip_prefix(&root).unwrap_or(&p));
    Ok((chuck_tools::Change { rel, path: p, before, after: Some(after), note: None }, said))
}

/// The pictures a text shows.
fn pictures(body: &str) -> Vec<String> {
    body.split("![").skip(1).filter_map(|r| {
        let r = r.split_once("](")?.1;
        Some(r[..r.find(')')?].trim().trim_matches(['<', '>']).to_string())
    }).collect()
}

fn pdf(p: &Path, body: &str, root: &Path, access: Access) -> Result<String, String> {
    let page = body.trim_start().get(..200.min(body.trim_start().len())).unwrap_or(body.trim_start()).to_lowercase();
    let own = page.starts_with("<!doctype") || page.starts_with("<html");
    let dir = p.parent().unwrap_or(root);
    let doc = chuck_office::md::parse(body);
    let (html, missing) = if own { (body.to_string(), vec![]) } else { chuck_office::html::make(&doc, dir) };
    // (beside the PDF, so that pictures named from there are found)
    let tmp = dir.join(format!(".chuck-{}.html", std::process::id()));
    std::fs::write(&tmp, html).map_err(|e| format!("couldn't write there: {e}"))?;
    let files = if access.full() { Default::default() } else { chuck_web::browser::Files { root: Some(root.to_path_buf()), hidden: vec![] } };
    let made = dir.join(format!(".chuck-{}.pdf", std::process::id()));
    let r = chuck_web::browser::print(&tmp, &made, files, access == Access::Sandbox);
    let _ = std::fs::remove_file(&tmp);
    match r {
        Ok(()) => std::fs::rename(&made, p).map_err(|e| format!("couldn't write {}: {e}", p.display()))?,
        Err(e) if own => return Err(format!("the browser couldn't print it: {e}")),
        Err(e) => {
            // no browser: LibreOffice makes one of the same document
            let _ = std::fs::remove_file(&made);
            let docx = dir.join(format!(".chuck-{}.docx", std::process::id()));
            let r = chuck_office::write(&docx, body).and_then(|_| see::convert(&docx, "pdf"));
            let _ = std::fs::remove_file(&docx);
            let out = r.map_err(|l| format!("a PDF is printed by a browser ({e}) or LibreOffice ({l})"))?;
            let done = std::fs::copy(&out, p).map_err(|e| e.to_string());
            let _ = std::fs::remove_dir_all(out.parent().unwrap_or(&out));
            done?;
        }
    }
    let mut said: Vec<String> = see::pdf_info(p).map(|(n, ..)| format!("{n} page{}", if n == 1 { "" } else { "s" })).into_iter().collect();
    said.extend(missing.iter().map(|m| format!("couldn't open the picture {m}")));
    Ok(said.join("\n"))
}

/// Is it something to be seen: a picture, a film, a document?
pub fn seen(path: &Path) -> bool {
    let e = ext(path);
    picture(&e) || film(&e) || e == "pdf" || chuck_office::made(&e) || chuck_office::read::can(&e)
}

/// Nothing in it to be read as text (an SVG is text).
pub fn only_seen(path: &Path) -> bool {
    let e = ext(path);
    (picture(&e) || film(&e)) && !e.starts_with("svg") && e != "xpm"
}

pub fn picture(e: &str) -> bool {
    matches!(e, "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "heic" | "heif" | "avif" | "svg" | "svgz" | "ico" | "jfif" | "xpm" | "psd" | "jxl")
}

fn film(e: &str) -> bool {
    matches!(e, "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "mpg" | "mpeg" | "wmv" | "flv" | "ogv" | "3gp")
}

/// ```look <file> [pages]```: the file as a person sees it. -> (did it work, a word on it, what the AI reads)
pub fn look(ctx: &Ctx, id: AgentId, root: &Path, arg: &str) -> (bool, String, String) {
    let (name, pages) = asked(root, arg);
    let Some(p) = Some(place(root, &name)).filter(|p| p.is_file()) else {
        return (false, "no such file".into(), format!("[look: no such file: {}]", name.strip_prefix(root.to_str().unwrap_or("?")).map_or(name.as_str(), |n| n.trim_start_matches('/'))));
    };
    match shown(ctx, &p, pages) {
        Ok((pic, what)) => {
            let text = crate::browse::view(ctx, id, &pic, &format!("{} ({what})", p.display()));
            let name = p.strip_prefix(root).map_or(name, |p| p.display().to_string());
            let said = if film(&ext(&p)) { format!("\n[what is said in it: ```hear {name}```]") } else { String::new() };
            (true, what.clone(), format!("LOOK {name} ({what}):\n{text}{said}"))
        }
        Err(e) => (false, e.clone(), format!("[look {name}: {e}]")),
    }
}

fn place(root: &Path, name: &str) -> PathBuf {
    chuck_sandbox::resolve(name, root).unwrap_or_else(|| root.join(name))
}

/// `report.pdf 3-5` → (the file, its pages)
pub fn asked(root: &Path, arg: &str) -> (String, Option<(usize, usize)>) {
    let arg = arg.trim().trim_matches(['"', '\'']);
    let there = |n: &str| place(root, n).is_file();
    if !there(arg) {
        if let Some((n, r)) = arg.rsplit_once([' ', ':']) {
            let n = n.trim().trim_end_matches(" pages").trim_end_matches(" page").trim_matches(['"', '\'']);
            let (a, b) = r.split_once('-').unwrap_or((r, r));
            if let (Ok(a), Ok(b), true) = (a.trim().parse(), b.trim().parse(), there(n)) {
                return (n.to_string(), Some((a, b)));
            }
        }
    }
    (arg.to_string(), None)
}

/// A picture of the file, kept with this job's; what it shows.
fn shown(ctx: &Ctx, p: &Path, pages: Option<(usize, usize)>) -> Result<(PathBuf, String), String> {
    let keep = |b: &[u8]| {
        let to = crate::browse::shot_path(ctx);
        std::fs::write(&to, b).map_err(|e| e.to_string()).map(|_| to)
    };
    let e = ext(p);
    if picture(&e) {
        return Ok(match see::small(p)? { Some(b) => (keep(&b)?, "a picture".into()), None => (p.to_path_buf(), "a picture".into()) });
    }
    if film(&e) {
        let (b, secs) = see::film(p)?;
        return Ok((keep(&b)?, format!("a film of {}:{:02}, twelve moments of it in order", secs as u64 / 60, secs as u64 % 60)));
    }
    if e == "pdf" || !chuck_office::read::can(&e) && !chuck_office::made(&e) {
        let (a, b) = pages.unwrap_or((1, 6));
        let (png, a, b, n) = see::pdf_look(p, a, b)?;
        return Ok((keep(&png)?, counted(a, b, n)));
    }
    let made = see::convert(p, "pdf")?;
    let slides = matches!(e.as_str(), "pptx" | "ppt" | "odp" | "pptm" | "ppsx");
    let (a, b) = pages.unwrap_or((1, if slides { see::PAGES } else { 6 }));
    let r = see::pdf_look(&made, a, b);
    let _ = std::fs::remove_dir_all(made.parent().unwrap_or(&made));
    let (png, a, b, n) = r?;
    Ok((keep(&png)?, counted(a, b, n)))
}

fn counted(a: usize, b: usize, n: usize) -> String {
    if n == 1 { "its one page".into() } else if a == b { format!("page {a} of {n}") } else if (a, b) == (1, n) { format!("all {n} pages") } else { format!("pages {a}-{b} of {n}") }
}

/// Can what was just made be shown to the AI at no real cost?
pub fn can_show(model: &str, path: &Path) -> bool {
    let e = ext(path);
    crate::agent::sees(model) && if e == "pdf" { see::has("pdftoppm") } else { see::has("pdftoppm") && (see::has("soffice") || see::has("libreoffice")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_told_from_a_text() {
        assert!(is("a/Report.DOCX") && is("x.pdf") && !is("x.md") && !is("x.csv") && !is("docx"));
        assert!(editable("x.xlsx") && editable("x.pdf") && editable("x.odt") && !editable("x.doc") && !editable("x.md"));
        assert_eq!(pictures("a ![x](p 1.png) b ![](</q.jpg>) ![no"), ["p 1.png", "/q.jpg"]);
        let d = std::env::temp_dir().join(format!("chuck-papers-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a b.pdf"), "x").unwrap();
        let f = |a: &str| asked(&d, a);
        assert_eq!((f("a b.pdf"), f("a b.pdf 3-5"), f("a b.pdf page 2"), f("\"a b.pdf\"")),
            (("a b.pdf".into(), None), ("a b.pdf".into(), Some((3, 5))), ("a b.pdf".into(), Some((2, 2))), ("a b.pdf".into(), None)));
        assert_eq!((counted(1, 1, 1), counted(1, 6, 9), counted(2, 2, 9), counted(1, 3, 3)), ("its one page".into(), "pages 1-6 of 9".into(), "page 2 of 9".into(), "all 3 pages".into()));
        // written, read back, changed; pictures from outside a restricted folder aren't shown in it
        let (c, _) = write(&d, "sub/r.docx", "# Hi\n\nyou", Access::Sandbox).unwrap();
        assert_eq!((c.before, c.after.as_deref()), (None, Some("# Hi\n\nyou")));
        let outside = if cfg!(windows) { "C:/Windows/win.ini" } else { "/etc/hostname" };
        assert!(write(&d, "r.docx", &format!("![x]({outside})"), Access::Sandbox).unwrap_err().contains("outside"));
        let (c, _) = chuck_tools::edit_office(&d, "sub/r.docx", "<<<<<<< SEARCH\n    3  you\n=======\nthem\n>>>>>>> REPLACE").unwrap();
        assert_eq!(c.after.as_deref(), Some("# Hi\n\nthem"));
        let _ = std::fs::remove_dir_all(d);
    }
}
