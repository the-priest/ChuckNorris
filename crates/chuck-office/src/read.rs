//! What an Office file says, as plain text: headings, lists and tables as
//! Markdown, sheets by their cells, slides by their number.

use crate::formula::{cell_ref, name_of};
use crate::xml::{attr, bits, esc, local, unesc, Bit};
use std::collections::HashMap;
use std::path::Path;

/// Which files are read here.
pub fn can(ext: &str) -> bool {
    matches!(ext, "docx" | "docm" | "dotx" | "xlsx" | "xlsm" | "xltx" | "pptx" | "pptm" | "ppsx" | "odt" | "ods" | "odp" | "ott" | "epub")
}

type Files = HashMap<String, Vec<u8>>;

pub fn read(path: &Path) -> Result<String, String> {
    let b = std::fs::read(path).map_err(|e| format!("couldn't open {}: {e}", path.display()))?;
    text(&b, &crate::ext(path))
}

pub fn text(b: &[u8], ext: &str) -> Result<String, String> {
    if crate::lock::is(b) {
        return Err(crate::lock::LOCKED.into());
    }
    let f: Files = crate::zip::unpack(b)?.into_iter().map(|e| (e.name, e.data)).collect();
    let out = match ext {
        "docx" | "docm" | "dotx" => docx(&f),
        "xlsx" | "xlsm" | "xltx" => xlsx(&f),
        "pptx" | "pptm" | "ppsx" => pptx(&f),
        "epub" => epub(&f),
        _ => odf(&f),
    }?;
    Ok(tidy(&out))
}

fn part(f: &Files, name: &str) -> Option<String> {
    f.get(name).map(|b| String::from_utf8_lossy(b).into_owned())
}

fn tidy(s: &str) -> String {
    let mut o = String::new();
    let mut gap = 0;
    for l in s.lines() {
        let l = l.trim_end();
        if l.is_empty() {
            gap += 1;
            continue;
        }
        if !o.is_empty() {
            o.push_str(if gap > 0 { "\n\n" } else { "\n" });
        }
        gap = 0;
        o.push_str(l);
    }
    o
}

/// A row of cells as a Markdown table's.
fn row(cells: &[String]) -> String {
    format!("| {} |\n", cells.iter().map(|c| c.trim().replace('\n', "<br>").replace('|', "\\|")).collect::<Vec<_>>().join(" | "))
}

fn table(rows: &[Vec<String>]) -> String {
    let n = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut s = String::from("\n");
    for (i, r) in rows.iter().enumerate() {
        let mut r = r.clone();
        r.resize(n, String::new());
        s += &row(&r);
        if i == 0 {
            s += &format!("|{}\n", "---|".repeat(n));
        }
    }
    s + "\n"
}

fn on(attrs: &str) -> bool {
    !matches!(attr(attrs, "w:val").as_deref(), Some("0" | "false" | "none"))
}

fn docx(f: &Files) -> Result<String, String> {
    let doc = part(f, "word/document.xml").ok_or("it isn't a Word document inside")?;
    // which styles are headings, whatever they are called in this language
    let mut level: HashMap<String, usize> = HashMap::new();
    // which styles are lists by themselves ("List Bullet"): (list, level), and what each is based on
    let mut lists: HashMap<String, (String, String)> = HashMap::new();
    let mut based: HashMap<String, String> = HashMap::new();
    if let Some(st) = part(f, "word/styles.xml") {
        let mut id = String::new();
        for b in bits(&st) {
            if let Bit::Open { name, attrs, .. } = b {
                match name {
                    "w:style" => id = attr(attrs, "w:styleId").unwrap_or_default(),
                    "w:name" => match attr(attrs, "w:val").unwrap_or_default().to_lowercase().as_str() {
                        "title" => drop(level.insert(id.clone(), 1)),
                        n => if let Some(k) = n.strip_prefix("heading ").and_then(|k| k.parse::<usize>().ok()) { level.insert(id.clone(), k); },
                    },
                    "w:basedOn" => drop(based.insert(id.clone(), attr(attrs, "w:val").unwrap_or_default())),
                    "w:numId" => lists.entry(id.clone()).or_default().0 = attr(attrs, "w:val").unwrap_or_default(),
                    "w:ilvl" => lists.entry(id.clone()).or_default().1 = attr(attrs, "w:val").unwrap_or_default(),
                    _ => {}
                }
            }
        }
    }
    // numbered or with a dot: by the list's own definition
    let mut kinds: HashMap<(String, String), bool> = HashMap::new();
    if let Some(n) = part(f, "word/numbering.xml") {
        let (mut abs, mut lvl, mut num) = (String::new(), String::new(), String::new());
        let mut by: HashMap<(String, String), bool> = HashMap::new();
        let mut nums: Vec<(String, String)> = Vec::new();
        for b in bits(&n) {
            if let Bit::Open { name, attrs, .. } = b {
                match name {
                    "w:abstractNum" => abs = attr(attrs, "w:abstractNumId").unwrap_or_default(),
                    "w:lvl" => lvl = attr(attrs, "w:ilvl").unwrap_or_default(),
                    "w:numFmt" => { by.insert((abs.clone(), lvl.clone()), attr(attrs, "w:val").as_deref() != Some("bullet")); }
                    "w:num" => num = attr(attrs, "w:numId").unwrap_or_default(),
                    "w:abstractNumId" => nums.push((num.clone(), attr(attrs, "w:val").unwrap_or_default())),
                    _ => {}
                }
            }
        }
        for (n, a) in nums {
            kinds.extend(by.iter().filter(|(k, _)| k.0 == a).map(|(k, v)| ((n.clone(), k.1.clone()), *v)));
        }
    }
    let of_style = |style: &str| {
        let mut s = style;
        for _ in 0..12 {
            if let Some(l) = lists.get(s).filter(|l| !l.0.is_empty()) {
                return Some(l.clone());
            }
            s = based.get(s)?;
        }
        None
    };
    let links = rels(f, "word/_rels/document.xml.rels");
    let extra = |name: &str, tag: &str| -> HashMap<String, String> {
        let Some(x) = part(f, name) else { return HashMap::new() };
        let (mut id, mut t, mut out) = (String::new(), String::new(), HashMap::new());
        for b in bits(&x) {
            match b {
                Bit::Open { name, attrs, .. } if name == tag => (id, t) = (attr(attrs, "w:id").unwrap_or_default(), String::new()),
                Bit::Text(s) => t += &unesc(s),
                Bit::Close("w:p") => t.push(' '),
                Bit::Close(n) if n == tag => { out.insert(id.clone(), t.trim().to_string()); }
                _ => {}
            }
        }
        out
    };
    let (notes, comments) = (extra("word/footnotes.xml", "w:footnote"), extra("word/comments.xml", "w:comment"));
    let mut out = String::new();
    // tables in tables: the innermost is written into the cell it is in
    let mut tables: Vec<(Vec<Vec<String>>, String)> = Vec::new();
    let (mut p, mut style, mut lvl, mut num) = (String::new(), String::new(), String::new(), String::new());
    let (mut bold, mut italic, mut under, mut text, mut gone, mut in_run, mut code) = (false, false, false, false, 0, false, 0);
    let mut link: Vec<String> = Vec::new();
    let mut foot: Vec<String> = Vec::new();
    let mut counts: HashMap<(String, usize), u32> = HashMap::new();
    let mut said: Vec<String> = Vec::new();
    for b in bits(&doc) {
        match b {
            Bit::Open { name, attrs, empty } => match name {
                "w:p" if !empty => (p, style, lvl, num) = Default::default(),
                "w:pStyle" => style = attr(attrs, "w:val").unwrap_or_default(),
                "w:ilvl" => lvl = attr(attrs, "w:val").unwrap_or_default(),
                "w:numId" => num = attr(attrs, "w:val").unwrap_or_default(),
                "w:r" => (bold, italic, under, in_run) = (false, false, false, true),
                "w:b" if in_run => bold = on(attrs),
                "w:i" if in_run => italic = on(attrs),
                "w:u" if in_run && link.is_empty() => under = on(attrs),
                "w:t" => text = !empty,
                "w:tab" if in_run => p.push('\t'),
                "w:br" | "w:cr" => if attr(attrs, "w:type").as_deref() != Some("page") { p.push('\n') },
                // what was struck out in a tracked change isn't in the document
                "w:del" | "w:moveFrom" if !empty => gone += 1,
                "w:instrText" => code += !empty as i32,
                "w:hyperlink" if !empty => {
                    link.push(attr(attrs, "r:id").and_then(|i| links.get(&i).cloned()).unwrap_or_default());
                    if link.last().is_some_and(|l| !l.is_empty()) {
                        p.push('[');
                    }
                }
                "w:footnoteReference" => if let Some(t) = attr(attrs, "w:id").and_then(|i| notes.get(&i)) {
                    foot.push(t.clone());
                    p += &format!("[^{}]", foot.len());
                },
                "w:commentReference" => if let Some(t) = attr(attrs, "w:id").and_then(|i| comments.get(&i)) { said.push(format!("(comment: {t})")) },
                "wp:docPr" => p += &format!("[picture{}]", attr(attrs, "descr").filter(|d| !d.is_empty()).map(|d| format!(": {d}")).unwrap_or_default()),
                "w:tbl" => tables.push((vec![], String::new())),
                "w:tr" => if let Some(t) = tables.last_mut() { t.0.push(vec![]) },
                _ => {}
            },
            Bit::Text(t) if text && gone == 0 && code == 0 => {
                let t = unesc(t);
                let head = level.contains_key(&style) || tables.last().is_some_and(|t| t.0.len() == 1);
                let mark = if head || t.trim().is_empty() { "" } else { match (bold, italic) { (true, true) => "***", (true, _) => "**", (_, true) => "*", _ => "" } };
                let under = under && !head && !t.trim().is_empty();
                let (open, close) = if under { (format!("<u>{mark}"), format!("{mark}</u>")) } else { (mark.to_string(), mark.to_string()) };
                // (two runs set alike are one)
                if !close.is_empty() && p.ends_with(&close) && !p.ends_with(&format!(" {close}")) && p.len() > close.len() {
                    p.truncate(p.len() - close.len());
                    p += &format!("{t}{close}");
                } else {
                    let (a, b) = (t.len() - t.trim_start().len(), t.trim_end().len());
                    if close.is_empty() { p += &t } else { p += &format!("{}{open}{}{close}{}", &t[..a], &t[a..b], &t[b..]) }
                }
            }
            Bit::Close(name) => match name {
                "w:t" => text = false,
                "w:r" => in_run = false,
                "w:del" | "w:moveFrom" => gone -= 1,
                "w:instrText" => code -= 1,
                "w:hyperlink" => if let Some(u) = link.pop().filter(|u| !u.is_empty()) { p += &format!("]({u})") },
                "w:p" => {
                    if num.is_empty() && !level.contains_key(&style) {
                        if let Some((n, l)) = of_style(&style) {
                            num = n;
                            if lvl.is_empty() { lvl = l }
                        }
                    }
                    let l: usize = lvl.parse().unwrap_or(0);
                    let line = if let Some(k) = level.get(&style) {
                        if p.trim().is_empty() { String::new() } else { format!("\n{} {}\n\n", "#".repeat(*k), p.trim()) }
                    } else if !num.is_empty() && num != "0" {
                        let mark = if kinds.get(&(num.clone(), l.to_string())).copied().unwrap_or(false) {
                            counts.retain(|k, _| k.0 != num || k.1 <= l);
                            let n = counts.entry((num.clone(), l)).or_insert(0);
                            *n += 1;
                            format!("{n}.")
                        } else { "-".into() };
                        format!("{}{mark} {}\n", "  ".repeat(l), p.trim())
                    } else if p.trim().is_empty() { "\n".into() } else {
                        // (what follows a list isn't part of its last item)
                        let gap = if tables.is_empty() && out.ends_with('\n') && !out.ends_with("\n\n") { "\n" } else { "" };
                        format!("{gap}{p}\n\n")
                    };
                    match tables.last_mut() { Some(t) => t.1 += &format!("{}\n", p.trim()), None => out += &line }
                    p.clear();
                    for s in said.drain(..) {
                        out += &format!("{s}\n\n");
                    }
                }
                "w:tc" => if let Some(t) = tables.last_mut() {
                    let c = std::mem::take(&mut t.1);
                    if let Some(r) = t.0.last_mut() { r.push(c.trim().to_string()) }
                },
                "w:tbl" => if let Some((rows, _)) = tables.pop() {
                    match tables.last_mut() {
                        Some(t) => t.1 += &rows.iter().map(|r| r.join(" / ")).collect::<Vec<_>>().join("\n"),
                        None => out += &table(&rows),
                    }
                },
                _ => {}
            },
            _ => {}
        }
    }
    for (i, t) in foot.iter().enumerate() {
        out += &format!("\n[^{}]: {t}\n", i + 1);
    }
    // what stands above and below every page (the same in several places: once)
    let mut names: Vec<&String> = f.keys().filter(|n| n.ends_with(".xml") && (n.starts_with("word/header") || n.starts_with("word/footer"))).collect();
    names.sort_by_key(|n| (!n.contains("header"), n.as_str()));
    let mut edges: Vec<String> = Vec::new();
    for n in names {
        let kind = if n.contains("header") { "header" } else { "footer" };
        for p in crate::edit::paras(&part(f, n).unwrap_or_default(), "docx") {
            for l in p.text.lines().filter(|l| l.contains(char::is_alphabetic)) {
                let l = format!("[{kind}] {}", l.trim());
                if !edges.contains(&l) { edges.push(l) }
            }
        }
    }
    if !edges.is_empty() {
        out += &format!("\n{}\n", edges.join("\n"));
    }
    Ok(out)
}

pub(crate) fn rels(f: &Files, name: &str) -> HashMap<String, String> {
    part(f, name).map(|x| bits(&x).filter_map(|b| if let Bit::Open { attrs, .. } = b { Some((attr(attrs, "Id")?, attr(attrs, "Target")?)) } else { None }).collect()).unwrap_or_default()
}

pub(crate) struct Sheet {
    pub name: String,
    pub file: String,
}

pub(crate) fn sheets(f: &Files) -> Vec<Sheet> {
    let links = rels(f, "xl/_rels/workbook.xml.rels");
    part(f, "xl/workbook.xml").map(|x| bits(&x).filter_map(|b| match b {
        Bit::Open { name, attrs, .. } if local(name) == "sheet" => {
            let t = links.get(&attr(attrs, "r:id")?)?;
            Some(Sheet { name: attr(attrs, "name")?, file: if let Some(t) = t.strip_prefix('/') { t.into() } else { format!("xl/{t}") } })
        }
        _ => None,
    }).collect()).unwrap_or_default()
}

pub(crate) fn strings(f: &Files) -> Vec<String> {
    let Some(x) = part(f, "xl/sharedStrings.xml") else { return vec![] };
    let mut out: Vec<String> = Vec::new();
    let (mut t, mut sound) = (false, false);
    for b in bits(&x) {
        match b {
            Bit::Open { name, empty, .. } => match local(name) {
                "si" => out.push(String::new()),
                "t" => t = !empty,
                "rPh" => sound = true,
                _ => {}
            },
            Bit::Close(n) => match local(n) { "t" => t = false, "rPh" => sound = false, _ => {} },
            Bit::Text(s) if t && !sound => if let Some(l) = out.last_mut() { *l += &unesc(s) },
            _ => {}
        }
    }
    out
}

/// Which formats show a number as a date, a share or money.
fn cell_formats(f: &Files) -> Vec<String> {
    let Some(x) = part(f, "xl/styles.xml") else { return vec![] };
    let mut own: HashMap<u32, String> = HashMap::new();
    let (mut out, mut inside) = (Vec::new(), false);
    for b in bits(&x) {
        match b {
            Bit::Open { name, attrs, .. } => match local(name) {
                "numFmt" => if let (Some(i), Some(c)) = (attr(attrs, "numFmtId").and_then(|i| i.parse().ok()), attr(attrs, "formatCode")) { own.insert(i, c); },
                "cellXfs" => inside = true,
                "xf" if inside => {
                    let i: u32 = attr(attrs, "numFmtId").and_then(|i| i.parse().ok()).unwrap_or(0);
                    out.push(own.get(&i).cloned().unwrap_or_else(|| match i {
                        14..=17 => "yyyy-mm-dd", 22 => "yyyy-mm-dd hh:mm", 18..=21 | 45..=47 => "hh:mm", 9 => "0%", 10 => "0.00%", 2 => "0.00", 3 => "#,##0", 4 => "#,##0.00", _ => "",
                    }.to_string()));
                }
                _ => {}
            },
            Bit::Close(n) if local(n) == "cellXfs" => inside = false,
            _ => {}
        }
    }
    out
}

/// A number as its cell shows it.
fn shown(v: f64, fmt: &str) -> String {
    let bare: String = fmt.split('"').step_by(2).collect::<String>().to_lowercase();
    let bare = bare.split(';').next().unwrap_or("").to_string();
    let bare: String = bare.split('[').map(|p| p.split_once(']').map_or(p, |x| x.1)).collect();
    if bare.contains('y') || bare.contains('d') && bare.contains('m') {
        return crate::day(v, if bare.contains('h') { "yyyy-mm-dd hh:mm" } else { "yyyy-mm-dd" });
    }
    if bare.contains('h') && bare.contains('m') {
        let m = ((v.fract()) * 1440.0).round() as i64;
        return format!("{:02}:{:02}", crate::whole(v) * 24 + m / 60, m % 60);
    }
    if bare.contains('%') {
        return format!("{}%", crate::num::show((v * 1e6).round() / 1e4));
    }
    crate::num::show(v)
}

/// A sheet with each formula written out where it stands. (Excel keeps one
/// that was filled down once, in its first cell, and the rest point there:
/// they'd look like plain numbers, and be lost with the first.)
pub(crate) fn unshared(x: String) -> String {
    if !x.contains("\"shared\"") {
        return x;
    }
    let mut first: HashMap<String, ((usize, usize), String)> = HashMap::new();
    let (mut out, mut from, mut at, mut open, mut pointer) = (String::new(), 0, (0, 0), None, false);
    let mut all = bits(&x);
    while let Some(b) = all.next() {
        match b {
            Bit::Open { name, attrs, .. } if local(name) == "c" => at = attr(attrs, "r").and_then(|r| crate::formula::cell_ref(&r)).unwrap_or(at),
            Bit::Open { name, attrs, empty } if local(name) == "f" && attr(attrs, "t").as_deref() == Some("shared") => {
                let (si, start, end) = (attr(attrs, "si").unwrap_or_default(), all.at, all.end);
                open = Some((si, start, end));
                pointer = empty;
            }
            Bit::Text(t) => if let Some((si, start, end)) = open.take() {
                first.insert(si, (at, unesc(t)));
                out.push_str(&x[from..start]);
                out.push_str("<f>");
                from = end;
            },
            Bit::Close(_) => pointer = true, // (`<f …></f>`)
            _ => {}
        }
        if let Some((si, start, _)) = open.take_if(|_| pointer) {
            if let Some(((r, c), f)) = first.get(&si) {
                out.push_str(&x[from..start]);
                out.push_str(&format!("<f>{}</f>", esc(&crate::formula::moved(f, at.0 as i64 - *r as i64, at.1 as i64 - *c as i64))));
                from = all.end;
            }
        }
        pointer = false;
    }
    out + &x[from..]
}

fn xlsx(f: &Files) -> Result<String, String> {
    let sheets = sheets(f);
    if sheets.is_empty() {
        return Err("it isn't an Excel workbook inside".into());
    }
    let (strings, fmts) = (strings(f), cell_formats(f));
    let mut out = String::new();
    for s in &sheets {
        let Some(x) = part(f, &s.file).map(unshared) else { continue };
        let mut rows: Vec<(usize, Vec<(usize, String)>)> = Vec::new();
        let (mut at, mut kind, mut style, mut v, mut fx, mut into) = ((0, 0), String::new(), 0usize, String::new(), String::new(), ' ');
        let mut next = (0, 0);
        let mut told = crate::formula::Told::default();
        for b in bits(&x) {
            match b {
                Bit::Open { name, attrs, empty } => match local(name) {
                    "row" => next = (attr(attrs, "r").and_then(|r| r.parse::<usize>().ok()).map_or(next.0, |r| r.saturating_sub(1)), 0),
                    "c" => {
                        at = attr(attrs, "r").and_then(|r| cell_ref(&r)).unwrap_or(next);
                        next.1 = at.1 + 1;
                        (kind, style, v, fx) = (attr(attrs, "t").unwrap_or_default(), attr(attrs, "s").and_then(|s| s.parse().ok()).unwrap_or(0), String::new(), String::new());
                    }
                    "v" | "t" if !empty => into = 'v',
                    "f" if !empty => into = 'f',
                    _ => {}
                },
                Bit::Text(t) => match into { 'v' => v += &unesc(t), 'f' => fx += &unesc(t), _ => {} },
                Bit::Close(n) => match local(n) {
                    "v" | "t" | "f" => into = ' ',
                    "row" => next.0 += 1,
                    "c" => {
                        let t = match kind.as_str() {
                            "s" => v.trim().parse::<usize>().ok().and_then(|i| strings.get(i).cloned()).unwrap_or_default(),
                            "b" => if v == "1" { "TRUE" } else { "FALSE" }.into(),
                            "" | "n" => v.parse::<f64>().map(|n| shown(n, fmts.get(style).map_or("", String::as_str))).unwrap_or(v.clone()),
                            _ => v.clone(),
                        };
                        let t = if fx.is_empty() { t } else { format!("{t} {}", told.say(&crate::functions::plain(&fx), at.0, at.1)).trim_start().to_string() };
                        if !t.is_empty() {
                            if rows.last().is_none_or(|r| r.0 != at.0) {
                                rows.push((at.0, vec![]));
                            }
                            rows.last_mut().unwrap().1.push((at.1, t));
                        }
                    }
                    _ => {}
                },
            }
        }
        let cols = rows.iter().flat_map(|r| r.1.iter().map(|c| c.0 + 1)).max().unwrap_or(0);
        if cols == 0 {
            out += &format!("# {} (empty)\n\n", s.name);
            continue;
        }
        out += &format!("# {} (A1:{})\n\n", s.name, name_of(rows.last().map_or(0, |r| r.0), cols - 1));
        if told.repeats {
            out += &format!("{}\n\n", crate::formula::REPEATS);
        }
        if cols <= 60 {
            // letters across the top and numbers down the side, as on the screen
            out += &row(&[String::new()].into_iter().chain((0..cols).map(crate::formula::col_name)).collect::<Vec<_>>());
            out += &format!("|{}\n", "---|".repeat(cols + 1));
            for (r, cells) in &rows {
                let mut line = vec![String::new(); cols + 1];
                line[0] = (r + 1).to_string();
                cells.iter().for_each(|(c, t)| line[c + 1] = t.clone());
                out += &row(&line);
            }
        } else {
            for (r, cells) in &rows {
                out += &format!("{}: {}\n", r + 1, cells.iter().map(|(c, t)| format!("{}={t}", name_of(*r, *c))).collect::<Vec<_>>().join(" | "));
            }
        }
        out.push('\n');
    }
    Ok(out)
}

/// The slides in their order: the file of each, and that of its notes.
pub(crate) fn slides(f: &Files) -> Vec<(String, Option<String>)> {
    let links = rels(f, "ppt/_rels/presentation.xml.rels");
    let main = part(f, "ppt/presentation.xml").unwrap_or_default();
    bits(&main).filter_map(|b| match b { Bit::Open { name: "p:sldId", attrs, .. } => links.get(&attr(attrs, "r:id")?).cloned(), _ => None }).map(|t| {
        let file = if let Some(t) = t.strip_prefix('/') { t.to_string() } else { format!("ppt/{t}") };
        let own = rels(f, &file.replace("slides/", "slides/_rels/").replace(".xml", ".xml.rels"));
        let notes = own.values().find(|t| t.contains("notesSlide")).map(|t| format!("ppt/{}", t.trim_start_matches("../")));
        (file, notes)
    }).collect()
}

fn pptx(f: &Files) -> Result<String, String> {
    part(f, "ppt/presentation.xml").ok_or("it isn't a PowerPoint file inside")?;
    let mut out = String::new();
    for (i, (file, notes)) in slides(f).iter().enumerate() {
        out += &format!("\n## Slide {}\n\n{}\n", i + 1, part(f, file).map(|x| slide(&x)).unwrap_or_default());
        if let Some(n) = notes.as_ref().and_then(|t| part(f, t)) {
            let n = slide(&n);
            let n: Vec<&str> = n.lines().filter(|l| !l.trim().is_empty() && l.trim().parse::<u32>().is_err()).collect();
            if !n.is_empty() {
                out += &format!("Notes: {}\n", n.join("\n"));
            }
        }
    }
    Ok(out)
}

fn slide(x: &str) -> String {
    let (mut o, mut p, mut text, mut lvl, mut title, mut bullet) = (String::new(), String::new(), false, 0usize, false, false);
    let mut rows: Option<Vec<Vec<String>>> = None;
    let mut cell = String::new();
    for b in bits(x) {
        match b {
            Bit::Open { name, attrs, empty } => match name {
                "p:sp" => title = false,
                "p:ph" => title = attr(attrs, "type").is_some_and(|t| t == "title" || t == "ctrTitle"),
                "a:p" => (p, lvl, bullet) = Default::default(),
                "a:pPr" => lvl = attr(attrs, "lvl").and_then(|l| l.parse().ok()).unwrap_or(0),
                "a:buChar" | "a:buAutoNum" => bullet = true,
                "a:t" => text = !empty,
                "a:br" => p.push('\n'),
                "a:tbl" => rows = Some(vec![]),
                "a:tr" => if let Some(r) = &mut rows { r.push(vec![]) },
                "a:tc" => cell.clear(),
                "p:cNvPr" => if let Some(d) = attr(attrs, "descr").filter(|d| !d.is_empty()) { o += &format!("[picture: {d}]\n") },
                _ => {}
            },
            Bit::Text(t) if text => p += &unesc(t),
            Bit::Close(n) => match n {
                "a:t" => text = false,
                "a:p" if rows.is_some() => cell += &format!("{p}\n"),
                "a:p" if !p.trim().is_empty() => o += &if title { format!("### {}\n\n", p.trim()) } else if bullet || lvl > 0 { format!("{}- {}\n", "  ".repeat(lvl), p.trim()) } else { format!("{}\n", p.trim()) },
                "a:tc" => if let Some(r) = rows.as_mut().and_then(|r| r.last_mut()) { r.push(cell.trim().to_string()) },
                "a:tbl" => if let Some(r) = rows.take() { o += &table(&r) },
                _ => {}
            },
            _ => {}
        }
    }
    o
}

/// LibreOffice's own formats.
fn odf(f: &Files) -> Result<String, String> {
    let x = part(f, "content.xml").ok_or("it isn't a document inside")?;
    let (mut o, mut p, mut depth, mut lists) = (String::new(), String::new(), 0, 0usize);
    let mut head = 0;
    let mut rows: Option<Vec<Vec<String>>> = None;
    let (mut cell, mut again, mut lines, mut skip) = (String::new(), 1usize, 1usize, 0);
    for b in bits(&x) {
        match b {
            Bit::Open { name, attrs, empty } => match name {
                "text:p" | "text:h" if !empty => {
                    if depth == 0 { p.clear() }
                    depth += 1;
                    head = if name == "text:h" { attr(attrs, "text:outline-level").and_then(|l| l.parse().ok()).unwrap_or(1) } else { 0 };
                }
                "text:list" => lists += 1,
                "text:s" => p += &" ".repeat(attr(attrs, "text:c").and_then(|c| c.parse().ok()).unwrap_or(1usize).min(40)),
                "text:tab" => p.push('\t'),
                "text:line-break" => p.push('\n'),
                "office:annotation" | "text:tracked-changes" if !empty => skip += 1,
                "draw:page" => o += &format!("\n## Slide {}\n\n", attr(attrs, "draw:name").unwrap_or_default().trim_start_matches("page")),
                "table:table" => {
                    if x.contains("office:spreadsheet") { o += &format!("\n# {}\n\n", attr(attrs, "table:name").unwrap_or_default()) }
                    rows = Some(vec![]);
                }
                "table:table-row" => {
                    lines = attr(attrs, "table:number-rows-repeated").and_then(|n| n.parse().ok()).unwrap_or(1);
                    if let Some(r) = &mut rows { r.push(vec![]) }
                }
                "table:table-cell" | "table:covered-table-cell" => {
                    again = attr(attrs, "table:number-columns-repeated").and_then(|n| n.parse().ok()).unwrap_or(1);
                    cell = attr(attrs, "table:formula").map(|f| format!(" [{}]", f.trim_start_matches("of:"))).unwrap_or_default();
                    if empty { fill(&mut rows, "", again) }
                }
                _ => {}
            },
            Bit::Text(t) if depth > 0 && skip == 0 => p += &unesc(t),
            Bit::Close(n) => match n {
                "text:p" | "text:h" => {
                    depth -= 1;
                    if depth == 0 && skip == 0 {
                        if rows.is_some() { cell = if cell.starts_with(" [") { format!("{p}{cell}") } else if cell.is_empty() { p.clone() } else { format!("{cell}\n{p}") } }
                        else if head > 0 { o += &format!("\n{} {}\n\n", "#".repeat(head), p.trim()) }
                        else if lists > 0 { o += &format!("{}- {}\n", "  ".repeat(lists - 1), p.trim()) }
                        else { o += &format!("{p}\n\n") }
                    }
                }
                "text:list" => lists = lists.saturating_sub(1),
                "office:annotation" | "text:tracked-changes" => skip -= 1,
                "table:table-cell" | "table:covered-table-cell" => fill(&mut rows, &cell, again),
                "table:table-row" => if let Some(r) = &mut rows {
                    if let Some(l) = r.last_mut() { while l.last().is_some_and(|c| c.is_empty()) { l.pop(); } }
                    let last = r.last().cloned().unwrap_or_default();
                    if !last.is_empty() { (1..lines.min(500)).for_each(|_| r.push(last.clone())) }
                },
                "table:table" => if let Some(mut r) = rows.take() {
                    while r.last().is_some_and(|l| l.is_empty()) { r.pop(); }
                    if !r.is_empty() { o += &table(&r) }
                },
                _ => {}
            },
            _ => {}
        }
    }
    Ok(o)
}

fn fill(rows: &mut Option<Vec<Vec<String>>>, cell: &str, n: usize) {
    if let Some(r) = rows.as_mut().and_then(|r| r.last_mut()) {
        // (the empty rest of a row is said to be a thousand cells)
        (0..if cell.is_empty() { n.min(60) } else { n.min(1000) }).for_each(|_| r.push(cell.trim().to_string()));
    }
}

fn epub(f: &Files) -> Result<String, String> {
    let root = part(f, "META-INF/container.xml").and_then(|x| bits(&x).find_map(|b| if let Bit::Open { attrs, .. } = b { attr(attrs, "full-path") } else { None })).ok_or("it isn't a book inside")?;
    let x = part(f, &root).ok_or("the book's contents are missing")?;
    let dir = root.rsplit_once('/').map_or(String::new(), |d| format!("{}/", d.0));
    let mut items: HashMap<String, String> = HashMap::new();
    let mut order = Vec::new();
    for b in bits(&x) {
        if let Bit::Open { name, attrs, .. } = b {
            match local(name) {
                "item" => if let (Some(i), Some(h)) = (attr(attrs, "id"), attr(attrs, "href")) { items.insert(i, h); },
                "itemref" => order.extend(attr(attrs, "idref")),
                _ => {}
            }
        }
    }
    // the book's own list of its chapters: for the pages that don't say their title as one
    let mut names: HashMap<String, String> = HashMap::new();
    let end = |h: &str| h.split('#').next().unwrap_or("").rsplit('/').next().unwrap_or("").replace("%20", " ");
    for h in items.values() {
        let list = h.ends_with(".ncx") || h.to_lowercase().contains("nav") && !h.ends_with(".css");
        if let Some(x) = list.then(|| part(f, &format!("{dir}{h}"))).flatten() {
            contents(&x).into_iter().for_each(|(to, t)| { names.entry(end(&to)).or_insert(t); });
        }
    }
    let mut o = String::new();
    for i in order {
        let Some(h) = items.get(&i) else { continue };
        if let Some(p) = part(f, &format!("{dir}{}", h.replace("%20", " "))) {
            let p = page(&p);
            let p = p.trim_start();
            if let Some(n) = names.get(&end(h)).filter(|_| !p.lines().any(|l| l.starts_with('#')) && p.chars().filter(|c| c.is_alphanumeric()).count() > 40) {
                // (it stands there as any other line)
                let same = |a: &str| a.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
                let first = p.lines().next().unwrap_or("");
                o += &format!("# {n}\n\n{}\n\n", if same(first) == same(n) { p[first.len()..].trim_start() } else { p });
                continue;
            }
            o += p;
            o += "\n\n";
        }
    }
    Ok(o)
}

/// What a book's list of contents says: (the page, its title).
fn contents(x: &str) -> Vec<(String, String)> {
    let (mut out, mut words, mut to): (Vec<(String, String)>, String, Option<String>) = (vec![], String::new(), None);
    for b in bits(x) {
        match b {
            Bit::Open { name, attrs, .. } => match local(name) {
                "navLabel" => words.clear(),
                "a" => { words.clear(); to = attr(attrs, "href") }
                "content" => if let Some(h) = attr(attrs, "src") { out.push((h, words.split_whitespace().collect::<Vec<_>>().join(" "))) },
                _ => {}
            },
            Bit::Close(n) if local(n) == "a" => if let Some(h) = to.take() { out.push((h, words.split_whitespace().collect::<Vec<_>>().join(" "))) },
            Bit::Text(t) => { words += &unesc(t); words.push(' ') }
            _ => {}
        }
    }
    out.retain(|(_, t)| !t.is_empty() && t.chars().count() < 120);
    out
}

/// A web page's words.
fn page(x: &str) -> String {
    let (mut o, mut skip) = (String::new(), 0);
    for b in bits(x) {
        match b {
            Bit::Open { name, empty, .. } => match local(name).to_lowercase().as_str() {
                "script" | "style" | "head" if !empty => skip += 1,
                h @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => o += &format!("\n\n{} ", "#".repeat(h[1..].parse().unwrap_or(1))),
                "li" => o += "\n- ",
                "br" => o.push('\n'),
                "p" | "div" | "tr" | "blockquote" => o += "\n\n",
                "td" | "th" => o += " | ",
                _ => {}
            },
            Bit::Close(n) => match local(n).to_lowercase().as_str() {
                "script" | "style" | "head" => skip -= 1,
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" => o += "\n\n",
                _ => {}
            },
            Bit::Text(t) if skip == 0 => {
                let t = unesc(t);
                let w = t.split_whitespace().collect::<Vec<_>>().join(" ");
                if t.starts_with(char::is_whitespace) && !o.ends_with(char::is_whitespace) { o.push(' ') }
                o += &w;
                if t.ends_with(char::is_whitespace) && !w.is_empty() { o.push(' ') }
            }
            _ => {}
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_knows_its_chapters() {
        let mut f: Files = HashMap::new();
        for (n, x) in [("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="OPS/b.opf"/></rootfiles></container>"#),
            ("OPS/b.opf", r#"<package><manifest><item id="a" href="a%20b.xhtml"/><item id="b" href="b.xhtml"/><item id="c" href="c.xhtml"/><item id="n" href="toc.ncx"/></manifest><spine><itemref idref="a"/><itemref idref="b"/><itemref idref="c"/></spine></package>"#),
            ("OPS/toc.ncx", r##"<ncx><navMap><navPoint><navLabel><text>One &amp; only</text></navLabel><content src="a%20b.xhtml#s"/></navPoint><navPoint><navLabel><text>Two</text></navLabel><content src="b.xhtml"/></navPoint><navPoint><navLabel><text>Three</text></navLabel><content src="c.xhtml"/></navPoint></navMap></ncx>"##),
            ("OPS/a b.xhtml", "<html><head><title>x</title></head><body><p class='t'>ONE &amp; ONLY</p><p>It was a dark night, and nobody was out in it at all.</p></body></html>"),
            ("OPS/b.xhtml", "<html><body><h2>Two, really</h2><p>Text.</p></body></html>"), ("OPS/c.xhtml", "<html><body><p>And on the third day it was as bright as it had ever been.</p></body></html>")] {
            f.insert(n.into(), x.as_bytes().to_vec());
        }
        assert_eq!(epub(&f).unwrap().trim(), "# One & only\n\nIt was a dark night, and nobody was out in it at all.\n\n\n\n## Two, really\n\n\n\nText.\n\n\n\n# Three\n\nAnd on the third day it was as bright as it had ever been.");
    }

    #[test]
    fn what_is_written_is_read_back() {
        let src = "# Plan\n\nHello **big *wide*** world, see [site](https://a.b/).\n\n## Steps\n\n1. one\n2. two\n   - deep\n\n| A | B |\n|---|---|\n| x \\| y | 2 |\n";
        let (b, _) = crate::docx::make(&crate::md::parse(src), Path::new("."));
        let t = text(&b, "docx").unwrap();
        assert_eq!(t, "# Plan\n\nHello **big** ***wide*** world, see [site](https://a.b/).\n\n# Steps\n\n1. one\n2. two\n  - deep\n\n| A | B |\n|---|---|\n| x \\| y | 2 |", "{t}");
        let (b, _) = crate::xlsx::make("# S & T\nday,sum\n2026-11-02,€5.50\n2026-11-03,€4.50\nTotal,=SUM(B2:B3)\n").unwrap();
        let t = text(&b, "xlsx").unwrap();
        assert!(t.starts_with("# S & T (A1:B4)") && t.contains("| 2 | 2026-11-02 | 5.5 |") && t.contains("| 4 | Total | 10 [=SUM(B2:B3)] |"), "{t}");
        let (b, ..) = crate::pptx::make(&crate::md::parse("# Deck\n## One\n- a\n\nNotes: say it\n"), Path::new(".")).unwrap();
        let t = text(&b, "pptx").unwrap();
        assert!(t.contains("## Slide 2\n\n### One\n\n- a") && t.contains("Notes: say it"), "{t}");
        assert!(text(b"not a zip", "docx").is_err() && text(&[], "xlsx").is_err());
        assert_eq!((shown(46378.0, "m/d/yyyy"), shown(0.255, "0.0%"), shown(0.5, "h:mm"), shown(12.0, "\"day\" 0")), ("2026-12-22".into(), "25.5%".into(), "12:00".into(), "12".into()));
    }
}
