//! A mail as it lies on the disk, made into what a person sees: who, when,
//! what about, the text, and the files that came with it.

use base64::Engine;
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// A file that came with a mail.
#[derive(Clone, Debug, PartialEq)]
pub struct Attached {
    pub name: String,
    pub kind: String,
    /// What is in it, as it was before it was sent.
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Mail {
    pub from: String,
    pub to: String,
    pub cc: String,
    /// Where an answer goes, when that is somewhere else.
    pub reply_to: String,
    pub subject: String,
    /// When it was sent, in seconds.
    pub date: i64,
    pub id: String,
    /// The mails it answers.
    pub answers: Vec<String>,
    pub text: String,
    pub files: Vec<Attached>,
    /// An invitation in it, as the calendar writes it.
    pub invitation: Option<String>,
}

/// The headers of a mail and where its body begins.
pub fn head(raw: &[u8]) -> (Vec<(String, Vec<u8>)>, usize) {
    let (mut out, mut at) = (Vec::<(String, Vec<u8>)>::new(), 0);
    while at < raw.len() {
        let end = memchr::memchr(b'\n', &raw[at..]).map_or(raw.len(), |i| at + i);
        let line = raw[at..end].strip_suffix(b"\r").unwrap_or(&raw[at..end]);
        at = (end + 1).min(raw.len());
        if line.is_empty() {
            break;
        }
        if matches!(line[0], b' ' | b'\t') {
            if let Some((_, v)) = out.last_mut() {
                v.push(b' ');
                v.extend_from_slice(line.trim_ascii());
            }
        } else if let Some(i) = memchr::memchr(b':', line) {
            out.push((String::from_utf8_lossy(&line[..i]).trim().to_ascii_lowercase(), line[i + 1..].trim_ascii().to_vec()));
        }
    }
    (out, at)
}

/// Bytes in an encoding by its name, or as they most likely are.
pub fn letters(b: &[u8], charset: &str) -> String {
    let told = encoding_rs::Encoding::for_label(charset.trim().trim_matches(['"', '\'']).as_bytes());
    // (what says ASCII and isn't: it was sent carelessly)
    match told.filter(|e| *e != encoding_rs::WINDOWS_1252 || std::str::from_utf8(b).is_err()) {
        Some(e) => e.decode(b).0.into_owned(),
        None => match std::str::from_utf8(b) {
            Ok(t) => t.to_string(),
            Err(_) => encoding_rs::WINDOWS_1252.decode(b).0.into_owned(),
        },
    }
}

fn base64(b: &[u8]) -> Vec<u8> {
    let mut clean: Vec<u8> = b.iter().copied().filter(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/')).collect();
    if clean.len() % 4 == 1 {
        clean.pop(); // (cut off in the middle)
    }
    let e = base64::engine::GeneralPurpose::new(&base64::alphabet::STANDARD, base64::engine::GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true).with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent));
    e.decode(&clean).unwrap_or_default()
}

fn quoted(b: &[u8], header: bool) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        match b[i] {
            b'_' if header => out.push(b' '),
            b'=' => {
                let hex = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                if let Some(c) = hex {
                    out.push(c);
                    i += 2;
                } else if b.get(i + 1) == Some(&b'\n') {
                    i += 1;
                } else if b.get(i + 1..i + 3) == Some(b"\r\n") {
                    i += 2;
                } else {
                    out.push(b'=');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// `=?utf-8?B?…?=` as it is read. Two pieces beside each other are one word,
/// also when a letter was cut in the middle between them.
pub fn words(raw: &[u8]) -> String {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"=\?([^?\s]+)\?([bBqQ])\?([^?]*)\?=").expect("valid regex"));
    let t = letters(raw, "");
    let (mut out, mut held, mut set, mut end) = (String::new(), Vec::new(), String::new(), 0);
    for c in R.captures_iter(&t) {
        let (Some(all), charset) = (c.get(0), c[1].split('*').next().unwrap_or("").to_string()) else { continue };
        let between = &t[end..all.start()];
        if held.is_empty() || !between.trim().is_empty() || !charset.eq_ignore_ascii_case(&set) {
            out.push_str(&letters(&held, &set));
            held.clear();
            if set.is_empty() || !between.trim().is_empty() {
                out.push_str(between);
            }
        }
        held.extend(if c[2].eq_ignore_ascii_case("b") { base64(c[3].as_bytes()) } else { quoted(c[3].as_bytes(), true) });
        (set, end) = (charset, all.end());
    }
    out.push_str(&letters(&held, &set));
    out.push_str(&t[end..]);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text/plain; charset="utf-8"; name*=utf-8''a%20b.txt` → the value of one of these.
fn param(value: &str, name: &str) -> Option<String> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#";\s*([\w*-]+?)\s*=\s*("(?:[^"\\]|\\.)*"|[^;]*)"#).expect("valid regex"));
    let mut parts: Vec<(usize, bool, String)> = Vec::new();
    for c in R.captures_iter(value) {
        let (key, v) = (c[1].to_ascii_lowercase(), c[2].trim());
        let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).map_or(v.to_string(), |v| v.replace("\\\"", "\"").replace("\\\\", "\\"));
        let (stem, rest) = key.split_once('*').unwrap_or((&key, ""));
        if stem == name {
            parts.push((rest.trim_end_matches('*').parse().unwrap_or(0), key.ends_with('*'), v));
        }
    }
    parts.sort_by_key(|p| p.0);
    let coded = parts.first()?.1;
    let all: String = parts.iter().map(|p| p.2.as_str()).collect();
    if !coded {
        return Some(words(all.as_bytes()));
    }
    let mut s = all.splitn(3, '\'');
    let (set, _, v) = (s.next()?, s.next()?, s.next()?);
    let hex = |c: &Captures| format!("={}", &c[1]);
    static P: LazyLock<Regex> = LazyLock::new(|| Regex::new("%([0-9A-Fa-f]{2})").expect("valid regex"));
    Some(letters(&quoted(P.replace_all(&v.replace('=', "=3D"), hex).as_bytes(), false), set))
}

/// One part of a mail.
struct Part<'a> {
    kind: String,
    /// The whole line that says so, with what else is on it.
    content: String,
    placed: String,
    inside: bool,
    body: std::borrow::Cow<'a, [u8]>,
}

fn part<'a>(raw: &'a [u8], default: &str) -> Part<'a> {
    let (h, at) = head(raw);
    let get = |k: &str| h.iter().find(|(n, _)| n == k).map(|(_, v)| letters(v, "")).unwrap_or_default();
    let content = Some(get("content-type")).filter(|c| c.contains('/')).unwrap_or_else(|| default.into());
    let kind = content.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let body = &raw[at..];
    let body = match get("content-transfer-encoding").trim().to_ascii_lowercase().as_str() {
        _ if kind.starts_with("multipart/") => body.into(),
        "base64" => base64(body).into(),
        "quoted-printable" => quoted(body, false).into(),
        _ => body.into(),
    };
    Part { kind, content, placed: get("content-disposition"), inside: !get("content-id").is_empty(), body }
}

/// The pieces between a mail's own dividing lines.
fn pieces<'a>(body: &'a [u8], line: &str) -> Vec<&'a [u8]> {
    let mark = format!("--{line}");
    let finder = memchr::memmem::Finder::new(mark.as_bytes());
    let starts: Vec<usize> = finder.find_iter(body).filter(|&i| i == 0 || body[i - 1] == b'\n').collect();
    let mut out = Vec::new();
    for (n, &s) in starts.iter().enumerate() {
        let after = s + mark.len();
        if body[after..].starts_with(b"--") {
            break;
        }
        // (a longer line that only begins alike is no end)
        let Some(nl) = memchr::memchr(b'\n', &body[after..]) else { break };
        if !body[after..after + nl].trim_ascii().is_empty() {
            continue;
        }
        let end = starts[n + 1..].iter().copied().find(|&e| {
            let rest = &body[e + mark.len()..];
            rest.starts_with(b"--") || rest[..memchr::memchr(b'\n', rest).unwrap_or(rest.len())].trim_ascii().is_empty()
        }).unwrap_or(body.len());
        out.push(body.get(after + nl + 1..end).unwrap_or(&[]));
    }
    out
}

/// `format=flowed`: lines that were broken only to be sent are one again.
fn flowed(t: &str, joined: bool) -> String {
    let mut out = String::with_capacity(t.len());
    let mut open: Option<usize> = None;
    for l in t.lines() {
        let deep = l.chars().take_while(|c| *c == '>').count();
        let l = if deep > 0 { &l[deep..] } else { l };
        let l = l.strip_prefix(' ').unwrap_or(l);
        if open != Some(deep) {
            if open.is_some() {
                out.push('\n');
            }
            if deep > 0 {
                out.push_str(&format!("{} ", ">".repeat(deep)));
            }
        }
        let soft = l.ends_with(' ') && l != "-- ";
        out.push_str(if soft && joined { &l[..l.len() - 1] } else { l });
        open = soft.then_some(deep);
        if !soft {
            out.push('\n');
        }
    }
    out
}

/// What the mail says, from the way it was written that says it best.
#[derive(Default)]
struct Read {
    plain: String,
    html: String,
}

impl Read {
    fn text(self) -> String {
        if self.html.trim().is_empty() {
            return self.plain;
        }
        let whole = chuck_web::html::readable(&self.html, 400_000);
        // (a plain part that only says "your program can't show this", or nothing)
        let (p, h) = (self.plain.trim().chars().count(), whole.trim().chars().count());
        if p == 0 || p < 200 && h > p * 4 { whole } else { self.plain }
    }
}

fn collect(p: &Part, deep: usize, all: bool, read: &mut Read, m: &mut Mail) {
    if deep > 12 {
        return;
    }
    let name = param(&p.placed, "filename").or_else(|| param(&p.content, "name")).filter(|n| !n.trim().is_empty());
    let attached = p.placed.trim().to_ascii_lowercase().starts_with("attachment");
    if let Some(sub) = p.kind.strip_prefix("multipart/") {
        let Some(line) = param(&p.content, "boundary") else { return };
        let default = if sub == "digest" { "message/rfc822" } else { "text/plain" };
        // (the ways it was written are kept apart: only one of them is read)
        let mut here = Read::default();
        for x in pieces(&p.body, &line) {
            collect(&part(x, default), deep + 1, all, &mut here, m);
        }
        if sub == "alternative" || read.plain.trim().is_empty() && read.html.trim().is_empty() {
            for (a, b) in [(&mut read.plain, here.plain), (&mut read.html, here.html)] {
                if !a.is_empty() && !b.is_empty() { a.push('\n'); }
                a.push_str(&b);
            }
        } else {
            read.plain.push('\n');
            read.plain.push_str(&here.text());
        }
        return;
    }
    let charset = param(&p.content, "charset").unwrap_or_default();
    match p.kind.as_str() {
        "text/calendar" => {
            m.invitation.get_or_insert(letters(&p.body, &charset));
        }
        "text/plain" | "text" if !attached => {
            let t = letters(&p.body, &charset).replace("\r\n", "\n");
            let t = if param(&p.content, "format").is_some_and(|f| f.eq_ignore_ascii_case("flowed")) {
                flowed(&t, param(&p.content, "delsp").is_some_and(|f| f.eq_ignore_ascii_case("yes")))
            } else { t };
            if !read.plain.is_empty() { read.plain.push('\n'); }
            read.plain.push_str(&t);
        }
        "text/html" if !attached => {
            if !read.html.is_empty() { read.html.push_str("<hr>"); }
            read.html.push_str(&letters(&p.body, &charset));
        }
        "message/rfc822" if all => {
            let n = parse(&p.body);
            read.plain.push_str(&format!("\n--- a mail that came with it ---\nFrom: {}\nTo: {}\nDate: {}\nSubject: {}\n\n{}\n", n.from, n.to, crate::when::stamp(n.date), n.subject, n.text));
            m.files.extend(n.files);
        }
        // (the small pictures that belong to how it looks)
        k if k.starts_with("image/") && p.inside && !attached => {}
        k if all && (name.is_some() || attached || !k.starts_with("text/")) && k != "application/pgp-signature" && k != "application/pkcs7-signature" => {
            let ending = match k { "message/delivery-status" | "text/plain" => "txt", "text/html" => "html", _ => k.rsplit('/').next().unwrap_or("bin").trim_start_matches("x-") };
            m.files.push(Attached { name: safe(&name.unwrap_or_else(|| format!("file{}.{ending}", m.files.len() + 1))), kind: k.into(), bytes: p.body.to_vec() });
        }
        _ => {}
    }
}

/// A name that is only a name: whoever sent it doesn't choose where it goes.
fn safe(name: &str) -> String {
    let n = name.rsplit(['/', '\\']).next().unwrap_or("").replace(|c: char| c.is_control(), "");
    let n = n.trim().trim_start_matches('.');
    if n.is_empty() { "file".into() } else { n.chars().take(150).collect() }
}

/// The ids in a line of them: `<a@b> <c@d>`
fn ids(v: &str) -> Vec<String> {
    v.split(['<', '>', ' ', ',']).filter(|x| x.contains('@')).map(String::from).collect()
}

/// Only who, when and what about.
pub fn glance(raw: &[u8]) -> Mail {
    let (h, _) = head(raw);
    let get = |k: &str| h.iter().find(|(n, _)| n == k).map(|(_, v)| words(v)).unwrap_or_default();
    let mut answers = ids(&get("references"));
    for i in ids(&get("in-reply-to")) {
        if !answers.contains(&i) { answers.push(i); }
    }
    Mail { from: get("from"), to: get("to"), cc: get("cc"), reply_to: get("reply-to"), subject: get("subject"), answers,
           date: crate::when::sent(&get("date")).or_else(|| h.iter().find(|(n, _)| n == "received")
               .and_then(|(_, v)| crate::when::sent(letters(v, "").rsplit(';').next().unwrap_or("")))).unwrap_or(0),
           id: ids(&get("message-id")).into_iter().next().unwrap_or_default(), ..Mail::default() }
}

/// The whole mail.
pub fn parse(raw: &[u8]) -> Mail {
    of(raw, true)
}

/// Its text only (to look for words in it).
pub fn text(raw: &[u8]) -> String {
    of(raw, false).text
}

fn of(raw: &[u8], all: bool) -> Mail {
    let mut m = glance(raw);
    let mut read = Read::default();
    collect(&part(raw, "text/plain"), 0, all, &mut read, &mut m);
    let t = read.text();
    // (invisible letters that mailings pad their first line with)
    let t: String = t.chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{34f}' | '\u{ad}' | '\u{feff}' | '\u{2060}' | '\r')).map(|c| if c == '\u{a0}' { ' ' } else { c }).collect();
    static MANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n[ \t]*(?:\n[ \t]*){2,}").expect("valid regex"));
    m.text = MANY.replace_all(t.trim(), "\n\n").into_owned();
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_subjects_are_read_whatever_they_were_sent_in() {
        for (raw, is) in [("=?utf-8?Q?Verwaltung_Kr=C3=BCger?= <a@b.de>", "Verwaltung Krüger <a@b.de>"), ("=?UTF-8?B?w5xiZXI=?= =?UTF-8?B?d2Vpc3VuZw==?=", "Überweisung"),
                          ("=?utf-8?B?w5w=?=\r\n =?iso-8859-1?Q?bung_f=FCr?= dich", "Übung für dich"), ("plain, really", "plain, really"), ("=?utf-8*de?q?a=5Fb?=", "a_b"),
                          // a letter cut in the middle between two pieces
                          ("=?utf-8?B?S3LD?= =?utf-8?B?vGdlcg==?=", "Krüger"), ("Re: =?x-nonsense?Q?ok?=", "Re: ok")] {
            assert_eq!(words(raw.as_bytes()), is, "{raw}");
        }
        assert_eq!(words(b"Gr\xfc\xdfe"), "Grüße");
        assert_eq!(param("attachment; filename*0*=utf-8''Rechnung%20M%C3%A4; filename*1*=rz.pdf", "filename").as_deref(), Some("Rechnung März.pdf"));
        assert_eq!(param("application/pdf; name=\"=?utf-8?Q?M=C3=A4rz=2Epdf?=\"", "name").as_deref(), Some("März.pdf"));
        assert_eq!(param("text/plain; charset=utf-8; format=flowed", "format").as_deref(), Some("flowed"));
    }

    const MIXED: &str = "From: \"Lindner, Anna\" <a@hv.de>\r\nTo: Sam <s@x.de>\r\nSubject: Termin\r\nDate: Mon, 21 Dec 2026 15:00:00 +0100\r\nMessage-ID: <1@hv>\r\nReferences: <0@hv>\r\n\
        MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"b1\"\r\n\r\nfor old programs\r\n--b1\r\nContent-Type: multipart/alternative; boundary=b1x\r\n\r\n--b1x\r\n\
        Content-Type: text/plain; charset=iso-8859-1\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nLieber Sam,=\r\n sch=F6ne Gr=FC=DFe\r\n--b1x\r\nContent-Type: text/html\r\n\r\n<p>Lieber Sam</p>\r\n--b1x--\r\n\
        --b1\r\nContent-Type: application/pdf; name=\"../../.bashrc\"\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment\r\n\r\nJVBERi0x\r\n--b1--\r\n";

    #[test]
    fn a_mail_is_who_when_what_and_its_files() {
        let m = parse(MIXED.as_bytes());
        assert_eq!((m.from.as_str(), m.subject.as_str(), m.text.as_str()), ("\"Lindner, Anna\" <a@hv.de>", "Termin", "Lieber Sam, schöne Grüße"));
        assert_eq!((m.date, m.id.as_str(), m.answers.join(" ").as_str()), (1_797_861_600, "1@hv", "0@hv"));
        assert_eq!(m.files, [Attached { name: "bashrc".into(), kind: "application/pdf".into(), bytes: b"%PDF-1".to_vec() }], "no name leads out of the folder");
        assert!(of(MIXED.as_bytes(), false).files.is_empty());
    }

    #[test]
    fn mail_that_is_only_a_page_is_read_and_a_plain_part_that_says_nothing_is_not() {
        let html = "<html><head><style>p{}</style></head><body><p>Your parcel comes <b>tomorrow</b> between 10 and 12, and it is left with the neighbour if you are out.</p></body></html>";
        let m = parse(format!("Content-Type: text/html; charset=utf-8\n\n{html}").as_bytes());
        assert!(m.text.contains("Your parcel comes tomorrow"), "{}", m.text);
        let m = parse(format!("Content-Type: multipart/alternative; boundary=x\n\n--x\n\nShow it in a browser.\n--x\nContent-Type: text/html\n\n{html}\n--x--\n").as_bytes());
        assert!(m.text.contains("Your parcel comes tomorrow"), "{}", m.text);
    }

    #[test]
    fn broken_mail_never_breaks_the_reader() {
        for cut in (0..MIXED.len()).step_by(7) {
            let _ = parse(&MIXED.as_bytes()[..cut]);
            let _ = parse(&MIXED.as_bytes()[cut..]);
        }
        for t in ["", "\n\n", ":", "Content-Type: multipart/mixed; boundary=\"\"\n\n----\n--\n", "Content-Type: multipart/mixed\n\nx", "Subject: =?utf-8?B?====?=\n\n=", "Content-Transfer-Encoding: base64\n\n@@@"] {
            let _ = parse(t.as_bytes());
        }
    }

    #[test]
    fn a_text_that_flows_is_whole_again() {
        assert_eq!(flowed("One long \nline.\n\n> quoted \n> text\nmine\n-- \nSam", false), "One long line.\n\n> quoted text\nmine\n-- \nSam\n");
    }

    #[test]
    fn a_mail_in_a_mail_is_told_too() {
        let m = parse(format!("Subject: Fwd\nContent-Type: multipart/mixed; boundary=q\n\n--q\n\nsee below\n--q\nContent-Type: message/rfc822\n\n{MIXED}\n--q--\n").as_bytes());
        assert!(m.text.contains("see below") && m.text.contains("Subject: Termin") && m.text.contains("schöne Grüße") && m.files.len() == 1, "{m:?}");
    }
}
