//! Changing an Office file that is already there, everything else left as it
//! is: words in a document or on slides (each keeps its own look), cells in
//! a sheet.

use crate::formula::{cell_ref, name_of, text, Book, Cell, Value};
use crate::xml::{attr, bits, esc, local, unesc, Bit};
use crate::zip::Entry;
use std::collections::HashMap;
use std::path::Path;

/// Which files are changed here.
pub fn can(ext: &str) -> bool {
    matches!(ext, "docx" | "docm" | "dotx" | "xlsx" | "xlsm" | "xltx" | "pptx" | "pptm" | "ppsx" | "odt" | "odp" | "ods")
}

/// `pairs`: what is there and what is to be there. In a spreadsheet the old
/// text may be left empty and the new one be `B7 = 42` lines.
pub fn edit(path: &Path, pairs: &[(String, String)]) -> Result<String, String> {
    let b = std::fs::read(path).map_err(|e| format!("couldn't open {}: {e}", path.display()))?;
    let mut files = crate::zip::unpack(&b)?;
    let ext = crate::ext(path);
    let said = if ext.starts_with("xl") { cells(&mut files, pairs)? } else { words(&mut files, pairs, &ext)? };
    crate::zip::replace(path, &crate::zip::pack(&files))?;
    Ok(said)
}

/// One paragraph: its pieces of text, where each stands in the file.
pub(crate) struct Para {
    pub text: String,
    /// (from, to in the file; where it begins in `text`)
    parts: Vec<(usize, usize, usize)>,
    /// The whole of it in the file.
    pub from: usize,
    pub to: usize,
}

pub(crate) fn paras(x: &str, ext: &str) -> Vec<Para> {
    let odf = ext.starts_with("od");
    let mut out: Vec<Para> = Vec::new();
    let mut open: Vec<Para> = Vec::new();
    let (mut t, mut gone) = (false, 0);
    let mut it = bits(x);
    while let Some(b) = it.next() {
        match b {
            Bit::Open { name, empty, .. } => match name {
                "w:p" | "a:p" | "text:p" | "text:h" if !empty => open.push(Para { text: String::new(), parts: vec![], from: it.at, to: 0 }),
                "w:t" | "a:t" => t = !empty,
                "w:del" | "w:moveFrom" | "text:tracked-changes" if !empty => gone += 1,
                "w:tab" | "text:tab" => if let Some(p) = open.last_mut() { p.text.push('\t') },
                "text:s" => if let Some(p) = open.last_mut() { p.text.push(' ') },
                "w:br" | "a:br" | "text:line-break" => if let Some(p) = open.last_mut() { p.text.push('\n') },
                _ => {}
            },
            Bit::Close(n) => match n {
                "w:p" | "a:p" | "text:p" | "text:h" => out.extend(open.pop().map(|p| Para { to: it.end, ..p })),
                "w:t" | "a:t" => t = false,
                "w:del" | "w:moveFrom" | "text:tracked-changes" => gone -= 1,
                _ => {}
            },
            Bit::Text(s) if (t || odf) && gone == 0 => if let Some(p) = open.last_mut() {
                p.parts.push((it.at, it.end, p.text.len()));
                p.text += &unesc(s);
            },
            _ => {}
        }
    }
    out
}

/// Marks an AI may copy from the text it was shown (`**`, `- `, `# `).
fn bare(s: &str) -> String {
    crate::md::plain(&crate::md::inline(line(s)))
}

fn line(s: &str) -> &str {
    let l = s.trim();
    let l = l.trim_start_matches('#').trim_start();
    l.strip_prefix("- ").unwrap_or(l)
}

/// What differs, when both say what is bold: each part against its own, so
/// that the bold words of a translation are bold too.
fn by_parts(a: &str, b: &str) -> Option<Vec<(usize, usize, String)>> {
    let (a, b) = (crate::md::inline(line(a)), crate::md::inline(line(b)));
    let look = |s: &crate::md::Span| (s.bold, s.italic);
    if a.len() < 2 || a.len() != b.len() || !a.iter().zip(&b).all(|(x, y)| look(x) == look(y)) {
        return None;
    }
    let mut at = 0;
    let mut out = Vec::new();
    for (x, y) in a.iter().zip(&b) {
        out.extend(differs(&x.text, &y.text).into_iter().map(|(s, e, n)| (s + at, e + at, n)));
        at += x.text.len();
    }
    Some(out)
}

fn words(files: &mut [Entry], pairs: &[(String, String)], ext: &str) -> Result<String, String> {
    let holds = |n: &str| n == "content.xml" || n == "styles.xml" && ext.starts_with("od") || n.starts_with("word/") && ["document", "header", "footer", "footnotes", "endnotes", "comments"].iter().any(|p| n[5..].starts_with(p))
        || n.starts_with("ppt/slides/slide") || n.starts_with("ppt/notesSlides/notes");
    let mut said = Vec::new();
    for (old, new) in pairs {
        // several paragraphs at once: one by one
        let (o, n): (Vec<&str>, Vec<&str>) = (old.lines().filter(|l| !l.trim().is_empty()).collect(), new.lines().filter(|l| !l.trim().is_empty()).collect());
        if crate::rows::are(&o) && (n.is_empty() || crate::rows::are(&n)) {
            said.push(table(files, &o, &n, &holds, ext)?);
            continue;
        }
        if ext.starts_with("do") && o.len() != n.len() && !o.is_empty() {
            said.push(paragraphs(files, &o, &n)?);
            continue;
        }
        if o.is_empty() {
            return Err("say which words are to be changed: the text that is there now, then the new one".into());
        }
        let steps: Vec<(String, String)> = if o.len() > 1 && o.len() == n.len() { o.iter().zip(&n).filter(|(a, b)| a != b).map(|(a, b)| (a.to_string(), b.to_string())).collect() }
            else if o.len() > 1 { return Err(format!("the old text is {} paragraphs and the new one {}: change as many as there are (they can't be added this way here)", o.len(), n.len())) }
            else { vec![(old.trim_matches('\n').to_string(), new.trim_matches('\n').to_string())] };
        for (a, b) in steps {
            if crate::rows::is(&a) && crate::rows::is(&b) {
                said.push(table(files, &[&a], &[&b], &holds, ext)?);
                continue;
            }
            let mut found = Vec::new();
            for (fi, f) in files.iter().enumerate().filter(|(_, f)| f.name.ends_with(".xml") && holds(&f.name)) {
                let x = String::from_utf8_lossy(&f.data).into_owned();
                for p in paras(&x, ext) {
                    p.text.match_indices(a.as_str()).for_each(|(i, _)| found.push((fi, i, a.len(), b.clone())));
                }
            }
            let (mut a, mut b) = (a, b);
            let mut steps = None;
            if b.contains("**") && !a.contains("**") {
                b = crate::md::plain(&crate::md::inline(&b));
            }
            if found.is_empty() && bare(&a) != a && !bare(&a).is_empty() {
                steps = by_parts(&a, &b);
                (a, b) = (bare(&a), bare(&b));
                for (fi, f) in files.iter().enumerate().filter(|(_, f)| f.name.ends_with(".xml") && holds(&f.name)) {
                    let x = String::from_utf8_lossy(&f.data).into_owned();
                    paras(&x, ext).iter().for_each(|p| p.text.match_indices(a.as_str()).for_each(|(i, _)| found.push((fi, i, a.len(), b.clone()))));
                }
            }
            if found.is_empty() {
                return Err(format!("\"{}\" isn't in it (words are matched within one paragraph or cell): read the file again and copy them exactly", crate::cut(&a, 80)));
            }
            let n = found.len();
            let mut last = None;
            for (fi, ..) in found {
                if last == Some(fi) {
                    continue;
                }
                last = Some(fi);
                let x = String::from_utf8_lossy(&files[fi].data).into_owned();
                files[fi].data = swap_by(&x, &a, steps.as_deref().unwrap_or(&differs(&a, &b)), ext).into_bytes();
            }
            said.push(format!("\"{}\" → \"{}\"{}", crate::cut(&a, 60), crate::cut(&b, 60), if n > 1 { format!(" in {n} places") } else { String::new() }));
        }
    }
    Ok(said.join("\n"))
}

/// Rows of a table: the first one that has them.
fn table(files: &mut [Entry], old: &[&str], new: &[&str], holds: &dyn Fn(&str) -> bool, ext: &str) -> Result<String, String> {
    for f in files.iter_mut().filter(|f| f.name.ends_with(".xml") && holds(&f.name)) {
        if let Some(r) = crate::rows::change(&String::from_utf8_lossy(&f.data), ext, old, new) {
            let (x, said) = r?;
            f.data = x.into_bytes();
            return Ok(said);
        }
    }
    Err(format!("no table in it has the row{} \"{}\": read the file again and copy whole rows, from the first | to the last", if old.len() > 1 { "s from" } else { "" }, crate::cut(old[0], 80)))
}

/// Paragraphs of a Word document put in, or taken out: those that stay keep
/// their look, a new one looks like the one before it (or like the headings
/// and lists the document has).
fn paragraphs(files: &mut [Entry], old: &[&str], new: &[&str]) -> Result<String, String> {
    let styles = files.iter().find(|f| f.name == "word/styles.xml").map(|f| String::from_utf8_lossy(&f.data).into_owned()).unwrap_or_default();
    let mut heads: HashMap<usize, String> = HashMap::new();
    let mut id = String::new();
    for b in bits(&styles) {
        if let Bit::Open { name, attrs, .. } = b {
            match name {
                "w:style" => id = attr(attrs, "w:styleId").unwrap_or_default(),
                "w:name" => if let Some(k) = attr(attrs, "w:val").and_then(|v| v.to_lowercase().strip_prefix("heading ").and_then(|k| k.parse().ok())) { heads.insert(k, id.clone()); },
                _ => {}
            }
        }
    }
    let f = files.iter_mut().find(|f| f.name == "word/document.xml").ok_or("it isn't a Word document inside")?;
    let x = String::from_utf8_lossy(&f.data).into_owned();
    let ps = paras(&x, "docx");
    let full: Vec<usize> = (0..ps.len()).filter(|i| !ps[*i].text.trim().is_empty()).collect();
    let same = |p: &Para, l: &str| p.text.trim() == l.trim() || p.text.trim() == bare(l).trim();
    // the first may be only a part of its paragraph when it is the only one
    let at = full.windows(old.len()).position(|w| w.iter().zip(old).all(|(i, l)| same(&ps[*i], l)))
        .or_else(|| if old.len() == 1 { full.iter().position(|i| ps[*i].text.contains(old[0].trim()) || ps[*i].text.contains(bare(old[0]).trim())) } else { None })
        .ok_or_else(|| format!("\"{}\" and what follows isn't in it as written: read the file again and copy the paragraphs exactly", crate::cut(old[0], 60)))?;
    let hit: Vec<&Para> = full[at..at + old.len()].iter().map(|i| &ps[*i]).collect();
    let ppr = |p: &Para| { let t = &x[p.from..p.to]; t.find("<w:pPr>").and_then(|a| t.find("</w:pPr>").map(|b| t[a..b + 8].to_string())).unwrap_or_default() };
    let rpr = |p: &Para| p.parts.first().map(|q| &x[p.from..q.0]).and_then(|t| { let r = t.rfind("<w:r>").or(t.rfind("<w:r "))?; let t = &t[r..]; Some(t[t.find("<w:rPr>")?..t.find("</w:rPr>")? + 8].to_string()) }).unwrap_or_default();
    let is_head = |p: &Para| heads.values().any(|h| ppr(p).contains(&format!("w:pStyle w:val=\"{h}\"")));
    let item = ps.iter().find(|p| ppr(p).contains("<w:numPr>") && !is_head(p)).map(ppr);
    let plain = || ps.iter().find(|p| !p.text.trim().is_empty() && !is_head(p) && !ppr(p).contains("<w:numPr>") && !ppr(p).contains("Title") && p.text.len() > 40).map(|p| (ppr(p), rpr(p))).unwrap_or_default();
    let make = |l: &str, like: &Para| {
        let t = l.trim();
        let n = t.chars().take_while(|c| *c == '#').count();
        let (look, run, t) = if n > 0 && t[n..].starts_with(' ') {
            (heads.get(&n).or(heads.get(&1)).map(|h| format!("<w:pPr><w:pStyle w:val=\"{h}\"/></w:pPr>")).unwrap_or_default(), String::new(), t[n..].trim().to_string())
        } else if let Some(r) = t.strip_prefix("- ").or(t.strip_prefix("* ")) {
            match &item { Some(i) => (i.clone(), String::new(), r.to_string()), None => (plain().0, plain().1, format!("• {r}")) }
        } else if is_head(like) || ppr(like).contains("<w:numPr>") { (plain().0, plain().1, t.to_string()) } else { (ppr(like), rpr(like), t.to_string()) };
        let runs: String = crate::md::inline(&t).iter().map(|s| {
            let own = format!("{}{}", if s.bold { "<w:b/>" } else { "" }, if s.italic { "<w:i/>" } else { "" });
            let own = if own.is_empty() { run.clone() } else if run.is_empty() { format!("<w:rPr>{own}</w:rPr>") } else { run.replace("</w:rPr>", &format!("{own}</w:rPr>")) };
            format!("<w:r>{own}<w:t xml:space=\"preserve\">{}</w:t></w:r>", esc(&s.text))
        }).collect();
        format!("<w:p>{look}{runs}</w:p>")
    };
    // what is in both stays as it is; the rest goes, or comes
    let stays: Vec<Option<usize>> = {
        let mut from = 0;
        new.iter().map(|l| {
            let k = (from..old.len()).find(|k| old[*k].trim() == l.trim())?;
            from = k + 1;
            Some(k)
        }).collect()
    };
    let mut o = x.clone();
    let mut end = hit.len();
    // (from the last to the first, so that places stay true)
    let mut adds: Vec<String> = Vec::new();
    for (l, k) in new.iter().zip(&stays).rev() {
        match k {
            None => adds.push(make(l, hit[end.min(hit.len()) - 1])),
            Some(k) => {
                drop_between(&mut o, &hit, *k + 1, end);
                o.insert_str(hit[*k].to, &adds.drain(..).rev().collect::<String>());
                end = *k;
            }
        }
    }
    drop_between(&mut o, &hit, 0, end);
    o.insert_str(hit[0].from, &adds.drain(..).rev().collect::<String>());
    f.data = o.into_bytes();
    let kept = stays.iter().flatten().count();
    Ok(format!("{} paragraphs put in, {} taken out", new.len() - kept, old.len() - kept))
}

fn drop_between(o: &mut String, hit: &[&Para], a: usize, b: usize) {
    for p in hit[a.min(b)..b].iter().rev() {
        // a cell of a table has to keep one
        let alone = o[..p.from].trim_end().ends_with("</w:tcPr>") && o[p.to..].trim_start().starts_with("</w:tc>");
        o.replace_range(p.from..p.to, if alone { "<w:p/>" } else { "" });
    }
}

/// What really differs between two texts, word by word: (from, to in the
/// old one, what is there now).
pub(crate) fn differs(a: &str, b: &str) -> Steps {
    let cut = |s: &str| {
        let mut v: Vec<(usize, usize)> = Vec::new();
        let kind = |c: char| if c.is_alphanumeric() || matches!(c, '€' | '$' | '£' | '%') { 0 } else if c.is_whitespace() { 1 } else { 2 };
        let mut last = 9;
        for (i, c) in s.char_indices() {
            match v.last_mut() {
                Some(w) if kind(c) == last && last != 2 => w.1 = i + c.len_utf8(),
                _ => v.push((i, i + c.len_utf8())),
            }
            last = kind(c);
        }
        v
    };
    let (wa, wb) = (cut(a), cut(b));
    if wa.len() * wb.len() > 4_000_000 {
        return vec![(0, a.len(), b.to_string())];
    }
    let (ta, tb) = (|i: usize| &a[wa[i].0..wa[i].1], |j: usize| &b[wb[j].0..wb[j].1]);
    // the longest run of words they share
    let mut t = vec![0u32; (wa.len() + 1) * (wb.len() + 1)];
    let at = |i: usize, j: usize| i * (wb.len() + 1) + j;
    for i in (0..wa.len()).rev() {
        for j in (0..wb.len()).rev() {
            t[at(i, j)] = if ta(i) == tb(j) { t[at(i + 1, j + 1)] + 1 } else { t[at(i + 1, j)].max(t[at(i, j + 1)]) };
        }
    }
    let mut out: Vec<(usize, usize, usize, usize)> = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < wa.len() || j < wb.len() {
        if i < wa.len() && j < wb.len() && ta(i) == tb(j) {
            (i, j) = (i + 1, j + 1);
            continue;
        }
        let (i0, j0) = (i, j);
        while (i < wa.len() || j < wb.len()) && !(i < wa.len() && j < wb.len() && ta(i) == tb(j)) {
            if j >= wb.len() || i < wa.len() && t[at(i + 1, j)] >= t[at(i, j + 1)] { i += 1 } else { j += 1 }
        }
        let place = |w: &[(usize, usize)], k: usize, all: usize| w.get(k).map_or(all, |x| x.0);
        let now = (place(&wa, i0, a.len()), place(&wa, i, a.len()), place(&wb, j0, b.len()), place(&wb, j, b.len()));
        match out.last_mut() {
            // (a space between two changes is part of the change)
            Some(l) if a[l.1..now.0].trim().is_empty() => (l.1, l.3) = (now.1, now.3),
            _ => out.push(now),
        }
    }
    out.into_iter().map(|(s, e, x, y)| (s, e, b[x..y].to_string())).collect()
}

/// `a` made `b` wherever it stands. Only the words that differ are touched:
/// a new one looks like the one it stands for, or like the one before it.
pub(crate) fn swap(x: &str, a: &str, b: &str, ext: &str) -> String {
    swap_by(x, a, &differs(a, b), ext)
}

fn swap_by(x: &str, a: &str, steps: &[(usize, usize, String)], ext: &str) -> String {
    let all = paras(x, ext).iter().enumerate().filter_map(|(k, p)| {
        let todo: Steps = p.text.match_indices(a).flat_map(|(i, _)| steps.iter().map(move |(s, e, n)| (i + s, i + e, n.clone()))).collect();
        (!todo.is_empty()).then_some((k, todo))
    }).collect();
    set(x, &all, ext, &mut Vec::new())
}

/// What is to be done to a paragraph's text: (from, to, what is there then).
pub(crate) type Steps = Vec<(usize, usize, String)>;

/// Paragraphs changed, each (by its number) its own way. `after`: places in
/// the file that are to stay true for what comes later.
pub(crate) fn set(x: &str, steps: &HashMap<usize, Steps>, ext: &str, after: &mut [(usize, usize, String)]) -> String {
    let mut change: Vec<(usize, usize, String)> = Vec::new();
    for (k, p) in paras(x, ext).into_iter().enumerate() {
        let Some(todo) = steps.get(&k) else { continue };
        for (k, (from, to, at)) in p.parts.iter().enumerate() {
            let own = unesc(&x[*from..*to]);
            let end = at + own.len();
            let (mut new, mut pos) = (String::new(), *at);
            for (s, e, n) in todo {
                let mine = if s == e { *s > *at && *s <= end || k == 0 && *s == 0 } else { *s >= *at && *s < end };
                if !mine && (*e <= pos || *s >= end) {
                    continue;
                }
                let upto = (*s).clamp(pos, end);
                new += &own[pos - at..upto - at];
                if mine {
                    new += n;
                }
                pos = (*e).clamp(upto, end);
            }
            new += &own[pos - at..];
            if new != own {
                change.push((*from, *to, new));
            }
        }
    }
    let mut out = x.to_string();
    change.sort_by_key(|c| std::cmp::Reverse(c.0));
    let br = match ext.get(..2) { Some("do") => "</w:t><w:br/><w:t xml:space=\"preserve\">", Some("od") => "<text:line-break/>", _ => " " };
    let tab = match ext.get(..2) { Some("do") => "</w:t><w:tab/><w:t xml:space=\"preserve\">", Some("od") => "<text:tab/>", _ => "\t" };
    for (from, to, new) in change {
        let put = esc(&new).replace('\n', br).replace('\t', tab);
        let more = put.len() as isize - (to - from) as isize + if new != new.trim() && out[..from].ends_with("<w:t>") { " xml:space=\"preserve\"".len() as isize } else { 0 };
        after.iter_mut().filter(|a| a.0 >= to).for_each(|a| (a.0, a.1) = ((a.0 as isize + more) as usize, (a.1 as isize + more) as usize));
        out.replace_range(from..to, &put);
        // Word drops spaces at the ends unless told to keep them
        if new != new.trim() && out[..from].ends_with("<w:t>") {
            out.replace_range(from - 1..from, " xml:space=\"preserve\">");
        }
    }
    out
}

/// `B7 = 42`, `Sheet2!C3: =SUM(C1:C2)`, `A9 = 1 | 2 | 3` (that cell and on
/// to the right)
fn orders(s: &str) -> Result<Vec<(Option<String>, (usize, usize), String)>, String> {
    let mut out = Vec::new();
    for l in s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("```")) {
        let bad = || format!("\"{}\" isn't a cell and its value: write lines like `B7 = 42` or `Sheet2!C3 = =SUM(C1:C2)`", crate::cut(l, 60));
        let i = l.find(['=', ':']).ok_or_else(bad)?;
        // (`Sheet!B7:C9` isn't one cell)
        let (at, v) = (l[..i].trim(), l[i + 1..].trim());
        let (sheet, cell) = match at.rsplit_once('!') { Some((s, c)) => (Some(s.trim_matches('\'').replace("''", "'")), c), None => (None, at) };
        let (r, c) = cell_ref(cell).ok_or_else(bad)?;
        if v.contains(" | ") && !v.starts_with('=') {
            v.split(" | ").enumerate().for_each(|(k, v)| out.push((sheet.clone(), (r, c + k), v.trim().to_string())));
        } else {
            out.push((sheet, (r, c), v.to_string()));
        }
    }
    if out.is_empty() {
        return Err("say which cells: lines like `B7 = 42`".into());
    }
    Ok(out)
}

fn cells(files: &mut Vec<Entry>, pairs: &[(String, String)]) -> Result<String, String> {
    let map: HashMap<String, Vec<u8>> = files.iter().map(|e| (e.name.clone(), e.data.clone())).collect();
    let sheets = crate::read::sheets(&map);
    if sheets.is_empty() {
        return Err("it isn't an Excel workbook inside".into());
    }
    let strings = crate::read::strings(&map);
    let mut book = Book::default();
    let mut raw: Vec<String> = Vec::new();
    for s in &sheets {
        let x = crate::read::unshared(map.get(&s.file).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default());
        book.sheets.push((s.name.clone(), grid(&x, &strings)));
        raw.push(x);
    }
    let mut todo = Vec::new();
    for (old, new) in pairs {
        if old.trim().is_empty() || orders(old).is_ok() && orders(new).is_ok() {
            todo.extend(orders(new)?);
            continue;
        }
        // words for words: every cell that says exactly that
        let hits: Vec<(Option<String>, (usize, usize), String)> = book.sheets.iter().flat_map(|(n, c)| c.iter().filter_map(|(k, v)| {
            let t = match v { Cell::Is(v) => text(v), Cell::Formula(f) => format!("={}", f.trim_start_matches('=')) };
            let o = old.trim();
            if t == o { Some((Some(n.clone()), *k, new.trim().to_string())) } else if matches!(v, Cell::Is(Value::Text(_))) && t.contains(o) { Some((Some(n.clone()), *k, t.replace(o, new.trim()))) } else { None }
        })).collect();
        if hits.is_empty() {
            return Err(format!("no cell says \"{}\": name the cell instead, `B7 = 42`", crate::cut(old.trim(), 60)));
        }
        todo.extend(hits);
    }
    let mut said = Vec::new();
    let mut touched = Vec::new();
    for (sheet, at, v) in &todo {
        let n = match sheet {
            Some(s) => book.sheet(s).ok_or_else(|| format!("there is no sheet \"{s}\": there {} {}", if sheets.len() == 1 { "is" } else { "are" }, sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")))?,
            None => 0,
        };
        let comma = !v.starts_with('=') && crate::num::parse(v, false).is_none() && crate::num::parse(v, true).is_some_and(|n| n.decimals > 0);
        let (c, _) = crate::xlsx::typed(v, comma);
        if c == Cell::Is(Value::Empty) { book.sheets[n].1.remove(at); } else { book.sheets[n].1.insert(*at, c); }
        touched.push((n, *at));
    }
    for (n, x) in raw.iter_mut().enumerate() {
        for (_, at) in touched.iter().filter(|t| t.0 == n) {
            *x = put(x, *at, book.sheets[n].1.get(at), book.value(n, at.0, at.1));
        }
        // the others that come out differently now
        *x = again(x, &book, n);
        if let Some(e) = files.iter_mut().find(|e| e.name == sheets[n].file) {
            e.data = x.clone().into_bytes();
        }
    }
    for (n, at) in &touched {
        let v = book.value(*n, at.0, at.1).map(|v| text(&v)).unwrap_or("worked out when it is opened".into());
        let f = match book.sheets[*n].1.get(at) { Some(Cell::Formula(f)) => format!(" [{f}]"), _ => String::new() };
        said.push(format!("{}{} = {}{f}", if sheets.len() > 1 { format!("{}!", sheets[*n].name) } else { String::new() }, name_of(at.0, at.1), if v.is_empty() { "(empty)" } else { &v }));
    }
    // the order formulas were last worked out in may name cells that are gone
    files.retain(|e| e.name != "xl/calcChain.xml");
    for e in files.iter_mut() {
        if e.name == "[Content_Types].xml" || e.name == "xl/_rels/workbook.xml.rels" {
            let x = String::from_utf8_lossy(&e.data).into_owned();
            if let Some(i) = x.find("calcChain") {
                let (a, b) = (x[..i].rfind('<').unwrap_or(i), x[i..].find("/>").map_or(i, |k| i + k + 2));
                e.data = format!("{}{}", &x[..a], &x[b..]).into_bytes();
            }
        }
        if e.name == "xl/workbook.xml" {
            let x = String::from_utf8_lossy(&e.data).into_owned();
            if !x.contains("fullCalcOnLoad") {
                e.data = if let Some(i) = x.find("<calcPr") { x[..i + 7].to_string() + " fullCalcOnLoad=\"1\"" + &x[i + 7..] } else { x }.into_bytes();
            }
        }
    }
    Ok(said.join("\n"))
}

fn grid(x: &str, strings: &[String]) -> HashMap<(usize, usize), Cell> {
    let mut out = HashMap::new();
    let (mut at, mut kind, mut v, mut f, mut into) = (None, String::new(), String::new(), String::new(), ' ');
    for b in bits(x) {
        match b {
            Bit::Open { name, attrs, empty } => match local(name) {
                "c" => (at, kind, v, f) = (attr(attrs, "r").and_then(|r| cell_ref(&r)), attr(attrs, "t").unwrap_or_default(), String::new(), String::new()),
                "v" | "t" if !empty => into = 'v',
                "f" if !empty => into = 'f',
                _ => {}
            },
            Bit::Text(t) => match into { 'v' => v += &unesc(t), 'f' => f += &unesc(t), _ => {} },
            Bit::Close(n) => match local(n) {
                "v" | "t" | "f" => into = ' ',
                "c" => if let Some(k) = at.filter(|_| !v.is_empty() || !f.is_empty()) {
                    let c = if !f.is_empty() { Cell::Formula(format!("={}", crate::functions::plain(&f))) } else {
                        Cell::Is(match kind.as_str() {
                            "s" => Value::Text(v.trim().parse::<usize>().ok().and_then(|i| strings.get(i).cloned()).unwrap_or_default()),
                            "b" => Value::Bool(v == "1"),
                            "" | "n" => v.parse().map(Value::Num).unwrap_or(Value::Text(v.clone())),
                            _ => Value::Text(v.clone()),
                        })
                    };
                    out.insert(k, c);
                },
                _ => {}
            },
        }
    }
    out
}

/// A cell written as the file keeps it; `s`: the look it has.
fn cell(at: (usize, usize), s: Option<String>, c: Option<&Cell>, v: Option<Value>) -> String {
    let s = s.map(|s| format!(" s=\"{s}\"")).unwrap_or_default();
    let r = name_of(at.0, at.1);
    let f = match c { Some(Cell::Formula(f)) => format!("<f>{}</f>", esc(&crate::functions::stored(f))), _ => String::new() };
    match v {
        Some(Value::Num(n)) => format!("<c r=\"{r}\"{s}>{f}<v>{n}</v></c>"),
        Some(Value::Bool(b)) => format!("<c r=\"{r}\"{s} t=\"b\">{f}<v>{}</v></c>", b as u8),
        Some(Value::Err(e)) => format!("<c r=\"{r}\"{s} t=\"e\">{f}<v>{e}</v></c>"),
        Some(Value::Text(t)) if f.is_empty() => format!("<c r=\"{r}\"{s} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", esc(&t)),
        Some(Value::Text(t)) => format!("<c r=\"{r}\"{s} t=\"str\">{f}<v>{}</v></c>", esc(&t)),
        _ => format!("<c r=\"{r}\"{s}>{f}</c>"),
    }
}

/// Where each row and cell stands: (row, from, to, inside from, inside to)
type Row = (usize, usize, usize, usize, usize);

fn rows(x: &str) -> (Vec<Row>, Option<(usize, usize)>) {
    let mut out: Vec<Row> = Vec::new();
    let mut data = None;
    let mut it = bits(x);
    let mut start = (0, 0, 0);
    while let Some(b) = it.next() {
        match b {
            Bit::Open { name, attrs, empty } => match local(name) {
                "sheetData" => data = Some((it.at, it.end)),
                "row" => {
                    let r = attr(attrs, "r").and_then(|r| r.parse::<usize>().ok()).unwrap_or(out.last().map_or(1, |r| r.0 + 2));
                    start = (r.max(1) - 1, it.at, it.end);
                    if empty { out.push((start.0, it.at, it.end, it.end, it.end)) }
                }
                _ => {}
            },
            Bit::Close(n) if local(n) == "row" => out.push((start.0, start.1, it.end, start.2, it.at)),
            _ => {}
        }
    }
    (out, data)
}

fn put(x: &str, at: (usize, usize), c: Option<&Cell>, v: Option<Value>) -> String {
    let (rows, data) = rows(x);
    let mut o = x.to_string();
    let Some(row) = rows.iter().find(|r| r.0 == at.0) else {
        // a new row, in its place (its cells look like those above)
        let look = rows.iter().rev().find(|r| r.0 < at.0).and_then(|r| look_in(&x[r.3..r.4], at.1)).filter(|_| at.0 > 1);
        let new = format!("<row r=\"{}\">{}</row>", at.0 + 1, cell(at, look, c, v));
        match (rows.iter().find(|r| r.0 > at.0), rows.last(), data) {
            (Some(r), ..) => o.insert_str(r.1, &new),
            (_, Some(r), _) => o.insert_str(r.2, &new),
            (_, _, Some((a, b))) if x[a..b].ends_with("/>") => {
                let tag = x[a..b].trim_end_matches("/>").trim_end().to_string();
                let name = tag.trim_start_matches('<').split_whitespace().next().unwrap_or("sheetData").to_string();
                o.replace_range(a..b, &format!("{tag}>{new}</{name}>"));
            }
            (_, _, Some((_, b))) => o.insert_str(b, &new),
            _ => {}
        }
        return o;
    };
    let (from, to) = (row.3, row.4);
    if from == row.2 {
        // `<row …/>`: opened up
        let tag = x[row.1..row.2].trim_end_matches("/>").to_string();
        o.replace_range(row.1..row.2, &format!("{tag}>{}</row>", cell(at, None, c, v)));
        return o;
    }
    let inner = &x[from..to];
    let mut it = bits(inner);
    let (mut start, mut before) = (None, None);
    while let Some(b) = it.next() {
        match b {
            Bit::Open { name, attrs, empty } if local(name) == "c" => {
                let k = attr(attrs, "r").and_then(|r| cell_ref(&r)).map(|k| k.1);
                if k == Some(at.1) {
                    let s = attr(attrs, "s");
                    if empty {
                        o.replace_range(from + it.at..from + it.end, &cell(at, s, c, v));
                        return o;
                    }
                    start = Some((it.at, s));
                } else if k.is_some_and(|k| k > at.1) && before.is_none() {
                    before = Some(it.at);
                }
            }
            Bit::Close(n) if local(n) == "c" => if let Some((a, s)) = start.take() {
                o.replace_range(from + a..from + it.end, &cell(at, s, c, v));
                return o;
            },
            _ => {}
        }
    }
    let look = rows.iter().rev().find(|r| r.0 < at.0).and_then(|r| look_in(&x[r.3..r.4], at.1)).filter(|_| at.0 > 1);
    o.insert_str(from + before.unwrap_or(inner.len()), &cell(at, look, c, v));
    o
}

fn look_in(row: &str, col: usize) -> Option<String> {
    bits(row).find_map(|b| match b { Bit::Open { name, attrs, .. } if local(name) == "c" && attr(attrs, "r").and_then(|r| cell_ref(&r)).is_some_and(|k| k.1 == col) => Some(attr(attrs, "s")), _ => None }).flatten()
}

/// Every formula's result, as it is now.
fn again(x: &str, book: &Book, n: usize) -> String {
    let mut change = Vec::new();
    let mut it = bits(x);
    let mut at = None;
    let mut text_kind = false;
    while let Some(b) = it.next() {
        match b {
            Bit::Open { name, attrs, .. } if local(name) == "c" => (at, text_kind) = (attr(attrs, "r").and_then(|r| cell_ref(&r)), attr(attrs, "t").is_some()),
            Bit::Open { name, empty: false, .. } if local(name) == "v" => if let Some(k) = at.filter(|k| matches!(book.sheets[n].1.get(k), Some(Cell::Formula(_)))) {
                if let (Some(Value::Num(v)), false) = (book.value(n, k.0, k.1), text_kind) {
                    if let Some(Bit::Text(t)) = it.next() {
                        if t.trim().parse::<f64>().is_ok_and(|o| (o - v).abs() > 1e-9 * v.abs().max(1.0)) {
                            change.push((it.at, it.end, v));
                        }
                    }
                }
            },
            _ => {}
        }
    }
    let mut o = x.to_string();
    for (a, b, v) in change.into_iter().rev() {
        o.replace_range(a..b, &format!("{v}"));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("chuck-office-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(name), bytes).unwrap();
        d.join(name)
    }
    fn p(a: &str, b: &str) -> Vec<(String, String)> {
        vec![(a.into(), b.into())]
    }

    #[test]
    fn words_change_and_keep_their_look() {
        let (b, _) = crate::docx::make(&crate::md::parse("# Offer\n\nThe price is **100 euros** until *May*.\n\nThe price is final.\n"), Path::new("."));
        let f = at("a.docx", &b);
        assert!(edit(&f, &p("The price is", "It costs")).unwrap().contains("in 2 places"));
        edit(&f, &p("costs 100 euros until May", "was 90 & more")).unwrap();
        assert_eq!(crate::read::read(&f).unwrap(), "# Offer\n\nIt was 90 & more.\n\nIt costs final.");
        // the word that changed is as bold as the one it stands for, the rest as it was
        let g = at("bold.docx", &crate::docx::make(&crate::md::parse("We pay **€900** a month, *always*.\n"), Path::new(".")).0);
        edit(&g, &p("We pay **€900** a month, always.", "We pay **€950** a month from May, always.")).unwrap();
        assert_eq!(crate::read::read(&g).unwrap(), "We pay **€950** a month from May, *always*.");
        edit(&g, &p("€950", "€1,000 or more")).unwrap();
        edit(&g, &p("We pay", "They paid")).unwrap();
        assert_eq!(crate::read::read(&g).unwrap(), "They paid **€1,000 or more** a month from May, *always*.");
        let h = at("bold2.docx", &crate::docx::make(&crate::md::parse("- Delivery within **six weeks** of your order.\n"), Path::new(".")).0);
        edit(&h, &p("- Delivery within **six weeks** of your order.", "- Lieferung innerhalb von **sechs Wochen** nach Ihrer Bestellung.")).unwrap();
        assert_eq!(crate::read::read(&h).unwrap(), "- Lieferung innerhalb von **sechs Wochen** nach Ihrer Bestellung.");
        edit(&f, &p("# Offer\n\nIt was 90 & more.", "# The offer\n\nIt was **80**.")).unwrap();
        assert!(crate::read::read(&f).unwrap().starts_with("# The offer\n\nIt was"));
        assert!(edit(&f, &p("not there", "x")).unwrap_err().contains("isn't in it"));
        assert!(edit(&f, &p("a\nb", "c")).is_err());
        // whole paragraphs, put in and taken out
        let f = at("b.docx", &crate::docx::make(&crate::md::parse("# T\n\n## One\n\nA first paragraph, long enough to be a plain one.\n\n- x\n- y\n\nThe end of it all, which is also quite plain.\n"), Path::new(".")).0);
        edit(&f, &p("- y", "- y\n- z **now**\n\n## Two\n\nMore *words* here.")).unwrap();
        edit(&f, &p("# One\n\nA first paragraph, long enough to be a plain one.", "# One")).unwrap();
        assert_eq!(crate::read::read(&f).unwrap(), "# T\n\n# One\n\n- x\n- y\n- z **now**\n\n## Two\n\nMore *words* here.\n\nThe end of it all, which is also quite plain.");
        let (b, ..) = crate::pptx::make(&crate::md::parse("# Deck\n## One\n- old point\n"), Path::new(".")).unwrap();
        let f = at("a.pptx", &b);
        edit(&f, &p("old", "new")).unwrap();
        assert!(crate::read::read(&f).unwrap().contains("- new point"));
    }

    #[test]
    fn rows_of_a_table_change_come_and_go() {
        let src = "Offer\n\n| Item | Quantity | Price |\n|---|--:|--:|\n| Table, *oak* | 1 | €1,240 |\n| Chairs | 6 | €1,080 |\n| Notes |  |  |\n| **Total** |  | **€2,320** |\n";
        let f = at("t.docx", &crate::docx::make(&crate::md::parse(src), Path::new(".")).0);
        let said = edit(&f, &p("| Item | Quantity | Price |\n|---|---|---|\n| Table, *oak* | 1 | €1,240 |", "| Artikel | Menge | Preis |\n|---|---|---|\n| Tisch, Eiche | 1 | 1.240 € |")).unwrap();
        assert_eq!(said, "table: 5 cells changed");
        // one row more, one less, an empty cell filled in, the sum still bold
        edit(&f, &p("| Chairs | 6 | €1,080 |\n| Notes |  |  |\n| **Total** |  | **€2,320** |", "| Chairs | 6 | €1,080 |\n| Bench & more | 2 | €300 |\n| Notes | by May |  |\n| **Total** |  | **€2,620** |")).unwrap();
        let t = crate::read::read(&f).unwrap();
        assert!(t.contains("| Artikel | Menge | Preis |\n|---|---|---|\n| Tisch, *Eiche* | 1 | 1.240 € |\n| Chairs | 6 | €1,080 |\n| Bench & more | 2 | €300 |\n| Notes | by May |  |\n| **Total** |  | **€2,620** |") || t.contains("| Tisch, Eiche | 1 |"), "{t}");
        assert!(edit(&f, &p("| Notes | by May |  |", "")).unwrap().contains("1 row taken out"));
        assert!(edit(&f, &p("| Nothing | 1 |", "| x | 2 |")).unwrap_err().contains("no table in it has the row"));
        // the words of one cell, without its row
        edit(&f, &p("Bench & more", "Bench")).unwrap();
        let t = crate::read::read(&f).unwrap();
        assert!(t.contains("| Bench | 2 | €300 |\n| **Total** |"), "{t}");
        // on a slide too
        let f = at("t.pptx", &crate::pptx::make(&crate::md::parse(&format!("# Deck\n## One\n{src}")), Path::new(".")).unwrap().0);
        edit(&f, &p("| Chairs | 6 | €1,080 |\n| Notes |  |  |", "| Chairs | 8 | €1,440 |\n| Bench | 2 | €300 |\n| Notes | by May |  |")).unwrap();
        let t = crate::read::read(&f).unwrap();
        assert!(t.contains("| Chairs | 8 | €1,440 |\n| Bench | 2 | €300 |\n| Notes | by May |  |\n"), "{t}");
    }

    #[test]
    fn a_formula_filled_down_survives_the_first_cell_being_changed() {
        let (b, _) = crate::xlsx::make("a,b\n1,=A2*2\n2,=A3*2\n3,=A4*2\n").unwrap();
        let mut files = crate::zip::unpack(&b).unwrap();
        let sheet = files.iter_mut().find(|e| e.name.ends_with("sheet1.xml")).unwrap();
        let x = String::from_utf8(sheet.data.clone()).unwrap().replace("<f>A2*2</f>", "<f t=\"shared\" ref=\"B2:B4\" si=\"0\">A2*2</f>")
            .replace("<f>A3*2</f>", "<f t=\"shared\" si=\"0\"/>").replace("<f>A4*2</f>", "<f t=\"shared\" si=\"0\"></f>");
        sheet.data = x.into_bytes();
        let said = cells(&mut files, &[(String::new(), "B2 = 7\nA3 = 10".into())]).unwrap();
        let x = String::from_utf8(files.iter().find(|e| e.name.ends_with("sheet1.xml")).unwrap().data.clone()).unwrap();
        assert!(x.contains("<f>A3*2</f><v>20</v>") && x.contains("<f>A4*2</f>") && !x.contains("shared"), "{said}\n{x}");
    }

    #[test]
    fn cells_change_and_the_sums_follow() {
        let (b, _) = crate::xlsx::make("# S\nk,v\na,€1.00\nb,€2.00\nTotal,=SUM(B2:B3)\n# T\nx\n=S!B4*2\n").unwrap();
        let f = at("a.xlsx", &b);
        assert_eq!(edit(&f, &p("", "B2 = 10\nT!C5 = =S!B4+1\nT!A9 = p | q | 3")).unwrap(), "S!B2 = 10\nT!C5 = 13 [=S!B4+1]\nT!A9 = p\nT!B9 = q\nT!C9 = 3");
        let t = crate::read::read(&f).unwrap();
        assert!(t.contains("| 4 | Total | 12 [=SUM(B2:B3)] |") && t.contains("| 2 | 24 [=S!B4*2] |") && t.contains("| 9 | p | q | 3 |") && t.contains("| 5 |  |  | 13 [=S!B4+1] |"), "{t}");
        // the look of the cell stays
        let e = crate::zip::unpack(&std::fs::read(&f).unwrap()).unwrap();
        let x = String::from_utf8(e.iter().find(|e| e.name == "xl/worksheets/sheet1.xml").unwrap().data.clone()).unwrap();
        assert!(x.contains("<c r=\"B2\" s=\"") && x.contains("<v>10</v>"), "{x}");
        assert!(edit(&f, &p("b", "bee")).unwrap().contains("S!A3 = bee"));
        assert!(edit(&f, &p("", "Nope!A1 = 2")).unwrap_err().contains("S, T") && edit(&f, &p("", "hello")).is_err());
        assert_eq!(edit(&f, &p("", "S!B2 =")).unwrap(), "S!B2 = (empty)");
        assert!(crate::read::read(&f).unwrap().contains("| 4 | Total | 2 ["));
    }
}
