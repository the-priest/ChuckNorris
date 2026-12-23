//! Days and times as mail and calendars write them, and as a person says them.

use jiff::civil::{Date, DateTime, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};

pub fn here() -> TimeZone {
    TimeZone::system()
}

pub fn today() -> Date {
    ZonedDateTime::now().date()
}

pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

pub fn weekday(d: Weekday) -> &'static str {
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][d.to_monday_zero_offset() as usize]
}

/// `Thu 7 Jan 2027`
pub fn day(d: Date) -> String {
    format!("{} {} {} {}", weekday(d.weekday()), d.day(), MONTHS[d.month() as usize - 1], d.year())
}

pub fn at(seconds: i64) -> Option<ZonedDateTime> {
    Timestamp::from_second(seconds).ok().map(|t| t.to_zoned_datetime(here()))
}

/// `Mon 21 Dec 2026 15:00`, in the time of this computer.
pub fn stamp(seconds: i64) -> String {
    match at(seconds).filter(|_| seconds != 0) {
        Some(z) => format!("{} {:02}:{:02}", day(z.date()), z.hour(), z.minute()),
        None => "no date".into(),
    }
}

/// When a mail says it was sent, however carelessly it says it.
pub fn sent(v: &str) -> Option<i64> {
    let v = v.split('(').next().unwrap_or("").replace(',', " ");
    let (mut d, mut m, mut y, mut time, mut zone) = (None, None, None, None, 0i64);
    for w in v.split_whitespace() {
        let n = w.parse::<i64>().ok();
        if let Some(t) = w.contains(':').then(|| w.split(':').map(|x| x.parse::<i64>().ok()).collect::<Option<Vec<_>>>()).flatten() {
            time = Some(t);
        } else if let Some(s) = w.strip_prefix(['+', '-']).filter(|s| s.len() == 4 && time.is_some()) {
            let z = s.parse::<i64>().ok()?;
            zone = (z / 100 * 60 + z % 100) * if w.starts_with('-') { -60 } else { 60 };
        } else if let Some(i) = w.is_ascii().then(|| MONTHS.iter().position(|m| w.len() >= 3 && w[..3].eq_ignore_ascii_case(m))).flatten().filter(|_| m.is_none()) {
            m = Some(i as i8 + 1);
        } else if let (Some(n), None) = (n, d) {
            d = Some(n);
        } else if let (Some(n), None) = (n, y) {
            y = Some(match n { 0..=69 => 2000 + n, 70..=99 => 1900 + n, _ => n });
        } else if time.is_some() {
            zone = match w.to_ascii_uppercase().as_str() { "EST" => -5, "EDT" => -4, "CST" => -6, "CDT" => -5, "MST" => -7, "MDT" => -6, "PST" => -8, "PDT" => -7,
                                                           "CET" | "BST" => 1, "CEST" | "EET" => 2, "JST" => 9, _ => 0 } * 3600;
        }
    }
    // (`2026-12-21T15:00:00Z`)
    if m.is_none() {
        return v.trim().parse::<Timestamp>().ok().map(|t| t.as_second());
    }
    let t = time.unwrap_or_default();
    let get = |i: usize| t.get(i).copied().unwrap_or(0);
    let date = Date::new(i16::try_from(y?).ok()?, m?, i8::try_from(d?).ok()?).ok()?;
    let days = TimeZone::UTC.to_timestamp(date.at(0, 0, 0, 0)).ok()?.as_second();
    Some(days + get(0) * 3600 + get(1) * 60 + get(2).min(59) - zone)
}

/// A stretch of days, as the user or the agent says it: `next week`, `january`,
/// `2027-01-07..2027-01-15`, `friday`, `next 30 days`. Both ends belong to it.
pub fn stretch(said: &str, today: Date) -> Option<(Date, Date)> {
    let s = said.trim().trim_start_matches("in ").trim_start_matches("on ").to_lowercase();
    if s.is_empty() {
        return Some((today, today + 13.days()));
    }
    let monday = today - i64::from(today.weekday().to_monday_zero_offset()).days();
    let month = |d: Date| (d.first_of_month(), d.last_of_month());
    let one = |d: Date| (d, d);
    match s.as_str() {
        "today" => return Some(one(today)),
        "tomorrow" => return Some(one(today + 1.day())),
        "yesterday" => return Some(one(today - 1.day())),
        "this week" | "week" => return Some((today, monday + 6.days())),
        "next week" => return Some((monday + 7.days(), monday + 13.days())),
        "last week" => return Some((monday - 7.days(), monday - 1.day())),
        "weekend" | "this weekend" => return Some((monday + 5.days(), monday + 6.days())),
        "this month" | "month" => return Some((today, today.last_of_month())),
        "next month" => return Some(month(today.last_of_month() + 1.day())),
        "last month" => return Some(month(today.first_of_month() - 1.day())),
        "this year" => return Some((today, today.last_of_year())),
        "next year" => return Some(((today.last_of_year() + 1.day()), (today.last_of_year() + 1.day()).last_of_year())),
        _ => {}
    }
    if let Some((a, b)) = s.split_once("..").or_else(|| s.split_once(" to ")).or_else(|| s.split_once(" until ")).or_else(|| s.split_once(" – ")).or_else(|| s.split_once(" - ")) {
        let (a, b) = (stretch(a.trim_start_matches("from "), today).filter(|_| !a.trim().is_empty())?, stretch(b, today).filter(|_| !b.trim().is_empty())?);
        return (a.0 <= b.1).then_some((a.0, b.1));
    }
    let s = match s.strip_prefix("past ") { Some(u) if !u.contains(' ') => format!("past 1 {u}"), _ => s };
    let w: Vec<&str> = s.split_whitespace().collect();
    if let [way @ ("next" | "last" | "past"), n, unit] = w[..] {
        let n: i64 = n.parse().ok().filter(|n| (1..=5000).contains(n))?;
        let span = match unit.trim_end_matches('s') { "day" => n.days(), "week" => n.weeks(), "month" => n.months(), "year" => n.years(), _ => return None };
        return Some(if way == "next" { (today, today + span) } else { (today - span, today) });
    }
    let name = |w: &str, all: &[&str]| all.iter().position(|m| w == *m || w == &m[..3]);
    if let Some(d) = w.last().filter(|_| w.len() == 1 || w.len() == 2 && matches!(w[0], "next" | "this")).and_then(|w| name(w, &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"])) {
        let ahead = (d as i64 - i64::from(today.weekday().to_monday_zero_offset())).rem_euclid(7);
        return Some(one(today + ahead.days()));
    }
    // a month, with or without its year: the next one there is
    if let Some(m) = name(w[0], &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"]).filter(|_| w.len() == 1 || w.len() == 2 && w[1].len() == 4) {
        let m = m as i8 + 1;
        let y = match w.get(1) { Some(y) => y.parse().ok()?, None if m < today.month() => today.year() + 1, None => today.year() };
        return Date::new(y, m, 1).ok().map(month);
    }
    if let Ok(d) = s.parse::<Date>() {
        return Some(one(d));
    }
    // `7 january`, `7.1.2027`
    let said = |y: i16| chuck_web::dates::parse(&if y == 0 { s.clone() } else { format!("{s} {y}") }).and_then(|d| Date::new(d.year as i16, d.month as i8, d.day as i8).ok());
    said(0).or_else(|| said(today.year()).map(|d| if d < today { said(today.year() + 1).unwrap_or(d) } else { d })).map(one)
}

/// A time zone by the name a calendar gives it.
pub fn zone(name: &str) -> Option<TimeZone> {
    let name = name.trim().trim_matches('"');
    if matches!(name, "" | "floating") {
        return None;
    }
    if name.eq_ignore_ascii_case("utc") || name == "Z" {
        return Some(TimeZone::UTC);
    }
    // (`/mozilla.org/20050126_1/Europe/Berlin`)
    let mut rest = name.trim_start_matches('/');
    loop {
        if let Ok(z) = TimeZone::get(rest) {
            return Some(z);
        }
        match rest.split_once('/') { Some((_, r)) => rest = r, None => break }
    }
    // as Windows calls them
    let iana = match name.trim_end_matches(" Standard Time") {
        "W. Europe" => "Europe/Berlin", "Central Europe" => "Europe/Budapest", "Central European" => "Europe/Warsaw", "Romance" => "Europe/Paris", "GMT" => "Europe/London",
        "Greenwich" => "Atlantic/Reykjavik", "E. Europe" => "Europe/Chisinau", "FLE" => "Europe/Kiev", "GTB" => "Europe/Bucharest", "Turkey" => "Europe/Istanbul", "Russian" => "Europe/Moscow",
        "Eastern" => "America/New_York", "Central" => "America/Chicago", "Mountain" => "America/Denver", "US Mountain" => "America/Phoenix", "Pacific" => "America/Los_Angeles",
        "Atlantic" => "America/Halifax", "E. South America" => "America/Sao_Paulo", "Argentina" => "America/Buenos_Aires", "South Africa" => "Africa/Johannesburg", "Egypt" => "Africa/Cairo",
        "Israel" => "Asia/Jerusalem", "Arabian" => "Asia/Dubai", "Arab" => "Asia/Riyadh", "India" => "Asia/Kolkata", "SE Asia" => "Asia/Bangkok", "Singapore" => "Asia/Singapore",
        "China" => "Asia/Shanghai", "Tokyo" => "Asia/Tokyo", "Korea" => "Asia/Seoul", "AUS Eastern" => "Australia/Sydney", "E. Australia" => "Australia/Brisbane",
        "W. Australia" => "Australia/Perth", "New Zealand" => "Pacific/Auckland",
        _ => return None,
    };
    TimeZone::get(iana).ok()
}

/// A time somewhere, as this computer's clock shows it.
pub fn local(t: DateTime, zone: Option<&TimeZone>) -> DateTime {
    match zone {
        Some(z) => t.to_zoned_datetime(z.clone()).map(|z| z.with_time_zone(here()).datetime()).unwrap_or(t),
        None => t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn every_way_a_mail_says_when() {
        let is = 1_797_861_600; // 21 Dec 2026, 14:00 UTC
        for v in ["Mon, 21 Dec 2026 15:00:00 +0100", "Mon, 21 Dec 2026 15:00:00 +0100 (CET)", "21 Dec 2026 14:00 GMT", "Mon, 21 Dec 26 09:00:00 EST", "Mon Dec 21 14:00:00 2026", "2026-12-21T14:00:00Z",
                  "Mon,21 Dec 2026 14:00:00 -0000"] {
            assert_eq!(sent(v), Some(is), "{v}");
        }
        for v in ["", "yesterday", "32 Foo 2026", "Mon, 99 Dec 2026 10:00:00 +0000"] {
            assert_eq!(sent(v), None, "{v}");
        }
    }

    #[test]
    fn a_stretch_of_days_as_it_is_said() {
        let t = date(2026, 12, 23); // a Wednesday
        for (s, a, b) in [("", date(2026, 12, 23), date(2027, 1, 5)), ("next week", date(2026, 12, 28), date(2027, 1, 3)), ("this week", t, date(2026, 12, 27)), ("january", date(2027, 1, 1), date(2027, 1, 31)),
                          ("December", date(2026, 12, 1), date(2026, 12, 31)), ("January 2028", date(2028, 1, 1), date(2028, 1, 31)), ("2027-01-07..2027-01-15", date(2027, 1, 7), date(2027, 1, 15)),
                          ("from 7 january to 15 january 2027", date(2027, 1, 7), date(2027, 1, 15)), ("friday", date(2026, 12, 25), date(2026, 12, 25)), ("on Monday", date(2026, 12, 28), date(2026, 12, 28)),
                          ("next 30 days", t, date(2027, 1, 22)), ("last month", date(2026, 11, 1), date(2026, 11, 30)), ("past month", date(2026, 11, 23), t), ("past 2 weeks", date(2026, 12, 9), t), ("2027-01-07", date(2027, 1, 7), date(2027, 1, 7)), ("next month", date(2027, 1, 1), date(2027, 1, 31)),
                          ("12 January", date(2027, 1, 12), date(2027, 1, 12)), ("tomorrow", date(2026, 12, 24), date(2026, 12, 24))] {
            assert_eq!(stretch(s, t), Some((a, b)), "{s}");
        }
        for s in ["dentist", "team meeting", "sunny", "mario", "2027-01-15..2027-01-07"] {
            assert_eq!(stretch(s, t), None, "{s}");
        }
    }

    #[test]
    fn zones_by_all_their_names() {
        for (n, is) in [("/mozilla.org/20050126_1/Europe/Berlin", "Europe/Berlin"), ("W. Europe Standard Time", "Europe/Berlin"), ("America/Argentina/Buenos_Aires", "America/Argentina/Buenos_Aires")] {
            assert_eq!(zone(n).unwrap().iana_name(), Some(is), "{n}");
        }
        assert!(zone("floating").is_none() && zone("Nowhere/At all").is_none());
    }
}
