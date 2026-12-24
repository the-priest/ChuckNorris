//! When something was written. What a page says about today is worth as much
//! as its date, so every result and every page comes with it, and with how
//! long ago that was: nobody reading has to do the sum.

use regex::Regex;
use std::sync::OnceLock;

/// A day (and, when it is given, a time), as it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct When {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub time: Option<(u32, u32)>,
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// Which month a word names (a whole word: "marble" is none).
fn month(w: &str) -> Option<u32> {
    const LONG: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    let w = w.to_lowercase();
    MONTHS.iter().zip(LONG).position(|(short, long)| w == *short || w == long || w == "sept" && *short == "sep").map(|i| i as u32 + 1)
}

/// Days since 1970-01-01.
fn days(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(if m <= 2 { y - 1 } else { y });
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (i64::from(m) + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((yoe + era * 400 + i64::from(m <= 2)) as i32, m, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

/// Today, as a day since 1970 (UTC: a day off at most, near midnight).
pub fn today() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 86_400)
}

/// The date of a day since 1970.
pub fn day(z: i64) -> When {
    let (year, month, day) = civil(z);
    When { year, month, day, time: None }
}

impl When {
    fn new(year: i32, month: u32, day: u32, time: Option<(u32, u32)>) -> Option<When> {
        ((1970..=2200).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day)).then_some(When { year, month, day, time })
    }

    pub fn day_number(&self) -> i64 {
        days(self.year, self.month, self.day)
    }

    /// `2026-12-18, 4 days ago`.
    pub fn told(&self, today: i64) -> String {
        let at = self.time.filter(|t| *t != (0, 0)).map(|(h, m)| format!(" {h:02}:{m:02}")).unwrap_or_default();
        let ago = match today - self.day_number() {
            i64::MIN..=-2 => String::new(), // (a date to come)
            -1 | 0 => ", today".into(),
            1 => ", yesterday".into(),
            n @ 2..=60 => format!(", {n} days ago"),
            n @ 61..=729 => format!(", {} months ago", n / 30),
            n => format!(", {} years ago", n / 365),
        };
        format!("{:04}-{:02}-{:02}{at}{ago}", self.year, self.month, self.day)
    }
}

/// The moment a page or an engine gives, in any of the ways they write it:
/// `2026-12-18T09:30:00+01:00`, `Fri, 18 Dec 2026 09:30:00 GMT`,
/// `December 18, 2026`, `1797586200`.
pub fn parse(s: &str) -> Option<When> {
    let s = s.trim();
    if (s.len() == 10 || s.len() == 13) && s.bytes().all(|b| b.is_ascii_digit()) {
        let secs = s[..10].parse::<i64>().ok()?;
        let (y, m, d) = civil(secs.div_euclid(86_400));
        let t = secs.rem_euclid(86_400) as u32;
        return When::new(y, m, d, Some((t / 3600, t % 3600 / 60)));
    }
    static ISO: OnceLock<Regex> = OnceLock::new();
    static TIME: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = ISO.get_or_init(|| Regex::new(r"^(\d{4})-?(\d{2})-?(\d{2})(?:[T ](\d{2}):(\d{2})|\D|$)").unwrap()).captures(s) {
        let n = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<u32>().ok());
        return When::new(n(1)? as i32, n(2)?, n(3)?, n(4).zip(n(5)));
    }
    let (_, w) = all_in(s).into_iter().find(|(_, w)| w.year != 0)?;
    let time = TIME.get_or_init(|| Regex::new(r"\b(\d{1,2}):(\d{2})\b").unwrap()).captures(s)
        .and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?))).filter(|(h, m)| *h < 24 && *m < 60);
    When::new(w.year, w.month, w.day, time)
}

/// Every date a text names, as it is written there. A year of 0: none was given.
pub fn all_in(text: &str) -> Vec<(String, When)> {
    static R: OnceLock<Regex> = OnceLock::new();
    // (only a month's own name: any other word would swallow the number after it)
    const M: &str = "jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?";
    let r = R.get_or_init(|| Regex::new(&r"(?xi)
        \b(?P<y>\d{4})-(?P<m>\d{2})-(?P<d>\d{2})
        | \b(?P<d2>\d{1,2})(?:st|nd|rd|th|\.)?\s+(?:of\s+)?(?P<n2>MONTH)\b\.?(?:,?\s+(?P<y2>\d{4})\b)?
        | \b(?P<n3>MONTH)\.?\s+(?P<d3>\d{1,2})(?:st|nd|rd|th)?\b(?:,?\s+(?P<y3>\d{4})\b)?
        | \b(?P<d4>\d{1,2})[./](?P<m4>\d{1,2})[./](?P<y4>\d{4})\b".replace("MONTH", M)).unwrap());
    let mut out = Vec::new();
    for c in r.captures_iter(text) {
        let n = |k: &str| c.name(k).and_then(|m| m.as_str().parse::<u32>().ok());
        let w = |k: &str| c.name(k).and_then(|m| month(m.as_str()));
        let (y, m, d) = if let (Some(y), Some(m), Some(d)) = (n("y"), n("m"), n("d")) { (y, m, d) }
            else if let (Some(m), Some(d)) = (w("n2"), n("d2")) { (n("y2").unwrap_or(0), m, d) }
            else if let (Some(m), Some(d)) = (w("n3"), n("d3")) { (n("y3").unwrap_or(0), m, d) }
            else if let (Some(a), Some(b), Some(y)) = (n("d4"), n("m4"), n("y4")) { if b > 12 { (y, a, b) } else { (y, b, a) } }
            else { continue };
        if (1..=12).contains(&m) && (1..=31).contains(&d) {
            out.push((c[0].trim().to_string(), When { year: y as i32, month: m, day: d, time: None }));
        }
    }
    out
}

/// The days of the week from Monday, and the months, as eight languages write them
/// (English, German, French, Spanish, Italian, Dutch, Portuguese, Polish).
const WEEK: [&str; 7] = ["monday|mon|montag|lundi|lunes|lunedì|maandag|segunda-feira|poniedziałek", "tuesday|tues|tue|dienstag|mardi|martes|martedì|dinsdag|terça-feira|wtorek",
    "wednesday|wed|mittwoch|mercredi|miércoles|mercoledì|woensdag|quarta-feira|środa", "thursday|thurs|thur|thu|donnerstag|jeudi|jueves|giovedì|donderdag|quinta-feira|czwartek",
    "friday|fri|freitag|vendredi|viernes|venerdì|vrijdag|sexta-feira|piątek", "saturday|sat|samstag|sonnabend|samedi|sábado|sabato|zaterdag|sobota",
    "sunday|sun|sonntag|dimanche|domingo|domenica|zondag|niedziela"];
const YEAR: [&str; 12] = ["january|januar|jänner|janvier|enero|gennaio|januari|janeiro|stycznia|jan", "february|februar|février|febrero|febbraio|februari|fevereiro|lutego|feb",
    "march|märz|mars|marzo|maart|março|marca|mar", "april|avril|abril|aprile|kwietnia|apr", "may|mai|mayo|maggio|mei|maio|maja", "june|juni|juin|junio|giugno|junho|czerwca|jun",
    "july|juli|juillet|julio|luglio|julho|lipca|jul", "august|août|agosto|augustus|sierpnia|aug", "september|septembre|septiembre|settembre|setembro|września|sept|sep",
    "october|oktober|octobre|octubre|ottobre|outubro|października|oct|okt", "november|novembre|noviembre|novembro|listopada|nov",
    "december|dezember|décembre|diciembre|dicembre|dezembro|grudnia|dec|dez"];
const DAY_NAMES: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// Which day of the week, Monday 0.
fn weekday(z: i64) -> usize {
    (z + 3).rem_euclid(7) as usize
}

fn long(m: u32, y: i32) -> u32 {
    match m { 2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29, 2 => 28, 4 | 6 | 9 | 11 => 30, _ => 31 }
}

/// The lines of a text that name a day of the week, each with the one before and after it. A code base of fifty thousand
/// lines has hardly any, and looking for dates in all of it took a third of the time of writing it down.
fn that_name_a_day(text: &str) -> String {
    static NAMES: OnceLock<std::collections::HashSet<&str>> = OnceLock::new();
    let names = NAMES.get_or_init(|| WEEK.iter().flat_map(|w| w.split('|')).map(|n| n.split('-').next().unwrap_or(n)).chain(["mo", "di", "mi", "do", "fr", "sa", "so"]).collect());
    let named = |l: &str| l.split(|c: char| !c.is_alphabetic()).any(|w| (2..=14).contains(&w.len()) && names.contains(w.to_lowercase().as_str()));
    let lines: Vec<&str> = text.lines().collect();
    let (mut out, mut next) = (String::new(), 0);
    for (i, _) in lines.iter().enumerate().filter(|(_, l)| named(l)) {
        if i > next + 1 {
            out.push_str("\n;\n"); // (what is left out between two keeps them apart)
        }
        for l in &lines[next.max(i.saturating_sub(1))..lines.len().min(i + 2)] {
            out.push_str(l);
            out.push('\n');
        }
        next = next.max(i + 2);
    }
    out
}

/// Where a text gives a day of the week with a date that doesn't fall on it
/// ("Friday, 9 January 2027": a Saturday), and days no month has. A date
/// without a year is in one the text names, else the nearest to `today`.
pub fn wrong_weekdays(text: &str, today: i64) -> Vec<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    static NAMED: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| {
        let (w, m) = (WEEK.join("|"), YEAR.join("|"));
        let date = |n: u8| format!(r"(?:(?P<y{n}>\d{{4}})-(?P<m{n}>\d{{1,2}})-(?P<d{n}>\d{{1,2}})|(?P<a{n}>\d{{1,2}})(?:st|nd|rd|th|er|\.|º)?\s+(?:of\s+|de\s+)?(?P<n{n}>{m})\b\.?(?:,?\s+(?:de\s+)?(?P<z{n}>\d{{4}})\b)?\
            |(?P<o{n}>{m})\.?\s+(?P<b{n}>\d{{1,2}})(?:st|nd|rd|th)?\b(?:,?\s+(?P<x{n}>\d{{4}})\b)?|(?P<e{n}>\d{{1,2}})(?P<s{n}>[./])(?P<f{n}>\d{{1,2}})[./](?P<g{n}>\d{{4}})\b)").replace("\\\n            ", "");
        Regex::new(&format!(r"(?i)(?:\b(?P<w1>{w})\b[,.]*\s+(?:(?:the|den|dem|der|le|el|il|dia|día|dnia)\s+)?{}|{}\s*\((?P<w2>{w})\)|\b(?P<w3>mo|di|mi|do|fr|sa|so)[.,]+\s*(?P<e3>\d{{1,2}})\.(?P<f3>\d{{1,2}})\.(?P<g3>\d{{4}}))", date(1), date(2))).unwrap()
    });
    let named = NAMED.get_or_init(|| Regex::new(r"\b(?:19|20)\d{2}\b").unwrap());
    let place = |names: &[&str], w: &str| names.iter().position(|n| n.split('|').any(|n| n == w));
    let mut out: Vec<String> = Vec::new();
    for c in r.captures_iter(&that_name_a_day(text)) {
        let k = if c.name("w1").is_some() { "1" } else if c.name("w2").is_some() { "2" } else { "3" };
        let word = |n: &str| c.name(&format!("{n}{k}")).map(|m| m.as_str().to_lowercase());
        let num = |n: &str| if k == "3" && !"efg".contains(n) { None } else { word(n).and_then(|t| t.parse::<u32>().ok()) };
        let text_of = |n: &str| if k == "3" { None } else { word(n) };
        let said = word("w").and_then(|w| place(&WEEK, &w).or_else(|| ["mo", "di", "mi", "do", "fr", "sa", "so"].iter().position(|d| *d == w)));
        let Some(said) = said else { continue };
        // (9/1/2027 is January in one country and September in another: either will do)
        let mut readings: Vec<(Option<u32>, u32, u32)> = Vec::new();
        if let (Some(y), Some(m), Some(d)) = (num("y"), num("m"), num("d")) {
            readings.push((Some(y), m, d));
        } else if let (Some(d), Some(m)) = (num("a"), text_of("n").and_then(|m| place(&YEAR, &m))) {
            readings.push((num("z"), m as u32 + 1, d));
        } else if let (Some(m), Some(d)) = (text_of("o").and_then(|m| place(&YEAR, &m)), num("b")) {
            readings.push((num("x"), m as u32 + 1, d));
        } else if let (Some(a), Some(b), Some(y)) = (num("e"), num("f"), num("g")) {
            readings.push((Some(y), b, a));
            if text_of("s").as_deref() == Some("/") {
                readings.push((Some(y), a, b));
            }
        }
        readings.retain(|r| (1..=12).contains(&r.1) && r.2 >= 1);
        let mut days_of: Vec<(i32, i64, u32, u32)> = Vec::new();
        for (y, m, d) in readings {
            let this = day(today).year;
            let mut years: Vec<i32> = y.map(|y| vec![y as i32]).unwrap_or_else(|| {
                let mut n: Vec<i32> = named.find_iter(text).filter_map(|m| m.as_str().parse().ok()).collect();
                n.sort_unstable();
                n.dedup();
                n
            });
            if years.is_empty() {
                // (what is written is mostly about what comes)
                years = (this - 1..=this + 1).filter(|y| (-90..275).contains(&(days(*y, m, d) - today))).collect();
            }
            days_of.extend(years.into_iter().map(|y| (y, days(y, m, d), m, d)));
        }
        let what = c[0].trim().trim_end_matches([',', '.']);
        if days_of.is_empty() || days_of.iter().any(|x| x.3 <= long(x.2, x.0) && weekday(x.1) == said) {
            continue;
        }
        let (y, z, m, d) = *days_of.iter().min_by_key(|x| (x.1 - today).abs()).expect("not empty");
        out.push(if d > long(m, y) { format!("\"{what}\": that month has {} days", long(m, y)) }
                 else { format!("\"{what}\": {y}-{m:02}-{d:02} is a {}", DAY_NAMES[weekday(z)]) });
    }
    out.dedup();
    out.truncate(4);
    out
}

/// When a page says it was written, and last changed: from what it tells
/// machines (its meta tags, its JSON-LD), else the first `<time>` in it.
pub fn of_page(raw: &str) -> (Option<When>, Option<When>) {
    static META: OnceLock<Regex> = OnceLock::new();
    static ATTR: OnceLock<Regex> = OnceLock::new();
    static LD: OnceLock<Regex> = OnceLock::new();
    static TIME: OnceLock<Regex> = OnceLock::new();
    let raw = crate::html::cut(raw, 1_500_000);
    let (mut made, mut changed) = (None, None);
    let attr = ATTR.get_or_init(|| Regex::new(r#"(?is)\b(name|property|itemprop|content)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).unwrap());
    for m in META.get_or_init(|| Regex::new(r"(?is)<meta\b[^>]{0,2000}>").unwrap()).find_iter(raw) {
        let (mut name, mut value) = (String::new(), String::new());
        for a in attr.captures_iter(m.as_str()) {
            let v = a.get(2).or(a.get(3)).map_or("", |m| m.as_str());
            if a[1].eq_ignore_ascii_case("content") { value = v.to_string() } else { name = v.to_lowercase() }
        }
        kept(&name, &value, &mut made, &mut changed);
    }
    for c in LD.get_or_init(|| Regex::new(r#""(datePublished|dateModified|uploadDate)"\s*:\s*"([^"]{4,40})""#).unwrap()).captures_iter(raw) {
        kept(&c[1].to_lowercase(), &c[2], &mut made, &mut changed);
    }
    if made.is_none() && changed.is_none() {
        let times: Vec<When> = TIME.get_or_init(|| Regex::new(r#"(?is)<time\b[^>]*\bdatetime\s*=\s*["']([^"']{4,40})["']"#).unwrap())
            .captures_iter(raw).filter_map(|c| parse(&c[1])).collect();
        // (a list of things has a day for each: none of them is the page's own)
        let days: std::collections::HashSet<i64> = times.iter().map(When::day_number).collect();
        made = times.first().copied().filter(|_| days.len() == 1 || times.len() <= 2);
    }
    (made, changed)
}

/// One of a page's own labels, if it is a date's.
pub(crate) fn kept(name: &str, value: &str, made: &mut Option<When>, changed: &mut Option<When>) {
    let flat: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
    let to = match flat.as_str() {
        "articlepublishedtime" | "ogpublishedtime" | "ogarticlepublishedtime" | "datepublished" | "uploaddate" | "pubdate" | "publishdate" | "publisheddate"
            | "publicationdate" | "date" | "dcdate" | "dcdateissued" | "dctermscreated" | "dctermsdate" | "dctermsissued" | "sailthrudate" | "parselypubdate"
            | "citationpublicationdate" | "citationdate" | "articlepublished" | "cxenseparsepublishtime" => made,
        "articlemodifiedtime" | "ogupdatedtime" | "datemodified" | "lastmodified" | "dctermsmodified" | "revised" | "articleupdated" => changed,
        _ => return,
    };
    if to.is_none() {
        *to = parse(value);
    }
}

/// `written 2026-12-18, 4 days ago; changed 2026-12-20, 2 days ago`.
pub fn told(made: Option<When>, changed: Option<When>, today: i64) -> Option<String> {
    let changed = changed.filter(|c| made.is_none_or(|m| c.day_number() > m.day_number()));
    let parts: Vec<String> = made.map(|w| format!("written {}", w.told(today))).into_iter()
        .chain(changed.map(|w| format!("changed {}", w.told(today)))).collect();
    (!parts.is_empty()).then(|| parts.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weekday_that_doesnt_fit_its_date_is_seen() {
        let today = days(2026, 12, 23); // a Wednesday
        let f = |t: &str| wrong_weekdays(t, today);
        for ok in ["Wednesday, 23 December 2026", "Mittwoch, den 23. Dezember 2026", "Mi., 23.12.2026", "mercredi 23 décembre 2026", "Wed, Dec 23, 2026", "Wednesday 2026-12-23", "23 December 2026 (Wednesday)",
                   "Saturday, the 9th of January", "Thursday, 7 January", "Monday, 4/1/2027 and Thursday, 4/1/2027 are both right", "miércoles, 23 de diciembre de 2026", "Monday morning, 12 people", "Sun 1.2.3",
                   "In 2015, on Friday, 9 January, two men", "Friday 12:30", "may 5 come on Sunday", "Tuesday 29 February 2028"] {
            assert_eq!(f(ok), Vec::<String>::new(), "{ok}");
        }
        assert_eq!(f("Next meeting: Friday, 9 January, 10:00."), ["\"Friday, 9 January\": 2027-01-09 is a Saturday"]);
        assert_eq!(f("Minutes, 5 January 2027. Next: Friday, the 9th of January."), ["\"Friday, the 9th of January\": 2027-01-09 is a Saturday"]);
        assert_eq!(f("Montag, 24. Dezember 2026"), ["\"Montag, 24. Dezember 2026\": 2026-12-24 is a Thursday"]);
        assert_eq!(f("Mo, 24.12.2026"), ["\"Mo, 24.12.2026\": 2026-12-24 is a Thursday"]);
        assert_eq!(f("due 2027-03-01 (Tuesday)"), ["\"2027-03-01 (Tuesday)\": 2027-03-01 is a Monday"]);
        assert_eq!(f("Monday, February 29, 2027"), ["\"Monday, February 29, 2027\": that month has 28 days"]);
        assert_eq!(f("domenica 27 dicembre 2026, lunedì 27 dicembre 2026").len(), 1);
        // over two lines, on the first and the last of many, and not made of two that are far from each other
        let code = "let x = 9; // January\n".repeat(400);
        assert_eq!(f(&format!("on FRIDAY,\n9 January 2027\n{code}2027-03-01\n(Tuesday)")), ["\"FRIDAY,\n9 January 2027\": 2027-01-09 is a Saturday", "\"2027-03-01\n(Tuesday)\": 2027-03-01 is a Monday"]);
        assert_eq!(f(&format!("see you Friday,\n\n{code}\n9 January 2027 (soon)\n")), Vec::<String>::new());
    }

    #[test]
    fn every_way_a_date_is_written() {
        let d = |y, m, d, t| Some(When { year: y, month: m, day: d, time: t });
        assert_eq!(parse("2026-12-18T09:30:00+01:00"), d(2026, 12, 18, Some((9, 30))));
        assert_eq!(parse("Fri, 18 Dec 2026 09:30:00 GMT"), d(2026, 12, 18, Some((9, 30))));
        assert_eq!(parse("December 18, 2026"), d(2026, 12, 18, None));
        assert_eq!(parse("18. December 2026"), d(2026, 12, 18, None));
        assert_eq!(parse("20261218"), d(2026, 12, 18, None));
        assert_eq!(parse("1797586200"), d(2026, 12, 18, Some((9, 30))));
        assert_eq!(parse("1797586200000"), d(2026, 12, 18, Some((9, 30))));
        assert_eq!(parse("18.12.2026"), d(2026, 12, 18, None));
        for not in ["", "yesterday", "v2.10.2", "0000-00-00", "12 months", "may 2026 be good"] {
            assert_eq!(parse(not), None, "{not}");
        }
        for z in [-1, 0, 59, 60, 11_016, 20_805, 47_540] {
            let (y, m, d) = civil(z);
            assert_eq!(days(y, m, d), z);
        }
    }

    #[test]
    fn how_long_ago() {
        let today = days(2026, 12, 22);
        let t = |s: &str| parse(s).unwrap().told(today);
        assert_eq!(t("2026-12-18"), "2026-12-18, 4 days ago");
        assert_eq!(t("2026-12-22T07:05:00Z"), "2026-12-22 07:05, today");
        assert_eq!(t("2026-12-21"), "2026-12-21, yesterday");
        assert_eq!(t("2025-12-20"), "2025-12-20, 12 months ago");
        assert_eq!(t("2019-01-01"), "2019-01-01, 7 years ago");
        assert_eq!(t("2027-03-01"), "2027-03-01");
    }

    #[test]
    fn a_page_says_when_it_was_written() {
        let today = days(2026, 12, 22);
        let page = r#"<head><meta content="2026-12-18T09:30:00Z" property="article:published_time"><meta name='viewport' content='width=1'>
            <script type="application/ld+json">{"@type":"NewsArticle","datePublished":"2026-12-18","dateModified":"2026-12-20T10:00:00Z"}</script></head>
            <time datetime="2020-01-01">old</time>"#;
        let (a, b) = of_page(page);
        assert_eq!(told(a, b, today).unwrap(), "written 2026-12-18 09:30, 4 days ago; changed 2026-12-20 10:00, 2 days ago");
        let (a, b) = of_page(r#"<p>By Ann</p><time class="x" datetime="2026-12-01">1 December</time>"#);
        assert_eq!(told(a, b, today).unwrap(), "written 2026-12-01, 21 days ago");
        let (a, b) = of_page(r#"<time datetime="2026-12-01">a</time><time datetime="2026-12-02">b</time><time datetime="2026-12-09">c</time>"#);
        assert_eq!(told(a, b, today), None, "a list");
        let (a, b) = of_page("<p>nothing</p>");
        assert_eq!(told(a, b, today), None);
    }

    #[test]
    fn dates_in_words() {
        let got: Vec<(String, u32, u32, i32)> = all_in("On 14 December the vote passed; Dec 9, 2026 it failed. Section 4 may not, 3 apples, 2026-01-05, 7/31/2026, the 2nd of June.")
            .into_iter().map(|(s, w)| (s, w.month, w.day, w.year)).collect();
        assert_eq!(got.iter().map(|g| (g.1, g.2, g.3)).collect::<Vec<_>>(), [(12, 14, 0), (12, 9, 2026), (5, 4, 0), (1, 5, 2026), (7, 31, 2026), (6, 2, 0)], "{got:?}");
    }
}
