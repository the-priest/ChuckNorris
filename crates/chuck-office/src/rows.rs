//! Rows of a table that is already there (a Word document, a slide, an
//! OpenDocument file), named the way they are shown: `| Chair | 6 |`. Cells
//! get new words, rows come and go; widths, borders, shading and fonts stay.

use crate::edit::{paras, swap};
use crate::xml::{attr, bits, esc, Bit};

struct Cell {
    from: usize,
    to: usize,
    text: String,
}

struct Row {
    from: usize,
    to: usize,
    table: usize,
    cells: Vec<Cell>,
}

/// Is every line one of a table's?
pub fn are(lines: &[&str]) -> bool {
    !lines.is_empty() && lines.iter().all(|l| is(l))
}

pub fn is(l: &str) -> bool {
    let l = l.trim();
    l.len() > 1 && l.starts_with('|') && l.ends_with('|')
}

/// The cells of `| a | b |` without their marks; none for the line under the headings.
fn split(l: &str) -> Vec<String> {
    cells(l).iter().map(|c| plain(c)).collect()
}

/// The cells of `| a | b |` as they are written.
pub(crate) fn cells(l: &str) -> Vec<String> {
    let l = l.trim();
    let mut v = vec![String::new()];
    let mut it = l[1..l.len() - 1].chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' if it.peek() == Some(&'|') => v.last_mut().unwrap().push(it.next().unwrap()),
            '|' => v.push(String::new()),
            c => v.last_mut().unwrap().push(c),
        }
    }
    let rule = |c: &String| { let c = c.trim().trim_matches(':'); !c.is_empty() && c.chars().all(|c| c == '-') };
    if v.iter().all(rule) { vec![] } else { v }
}

fn plain(c: &str) -> String {
    crate::md::plain(&crate::md::inline(&c.trim().replace("<br>", "\n")))
}

fn same(a: &[String], b: &Row) -> bool {
    let key = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = a.len().max(b.cells.len());
    (0..n).all(|i| key(a.get(i).map_or("", |c| c)) == key(&plain(b.cells.get(i).map_or("", |c| &c.text))))
}

fn rows(x: &str, ext: &str) -> Vec<Row> {
    let (tr, tc) = match ext.get(..2) { Some("do") => ("w:tr", "w:tc"), Some("od") => ("table:table-row", "table:table-cell"), _ => ("a:tr", "a:tc") };
    let (mut out, mut open, mut cell): (Vec<Row>, Vec<Row>, Vec<usize>) = Default::default();
    let mut tables = 0;
    let mut it = bits(x);
    while let Some(b) = it.next() {
        match b {
            Bit::Open { name, empty: false, .. } if name == tr => open.push(Row { from: it.at, to: 0, table: tables, cells: vec![] }),
            Bit::Open { name, empty, .. } if name == tc => {
                if !empty { cell.push(it.at) } else if let Some(r) = open.last_mut() { r.cells.push(Cell { from: it.at, to: it.end, text: String::new() }) }
            }
            Bit::Open { name: "w:tbl" | "a:tbl" | "table:table", .. } => tables += 1,
            Bit::Close(n) if n == tc => if let (Some(from), Some(r)) = (cell.pop(), open.last_mut()) {
                let text = paras(&x[from..it.end], ext).iter().map(|p| p.text.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
                r.cells.push(Cell { from, to: it.end, text });
            },
            Bit::Close(n) if n == tr => out.extend(open.pop().map(|r| Row { to: it.end, ..r })),
            _ => {}
        }
    }
    out
}

/// A cell with other words in it. `look`: a run's look, for one that is
/// empty and has none of its own.
fn fill(cell: &str, new: &str, ext: &str, look: &str) -> String {
    let ps = paras(cell, ext);
    let full: Vec<_> = ps.iter().filter(|p| !p.text.trim().is_empty()).collect();
    let mut o = cell.to_string();
    if let Some(first) = full.first() {
        let lines: Vec<&str> = new.split('\n').collect();
        if lines.len() == full.len() {
            for (p, l) in full.iter().zip(&lines).rev() {
                o.replace_range(p.from..p.to, &swap(&cell[p.from..p.to], &p.text, l.trim(), ext));
            }
        } else {
            for p in full[1..].iter().rev() {
                o.replace_range(p.from..p.to, "");
            }
            o.replace_range(first.from..first.to, &swap(&cell[first.from..first.to], &first.text, new, ext));
        }
    } else if !new.is_empty() {
        let text = esc(new);
        let (p, run) = match ext.get(..2) {
            Some("do") => ("w:p", format!("<w:r>{look}<w:t xml:space=\"preserve\">{}</w:t></w:r>", text.replace('\n', "</w:t><w:br/><w:t xml:space=\"preserve\">"))),
            Some("od") => ("text:p", text.replace('\n', "<text:line-break/>")),
            _ => ("a:p", format!("<a:r>{look}<a:t>{}</a:t></a:r>", text.replace('\n', " "))),
        };
        let mut it = bits(cell);
        let mut whole = None;
        while let Some(b) = it.next() {
            match b {
                Bit::Open { name, empty: true, .. } if name == p => {
                    whole = Some((it.at, it.end, format!("{}>{run}</{p}>", cell[it.at..it.end].trim_end_matches("/>"))));
                    break;
                }
                Bit::Open { name: "a:endParaRPr", .. } => {
                    whole = Some((it.at, it.at, run.clone()));
                    break;
                }
                Bit::Close(n) if n == p => {
                    whole = Some((it.at, it.at, run.clone()));
                    break;
                }
                _ => {}
            }
        }
        match whole {
            Some((a, b, t)) => o.replace_range(a..b, &t),
            // (an OpenDocument cell may hold nothing at all)
            None if ext.starts_with("od") => o = match cell.strip_suffix("/>") {
                Some(c) => format!("{c}><text:p>{run}</text:p></table:table-cell>"),
                None => cell.replacen("</table:table-cell>", &format!("<text:p>{run}</text:p></table:table-cell>"), 1),
            },
            None => {}
        }
    }
    if ext == "ods" { value(&o, new) } else { o }
}

/// A sheet's cell holds its value apart from what it shows.
fn value(cell: &str, new: &str) -> String {
    let end = cell.find('>').unwrap_or(0);
    let (head, rest) = cell.split_at(end);
    let mut h = head.to_string();
    for k in ["office:value", "office:value-type", "calcext:value-type", "office:string-value", "office:date-value", "table:formula"] {
        if let (Some(v), Some(i)) = (attr(&h[h.find(' ').unwrap_or(h.len())..], k), h.find(&format!(" {k}=\""))) {
            let to = i + k.len() + 4 + esc(&v).len();
            h.replace_range(i..to.min(h.len()), "");
        }
    }
    let kind = match new.trim().replace(',', "").parse::<f64>() {
        Ok(v) => format!(" office:value-type=\"float\" office:value=\"{v}\""),
        Err(_) if new.is_empty() => String::new(),
        Err(_) => " office:value-type=\"string\"".into(),
    };
    let at = h.find(' ').unwrap_or(h.len());
    h.insert_str(at, &kind);
    h + rest
}

/// The look of the first run in there.
fn look(x: &str) -> String {
    let find = |a: &str, b: &str| x.find(a).and_then(|i| x[i..].find(b).map(|e| x[i..i + e + b.len()].to_string()));
    if x.contains("<a:r>") {
        let own = x.find("<a:r>").map(|i| &x[i + 5..]).filter(|t| t.starts_with("<a:rPr")).unwrap_or("");
        return own.find('>').map(|e| if own[..e].ends_with('/') { own[..e + 1].to_string() } else { own.find("</a:rPr>").map(|e| own[..e + 8].to_string()).unwrap_or_default() }).unwrap_or_default();
    }
    find("<w:r><w:rPr>", "</w:rPr>").map(|t| t[5..].to_string()).unwrap_or_default()
}

/// Like another row, with these words.
fn like(row: &str, ext: &str, new: &[String]) -> String {
    let own = rows(row, ext);
    let Some(r) = own.last() else { return String::new() };
    let mut o = row.to_string();
    for (i, c) in r.cells.iter().enumerate().rev() {
        o.replace_range(c.from..c.to, &fill(&row[c.from..c.to], new.get(i).map_or("", |n| n), ext, &look(row)));
    }
    // (Word numbers its paragraphs, each only once)
    for k in [" w14:paraId=\"", " w14:textId=\""] {
        while let Some(i) = o.find(k) {
            let Some(e) = o[i + k.len()..].find('"') else { break };
            o.replace_range(i..i + k.len() + e + 1, "");
        }
    }
    o
}

/// `old` rows made `new` ones. None: no table in there has them.
pub fn change(x: &str, ext: &str, old: &[&str], new: &[&str]) -> Option<Result<(String, String), String>> {
    let cells = |l: &[&str]| l.iter().map(|l| split(l)).filter(|c| !c.is_empty()).collect::<Vec<_>>();
    let (old, new) = (cells(old), cells(new));
    let all = rows(x, ext);
    if old.is_empty() || all.len() < old.len() {
        return None;
    }
    let at = (0..=all.len() - old.len()).find(|i| old.iter().zip(&all[*i..]).all(|(o, r)| same(o, r)) && all[*i].table == all[i + old.len() - 1].table)?;
    let hit = &all[at..at + old.len()];
    let mates = all.iter().filter(|r| r.table == hit[0].table).count();
    if new.is_empty() && mates == old.len() {
        return Some(Err("that would take out every row of the table, and a table needs one: change its cells instead, or make the document anew".into()));
    }
    // which old row each new one is: the same words first, then in order
    let mut pairs: Vec<Option<usize>> = Vec::new();
    let mut from = 0;
    for n in &new {
        let k = (from..old.len()).find(|k| old[*k] == *n);
        if let Some(k) = k { from = k + 1 }
        pairs.push(k);
    }
    // what is left between those: as many as there were, in order; else the
    // ones that have a cell in common
    let mut j = 0;
    while j < pairs.len() {
        let left = pairs[j..].iter().take_while(|p| p.is_none()).count();
        let mut lo = j.checked_sub(1).and_then(|p| pairs[p]).map_or(0, |k| k + 1);
        let hi = pairs[j + left..].first().copied().flatten().unwrap_or(old.len());
        for i in j..j + left {
            let near = |k: &usize| old[*k].iter().zip(&new[i]).any(|(a, b)| a == b && !a.is_empty());
            let k = if hi - lo == j + left - i { Some(lo).filter(|k| *k < hi) } else { (lo..hi).find(near) };
            if let Some(k) = k { lo = k + 1 }
            pairs[i] = k;
        }
        j += left + 1;
    }
    let mut o = x.to_string();
    let (mut changed, mut put, mut gone, mut end) = (0, 0, 0, hit.len());
    let mut adds: Vec<String> = Vec::new();
    let model = |k: usize| {
        // (not like the headings, when there is another)
        let r = &hit[k];
        let i = at + k;
        let first = i == 0 || all[i - 1].table != r.table;
        let r = if first { all.get(i + 1).filter(|n| n.table == r.table).unwrap_or(r) } else { r };
        &x[r.from..r.to]
    };
    for (n, k) in new.iter().zip(&pairs).rev() {
        let Some(k) = *k else {
            adds.push(like(model(end.min(hit.len()).saturating_sub(1)), ext, n));
            put += 1;
            continue;
        };
        for r in hit[k + 1..end].iter().rev() {
            o.replace_range(r.from..r.to, "");
            gone += 1;
        }
        o.insert_str(hit[k].to, &adds.drain(..).rev().collect::<String>());
        end = k;
        for (i, c) in hit[k].cells.iter().enumerate().rev() {
            let (a, b) = (old[k].get(i).map_or("", |c| c), n.get(i).map_or("", |c| c));
            if a != b {
                o.replace_range(c.from..c.to, &fill(&x[c.from..c.to], b, ext, &look(&x[hit[k].from..hit[k].to])));
                changed += 1;
            }
        }
    }
    for r in hit[..end].iter().rev() {
        o.replace_range(r.from..r.to, "");
        gone += 1;
    }
    o.insert_str(hit[0].from, &adds.drain(..).rev().collect::<String>());
    let many = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    let mut said = Vec::new();
    if changed > 0 { said.push(format!("{} changed", many(changed, "cell"))) }
    if put > 0 { said.push(format!("{} put in", many(put, "row"))) }
    if gone > 0 { said.push(format!("{} taken out", many(gone, "row"))) }
    Some(Ok((o, if said.is_empty() { "nothing to change in the table".into() } else { format!("table: {}", said.join(", ")) })))
}
