//! The same document as a web page: how it goes to a PDF.

use crate::md::{Align, Block, Doc, Item, Meta, Span, Table};
use crate::xml::esc;
use std::path::Path;

fn spans(s: &[Span]) -> String {
    s.iter().map(|x| {
        let mut t = esc(&x.text).replace('\n', "<br>");
        for (on, tag) in [(x.code, "code"), (x.bold, "strong"), (x.italic, "em"), (x.strike, "s"), (x.under, "u")] {
            if on {
                t = format!("<{tag}>{t}</{tag}>");
            }
        }
        match &x.link { Some(u) if !u.trim().to_lowercase().starts_with("javascript") => format!("<a href=\"{}\">{t}</a>", esc(u)), _ => t }
    }).collect()
}

fn list(items: &[Item], i: &mut usize, level: usize) -> String {
    let numbered = items[*i].number.is_some() && items[*i].task.is_none();
    let mut s = if numbered { format!("<ol start=\"{}\">", items[*i].number.unwrap_or(1)) } else { "<ul>".into() };
    while *i < items.len() && items[*i].level >= level {
        let it = &items[*i];
        if (it.number.is_some() && it.task.is_none()) != numbered && it.level == level {
            break;
        }
        s += &match it.task { Some(d) => format!("<li class=\"task\"><span class=\"box\">{}</span>", if d { "☑" } else { "☐" }), None => "<li>".into() };
        s += &spans(&it.text);
        *i += 1;
        while *i < items.len() && items[*i].level > level {
            let l = items[*i].level;
            s += &list(items, i, l);
        }
        s += "</li>";
    }
    s + if numbered { "</ol>" } else { "</ul>" }
}

fn table(t: &Table) -> String {
    let mut s = String::from("<table>");
    for (r, row) in t.rows.iter().enumerate() {
        if r == 0 && row.iter().all(|c| c.is_empty()) {
            continue;
        }
        let total = r > 0 && r + 1 == t.rows.len() && row.first().is_some_and(|c| crate::xlsx::total_word(&crate::md::plain(c)));
        s += if r == 0 { "<thead><tr>" } else if total { "<tr class=\"total\">" } else { "<tr>" };
        for (c, x) in row.iter().enumerate() {
            let right = t.align[c] == Align::Right || t.align[c] == Align::None && crate::docx::number_column(t, c);
            let k = if right { " class=\"n\"" } else if t.align[c] == Align::Center { " class=\"c\"" } else { "" };
            s += &if r == 0 { format!("<th{k}>{}</th>", spans(x)) } else { format!("<td{k}>{}</td>", spans(x)) };
        }
        s += if r == 0 { "</tr></thead>" } else { "</tr>" };
    }
    s + "</table>"
}

fn body(blocks: &[Block], up: bool, dir: &Path, missing: &mut Vec<String>) -> String {
    let mut s = String::new();
    for b in blocks {
        s += &match b {
            Block::Heading(n, t) => {
                let n = if up { (*n).max(2) - 1 } else { *n };
                format!("<h{n}>{}</h{n}>", spans(t))
            }
            Block::Para(t, a) => format!("<p{}>{}</p>", match a { Align::Center => " class=\"c\"", Align::Right => " class=\"n\"", _ => "" }, spans(t)),
            Block::List(items) => {
                let (mut i, mut o) = (0, String::new());
                while i < items.len() {
                    let l = items[i].level;
                    o += &list(items, &mut i, l);
                }
                o
            }
            Block::Table(t) => table(t),
            Block::Figures(f) => format!("<div class=\"figures\">{}</div>", f.iter().map(|(n, w)| format!("<div><b>{}</b><span>{}</span></div>", esc(n), esc(w))).collect::<String>()),
            Block::Chart(c) => format!("<figure>{}</figure>", c.svg(640.0)),
            Block::Code(t) => format!("<pre>{}</pre>", esc(t)),
            Block::Quote(b) => format!("<blockquote>{}</blockquote>", body(b, up, dir, missing)),
            Block::Image { path, alt } => match crate::docx::load(path, dir) {
                Some((k, _, _, b)) => {
                    use base64::Engine;
                    format!("<figure><img src=\"data:image/{k};base64,{}\" alt=\"{}\">{}</figure>", base64::engine::general_purpose::STANDARD.encode(b), esc(alt),
                        if alt.is_empty() { String::new() } else { format!("<figcaption>{}</figcaption>", spans(&crate::md::inline(alt))) })
                }
                None => {
                    missing.push(path.clone());
                    format!("<p><em>[picture: {}]</em></p>", esc(if alt.is_empty() { path } else { alt }))
                }
            },
            Block::Rule => "<hr>".into(),
            Block::PageBreak => "<div class=\"break\"></div>".into(),
        };
    }
    s
}

/// A whole page, and the pictures it couldn't open.
pub fn make(doc: &Doc, dir: &Path) -> (String, Vec<String>) {
    let m: &Meta = &doc.meta;
    let mut missing = Vec::new();
    let mut blocks = &doc.blocks[..];
    let ones = blocks.iter().filter(|b| matches!(b, Block::Heading(1, _))).count();
    let own = matches!(blocks.first(), Some(Block::Heading(1, t)) if ones == 1 || crate::md::plain(t) == m.title);
    let mut top = String::new();
    if let Some(Block::Heading(1, t)) = blocks.first().filter(|_| own) {
        top += &format!("<h1 class=\"title\">{}</h1>", spans(t));
        blocks = &blocks[1..];
    } else if ones == 0 && !m.title.is_empty() {
        top += &format!("<h1 class=\"title\">{}</h1>", esc(&m.title));
    }
    if !m.subtitle.is_empty() {
        top += &format!("<p class=\"subtitle\">{}</p>", esc(&m.subtitle));
    }
    let by: Vec<&str> = [m.author.as_str(), m.date.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    if !by.is_empty() {
        top += &format!("<p class=\"by\">{}</p>", esc(&by.join("  ·  ")));
    }
    let up = own && !blocks.iter().any(|b| matches!(b, Block::Heading(1, _)));
    if m.toc {
        let heads: Vec<(u8, String)> = blocks.iter().filter_map(|b| match b { Block::Heading(n, t) if *n <= 3 => Some((*n, crate::md::plain(t))), _ => None }).collect();
        let least = heads.iter().map(|h| h.0).min().unwrap_or(1);
        top += &format!("<nav><h2>Contents</h2>{}</nav><div class=\"break\"></div>", heads.iter().map(|(n, t)| format!("<p style=\"margin-left:{}em\">{}</p>", (n - least) as f64 * 1.4, esc(t))).collect::<String>());
    }
    let main = body(blocks, up, dir, &mut missing);
    let a = &m.accent;
    let corner = |at: &str, what: &str| format!("@{at} {{ content: {what}; font: 9pt var(--f); color: #7f7f7f; }}");
    let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '<'], " "));
    let mut margins = String::new();
    if m.numbers {
        margins += &corner("bottom-right", "counter(page) \" / \" counter(pages)");
    }
    if !m.footer.is_empty() {
        margins += &corner("bottom-left", &quoted(&m.footer));
    }
    if !m.header.is_empty() {
        margins += &corner("top-right", &quoted(&m.header));
    }
    let css = format!("@page {{ size: {} {}; margin: 22mm 21mm 20mm; {margins} }}
:root {{ --f: \"{}\", Carlito, \"Noto Sans\", \"Liberation Sans\", Cantarell, system-ui, sans-serif; --a: #{a}; }}
* {{ box-sizing: border-box; }} html {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; }}
body {{ font: {}pt/1.5 var(--f); color: #1f2328; margin: 0; overflow-wrap: break-word; }}
@media screen {{ body {{ max-width: 46em; margin: 3em auto; padding: 0 1.2em; }} }}
h1, h2, h3, h4, h5, h6 {{ line-height: 1.22; margin: 1.35em 0 .4em; break-after: avoid; break-inside: avoid; }}
h1 {{ font-size: 1.6em; color: var(--a); }} h2 {{ font-size: 1.3em; color: var(--a); }} h3 {{ font-size: 1.12em; }} h4, h5, h6 {{ font-size: 1em; }}
h1.title {{ font-size: 2.3em; margin: 0 0 .2em; }} .subtitle {{ font-size: 1.25em; color: #5b6470; margin: 0 0 .5em; }}
.by {{ color: #5b6470; border-bottom: 1px solid var(--a); padding-bottom: .6em; margin: 0 0 1.4em; white-space: pre-wrap; }}
p {{ margin: 0 0 .7em; orphans: 3; widows: 3; }} ul, ol {{ margin: 0 0 .8em; padding-left: 1.5em; }} li {{ margin: .15em 0; }} li::marker {{ color: var(--a); }}
li.task {{ list-style: none; margin-left: -1.3em; }} .box {{ margin-right: .45em; }}
a {{ color: #0563c1; }} code {{ font-family: Consolas, \"DejaVu Sans Mono\", \"Liberation Mono\", monospace; font-size: .88em; background: #f3f3f3; padding: .08em .3em; border-radius: 3px; }}
pre {{ font: .84em/1.45 Consolas, \"DejaVu Sans Mono\", \"Liberation Mono\", monospace; background: #f5f6f8; padding: .8em 1em; border-radius: 5px; white-space: pre-wrap; margin: 0 0 1em; }}
.figures {{ display: flex; flex-wrap: wrap; gap: 14px; margin: .4em 0 1.3em; break-inside: avoid; }} .figures div {{ flex: 1 1 22%; background: #f5f7fa; border-left: 3px solid var(--a); padding: .7em 1em; }}
.figures b {{ display: block; font-size: 1.9em; line-height: 1.15; color: var(--a); }} .figures span {{ color: #5b6470; }}
blockquote {{ margin: 0 0 1em; padding: .1em 0 .1em 1em; border-left: 3px solid var(--a); color: #404a55; }} blockquote p:last-child {{ margin: 0; }}
table {{ border-collapse: collapse; margin: .3em 0 1.2em; font-size: .92em; min-width: 55%; border-top: 1px solid var(--a); border-bottom: 1px solid #bfbfbf; }}
th {{ background: var(--a); color: #{}; text-align: left; }} th, td {{ padding: .42em .75em; vertical-align: top; }} td {{ border-top: 1px solid #dfe3e8; }} tr {{ break-inside: avoid; }} tr:nth-child(even) td {{ background: #f6f8fa; }}
.n {{ text-align: right; }} td.n {{ font-variant-numeric: tabular-nums; white-space: nowrap; }} .c {{ text-align: center; }} .total td {{ font-weight: 700; border-top: 1.5px solid var(--a); }}
figure {{ margin: .6em 0 1.2em; text-align: center; break-inside: avoid; }} figure img {{ max-width: 100%; max-height: 150mm; }} figure svg {{ max-width: 100%; height: auto; }} figcaption {{ color: #5b6470; font-size: .86em; font-style: italic; margin-top: .4em; }}
hr {{ border: 0; border-top: 1px solid #cfd4da; margin: 1.4em 0; }} .break {{ break-after: page; }} nav p {{ margin: .2em 0; }}",
        if m.letter { "letter" } else { "A4" }, if m.landscape { "landscape" } else { "portrait" }, m.font.replace(['"', '\\', '<'], ""), m.size, crate::ink_on(a));
    (format!("<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{}</title><style>{css}</style></head><body>{top}{main}</body></html>\n", esc(&m.title)), missing)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_page_holds_it_all_and_nothing_runs() {
        let src = "# T\n## S\n- a\n  1. b\n  2. c\n- d\n\n1. x\n\n<script>alert(1)</script> [y](javascript:alert(1)) `a<b`\n\n![no](no.png)\n\n| a | b |\n|---|---|\n| x | 2 |\n";
        let (h, missing) = super::make(&crate::md::parse(src), std::path::Path::new("/nowhere"));
        assert!(h.contains("<ul><li>a<ol start=\"1\"><li>b</li><li>c</li></ol></li><li>d</li></ul>") && h.contains("<h1>S</h1>") && h.contains("<td class=\"n\">2</td>"), "{h}");
        assert!(!h.contains("<script") && !h.contains("javascript:"));
        assert_eq!(missing, ["no.png"]);
    }
}
