//! What every Office file has round its contents.

use crate::md::Meta;
use crate::xml::esc;
use crate::zip::Entry;

pub const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
pub const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

pub fn rels(links: &str) -> String {
    format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{links}</Relationships>")
}

/// The list of types, the way in, and who made it.
pub fn frame(types: &str, main: &str, m: &Meta) -> Vec<Entry> {
    let now = crate::now();
    let e = |name: &str, data: String| Entry { name: name.into(), data: data.into_bytes() };
    vec![
        e("[Content_Types].xml", format!("{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
            <Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Default Extension=\"gif\" ContentType=\"image/gif\"/>\
            {types}<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\
            <Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/></Types>")),
        e("_rels/.rels", rels(&format!("<Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"{main}\"/>\
            <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
            <Relationship Id=\"rId3\" Type=\"{REL}/extended-properties\" Target=\"docProps/app.xml\"/>"))),
        e("docProps/core.xml", format!("{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
            xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator>\
            <dcterms:created xsi:type=\"dcterms:W3CDTF\">{now}</dcterms:created><dcterms:modified xsi:type=\"dcterms:W3CDTF\">{now}</dcterms:modified></cp:coreProperties>", esc(&m.title), esc(&m.author))),
        e("docProps/app.xml", format!("{XML}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>Chuck</Application></Properties>")),
    ]
}

/// A picture for a document: what kind it is and how big (None: not one
/// Office can show).
pub fn picture(b: &[u8]) -> Option<(&'static str, u32, u32)> {
    let n = |b: &[u8]| b.iter().fold(0u32, |a, x| a << 8 | *x as u32);
    if b.starts_with(b"\x89PNG\r\n\x1a\n") && b.len() > 24 {
        return Some(("png", n(&b[16..20]), n(&b[20..24])));
    }
    if b.starts_with(b"GIF8") && b.len() > 10 {
        return Some(("gif", u16::from_le_bytes([b[6], b[7]]) as u32, u16::from_le_bytes([b[8], b[9]]) as u32));
    }
    if b.starts_with(&[0xff, 0xd8]) {
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xff {
                i += 1;
                continue;
            }
            let m = b[i + 1];
            if (0xc0..=0xcf).contains(&m) && !matches!(m, 0xc4 | 0xc8 | 0xcc) {
                return Some(("jpeg", n(&b[i + 7..i + 9]), n(&b[i + 5..i + 7])));
            }
            i += if matches!(m, 0xff) { 1 } else if (0xd0..=0xd9).contains(&m) || m == 1 { 2 } else { 2 + n(&b[i + 2..i + 4]) as usize };
        }
    }
    None
}
