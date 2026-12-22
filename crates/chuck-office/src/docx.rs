//! A Word document from Markdown: real headings, lists, tables, pictures,
//! links, contents and page numbers, all of it still editable in Word.

use crate::md::{Align, Block, Doc, Item, Meta, Span, Table};
use crate::parts::{self, REL, XML};
use crate::xml::esc;
use crate::zip::Entry;
use std::path::Path;

const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
    xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
    xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";
const MAIN: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

struct Out<'a> {
    m: &'a Meta,
    dir: &'a Path,
    links: String,
    n_link: usize,
    files: Vec<Entry>,
    types: String,
    /// Numbered lists: (number it starts at) one each, so each counts for itself.
    lists: Vec<u32>,
    n_mark: usize,
    pics: usize,
    charts: usize,
    /// Twips across the text.
    width: i64,
    height: i64,
    missing: Vec<String>,
}

/// The file, and what it couldn't put in.
pub fn make(doc: &Doc, dir: &Path) -> (Vec<u8>, Vec<String>) {
    let m = &doc.meta;
    let (mut pw, mut ph) = if m.letter { (12240, 15840) } else { (11906, 16838) };
    if m.landscape {
        std::mem::swap(&mut pw, &mut ph);
    }
    let edge = 1247; // 2.2 cm
    let mut o = Out { m, dir, links: String::new(), n_link: 10, files: vec![], types: String::new(), lists: vec![], n_mark: 0, pics: 0, charts: 0, width: pw - 2 * edge, height: ph - 2 * edge - 600, missing: vec![] };
    let mut body = String::new();
    let mut blocks = &doc.blocks[..];
    // the title: given at the top, or the first heading when it's the only one of its size
    let ones = blocks.iter().filter(|b| matches!(b, Block::Heading(1, _))).count();
    let own = matches!(blocks.first(), Some(Block::Heading(1, t)) if ones == 1 || crate::md::plain(t) == m.title);
    if own || !m.title.is_empty() && ones == 0 {
        let spans = match blocks.first() { Some(Block::Heading(1, t)) if own => t.clone(), _ => vec![Span { text: m.title.clone(), ..Span::default() }] };
        if own {
            blocks = &blocks[1..];
        }
        body += &o.para("<w:pStyle w:val=\"Title\"/>", &spans, "");
        if !m.subtitle.is_empty() {
            body += &o.para("<w:pStyle w:val=\"Subtitle\"/>", &crate::md::inline(&m.subtitle), "");
        }
    }
    let by: Vec<&str> = [m.author.as_str(), m.date.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    if !by.is_empty() {
        body += &o.para("<w:pStyle w:val=\"Byline\"/>", &[Span { text: by.join("  ·  "), ..Span::default() }], "");
    }
    if m.toc {
        body += &contents(doc, own);
    }
    // where nothing is a section but the title, `##` is the first level
    let up = own && !blocks.iter().any(|b| matches!(b, Block::Heading(1, _)));
    body += &o.blocks(blocks, up, "");
    let (mut sect, mut extra) = (String::new(), String::new());
    if !m.header.is_empty() {
        o.files.push(Entry { name: "word/header1.xml".into(), data: format!("{XML}<w:hdr {W}><w:p><w:pPr><w:pStyle w:val=\"Header\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:hdr>", esc(&m.header)).into_bytes() });
        o.links += &format!("<Relationship Id=\"rId5\" Type=\"{REL}/header\" Target=\"header1.xml\"/>");
        o.types += &format!("<Override PartName=\"/word/header1.xml\" ContentType=\"{MAIN}.header+xml\"/>");
        sect += "<w:headerReference w:type=\"default\" r:id=\"rId5\"/>";
    }
    if m.numbers || !m.footer.is_empty() {
        let field = |f: &str, n: &str| format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {f} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>{n}</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>");
        let foot = format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>{}", esc(&m.footer),
            if m.numbers { format!("<w:r><w:tab/></w:r>{}<w:r><w:t xml:space=\"preserve\"> / </w:t></w:r>{}", field("PAGE", "1"), field("NUMPAGES", "1")) } else { String::new() });
        o.files.push(Entry { name: "word/footer1.xml".into(), data: format!("{XML}<w:ftr {W}><w:p><w:pPr><w:pStyle w:val=\"Footer\"/><w:tabs><w:tab w:val=\"right\" w:pos=\"{}\"/></w:tabs></w:pPr>{foot}</w:p></w:ftr>", o.width).into_bytes() });
        o.links += &format!("<Relationship Id=\"rId6\" Type=\"{REL}/footer\" Target=\"footer1.xml\"/>");
        o.types += &format!("<Override PartName=\"/word/footer1.xml\" ContentType=\"{MAIN}.footer+xml\"/>");
        sect += "<w:footerReference w:type=\"default\" r:id=\"rId6\"/>";
    }
    if m.toc {
        extra = "<w:updateFields w:val=\"true\"/>".into();
    }
    sect += &format!("<w:pgSz w:w=\"{pw}\" w:h=\"{ph}\"{}/><w:pgMar w:top=\"{edge}\" w:right=\"{edge}\" w:bottom=\"{edge}\" w:left=\"{edge}\" w:header=\"624\" w:footer=\"567\" w:gutter=\"0\"/>", if m.landscape { " w:orient=\"landscape\"" } else { "" });
    let types = format!("{}<Override PartName=\"/word/document.xml\" ContentType=\"{MAIN}.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"{MAIN}.styles+xml\"/>\
        <Override PartName=\"/word/numbering.xml\" ContentType=\"{MAIN}.numbering+xml\"/><Override PartName=\"/word/settings.xml\" ContentType=\"{MAIN}.settings+xml\"/>", o.types);
    let mut all = parts::frame(&types, "word/document.xml", m);
    let mut e = |name: &str, data: String| all.push(Entry { name: name.into(), data: data.into_bytes() });
    e("word/document.xml", format!("{XML}<w:document {W}><w:body>{body}<w:sectPr>{sect}</w:sectPr></w:body></w:document>"));
    e("word/_rels/document.xml.rels", parts::rels(&format!("<Relationship Id=\"rId1\" Type=\"{REL}/styles\" Target=\"styles.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/numbering\" Target=\"numbering.xml\"/>\
        <Relationship Id=\"rId3\" Type=\"{REL}/settings\" Target=\"settings.xml\"/>{}", o.links)));
    e("word/styles.xml", styles(m));
    e("word/numbering.xml", numbering(&o.lists, &m.accent));
    e("word/settings.xml", format!("{XML}<w:settings {W}>{extra}<w:defaultTabStop w:val=\"720\"/><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>"));
    all.append(&mut o.files);
    (crate::zip::pack(&all), o.missing)
}

/// The contents as they are now; Word puts the page numbers in as it opens.
fn contents(doc: &Doc, own: bool) -> String {
    let heads: Vec<(u8, String)> = doc.blocks.iter().skip(own as usize).filter_map(|b| match b { Block::Heading(n, t) if *n <= 3 => Some((*n, crate::md::plain(t))), _ => None }).collect();
    let least = heads.iter().map(|h| h.0).min().unwrap_or(1);
    let mut s = String::from("<w:p><w:pPr><w:pStyle w:val=\"TOCHeading\"/></w:pPr><w:r><w:t>Contents</w:t></w:r></w:p>");
    let n = heads.len();
    for (i, (l, t)) in heads.iter().enumerate() {
        s += &format!("<w:p><w:pPr><w:pStyle w:val=\"TOC{}\"/></w:pPr>{}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>{}</w:p>", l - least + 1,
            if i == 0 { "<w:r><w:fldChar w:fldCharType=\"begin\" w:dirty=\"true\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> TOC \\o \"1-3\" \\h \\z \\u </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>" } else { "" },
            esc(t), if i + 1 == n { "<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>" } else { "" });
    }
    s + "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"
}

impl Out<'_> {
    fn runs(&mut self, spans: &[Span], extra: &str) -> String {
        let mut s = String::new();
        for x in spans {
            let mut p = extra.to_string();
            if x.code {
                p += "<w:rStyle w:val=\"CodeText\"/>";
            }
            if x.link.is_some() {
                p += "<w:rStyle w:val=\"Hyperlink\"/>";
            }
            for (on, t) in [(x.bold, "<w:b/>"), (x.italic, "<w:i/>"), (x.strike, "<w:strike/>"), (x.under, "<w:u w:val=\"single\"/>")] {
                if on {
                    p += t;
                }
            }
            let lines: Vec<String> = x.text.split('\n').map(|l| format!("<w:t xml:space=\"preserve\">{}</w:t>", esc(l))).collect();
            let r = format!("<w:r>{}{}</w:r>", if p.is_empty() { String::new() } else { format!("<w:rPr>{p}</w:rPr>") }, lines.join("<w:br/>"));
            match x.link.as_deref().filter(|l| l.contains(':')) {
                Some(u) => {
                    self.n_link += 1;
                    self.links += &format!("<Relationship Id=\"rId{}\" Type=\"{REL}/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", self.n_link, esc(u));
                    s += &format!("<w:hyperlink r:id=\"rId{}\">{r}</w:hyperlink>", self.n_link);
                }
                None => s += &r,
            }
        }
        s
    }

    fn para(&mut self, ppr: &str, spans: &[Span], extra: &str) -> String {
        format!("<w:p>{}{}</w:p>", if ppr.is_empty() { String::new() } else { format!("<w:pPr>{ppr}</w:pPr>") }, self.runs(spans, extra))
    }

    fn blocks(&mut self, blocks: &[Block], up: bool, style: &str) -> String {
        let mut s = String::new();
        for (i, b) in blocks.iter().enumerate() {
            s += &match b {
                Block::Heading(n, t) => {
                    self.n_mark += 1;
                    let n = if up { (*n).max(2) - 1 } else { *n };
                    let k = self.n_mark;
                    format!("<w:p><w:pPr><w:pStyle w:val=\"Heading{n}\"/></w:pPr><w:bookmarkStart w:id=\"{k}\" w:name=\"_Toc{k:06}\"/>{}<w:bookmarkEnd w:id=\"{k}\"/></w:p>", self.runs(t, ""))
                }
                Block::Para(t, a) => {
                    let j = match a { Align::Center => "<w:jc w:val=\"center\"/>", Align::Right => "<w:jc w:val=\"right\"/>", _ => "" };
                    self.para(&format!("{style}{j}"), t, "")
                }
                Block::List(items) => self.list(items),
                Block::Table(t) => self.table(t) + &gap(blocks.get(i + 1)),
                Block::Figures(f) => self.figures(f) + &gap(blocks.get(i + 1)),
                Block::Chart(c) => {
                    self.charts += 1;
                    let n = self.charts;
                    self.files.push(Entry { name: format!("word/charts/chart{n}.xml"), data: c.office(None, &self.m.font).into_bytes() });
                    self.types += &format!("<Override PartName=\"/word/charts/chart{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/>");
                    self.n_link += 1;
                    self.links += &format!("<Relationship Id=\"rId{}\" Type=\"{REL}/chart\" Target=\"charts/chart{n}.xml\"/>", self.n_link);
                    let w = self.width.min(9400) * 635;
                    let h = if c.kind == crate::chart::Kind::Bar { (900_000 + 300_000 * c.cats.len() as i64 * c.series.len().max(1) as i64).clamp(1_800_000, 6_500_000) } else { w * 9 / 18 };
                    format!("<w:p><w:pPr><w:keepLines/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{w}\" cy=\"{h}\"/><wp:docPr id=\"{0}\" name=\"Chart {n}\" descr=\"{1}\"/>\
                        <wp:cNvGraphicFramePr/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" r:id=\"rId{2}\"/>\
                        </a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>", 1000 + n, esc(&c.title), self.n_link)
                }
                Block::Code(t) => {
                    let lines: Vec<&str> = t.split('\n').collect();
                    lines.iter().enumerate().map(|(i, l)| format!("<w:p><w:pPr><w:pStyle w:val=\"Code\"/>{}<w:spacing w:before=\"{}\" w:after=\"{}\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        if i + 1 < lines.len() && lines.len() < 30 { "<w:keepNext/>" } else { "" }, if i == 0 { 80 } else { 0 }, if i + 1 == lines.len() { 160 } else { 0 }, esc(l))).collect()
                }
                Block::Quote(b) => self.blocks(b, up, "<w:pStyle w:val=\"Quote\"/>"),
                Block::Image { path, alt } => self.picture(path, alt),
                Block::Rule => "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"BFBFBF\"/></w:pBdr></w:pPr></w:p>".into(),
                Block::PageBreak => "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".into(),
            };
        }
        s
    }

    fn list(&mut self, items: &[Item]) -> String {
        let mut own: Vec<Option<usize>> = vec![None; 9];
        let mut s = String::new();
        for (i, it) in items.iter().enumerate() {
            let l = it.level.min(8);
            own[l + 1..].iter_mut().for_each(|o| *o = None);
            let last = i + 1 == items.len();
            let end = if last { "<w:spacing w:after=\"160\"/>" } else { "" };
            let num = match it.number {
                Some(n) if it.task.is_none() => {
                    if own[l].is_none() {
                        self.lists.push(n);
                        own[l] = Some(self.lists.len() + 1);
                    }
                    own[l].unwrap_or(1)
                }
                _ => {
                    own[l] = None;
                    1
                }
            };
            if let Some(done) = it.task {
                let mut t = vec![Span { text: if done { "☒ " } else { "☐ " }.into(), ..Span::default() }];
                t.extend(it.text.iter().cloned());
                s += &self.para(&format!("<w:pStyle w:val=\"ListParagraph\"/>{end}<w:ind w:left=\"{}\" w:hanging=\"340\"/>", 340 + l * 400), &t, "");
            } else {
                s += &self.para(&format!("<w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"{l}\"/><w:numId w:val=\"{num}\"/></w:numPr>{end}"), &it.text, "");
            }
        }
        s
    }

    /// The numbers that matter, large, side by side.
    fn figures(&mut self, f: &[(String, String)]) -> String {
        let across = if f.len() > 4 { f.len().div_ceil(2) } else { f.len() };
        let w = self.width / across as i64;
        let accent = self.m.accent.clone();
        let mut s = format!("<w:tbl><w:tblPr><w:tblW w:w=\"{}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/><w:tblCellMar><w:top w:w=\"120\" w:type=\"dxa\"/><w:left w:w=\"160\" w:type=\"dxa\"/><w:bottom w:w=\"120\" w:type=\"dxa\"/><w:right w:w=\"160\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid>{}</w:tblGrid>",
            w * across as i64, format!("<w:gridCol w:w=\"{w}\"/>").repeat(across));
        for row in f.chunks(across) {
            s += "<w:tr><w:trPr><w:cantSplit/></w:trPr>";
            for c in 0..across {
                let (n, what) = row.get(c).map_or(("", ""), |x| (x.0.as_str(), x.1.as_str()));
                let size = if n.chars().count() > 9 { 36 } else { 48 };
                let one = |t: &str| [Span { text: t.into(), ..Span::default() }];
                s += &format!("<w:tc><w:tcPr><w:tcW w:w=\"{w}\" w:type=\"dxa\"/><w:tcBorders><w:left w:val=\"single\" w:sz=\"24\" w:space=\"0\" w:color=\"{}\"/></w:tcBorders></w:tcPr>{}{}</w:tc>", if n.is_empty() { "FFFFFF" } else { &accent },
                    self.para("<w:pStyle w:val=\"TableText\"/><w:keepNext/>", &one(n), &format!("<w:b/><w:color w:val=\"{accent}\"/><w:sz w:val=\"{size}\"/>")),
                    self.para("<w:pStyle w:val=\"TableText\"/>", &one(what), "<w:color w:val=\"5B6470\"/>"));
            }
            s += "</w:tr>";
        }
        s + "</w:tbl>"
    }

    fn table(&mut self, t: &Table) -> String {
        let n = t.align.len().max(1);
        let ws = widths(t, self.width as f64);
        let head = t.rows.first().is_some_and(|r| r.iter().any(|c| !c.is_empty()));
        let accent = &self.m.accent.clone();
        let mut s = format!("<w:tbl><w:tblPr><w:tblStyle w:val=\"ChuckTable\"/><w:tblW w:w=\"{}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/><w:tblLook w:val=\"0420\" w:firstRow=\"{}\" w:noHBand=\"0\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>{}</w:tblGrid>",
            ws.iter().sum::<i64>(), head as u8, ws.iter().map(|w| format!("<w:gridCol w:w=\"{w}\"/>")).collect::<String>());
        for (r, row) in t.rows.iter().enumerate().skip(!head as usize) {
            let first = r == 0;
            let total = !first && r + 1 == t.rows.len() && row.first().is_some_and(|c| crate::xlsx::total_word(&crate::md::plain(c)));
            s += &format!("<w:tr><w:trPr><w:cantSplit/>{}</w:trPr>", if first { "<w:tblHeader/>" } else { "" });
            for c in 0..n {
                let empty = vec![];
                let cell = row.get(c).unwrap_or(&empty);
                let right = matches!(t.align[c], Align::Right) || t.align[c] == Align::None && number_column(t, c);
                let j = if right { "<w:jc w:val=\"right\"/>" } else if t.align[c] == Align::Center { "<w:jc w:val=\"center\"/>" } else { "" };
                let keep = if first || r + 2 == t.rows.len() && t.rows.len() > 2 { "<w:keepNext/>" } else { "" };
                let look = if first { format!("<w:b/><w:color w:val=\"{}\"/>", crate::ink_on(accent)) } else if total { "<w:b/>".into() } else { String::new() };
                let edge = if total { format!("<w:tcBorders><w:top w:val=\"single\" w:sz=\"8\" w:space=\"0\" w:color=\"{accent}\"/></w:tcBorders>") } else { String::new() };
                s += &format!("<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/>{edge}<w:vAlign w:val=\"center\"/></w:tcPr>{}</w:tc>", ws[c],
                    self.para(&format!("<w:pStyle w:val=\"TableText\"/>{keep}{j}"), cell, &look));
            }
            s += "</w:tr>";
        }
        s + "</w:tbl>"
    }

    fn picture(&mut self, path: &str, alt: &str) -> String {
        let Some((kind, w, h, data)) = load(path, self.dir) else {
            self.missing.push(path.to_string());
            return self.para("", &[Span { text: format!("[picture: {}]", if alt.is_empty() { path } else { alt }), italic: true, ..Span::default() }], "");
        };
        self.pics += 1;
        self.n_link += 1;
        let (n, id) = (self.pics, self.n_link);
        self.files.push(Entry { name: format!("word/media/image{n}.{kind}"), data });
        self.links += &format!("<Relationship Id=\"rId{id}\" Type=\"{REL}/image\" Target=\"media/image{n}.{kind}\"/>");
        // at 96 dots an inch, and never past the edges or half as tall again as the page is wide
        let (mw, mh) = (self.width as f64 * 635.0, self.height as f64 * 635.0 * 0.62);
        let (w, h) = (w.max(1) as f64 * 9525.0, h.max(1) as f64 * 9525.0);
        let k = (mw / w).min(mh / h).min(1.0);
        let (w, h) = ((w * k) as i64, (h * k) as i64);
        let mut s = format!("<w:p><w:pPr>{1}<w:jc w:val=\"center\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{w}\" cy=\"{h}\"/><wp:docPr id=\"{n}\" name=\"Picture {n}\" descr=\"{0}\"/>\
            <wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr>\
            <pic:cNvPr id=\"{n}\" name=\"image{n}\" descr=\"{0}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rId{id}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/>\
            <a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>", esc(alt),
            if alt.is_empty() { "" } else { "<w:keepNext/>" });
        if !alt.is_empty() {
            s += &self.para("<w:pStyle w:val=\"Caption\"/>", &crate::md::inline(alt), "");
        }
        s
    }
}

/// Room under a table: two in a row would run together.
fn gap(next: Option<&Block>) -> String {
    match next {
        Some(Block::Heading(..)) => String::new(),
        _ => "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"200\" w:lineRule=\"exact\"/></w:pPr></w:p>".into(),
    }
}

/// A picture from a path (`~`, a `file://` address, or beside the document),
/// as bytes a document can hold.
pub(crate) fn load(path: &str, dir: &Path) -> Option<(&'static str, u32, u32, Vec<u8>)> {
    let p = path.strip_prefix("file://").unwrap_or(path).replace("%20", " ");
    let p = match p.strip_prefix("~/") { Some(r) => Path::new(&std::env::var("HOME").ok()?).join(r), None => dir.join(&p) };
    let b = std::fs::read(&p).ok()?;
    if let Some((k, w, h)) = parts::picture(&b) {
        return Some((k, w, h, b));
    }
    // webp, svg, heic, bmp …: a PNG of it, by whichever tool is here
    let tmp = std::env::temp_dir().join(format!("chuck-pic-{}-{}.png", std::process::id(), b.len()));
    let (i, o) = (p.to_str()?, tmp.to_str()?);
    let svg = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    let tries: [(&str, Vec<&str>); 4] = [("rsvg-convert", vec!["-w", "1600", "-o", o, i]), ("ffmpeg", vec!["-v", "error", "-y", "-i", i, "-frames:v", "1", o]), ("magick", vec![i, o]), ("convert", vec![i, o])];
    for (cmd, args) in tries.iter().filter(|(c, _)| svg || *c != "rsvg-convert") {
        if std::process::Command::new(cmd).args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) {
            if let Some((k, w, h, b)) = std::fs::read(&tmp).ok().and_then(|b| parts::picture(&b).map(|(k, w, h)| (k, w, h, b))) {
                let _ = std::fs::remove_file(&tmp);
                return Some((k, w, h, b));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    None
}

/// All of a column's cells are numbers: they are read down the right.
pub(crate) fn number_column(t: &Table, c: usize) -> bool {
    let mut any = false;
    t.rows.iter().skip(1).filter_map(|r| r.get(c)).map(|x| crate::md::plain(x)).filter(|x| !matches!(x.trim(), "" | "-" | "–" | "—" | "n/a")).all(|x| {
        any = true;
        crate::num::parse(&x, false).or_else(|| crate::num::parse(&x, true)).is_some()
    }) && any
}

/// How wide each column is: by what is in it, none squeezed to nothing.
pub(crate) fn widths(t: &Table, all: f64) -> Vec<i64> {
    let n = t.align.len().max(1);
    let mut want = vec![0.0f64; n];
    let mut least = vec![0.0f64; n];
    for r in &t.rows {
        for (c, x) in r.iter().enumerate().take(n) {
            let s = crate::md::plain(x);
            want[c] = want[c].max(s.chars().count() as f64);
            least[c] = least[c].max(s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(0) as f64);
        }
    }
    // a long text is taken for less than it is: it can run over lines
    let w: Vec<f64> = want.iter().zip(&least).map(|(w, l)| (w.min(24.0) + (w - 24.0).max(0.0).sqrt() * 3.0).max(l.min(28.0)) + 3.0).collect();
    let sum: f64 = w.iter().sum();
    // few narrow columns don't need the whole width
    let unit = all / sum;
    let fair = unit.min(170.0).max(if n > 1 { 0.0 } else { unit });
    let full = if sum * fair < all * 0.55 { all * 0.55 / sum } else { fair };
    w.iter().map(|x| (x * full) as i64).collect()
}

fn numbering(lists: &[u32], accent: &str) -> String {
    let lvl = |i: usize, fmt: &str, text: &str, start: u32, look: &str| format!("<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"{start}\"/><w:numFmt w:val=\"{fmt}\"/><w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"left\"/>\
        <w:pPr><w:ind w:left=\"{}\" w:hanging=\"340\"/></w:pPr><w:rPr>{look}</w:rPr></w:lvl>", 340 + i * 400);
    let dot: String = (0..9).map(|i| lvl(i, "bullet", ["•", "–", "▪"][i % 3], 1, &format!("<w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:hint=\"default\"/><w:color w:val=\"{accent}\"/>"))).collect();
    let mut abs = format!("<w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{dot}</w:abstractNum>");
    let mut nums = String::from("<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>");
    for (k, start) in lists.iter().enumerate() {
        let l: String = (0..9).map(|i| lvl(i, ["decimal", "lowerLetter", "lowerRoman"][i % 3], &format!("%{}.", i + 1), *start, "")).collect();
        abs += &format!("<w:abstractNum w:abstractNumId=\"{}\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{l}</w:abstractNum>", k + 1);
        nums += &format!("<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{}\"/></w:num>", k + 2, k + 1);
    }
    format!("{XML}<w:numbering {W}>{abs}{nums}</w:numbering>")
}

fn styles(m: &Meta) -> String {
    let (font, a) = (esc(&m.font), &m.accent);
    let sz = (m.size * 2.0).round() as i64;
    let p = |id: &str, name: &str, based: &str, ppr: &str, rpr: &str, next: &str| format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{}{}<w:qFormat/><w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>",
        if based.is_empty() { String::new() } else { format!("<w:basedOn w:val=\"{based}\"/>") }, if next.is_empty() { String::new() } else { format!("<w:next w:val=\"{next}\"/>") });
    let h = |n: i64, size: i64, before: i64, after: i64, look: &str| p(&format!("Heading{n}"), &format!("heading {n}"), "Normal",
        &format!("<w:keepNext/><w:keepLines/><w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"240\" w:lineRule=\"auto\"/><w:outlineLvl w:val=\"{}\"/>", n - 1), &format!("<w:b/>{look}<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"), "Normal");
    let ink = format!("<w:color w:val=\"{a}\"/>");
    let dark = "<w:color w:val=\"262626\"/>";
    let mut s = format!("{XML}<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\" w:eastAsia=\"{font}\"/><w:sz w:val=\"{sz}\"/><w:szCs w:val=\"{sz}\"/><w:lang w:val=\"en-US\"/></w:rPr></w:rPrDefault>\
        <w:pPrDefault><w:pPr><w:spacing w:after=\"140\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>");
    s += &p("Title", "Title", "Normal", "<w:keepNext/><w:spacing w:before=\"0\" w:after=\"80\" w:line=\"240\" w:lineRule=\"auto\"/>", &format!("<w:b/>{ink}<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", sz * 5 / 2), "Normal");
    s += &p("Subtitle", "Subtitle", "Normal", "<w:spacing w:before=\"0\" w:after=\"120\"/>", &format!("<w:color w:val=\"595959\"/><w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", sz * 14 / 11), "Normal");
    s += &p("Byline", "Byline", "Normal", &format!("<w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"6\" w:color=\"{a}\"/></w:pBdr><w:spacing w:before=\"0\" w:after=\"240\"/>"), "<w:color w:val=\"595959\"/>", "Normal");
    s += &(h(1, sz * 17 / 11, 360, 120, &ink) + &h(2, sz * 14 / 11, 280, 90, &ink) + &h(3, sz * 12 / 11, 220, 70, dark) + &h(4, sz, 180, 60, dark) + &h(5, sz, 160, 60, "<w:i/><w:color w:val=\"404040\"/>") + &h(6, sz, 160, 60, "<w:i/><w:color w:val=\"595959\"/>"));
    s += &p("ListParagraph", "List Paragraph", "Normal", "<w:spacing w:after=\"50\"/>", "", "");
    s += &p("Quote", "Quote", "Normal", &format!("<w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"10\" w:color=\"{a}\"/></w:pBdr><w:ind w:left=\"340\" w:right=\"340\"/>"), "<w:color w:val=\"404040\"/>", "Normal");
    s += &p("Code", "Code", "Normal", "<w:pBdr><w:top w:val=\"single\" w:sz=\"4\" w:space=\"4\" w:color=\"F3F3F3\"/><w:left w:val=\"single\" w:sz=\"4\" w:space=\"6\" w:color=\"F3F3F3\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"4\" w:color=\"F3F3F3\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"6\" w:color=\"F3F3F3\"/></w:pBdr>\
        <w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F3F3F3\"/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"252\" w:lineRule=\"auto\"/><w:ind w:left=\"140\" w:right=\"140\"/>",
        &format!("<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Consolas\"/><w:noProof/><w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", sz * 9 / 11), "");
    s += &p("Caption", "caption", "Normal", "<w:spacing w:before=\"60\" w:after=\"200\"/><w:jc w:val=\"center\"/>", &format!("<w:i/><w:color w:val=\"595959\"/><w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", sz * 9 / 11), "Normal");
    s += &p("TableText", "Table Text", "Normal", "<w:spacing w:before=\"50\" w:after=\"50\" w:line=\"240\" w:lineRule=\"auto\"/>", &format!("<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", sz * 10 / 11), "");
    s += &p("Header", "header", "Normal", "<w:spacing w:after=\"0\"/><w:jc w:val=\"right\"/>", "<w:color w:val=\"7F7F7F\"/><w:sz w:val=\"18\"/>", "");
    s += &p("Footer", "footer", "Normal", "<w:spacing w:after=\"0\"/>", "<w:color w:val=\"7F7F7F\"/><w:sz w:val=\"18\"/>", "");
    s += &p("TOCHeading", "TOC Heading", "Normal", "<w:keepNext/><w:spacing w:before=\"240\" w:after=\"120\"/>", &format!("<w:b/>{ink}<w:sz w:val=\"{}\"/>", sz * 14 / 11), "");
    for n in 1..=3 {
        s += &p(&format!("TOC{n}"), &format!("toc {n}"), "Normal", &format!("<w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"9400\"/></w:tabs><w:spacing w:after=\"60\"/><w:ind w:left=\"{}\"/>", (n - 1) * 280), "", "");
    }
    s += "<w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:rPr><w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/></w:rPr></w:style>";
    s += &format!("<w:style w:type=\"character\" w:styleId=\"CodeText\"><w:name w:val=\"Code Text\"/><w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Consolas\"/><w:noProof/><w:sz w:val=\"{}\"/><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F3F3F3\"/></w:rPr></w:style>", sz * 10 / 11);
    s += &format!("<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>\
        <w:style w:type=\"table\" w:styleId=\"ChuckTable\"><w:name w:val=\"Chuck Table\"/><w:basedOn w:val=\"TableNormal\"/><w:tblPr><w:tblStyleRowBandSize w:val=\"1\"/><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"{a}\"/>\
        <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFBFBF\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"D9D9D9\"/></w:tblBorders></w:tblPr>\
        <w:tblStylePr w:type=\"firstRow\"><w:tcPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{a}\"/></w:tcPr></w:tblStylePr>\
        <w:tblStylePr w:type=\"band2Horz\"><w:tcPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F6F8FA\"/></w:tcPr></w:tblStylePr></w:style></w:styles>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_document_is_well_formed_and_whole() {
        let src = "---\ntitle: T & Co\nauthor: Ana\nheader: Secret\ntoc: yes\n---\n# T & Co\n\n## One\nHi **you** <there> [site](https://a.b/?x=1&y=2)\n\n1. a\n2. b\n   - c\n\n- [ ] do\n\n| A | N |\n|---|---|\n| x | 1 |\n| Total | 1 |\n\n```\nif a < b:\n```\n> q\n\n![gone](nope.png)\n\nchart: pie | S\n| k | v |\n|---|---|\n| a | 1 |\n";
        let (b, missing) = make(&crate::md::parse(src), Path::new("/nowhere"));
        assert_eq!(missing, ["nope.png"]);
        let e = crate::zip::unpack(&b).unwrap();
        for x in &e {
            let s = String::from_utf8(x.data.clone()).unwrap();
            let (mut open, mut n) = (Vec::new(), 0);
            for b in crate::xml::bits(&s) {
                n += 1;
                match b {
                    crate::xml::Bit::Open { name, empty: false, .. } => open.push(name.to_string()),
                    crate::xml::Bit::Close(name) => assert_eq!(open.pop().as_deref(), Some(name), "{}", x.name),
                    _ => {}
                }
            }
            assert!(open.is_empty() && n > 1, "{}", x.name);
        }
        let d = String::from_utf8(e.iter().find(|x| x.name == "word/document.xml").unwrap().data.clone()).unwrap();
        for want in ["T &amp; Co", "w:val=\"Heading1\"", "&lt;there&gt;", "w:numId w:val=\"2\"", "☐ ", "if a &lt; b:", "TOC \\o", "<c:chart"] {
            assert!(d.contains(want), "{want}");
        }
    }
}
