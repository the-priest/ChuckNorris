//! A letter and an appointment, written out as files the user's own programs
//! open: with everything filled in, for them to look at and send or keep.

use crate::when;
use base64::Engine;
use jiff::civil::{Date, DateTime, Time};
use jiff::{Timestamp, ToSpan};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Default, Debug)]
pub struct Letter {
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub text: String,
    /// The mail it answers, and those before that one.
    pub answers: Vec<String>,
    pub files: Vec<(String, Vec<u8>)>,
}

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

/// Words of a header: as they are, or coded when they aren't plain letters.
fn coded(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if s.is_ascii() && !s.contains("=?") {
        return s;
    }
    // (each piece at most 75 letters long, and none cut through a letter)
    let (mut out, mut piece) = (Vec::new(), String::new());
    for c in s.chars() {
        if piece.len() + c.len_utf8() > 42 { out.push(std::mem::take(&mut piece)); }
        piece.push(c);
    }
    out.push(piece);
    out.iter().map(|p| format!("=?UTF-8?B?{}?=", b64(p.as_bytes()))).collect::<Vec<_>>().join("\r\n ")
}

/// `Krüger, Anna <a@b.de>` as a header has it.
fn person(who: &str) -> String {
    match who.rsplit_once('<') {
        Some((name, a)) if a.trim_end().ends_with('>') => {
            let (name, a) = (name.trim().trim_matches('"').replace(['"', '\\'], ""), a.trim());
            if name.is_empty() { format!("<{a}") } else if name.is_ascii() { format!("\"{name}\" <{a}") } else { format!("{}\r\n <{a}", coded(&name)) }
        }
        _ => who.trim().to_string(),
    }
}

/// Is there an address in it that a mail could go to?
pub fn reachable(who: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^\s@<>,;]+@[^\s@<>,;]+\.[^\s@<>,;.]+$").expect("valid regex"));
    R.is_match(&crate::boxes::address(who))
}

/// `Krüger, Anna <a@b.de>, c@d.de` → each one (a comma can be part of a name).
pub fn people(s: &str) -> Vec<String> {
    let (mut out, mut one, mut quote) = (Vec::new(), String::new(), false);
    for c in s.chars() {
        match c {
            '"' => { quote = !quote; one.push(c); }
            ';' if !quote => out.push(std::mem::take(&mut one)),
            // (the name before an address goes on over a comma until the address is there)
            ',' if !quote && (one.contains('@') || !s.contains('@')) => out.push(std::mem::take(&mut one)),
            c => one.push(c),
        }
    }
    out.push(one);
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

fn kind(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "pdf" => "application/pdf", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "txt" | "md" | "log" => "text/plain", "csv" => "text/csv",
        "html" | "htm" => "text/html", "ics" => "text/calendar", "zip" => "application/zip", "mp3" => "audio/mpeg", "mp4" => "video/mp4", "json" => "application/json",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document", "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation", "odt" => "application/vnd.oasis.opendocument.text", "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        _ => "application/octet-stream",
    }
}

fn lines(b: &[u8]) -> String {
    let c = b64(b);
    let mut out = String::with_capacity(c.len() + c.len() / 38 + 2);
    for i in (0..c.len()).step_by(76) {
        out.push_str(&c[i..c.len().min(i + 76)]);
        out.push_str("\r\n");
    }
    out
}

impl Letter {
    /// The letter as a file that a mail program opens to be gone on with
    /// (`X-Unsent`), not as a mail that came.
    pub fn eml(&self) -> Vec<u8> {
        let mut h = String::from("X-Unsent: 1\r\n");
        for (name, all) in [("To", &self.to), ("Cc", &self.cc), ("Bcc", &self.bcc)] {
            if !all.is_empty() {
                h.push_str(&format!("{name}: {}\r\n", all.iter().map(|p| person(p)).collect::<Vec<_>>().join(",\r\n ")));
            }
        }
        h.push_str(&format!("Subject: {}\r\n", coded(&self.subject)));
        let ids: Vec<String> = self.answers.iter().filter(|i| !i.is_empty() && !i.contains(char::is_whitespace)).map(|i| format!("<{}>", i.trim_matches(['<', '>']))).collect();
        if let Some(last) = ids.last() {
            h.push_str(&format!("In-Reply-To: {last}\r\nReferences: {}\r\n", ids.join("\r\n ")));
        }
        h.push_str("MIME-Version: 1.0\r\n");
        let text = format!("Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}", lines(self.text.trim_end().replace("\r\n", "\n").replace('\n', "\r\n").as_bytes()));
        if self.files.is_empty() {
            h.push_str(&text);
            return h.into_bytes();
        }
        // (nothing in it can look like the line between the parts: all of it is coded)
        const LINE: &str = "=_chuck_part";
        h.push_str(&format!("Content-Type: multipart/mixed; boundary=\"{LINE}\"\r\n\r\n--{LINE}\r\n{text}"));
        for (name, bytes) in &self.files {
            let name: String = name.chars().filter(|c| !c.is_control() && !matches!(c, '"' | '\\')).collect();
            let safe: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"._-".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            h.push_str(&format!("--{LINE}\r\nContent-Type: {}; name=\"{}\"\r\nContent-Disposition: attachment; filename*=UTF-8''{safe}\r\nContent-Transfer-Encoding: base64\r\n\r\n{}",
                                kind(&name), coded(&name), lines(bytes)));
        }
        h.push_str(&format!("--{LINE}--\r\n"));
        h.into_bytes()
    }

    /// The same for a program that only takes a link.
    pub fn link(&self) -> String {
        let e = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~@".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
        let to = |v: &[String]| v.iter().map(|p| e(&crate::boxes::address(p))).collect::<Vec<_>>().join(",");
        let mut q = vec![format!("subject={}", e(&self.subject))];
        q.extend([("cc", &self.cc), ("bcc", &self.bcc)].iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}={}", to(v))));
        q.push(format!("body={}", e(&self.text.trim_end().replace("\r\n", "\n").replace('\n', "\r\n"))));
        format!("mailto:{}?{}", to(&self.to), q.join("&"))
    }
}

/// A stretch of time, as it's said: `2027-01-15 09:00-11:00`, `friday 14:00`
/// (an hour), `7 january`, `2027-01-15..2027-01-18` (whole days),
/// `2027-01-15 22:00 - 2027-01-16 02:00`. -> (from, to, whole days)
pub fn slot(said: &str, today: Date) -> Option<(DateTime, DateTime, bool)> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)^(|.*?[\s,])(?:(?:at|um|from|von|between|zwischen|ab)\s+)?(\d{1,2})(?:[:.h](\d{2}))?\s*(am|pm|uhr|h)?(?:\s*(?:-|–|—|to|bis|until|and|und)\s*(\d{1,2})(?:[:.h](\d{2}))?\s*(am|pm|uhr|h)?)?$").expect("valid regex"));
    static TWO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(.*\d[:.]\d{2})\s*(?:-|–|—|to|bis|until|\.\.)\s*(\D*\d.*[\s,T]\d{1,2}[:.]\d{2})$").expect("valid regex"));
    static T: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d)T(\d)").expect("valid regex"));
    let s = T.replace_all(said.trim().trim_end_matches(['.', ',', ';']), "$1 $2");
    let s = s.as_ref();
    // from one day into another
    if let Some(c) = TWO.captures(s) {
        if let (Some((a, _, false)), Some((b, _, false))) = (slot(&c[1], today), slot(&c[2], today)) {
            return (a < b).then_some((a, b, false));
        }
    }
    let whole = |s: &str| when::stretch(s, today).filter(|_| !s.trim().is_empty()).and_then(|(a, b)| Some((a.at(0, 0, 0, 0), b.tomorrow().ok()?.at(0, 0, 0, 0), true)));
    if let Some(c) = R.captures(s) {
        let word = |i: usize| c.get(i).map(|m| m.as_str().to_lowercase());
        // (`Jan 15` and `Jan 15-17` are days, not hours)
        let clock = c.get(3).is_some() || word(4).is_some() || c.get(6).is_some() || word(7).is_some() || c.get(5).is_some() && c[1].contains(|c: char| c.is_ascii_digit());
        let time = |h: usize, half: Option<String>| -> Option<Time> {
            let (mut n, m) = (c.get(h)?.as_str().parse::<i8>().ok()?, c.get(h + 1).map_or(Some(0), |m| m.as_str().parse::<i8>().ok())?);
            match half.as_deref() { Some("pm") if n < 12 => n += 12, Some("am") if n == 12 => n = 0, _ => {} }
            if n == 24 && m == 0 { return Some(Time::midnight()); }
            Time::new(n, m, 0, 0).ok()
        };
        if clock {
            let day = c[1].trim().trim_end_matches(',');
            let d = if day.is_empty() { today } else { when::stretch(day, today).filter(|(a, b)| a == b).map(|x| x.0)? };
            // (`9-11 am`: both)
            let half = word(4).or_else(|| word(7).filter(|h| h == "am" || h == "pm" && c[2].parse::<u8>().ok() < c.get(5).and_then(|x| x.as_str().parse::<u8>().ok())));
            let a = d.to_datetime(time(2, half)?);
            let mut b = if c.get(5).is_some() { d.to_datetime(time(5, word(7))?) } else { a + 1.hour() };
            if b <= a { b = b.checked_add(1.day()).ok()?; } // past midnight
            return Some((a, b, false));
        }
    }
    whole(s)
}

/// An appointment as every calendar program takes it.
pub struct Appointment {
    pub title: String,
    pub from: DateTime,
    pub to: DateTime,
    pub whole_days: bool,
    pub place: String,
    pub notes: String,
    /// `FREQ=WEEKLY`, if it comes again.
    pub again: Option<String>,
    /// So long before it the calendar speaks up, in minutes.
    pub remind: Option<i64>,
}

/// `every week`, `every 2 weeks`, `monthly until 2027-06-30` → how calendars say it.
pub fn again(said: &str, today: Date) -> Option<String> {
    let s = said.trim().to_lowercase();
    let up = said.trim().trim_start_matches("RRULE:").to_uppercase();
    if up.starts_with("FREQ=") {
        return crate::cal::Rule::parse(&up).map(|_| up);
    }
    let (s, until) = match s.split_once(" until ") {
        Some((a, u)) => (a.to_string(), format!(";UNTIL={}", when::stretch(u, today)?.1.strftime("%Y%m%dT235959Z"))),
        None => (s, String::new()),
    };
    let s = s.trim_start_matches("every ").trim_start_matches("each ").trim_start_matches("other ").trim();
    let (n, unit) = s.split_once(' ').and_then(|(n, u)| Some((n.parse::<u32>().ok()?, u))).unwrap_or((if said.to_lowercase().contains("every other") { 2 } else { 1 }, s));
    let days = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
    let codes = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let rule = match unit.trim_end_matches('s') {
        "day" | "daily" => "DAILY".to_string(), "week" | "weekly" => "WEEKLY".into(), "month" | "monthly" => "MONTHLY".into(), "year" | "yearly" | "annually" => "YEARLY".into(),
        "weekday" | "workday" => "WEEKLY;BYDAY=MO,TU,WE,TH,FR".into(),
        "biweekly" => return Some(format!("FREQ=WEEKLY;INTERVAL=2{until}")),
        u => format!("WEEKLY;BYDAY={}", codes[days.iter().position(|d| *d == u)?]),
    };
    Some(format!("FREQ={rule}{}{until}", if n > 1 { format!(";INTERVAL={n}") } else { String::new() }))
}

impl Appointment {
    pub fn ics(&self) -> String {
        let t = |s: &str| s.trim().replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n").replace('\r', "");
        let here = when::here();
        let time = |name: &str, d: DateTime| {
            if self.whole_days {
                return format!("{name};VALUE=DATE:{}", d.strftime("%Y%m%d"));
            }
            match here.iana_name() {
                // (what comes again stays at the same hour in summer and winter)
                Some(z) if self.again.is_some() && z != "UTC" => format!("{name};TZID={z}:{}", d.strftime("%Y%m%dT%H%M%S")),
                _ => d.to_zoned_datetime(here.clone()).map_or_else(|_| format!("{name}:{}", d.strftime("%Y%m%dT%H%M%S")), |z| format!("{name}:{}", z.timestamp().strftime("%Y%m%dT%H%M%SZ"))),
            }
        };
        let now = Timestamp::now();
        let mut l = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".into(), "PRODID:-//Chuck//Chuck//EN".into(), "METHOD:PUBLISH".into(), "BEGIN:VEVENT".into(),
                         format!("UID:{}-{}@chuck", now.as_nanosecond(), std::process::id()), format!("DTSTAMP:{}", now.strftime("%Y%m%dT%H%M%SZ")),
                         time("DTSTART", self.from), time("DTEND", self.to), format!("SUMMARY:{}", t(&self.title))];
        for (k, v) in [("LOCATION", &self.place), ("DESCRIPTION", &self.notes)] {
            if !v.trim().is_empty() { l.push(format!("{k}:{}", t(v))); }
        }
        if let Some(r) = &self.again { l.push(format!("RRULE:{r}")); }
        if let Some(m) = self.remind {
            l.extend(["BEGIN:VALARM".into(), "ACTION:DISPLAY".into(), format!("DESCRIPTION:{}", t(&self.title)), format!("TRIGGER:-PT{m}M"), "END:VALARM".into()]);
        }
        l.extend(["END:VEVENT".into(), "END:VCALENDAR".into()]);
        // no line longer than 75 bytes
        let mut out = String::new();
        for x in l {
            let mut n = 0;
            for c in x.chars() {
                if n + c.len_utf8() > 73 { out.push_str("\r\n "); n = 1; }
                out.push(c);
                n += c.len_utf8();
            }
            out.push_str("\r\n");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cal, mime};
    use jiff::civil::date;

    #[test]
    fn a_letter_comes_back_as_it_was_written() {
        let text = "Sehr geehrte Frau Lindner,\n\nder 15. Januar passt – \"gut\".\n\n.\nFrom here on\n";
        let l = Letter { to: vec!["Hausverwaltung Krüger, Anna Lindner <a.lindner@hv.de>".into()], cc: vec!["Bob, B. <b@x.org>".into(), "c@x.org".into()], subject: "Re: Heizungsablesung und Wartung – Terminvorschlag für die Lindenstraße 14, 3. OG".into(),
                         text: text.into(), answers: vec!["a@x".into(), "<b@x>".into()], files: vec![("Schlüssel \"1\".txt".into(), b"hallo\r\n--=_chuck_part--".to_vec()), ("b.pdf".into(), vec![0, 255, 13, 10])], ..Letter::default() };
        let raw = l.eml();
        assert!(raw.is_ascii() && raw.split(|b| *b == b'\n').all(|l| l.len() < 120), "{}", String::from_utf8_lossy(&raw));
        let m = mime::parse(&raw);
        assert_eq!((m.to.as_str(), m.cc.as_str()), ("Hausverwaltung Krüger, Anna Lindner <a.lindner@hv.de>", "\"Bob, B.\" <b@x.org>, c@x.org"));
        assert_eq!((m.subject, m.text), (l.subject.clone(), text.trim_end().to_string()));
        assert_eq!(m.answers, ["a@x", "b@x"]);
        assert_eq!(m.files.iter().map(|f| (f.name.as_str(), f.bytes.len())).collect::<Vec<_>>(), [("Schlüssel 1.txt", 23), ("b.pdf", 4)]);
        // a line that would begin another header can't be slipped in
        let l = Letter { to: vec!["a@b.de".into()], subject: "x\r\nBcc: evil@x.org".into(), text: "t".into(), ..Letter::default() };
        assert!(!String::from_utf8(l.eml()).unwrap().contains("\nBcc"));
        assert_eq!(Letter { to: vec!["Anna <a@b.de>".into()], subject: "a & b".into(), text: "ü\nx".into(), ..Letter::default() }.link(), "mailto:a@b.de?subject=a%20%26%20b&body=%C3%BC%0D%0Ax");
    }

    #[test]
    fn who_it_goes_to() {
        assert_eq!(people("Krüger, Anna <a@b.de>, c@d.de; \"X, Y\" <e@f.de>"), ["Krüger, Anna <a@b.de>", "c@d.de", "\"X, Y\" <e@f.de>"]);
        assert_eq!(people("Anna, Bob"), ["Anna", "Bob"]);
        assert!(reachable("Anna <a@b.de>") && reachable("a.b+c@d-e.co.uk") && !reachable("Anna") && !reachable("a@b") && !reachable("a@b.de.") && !reachable("a b@c.de"));
    }

    #[test]
    fn a_time_as_it_is_said() {
        let t = date(2026, 12, 23); // a Wednesday
        let at = |d: Date, h, m| d.at(h, m, 0, 0);
        let (j15, j16) = (date(2027, 1, 15), date(2027, 1, 16));
        for (s, a, b) in [("2027-01-15 09:00-11:00", at(j15, 9, 0), at(j15, 11, 0)), ("2027-01-15T09:00", at(j15, 9, 0), at(j15, 10, 0)), ("15 January 2027, 9-11", at(j15, 9, 0), at(j15, 11, 0)),
                          ("15 January from 9 to 11 am", at(j15, 9, 0), at(j15, 11, 0)), ("15.1.2027 9 Uhr", at(j15, 9, 0), at(j15, 10, 0)), ("friday 2:30pm - 4pm", at(date(2026, 12, 25), 14, 30), at(date(2026, 12, 25), 16, 0)),
                          ("tomorrow 14:00", at(date(2026, 12, 24), 14, 0), at(date(2026, 12, 24), 15, 0)), ("2027-01-15 22:00-02:00", at(j15, 22, 0), at(j16, 2, 0)), ("2027-01-15 22:00-24:00", at(j15, 22, 0), at(j16, 0, 0)),
                          ("2027-01-15 22:00 - 2027-01-16 02:00", at(j15, 22, 0), at(j16, 2, 0)), ("18:15", at(t, 18, 15), at(t, 19, 15)), ("15 January 11-1 pm", at(j15, 11, 0), at(j15, 13, 0))] {
            assert_eq!(slot(s, t), Some((a, b, false)), "{s}");
        }
        for (s, a, b) in [("2027-01-15", j15, j16), ("15 January", j15, j16), ("Jan 15", j15, j16), ("2027-01-15..2027-01-18", j15, date(2027, 1, 19))] {
            assert_eq!(slot(s, t), Some((at(a, 0, 0), at(b, 0, 0), true)), "{s}");
        }
        for s in ["", "dentist", "dentist 9:00", "2027-01-15 25:00", "2027-01-15 09:71"] {
            assert_eq!(slot(s, t), None, "{s}");
        }
    }

    #[test]
    fn an_appointment_comes_back_as_it_was_written() {
        let t = date(2026, 12, 23);
        for (s, r) in [("every week", "FREQ=WEEKLY"), ("weekly", "FREQ=WEEKLY"), ("every 2 weeks", "FREQ=WEEKLY;INTERVAL=2"), ("every other week", "FREQ=WEEKLY;INTERVAL=2"), ("every friday", "FREQ=WEEKLY;BYDAY=FR"), ("monthly", "FREQ=MONTHLY"),
                       ("every year", "FREQ=YEARLY"), ("every weekday until 2027-01-31", "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR;UNTIL=20270131T235959Z"), ("FREQ=DAILY;COUNT=3", "FREQ=DAILY;COUNT=3")] {
            assert_eq!(again(s, t).as_deref(), Some(r), "{s}");
        }
        assert!(again("sometimes", t).is_none());
        let (from, to, whole_days) = slot("2027-01-15 09:00-11:00", t).unwrap();
        let mut a = Appointment { title: "Heizung, Wartung; Krüger".into(), from, to, whole_days, place: "Lindenstraße 14\n3. OG".into(), notes: "Zugang zum Keller und zum Badezimmer bereithalten, dauert etwa 45 Minuten".into(), again: None, remind: Some(60) };
        for again in [None, Some("FREQ=WEEKLY;COUNT=2".to_string())] {
            a.again = again;
            let e = cal::between(&cal::read(&a.ics(), ""), date(2027, 1, 1), date(2027, 2, 1));
            assert_eq!((e.len(), e[0].start, e[0].end, e[0].title.as_str(), e[0].place.as_str(), e[0].notes == a.notes), (1 + usize::from(a.again.is_some()), from, to, a.title.as_str(), a.place.as_str(), true), "{}", a.ics());
        }
        let (from, to, whole_days) = slot("2027-01-15..2027-01-16", t).unwrap();
        let e = cal::between(&cal::read(&Appointment { from, to, whole_days, again: None, ..a }.ics(), ""), date(2027, 1, 1), date(2027, 2, 1));
        assert!(e[0].all_day && e[0].start.date() == date(2027, 1, 15) && e[0].end.date() == date(2027, 1, 17));
    }
}
