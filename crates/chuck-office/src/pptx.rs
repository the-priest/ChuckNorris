//! Slides from Markdown: each `#`/`##` heading (or `---`) begins one.

use crate::md::{Align, Block, Doc, Span, Table};
use crate::parts::{self, REL, XML};
use crate::xml::esc;
use crate::zip::Entry;
use std::path::Path;

const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
    xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
/// 16:9, in the smallest unit (914400 to the inch).
const W: i64 = 12_192_000;
const H: i64 = 6_858_000;
const EDGE: i64 = 640_000;
const PT: i64 = 12_700;

#[derive(Default, Debug)]
struct Slide {
    title: Vec<Span>,
    big: bool,
    body: Vec<Block>,
    notes: String,
}

fn slides(doc: &Doc) -> Vec<Slide> {
    let mut out: Vec<Slide> = Vec::new();
    let m = &doc.meta;
    let first_is_title = matches!(doc.blocks.first(), Some(Block::Heading(1, _)));
    if !m.title.is_empty() && !first_is_title {
        out.push(Slide { title: crate::md::inline(&m.title), big: true, ..Slide::default() });
    }
    let mut fresh = true;
    for b in &doc.blocks {
        match b {
            Block::Heading(n, t) if *n <= 2 => {
                out.push(Slide { title: t.clone(), big: *n == 1, ..Slide::default() });
                fresh = false;
            }
            Block::Rule | Block::PageBreak => fresh = true,
            b => {
                if fresh || out.is_empty() {
                    // a slide begun by `---`: its first heading is its title
                    if let Block::Heading(_, t) = b {
                        out.push(Slide { title: t.clone(), ..Slide::default() });
                        fresh = false;
                        continue;
                    }
                    out.push(Slide::default());
                    fresh = false;
                }
                let s = out.last_mut().unwrap();
                match b {
                    Block::Para(t, _) if note(t).is_some() => s.notes = [s.notes.as_str(), &note(t).unwrap_or_default()].iter().filter(|x| !x.is_empty()).map(|x| x.to_string()).collect::<Vec<_>>().join("\n"),
                    b => s.body.push(b.clone()),
                }
            }
        }
    }
    // a `#` in a deck without `##`, or with more than a line under it, is a slide like any other
    let twos = doc.blocks.iter().any(|b| matches!(b, Block::Heading(2, _)));
    for (i, s) in out.iter_mut().enumerate() {
        let plain = s.body.iter().all(|b| matches!(b, Block::Para(..))) && s.body.len() <= 2;
        s.big = s.big && plain && (twos || i == 0);
    }
    if let Some(s) = out.first_mut().filter(|s| s.big && s.body.is_empty()) {
        for t in [m.subtitle.clone(), [m.author.as_str(), m.date.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("  ·  ")] {
            if !t.is_empty() {
                s.body.push(Block::Para(crate::md::inline(&t), Align::None));
            }
        }
    }
    out
}

/// `Notes: what to say`
fn note(t: &[Span]) -> Option<String> {
    let s = crate::md::plain(t);
    let r = ["Notes:", "Note:", "notes:", "Speaker notes:"].iter().find_map(|p| s.strip_prefix(p))?;
    Some(r.trim().to_string())
}

struct Look {
    bg: &'static str,
    ink: &'static str,
    soft: &'static str,
    line: &'static str,
    band: &'static str,
    accent: String,
    font: String,
}

struct Out<'a> {
    dir: &'a Path,
    look: Look,
    files: Vec<Entry>,
    types: String,
    links: String,
    n_link: usize,
    id: usize,
    pics: usize,
    charts: usize,
    missing: Vec<String>,
    /// Words that didn't fit even small: which slide.
    full: Vec<usize>,
}

pub fn make(doc: &Doc, dir: &Path) -> Result<(Vec<u8>, usize, Vec<String>), String> {
    let slides = slides(doc);
    if slides.is_empty() {
        return Err("there are no slides in it: begin each with a `## Title` line".into());
    }
    let m = &doc.meta;
    let mut accent = m.accent.clone();
    if m.dark && crate::ink_on(&accent) == "FFFFFF" {
        // a dark accent isn't seen on a dark slide
        accent = lighter(&accent, 0.45);
    }
    let look = if m.dark { Look { bg: "15181D", ink: "F2F2F2", soft: "A9B0BA", line: "3A414C", band: "1F242C", accent, font: m.font.clone() } }
        else { Look { bg: "FFFFFF", ink: "1F2328", soft: "5B6470", line: "D5D9DF", band: "F5F7FA", accent, font: m.font.clone() } };
    let mut o = Out { dir, look, files: vec![], types: String::new(), links: String::new(), n_link: 0, id: 1, pics: 0, charts: 0, missing: vec![], full: vec![] };
    let n = slides.len();
    let mut list = String::new();
    let mut links = String::new();
    let any_notes = slides.iter().any(|s| !s.notes.is_empty());
    for (i, s) in slides.iter().enumerate() {
        let k = i + 1;
        (o.links, o.n_link, o.id) = (format!("<Relationship Id=\"rId1\" Type=\"{REL}/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>"), 1, 1);
        let shapes = if s.big { o.title_slide(s) } else { o.slide(s, k, n, &m.footer) };
        let bg = if s.big { o.look.accent.clone() } else { o.look.bg.to_string() };
        o.files.push(Entry { name: format!("ppt/slides/slide{k}.xml"), data: format!("{XML}<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"{bg}\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{TREE}{shapes}</p:spTree></p:cSld>\
            <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>").into_bytes() });
        if !s.notes.is_empty() {
            o.links += &format!("<Relationship Id=\"rId99\" Type=\"{REL}/notesSlide\" Target=\"../notesSlides/notesSlide{k}.xml\"/>");
            o.files.push(Entry { name: format!("ppt/notesSlides/notesSlide{k}.xml"), data: format!("{XML}<p:notes {NS}><p:cSld><p:spTree>{TREE}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Notes\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr>\
                <p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{}</p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>",
                s.notes.lines().map(|l| format!("<a:p><a:r><a:rPr lang=\"en-US\"/><a:t>{}</a:t></a:r></a:p>", esc(l))).collect::<String>()).into_bytes() });
            o.files.push(Entry { name: format!("ppt/notesSlides/_rels/notesSlide{k}.xml.rels"), data: parts::rels(&format!("<Relationship Id=\"rId1\" Type=\"{REL}/notesMaster\" Target=\"../notesMasters/notesMaster1.xml\"/>\
                <Relationship Id=\"rId2\" Type=\"{REL}/slide\" Target=\"../slides/slide{k}.xml\"/>")).into_bytes() });
            o.types += &format!("<Override PartName=\"/ppt/notesSlides/notesSlide{k}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml\"/>");
        }
        o.files.push(Entry { name: format!("ppt/slides/_rels/slide{k}.xml.rels"), data: parts::rels(&o.links).into_bytes() });
        o.types += &format!("<Override PartName=\"/ppt/slides/slide{k}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>");
        list += &format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + k, 10 + k);
        links += &format!("<Relationship Id=\"rId{}\" Type=\"{REL}/slide\" Target=\"slides/slide{k}.xml\"/>", 10 + k);
    }
    const P: &str = "application/vnd.openxmlformats-officedocument.presentationml";
    let mut types = format!("{}<Override PartName=\"/ppt/presentation.xml\" ContentType=\"{P}.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"{P}.slideMaster+xml\"/>\
        <Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"{P}.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>", o.types);
    if any_notes {
        types += &format!("<Override PartName=\"/ppt/notesMasters/notesMaster1.xml\" ContentType=\"{P}.notesMaster+xml\"/><Override PartName=\"/ppt/theme/theme2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>");
    }
    let mut all = parts::frame(&types, "ppt/presentation.xml", m);
    let mut e = |name: &str, data: String| all.push(Entry { name: name.into(), data: data.into_bytes() });
    e("ppt/presentation.xml", format!("{XML}<p:presentation {NS} saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>{}<p:sldIdLst>{list}</p:sldIdLst><p:sldSz cx=\"{W}\" cy=\"{H}\"/>\
        <p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>", if any_notes { "<p:notesMasterIdLst><p:notesMasterId r:id=\"rId3\"/></p:notesMasterIdLst>" } else { "" }));
    e("ppt/_rels/presentation.xml.rels", parts::rels(&format!("<Relationship Id=\"rId1\" Type=\"{REL}/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/theme\" Target=\"theme/theme1.xml\"/>{}{links}",
        if any_notes { format!("<Relationship Id=\"rId3\" Type=\"{REL}/notesMaster\" Target=\"notesMasters/notesMaster1.xml\"/>") } else { String::new() })));
    let theme = theme(&o.look);
    let map = "bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"";
    let ph = |id: u32, kind: &str, y: i64, h: i64| format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{kind}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"{kind}\"{}/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{EDGE}\" y=\"{y}\"/>\
        <a:ext cx=\"{}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp>", if kind == "body" { " idx=\"1\"" } else { "" }, W - 2 * EDGE);
    let bg = format!("<p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>", o.look.bg);
    e("ppt/slideMasters/slideMaster1.xml", format!("{XML}<p:sldMaster {NS}><p:cSld>{bg}<p:spTree>{TREE}{}{}</p:spTree></p:cSld><p:clrMap {map}/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst>\
        <p:txStyles><p:titleStyle><a:lvl1pPr algn=\"l\"><a:defRPr sz=\"2800\" b=\"1\"/></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz=\"2000\"/></a:lvl1pPr></p:bodyStyle><p:otherStyle/></p:txStyles></p:sldMaster>",
        ph(2, "title", 380_000, 900_000), ph(3, "body", 1_500_000, 4_600_000)));
    e("ppt/slideMasters/_rels/slideMaster1.xml.rels", parts::rels(&format!("<Relationship Id=\"rId1\" Type=\"{REL}/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/theme\" Target=\"../theme/theme1.xml\"/>")));
    e("ppt/slideLayouts/slideLayout1.xml", format!("{XML}<p:sldLayout {NS} type=\"obj\" preserve=\"1\"><p:cSld name=\"Title and Content\"><p:spTree>{TREE}{}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>",
        ph(2, "title", 380_000, 900_000), ph(3, "body", 1_500_000, 4_600_000)));
    e("ppt/slideLayouts/_rels/slideLayout1.xml.rels", parts::rels(&format!("<Relationship Id=\"rId1\" Type=\"{REL}/slideMaster\" Target=\"../slideMasters/slideMaster1.xml\"/>")));
    e("ppt/theme/theme1.xml", theme.clone());
    if any_notes {
        e("ppt/theme/theme2.xml", theme);
        e("ppt/notesMasters/notesMaster1.xml", format!("{XML}<p:notesMaster {NS}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{TREE}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Notes\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr>\
            <p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"685800\" y=\"4400550\"/><a:ext cx=\"5486400\" cy=\"3600450\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>\
            <p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMap {map}/></p:notesMaster>"));
        e("ppt/notesMasters/_rels/notesMaster1.xml.rels", parts::rels(&format!("<Relationship Id=\"rId1\" Type=\"{REL}/theme\" Target=\"../theme/theme2.xml\"/>")));
    }
    all.append(&mut o.files);
    let mut said = o.missing.iter().map(|p| format!("couldn't open the picture {p}")).collect::<Vec<_>>();
    if !o.full.is_empty() {
        said.push(format!("too much on slide {}: its text is very small, split it", o.full.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")));
    }
    Ok((crate::zip::pack(&all), n, said))
}

const TREE: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";

fn lighter(rgb: &str, by: f64) -> String {
    (0..3).map(|i| {
        let v = u8::from_str_radix(rgb.get(i * 2..i * 2 + 2).unwrap_or("80"), 16).unwrap_or(128) as f64;
        format!("{:02X}", (v + (255.0 - v) * by) as u8)
    }).collect()
}

fn theme(l: &Look) -> String {
    let c = |n: &str, v: &str| format!("<a:{n}><a:srgbClr val=\"{v}\"/></a:{n}>");
    let k = &crate::chart::COLORS;
    let font = format!("<a:latin typeface=\"{}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/>", esc(&l.font));
    let fill = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let line = "<a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>";
    let fx = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!("{XML}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Chuck\"><a:themeElements><a:clrScheme name=\"Chuck\">{}{}{}{}{}{}{}{}{}{}{}{}</a:clrScheme>\
        <a:fontScheme name=\"Chuck\"><a:majorFont>{font}</a:majorFont><a:minorFont>{font}</a:minorFont></a:fontScheme><a:fmtScheme name=\"Chuck\"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{line}{line}{line}</a:lnStyleLst>\
        <a:effectStyleLst>{fx}{fx}{fx}</a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>",
        c("dk1", l.ink), c("lt1", l.bg), c("dk2", l.soft), c("lt2", l.band), c("accent1", &l.accent), c("accent2", k[1]), c("accent3", k[2]), c("accent4", k[3]), c("accent5", k[4]), c("accent6", k[5]), c("hlink", "2F7DE1"), c("folHlink", "6A4CE2"))
}

/// Lines a text takes at a size, in a width.
fn lines(t: &str, pt: f64, width: i64) -> f64 {
    let per = (width as f64 / PT as f64) / (pt * 0.5);
    t.split('\n').map(|l| (l.chars().map(|c| if c > '\u{2e80}' { 2.0 } else { 1.0 }).sum::<f64>() / per).ceil().max(1.0)).sum()
}

/// A paragraph on a slide: how far in, its bullet, its words.
struct P {
    level: usize,
    mark: String,
    text: Vec<Span>,
    head: bool,
    code: bool,
    quote: bool,
}

fn size(p: &P, pt: f64) -> f64 {
    if p.code { pt * 0.75 } else if p.level > 1 { pt * 0.88 } else { pt }
}

/// How tall they are at a size, in a width.
fn need(ps: &[P], pt: f64, w: i64) -> f64 {
    ps.iter().map(|p| lines(&crate::md::plain(&p.text), size(p, pt) * if p.code { 1.15 } else { 1.0 }, w - 260_000 * p.level as i64) * size(p, pt) * 1.2 + if p.code { 0.0 } else { pt * 0.42 }).sum::<f64>() * PT as f64
}

fn paras(blocks: &[&Block]) -> Vec<P> {
    let mut ps: Vec<P> = Vec::new();
    fn add(b: &Block, quote: bool, ps: &mut Vec<P>) {
        let p = |text: Vec<Span>| P { level: 0, mark: String::new(), text, head: false, code: false, quote };
        match b {
            Block::Heading(_, t) => ps.push(P { head: true, ..p(t.clone()) }),
            Block::Para(t, _) => ps.push(p(t.clone())),
            Block::Code(t) => t.lines().for_each(|l| ps.push(P { code: true, ..p(vec![Span { text: l.into(), ..Span::default() }]) })),
            Block::Quote(b) => b.iter().for_each(|b| add(b, true, ps)),
            Block::List(items) => {
                let mut n = [0u32; 10];
                for it in items {
                    let l = it.level.min(4);
                    n[l + 1..].iter_mut().for_each(|x| *x = 0);
                    let mark = match (it.task, it.number) {
                        (Some(d), _) => if d { "☑" } else { "☐" }.to_string(),
                        (_, Some(k)) => {
                            n[l] = if n[l] == 0 { k } else { n[l] + 1 };
                            format!("{}.", n[l])
                        }
                        _ => if l == 0 { "•" } else { "–" }.to_string(),
                    };
                    ps.push(P { level: l + 1, mark, ..p(it.text.clone()) });
                }
            }
            _ => {}
        }
    }
    blocks.iter().for_each(|b| add(b, false, &mut ps));
    ps
}

impl Out<'_> {
    fn runs(&mut self, spans: &[Span], pt: f64, color: &str, bold: bool, code: bool) -> String {
        let mut s = String::new();
        for x in spans {
            let link = x.link.as_deref().filter(|l| l.contains(':')).map(|u| {
                self.n_link += 1;
                self.links += &format!("<Relationship Id=\"rId{}\" Type=\"{REL}/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", self.n_link, esc(u));
                format!("<a:hlinkClick r:id=\"rId{}\"/>", self.n_link)
            }).unwrap_or_default();
            let mono = if x.code || code { "<a:latin typeface=\"Consolas\"/><a:cs typeface=\"Consolas\"/>" } else { "<a:latin typeface=\"+mn-lt\"/>" };
            for (i, l) in x.text.split('\n').enumerate() {
                if i > 0 {
                    s += "<a:br/>";
                }
                if !l.is_empty() {
                    s += &format!("<a:r><a:rPr lang=\"en-US\" sz=\"{}\"{}{}{}{} dirty=\"0\"><a:solidFill><a:srgbClr val=\"{color}\"/></a:solidFill>{mono}{link}</a:rPr><a:t>{}</a:t></a:r>", (pt * 100.0) as i64,
                        if x.bold || bold { " b=\"1\"" } else { "" }, if x.italic { " i=\"1\"" } else { "" }, if x.strike { " strike=\"sngStrike\"" } else { "" }, if x.under { " u=\"sng\"" } else { "" }, esc(l));
                }
            }
        }
        s
    }

    fn shape(&mut self, name: &str, ph: &str, x: i64, y: i64, w: i64, h: i64, anchor: &str, fill: Option<&str>, paras: &str) -> String {
        self.id += 1;
        format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{name}\"/><p:cNvSpPr{}/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{}\
            </p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"{anchor}\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>", self.id, if ph.is_empty() { " txBox=\"1\"" } else { "" },
            fill.map_or("<a:noFill/>".to_string(), |c| format!("<a:solidFill><a:srgbClr val=\"{c}\"/></a:solidFill>")), if paras.is_empty() { "<a:p><a:endParaRPr lang=\"en-US\"/></a:p>" } else { paras })
    }

    fn title_slide(&mut self, s: &Slide) -> String {
        let ink = crate::ink_on(&self.look.accent);
        let t = crate::md::plain(&s.title);
        let w = W - 2 * EDGE - 900_000;
        let pt = [48.0, 40.0, 34.0].into_iter().find(|p| lines(&t, *p, w) <= 2.0).unwrap_or(28.0);
        let r = self.runs(&s.title, pt, ink, true, false);
        let mut o = self.shape("Title", "<p:ph type=\"title\"/>", EDGE + 200_000, 1_500_000, w, 2_000_000, "b", None, &format!("<a:p><a:pPr algn=\"l\"/>{r}</a:p>"));
        let bar = self.shape("Line", "", EDGE + 200_000, 3_680_000, 1_100_000, 38_100, "t", Some(ink), "");
        o += &bar;
        let mut p = String::new();
        for b in &s.body {
            if let Block::Para(t, _) = b {
                let r = self.runs(t, 20.0, ink, false, false);
                p += &format!("<a:p><a:pPr algn=\"l\"><a:spcAft><a:spcPts val=\"600\"/></a:spcAft><a:buNone/></a:pPr>{r}</a:p>");
            }
        }
        if !p.is_empty() {
            o += &self.shape("Subtitle", "<p:ph type=\"body\" idx=\"1\"/>", EDGE + 200_000, 3_950_000, w, 1_500_000, "t", None, &p);
        }
        o
    }

    fn slide(&mut self, s: &Slide, k: usize, n: usize, footer: &str) -> String {
        let (ink, soft, accent) = (self.look.ink, self.look.soft, self.look.accent.clone());
        let full = W - 2 * EDGE;
        let mut o = String::new();
        let mut top = 460_000;
        if !s.title.is_empty() {
            let t = crate::md::plain(&s.title);
            let pt = [30.0, 26.0].into_iter().find(|p| lines(&t, *p, full) <= 1.0).unwrap_or(24.0);
            let h = (lines(&t, pt, full) * pt * 1.2) as i64 * PT + 40_000;
            let color = if self.look.bg == "FFFFFF" { accent.clone() } else { ink.to_string() };
            let r = self.runs(&s.title, pt, &color, true, false);
            o += &self.shape("Title", "<p:ph type=\"title\"/>", EDGE, top, full, h, "t", None, &format!("<a:p><a:pPr algn=\"l\"/>{r}</a:p>"));
            top += h + 60_000;
            o += &self.shape("Line", "", EDGE, top, 700_000, 38_100, "t", Some(&accent), "");
            top += 290_000;
        }
        let bottom = H - 620_000;
        let gap = 420_000;
        // the few numbers that matter stand above everything else
        let mut rest: Vec<&Block> = Vec::new();
        let alone = s.body.iter().all(|b| matches!(b, Block::Figures(_)));
        for b in &s.body {
            match b {
                Block::Figures(f) => {
                    let rows = f.len().div_ceil(4) as i64;
                    let h = if alone { ((bottom - top) * 6 / 10 / rows).min(2_500_000) } else { 1_450_000 };
                    o += &self.figures(f, EDGE, top, full, h);
                    top += (h + 200_000) * rows + 130_000;
                }
                b => rest.push(b),
            }
        }
        let seen = |b: &Block| matches!(b, Block::Table(_) | Block::Chart(_) | Block::Image { .. });
        // words on one side, what is to be looked at on the other
        let (see, say): (Vec<&Block>, Vec<&Block>) = rest.iter().partition(|b| seen(b));
        let wide_table = see.iter().any(|b| matches!(b, Block::Table(t) if t.align.len() > 4));
        let words: usize = say.iter().map(|b| words(b)).sum();
        if !see.is_empty() && !say.is_empty() && !wide_table && words > 60 {
            let left = (full - gap) * 46 / 100;
            o += &self.words(&say, EDGE, top, left, bottom - top, k);
            o += &self.sights(&see, EDGE + left + gap, top, full - gap - left, bottom - top);
        } else if see.is_empty() {
            o += &self.words(&say, EDGE, top, full, bottom - top, k);
        } else {
            // one above the other, in the order they were written
            let first = rest.iter().position(|b| seen(b)).unwrap_or(0);
            let (before, after): (Vec<&Block>, Vec<&Block>) = (rest[..first].to_vec(), rest[first..].iter().copied().filter(|b| !seen(b)).collect());
            let (above, below) = (paras(&before), paras(&after));
            let space = bottom - top;
            let tables = see.iter().all(|b| matches!(b, Block::Table(_)));
            // (tables as tall as they are; a chart or a picture takes what is left)
            let tall = |pt: f64| see.iter().map(|b| if let Block::Table(t) = b { (t.rows.len().max(1) as f64 * pt * 2.1) as i64 * PT } else { 0 }).max().unwrap_or(0);
            let part = |ps: &[P], pt: f64| if ps.is_empty() { 0 } else { need(ps, pt, full) as i64 + 150_000 };
            let pt = [26.0, 24.0, 22.0, 20.0, 18.0, 16.0, 14.0].into_iter().find(|p| {
                let t = part(&above, *p) + part(&below, *p);
                if tables { t + tall(16.0) <= space } else { t <= space * 38 / 100 }
            }).unwrap_or(12.0);
            if pt < 14.0 {
                self.full.push(k);
            }
            let (up, down) = (part(&above, pt), part(&below, pt));
            let mid = if tables { tall(22.0).min(space - up - down) } else { space - up - down };
            o += &self.say(&above, pt, 1.0, EDGE, top, full, up);
            o += &self.sights(&see, EDGE, top + up, full, mid);
            o += &self.say(&below, pt, 1.0, EDGE, top + up + mid + if tables { 200_000 } else { 100_000 }, full, down);
        }
        let foot = |me: &mut Self, t: &str, right: bool| {
            let r = me.runs(&[Span { text: t.into(), ..Span::default() }], 10.0, soft, false, false);
            me.shape("Footer", "", if right { W - EDGE - 1_500_000 } else { EDGE }, H - 380_000, if right { 1_500_000 } else { full - 1_600_000 }, 200_000, "ctr", None, &format!("<a:p><a:pPr algn=\"{}\"/>{r}</a:p>", if right { "r" } else { "l" }))
        };
        if !footer.is_empty() {
            o += &foot(self, footer, false);
        }
        o + &foot(self, &format!("{k} / {n}"), true)
    }

    /// The words of a slide in one box, as large as fits.
    fn words(&mut self, blocks: &[&Block], x: i64, y: i64, w: i64, h: i64, slide: usize) -> String {
        let ps = paras(blocks);
        if ps.is_empty() {
            return String::new();
        }
        // a few words may be large and airy; what fills the slide is as large as fits
        let few = [30.0, 28.0, 26.0].into_iter().find(|p| need(&ps, *p, w) <= h as f64 * 0.72);
        let pt = few.or_else(|| [24.0, 22.0, 20.0, 18.0, 16.0, 14.0, 12.0].into_iter().find(|p| need(&ps, *p, w) <= h as f64)).unwrap_or(10.5);
        let air = (h as f64 * 0.8 / need(&ps, pt, w)).clamp(1.0, 1.9);
        if pt < 12.0 {
            self.full.push(slide);
        }
        self.say(&ps, pt, air, x, y, w, h)
    }

    /// Paragraphs at a size.
    fn say(&mut self, ps: &[P], pt: f64, air: f64, x: i64, y: i64, w: i64, h: i64) -> String {
        if ps.is_empty() {
            return String::new();
        }
        let (ink, soft, accent) = (self.look.ink, self.look.soft, self.look.accent.clone());
        let mut s = String::new();
        for p in ps {
            let r = self.runs(&p.text, size(p, pt), if p.quote { soft } else { ink }, p.head, p.code);
            let ind = (pt * if p.mark.ends_with('.') { 1.35 } else { 0.95 }) as i64 * PT;
            let (mar, bu) = if p.level == 0 { (String::new(), "<a:buNone/>".to_string()) } else {
                (format!(" marL=\"{}\" indent=\"-{ind}\"", ind * p.level as i64), format!("<a:buClr><a:srgbClr val=\"{accent}\"/></a:buClr><a:buFont typeface=\"Arial\"/><a:buChar char=\"{}\"/>", p.mark))
            };
            // (a number is a bullet of its own kind)
            let bu = if p.mark.ends_with('.') { format!("<a:buClr><a:srgbClr val=\"{accent}\"/></a:buClr><a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"arabicPeriod\" startAt=\"{}\"/>", p.mark.trim_end_matches('.')) } else { bu };
            s += &format!("<a:p><a:pPr{mar} algn=\"l\"><a:lnSpc><a:spcPct val=\"100000\"/></a:lnSpc><a:spcAft><a:spcPts val=\"{}\"/></a:spcAft>{bu}</a:pPr>{r}</a:p>", if p.code { 0 } else { (pt * 42.0 * air) as i64 });
        }
        self.shape("Content", "<p:ph type=\"body\" idx=\"1\"/>", x, y, w, h, "t", None, &s)
    }

    /// Cards with a large number and what it is, up to four in a row.
    fn figures(&mut self, f: &[(String, String)], x: i64, y: i64, w: i64, h: i64) -> String {
        let (accent, soft, band) = (self.look.accent.clone(), self.look.soft, self.look.band);
        let gap = 240_000;
        let across = if f.len() > 4 { f.len().div_ceil(f.len().div_ceil(4)) } else { f.len().max(1) } as i64;
        let cw = (w - gap * (across - 1)) / across;
        let pad = 230_000;
        let widest = f.iter().map(|x| x.0.chars().count()).max().unwrap_or(1).max(1) as f64;
        let big = ((cw - 2 * pad) as f64 / PT as f64 / (widest * 0.56)).clamp(20.0, if h > 2_000_000 { 60.0 } else { 44.0 }).floor();
        let small = [20.0, 18.0, 16.0, 14.0].into_iter().find(|p| f.iter().all(|x| lines(&x.1, *p, cw - 2 * pad) <= 2.0)).unwrap_or(12.0);
        // (all begin at the same height, however long what they say is)
        let most = f.iter().map(|x| lines(&x.1, small, cw - 2 * pad)).fold(1.0, f64::max);
        let down = ((h - ((big * 1.22 + 3.0 + most * small * 1.22) * PT as f64) as i64) / 2).max(60_000);
        let mut o = String::new();
        for (i, (n, what)) in f.iter().enumerate() {
            let (cx, cy) = (x + (cw + gap) * (i as i64 % across), y + (h + 200_000) * (i as i64 / across));
            o += &self.shape("Card", "", cx, cy, cw, h, "ctr", Some(band), "");
            o += &self.shape("Edge", "", cx, cy, 50_000, h, "ctr", Some(&accent), "");
            let one = |t: &str| [Span { text: t.into(), ..Span::default() }];
            let (a, b) = (self.runs(&one(n), big, &accent, true, false), self.runs(&one(what), small, soft, false, false));
            o += &self.shape("Figure", "", cx + pad, cy + down, cw - 2 * pad, h - down, "t", None, &format!("<a:p><a:pPr algn=\"l\"><a:spcAft><a:spcPts val=\"300\"/></a:spcAft><a:buNone/></a:pPr>{a}</a:p><a:p><a:pPr algn=\"l\"><a:buNone/></a:pPr>{b}</a:p>"));
        }
        o
    }

    /// Tables, charts and pictures, side by side when there are several.
    fn sights(&mut self, blocks: &[&Block], x: i64, y: i64, w: i64, h: i64) -> String {
        let n = blocks.len() as i64;
        let gap = 300_000;
        let across = w > h * 5 / 4;
        let (cw, ch) = if across { ((w - gap * (n - 1)) / n, h) } else { (w, (h - gap * (n - 1)) / n) };
        let mut o = String::new();
        for (i, b) in blocks.iter().enumerate() {
            let (x, y) = if across { (x + (cw + gap) * i as i64, y) } else { (x, y + (ch + gap) * i as i64) };
            o += &match b {
                Block::Table(t) => self.table(t, x, y, cw, ch),
                Block::Chart(c) => {
                    self.charts += 1;
                    self.id += 1;
                    self.n_link += 1;
                    let (n, id, l) = (self.charts, self.id, self.n_link);
                    // (on a dark slide the chart keeps its own light card)
                    self.files.push(Entry { name: format!("ppt/charts/chart{n}.xml"), data: c.office(None, &self.look.font).replace("sz=\"1200\" b=\"1\"", "sz=\"1800\" b=\"1\"").replace("sz=\"900\"", "sz=\"1400\"").into_bytes() });
                    self.types += &format!("<Override PartName=\"/ppt/charts/chart{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/>");
                    self.links += &format!("<Relationship Id=\"rId{l}\" Type=\"{REL}/chart\" Target=\"../charts/chart{n}.xml\"/>");
                    format!("<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"Chart {n}\" descr=\"{}\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cw}\" cy=\"{ch}\"/></p:xfrm><a:graphic>\
                        <a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" r:id=\"rId{l}\"/></a:graphicData></a:graphic></p:graphicFrame>", esc(&c.title))
                }
                Block::Image { path, alt } => self.picture(path, alt, x, y, cw, ch),
                _ => String::new(),
            };
        }
        o
    }

    fn picture(&mut self, path: &str, alt: &str, x: i64, y: i64, w: i64, h: i64) -> String {
        let Some((kind, pw, ph, data)) = crate::docx::load(path, self.dir) else {
            self.missing.push(path.into());
            return String::new();
        };
        self.pics += 1;
        self.id += 1;
        self.n_link += 1;
        let (n, id, l) = (self.pics, self.id, self.n_link);
        self.files.push(Entry { name: format!("ppt/media/image{n}.{kind}"), data });
        self.links += &format!("<Relationship Id=\"rId{l}\" Type=\"{REL}/image\" Target=\"../media/image{n}.{kind}\"/>");
        let k = (w as f64 / pw.max(1) as f64).min(h as f64 / ph.max(1) as f64).min(9525.0 * 3.0);
        let (iw, ih) = ((pw as f64 * k) as i64, (ph as f64 * k) as i64);
        format!("<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"Picture {n}\" descr=\"{}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId{l}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>\
            <p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{iw}\" cy=\"{ih}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>", esc(alt), x + (w - iw) / 2, y + (h - ih) / 2)
    }

    fn table(&mut self, t: &Table, x: i64, y: i64, w: i64, h: i64) -> String {
        self.id += 1;
        let n = t.align.len().max(1);
        let ws: Vec<i64> = {
            let v = crate::docx::widths(t, 10_000.0);
            let sum = v.iter().sum::<i64>().max(1);
            v.iter().map(|x| x * w / sum).collect()
        };
        let rows = t.rows.len().max(1) as i64;
        let pt = [22.0, 20.0, 18.0, 16.0, 14.0, 12.0, 11.0, 10.0, 9.0].into_iter().find(|p| {
            let need: f64 = t.rows.iter().map(|r| r.iter().enumerate().map(|(c, x)| lines(&crate::md::plain(x), *p, ws.get(c).copied().unwrap_or(w) - 180_000)).fold(1.0, f64::max) * p * 1.2 + p * 0.9).sum();
            need * PT as f64 <= h as f64
        }).unwrap_or(8.0);
        let rh = ((pt * 2.1) as i64 * PT).min(h / rows);
        let (accent, ink, line, band) = (self.look.accent.clone(), self.look.ink, self.look.line, self.look.band);
        let mut s = String::new();
        for (r, row) in t.rows.iter().enumerate() {
            s += &format!("<a:tr h=\"{rh}\">");
            for c in 0..n {
                let e = vec![];
                let cell = row.get(c).unwrap_or(&e);
                let total = r > 0 && r + 1 == t.rows.len() && row.first().is_some_and(|c| crate::xlsx::total_word(&crate::md::plain(c)));
                let right = t.align[c] == Align::Right || t.align[c] == Align::None && crate::docx::number_column(t, c);
                let runs = self.runs(cell, pt, if r == 0 { crate::ink_on(&accent) } else { ink }, r == 0 || total, false);
                let fill = if r == 0 { accent.as_str() } else if r % 2 == 0 { band } else { self.look.bg };
                let no = |e: &str| format!("<a:{e} w=\"0\"><a:noFill/></a:{e}>");
                let edge = |e: &str| format!("<a:{e} w=\"6350\"><a:solidFill><a:srgbClr val=\"{line}\"/></a:solidFill></a:{e}>");
                s += &format!("<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn=\"{}\"/>{runs}{}</a:p></a:txBody><a:tcPr marL=\"90000\" marR=\"90000\" marT=\"40000\" marB=\"40000\" anchor=\"ctr\">{}{}{}{}<a:solidFill><a:srgbClr val=\"{fill}\"/></a:solidFill></a:tcPr></a:tc>",
                    if right { "r" } else if t.align[c] == Align::Center { "ctr" } else { "l" }, if runs.is_empty() { format!("<a:endParaRPr lang=\"en-US\" sz=\"{}\"/>", (pt * 100.0) as i64) } else { String::new() }, no("lnL"), no("lnR"), edge("lnT"), edge("lnB"));
            }
            s += "</a:tr>";
        }
        format!("<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{}\" name=\"Table\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{}\" cy=\"{}\"/></p:xfrm><a:graphic>\
            <a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr firstRow=\"1\"/><a:tblGrid>{}</a:tblGrid>{s}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>", self.id, ws.iter().sum::<i64>(), rh * rows,
            ws.iter().map(|w| format!("<a:gridCol w=\"{w}\"/>")).collect::<String>())
    }
}

fn flat(b: &Block) -> String {
    match b {
        Block::Heading(_, t) | Block::Para(t, _) => crate::md::plain(t),
        Block::List(i) => i.iter().map(|i| crate::md::plain(&i.text)).collect::<Vec<_>>().join("\n"),
        Block::Code(t) => t.clone(),
        Block::Quote(b) => b.iter().map(flat).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

fn words(b: &Block) -> usize {
    flat(b).chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deck_is_its_headings() {
        let src = "# Launch\nThe plan for spring\n\n## Why now\n- first **reason**\n  - detail\n1. one\n2. two\n\nNotes: say hello\n\n## Numbers\n| a | b |\n|---|---|\n| x | 1 |\n\n---\n### Loose\nwords\n\n---\n\nno title here\n";
        let s = slides(&crate::md::parse(src));
        assert_eq!(s.iter().map(|s| (crate::md::plain(&s.title), s.big)).collect::<Vec<_>>(),
            [("Launch".to_string(), true), ("Why now".into(), false), ("Numbers".into(), false), ("Loose".into(), false), (String::new(), false)]);
        assert_eq!(s[1].notes, "say hello");
        let (b, n, said) = make(&crate::md::parse(src), Path::new(".")).unwrap();
        assert_eq!((n, said.len()), (5, 0));
        for x in crate::zip::unpack(&b).unwrap() {
            let s = String::from_utf8(x.data.clone()).unwrap();
            let mut open = 0i32;
            crate::xml::bits(&s).for_each(|b| match b { crate::xml::Bit::Open { empty, .. } => open += !empty as i32, crate::xml::Bit::Close(_) => open -= 1, _ => {} });
            assert_eq!(open, 0, "{}", x.name);
        }
        assert!(make(&crate::md::parse(""), Path::new(".")).is_err());
    }

    #[test]
    fn a_slide_keeps_the_order_it_was_written_in() {
        let src = "## A\nfigures: €1.84M revenue | 38% margin\n\n- before\n\n| a | b |\n|---|---|\n| x | 1 |\n\n- after\n";
        let (b, _, said) = make(&crate::md::parse(src), Path::new(".")).unwrap();
        assert!(said.is_empty(), "{said:?}");
        let s = crate::zip::unpack(&b).unwrap().into_iter().find(|f| f.name == "ppt/slides/slide1.xml").map(|f| String::from_utf8(f.data).unwrap()).unwrap();
        // from top to bottom
        let at = |what: &str| {
            let end = s.find(&format!("<a:t>{what}</a:t>")).unwrap_or_else(|| panic!("{what} isn't there"));
            let y = s[..end].rfind("<a:off ").unwrap();
            s[y..].split('"').nth(3).unwrap().parse::<i64>().unwrap()
        };
        let y: Vec<i64> = ["€1.84M", "before", "x", "after"].iter().map(|w| at(w)).collect();
        assert!(y.windows(2).all(|w| w[0] < w[1]) && y[3] < H - 700_000, "{y:?}");
        assert_eq!(at("€1.84M"), at("38%"));
    }
}
