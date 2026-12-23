//! Appointments: read from the iCalendar text every program knows, and laid
//! out on the days they fall on, those that come again and again too.

use crate::when;
use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::ToSpan;

#[derive(Clone, Debug)]
pub struct Event {
    pub uid: String,
    pub title: String,
    pub place: String,
    pub notes: String,
    /// In its own zone (None: wherever one is).
    pub start: DateTime,
    pub end: DateTime,
    pub zone: Option<TimeZone>,
    pub all_day: bool,
    pub rules: Vec<Rule>,
    /// Days it doesn't take place, and some more it does.
    pub except: Vec<DateTime>,
    pub also: Vec<DateTime>,
    /// This one stands for that turn of a repeated one.
    pub instead_of: Option<DateTime>,
    pub cancelled: bool,
    pub calendar: String,
}

impl Event {
    pub fn new(uid: &str, title: &str, start: DateTime, end: DateTime) -> Event {
        Event { uid: uid.into(), title: title.into(), place: String::new(), notes: String::new(), start, end, zone: None, all_day: false, rules: Vec::new(), except: Vec::new(), also: Vec::new(),
                instead_of: None, cancelled: false, calendar: String::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}

/// `FREQ=MONTHLY;BYDAY=-1FR;COUNT=5`
#[derive(Clone, Debug)]
pub struct Rule {
    every: Every,
    step: i64,
    count: Option<usize>,
    /// (as the clock says it there, whether it is told in UTC)
    until: Option<(DateTime, bool)>,
    /// (the how-manieth of them, 0: all)
    days: Vec<(i8, Weekday)>,
    month_days: Vec<i8>,
    months: Vec<i8>,
    set: Vec<i32>,
    week_begins: Weekday,
}

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s { "MO" => Weekday::Monday, "TU" => Weekday::Tuesday, "WE" => Weekday::Wednesday, "TH" => Weekday::Thursday, "FR" => Weekday::Friday, "SA" => Weekday::Saturday, "SU" => Weekday::Sunday, _ => return None })
}

/// `20270107T090000Z`, `20270107`
fn moment(s: &str) -> Option<(DateTime, bool, bool)> {
    let s = s.trim();
    let (d, t) = s.split_once('T').unwrap_or((s, ""));
    let n = |s: &str, a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i16>().ok());
    let date = Date::new(n(d, 0, 4)?, n(d, 4, 6)? as i8, n(d, 6, 8)? as i8).ok()?;
    if t.is_empty() {
        return Some((date.at(0, 0, 0, 0), false, true));
    }
    let time = Time::new(n(t, 0, 2)? as i8, n(t, 2, 4)? as i8, n(t, 4, 6).unwrap_or(0).min(59) as i8, 0).ok()?;
    Some((date.to_datetime(time), t.ends_with('Z'), false))
}

impl Rule {
    pub fn parse(s: &str) -> Option<Rule> {
        let mut r = Rule { every: Every::Day, step: 1, count: None, until: None, days: vec![], month_days: vec![], months: vec![], set: vec![], week_begins: Weekday::Monday };
        let mut known = false;
        for part in s.trim().split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            let v = v.trim();
            match k.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    r.every = match v { "DAILY" => Every::Day, "WEEKLY" => Every::Week, "MONTHLY" => Every::Month, "YEARLY" => Every::Year, _ => return None };
                    known = true;
                }
                "INTERVAL" => r.step = v.parse().ok().filter(|n| (1..=1000).contains(n)).unwrap_or(1),
                "COUNT" => r.count = v.parse().ok(),
                "UNTIL" => r.until = moment(v).map(|(t, utc, day)| (if day { t.date().at(23, 59, 59, 0) } else { t }, utc)),
                "BYDAY" => r.days = v.split(',').filter_map(|d| {
                    let at = d.len().checked_sub(2)?;
                    Some((d.get(..at)?.trim_start_matches('+').parse().unwrap_or(0), weekday(d.get(at..)?)?))
                }).collect(),
                "BYMONTHDAY" => r.month_days = v.split(',').filter_map(|d| d.parse().ok()).collect(),
                "BYMONTH" => r.months = v.split(',').filter_map(|d| d.parse().ok()).collect(),
                "BYSETPOS" => r.set = v.split(',').filter_map(|d| d.parse().ok()).collect(),
                "WKST" => r.week_begins = weekday(v).unwrap_or(Weekday::Monday),
                _ => {}
            }
        }
        known.then_some(r)
    }

    /// The days of one month it falls on.
    fn in_month(&self, first: Date, like: Date) -> Vec<Date> {
        let last = first.days_in_month();
        let on = |n: i8| Date::new(first.year(), first.month(), if n < 0 { last + 1 + n } else { n }).ok();
        let mut out: Vec<Date> = if !self.month_days.is_empty() {
            self.month_days.iter().filter_map(|n| on(*n)).filter(|d| self.days.is_empty() || self.days.iter().any(|(_, w)| *w == d.weekday())).collect()
        } else if !self.days.is_empty() {
            self.days.iter().flat_map(|(n, w)| {
                let all: Vec<Date> = (1..=last).filter_map(on).filter(|d| d.weekday() == *w).collect();
                nth(all, *n)
            }).collect()
        } else {
            on(like.day()).into_iter().collect()
        };
        out.sort();
        out.dedup();
        out
    }

    /// The days it falls on, from the first on, up to `last`.
    fn dates(&self, first: Date, last: Date) -> Vec<Date> {
        let mut out = vec![first];
        let month_ok = |d: Date| self.months.is_empty() || self.months.contains(&d.month());
        for turn in 0..20_000i64 {
            let n = turn * self.step;
            let (begins, mut here): (Date, Vec<Date>) = match self.every {
                Every::Day => {
                    let Ok(d) = first.checked_add(n.days()) else { break };
                    let fits = month_ok(d) && (self.days.is_empty() || self.days.iter().any(|(_, w)| *w == d.weekday()))
                        && (self.month_days.is_empty() || self.month_days.iter().any(|m| *m == d.day() || *m < 0 && d.days_in_month() + 1 + m == d.day()));
                    (d, fits.then_some(d).into_iter().collect())
                }
                Every::Week => {
                    let back = i64::from(self.week_begins.until(first.weekday()));
                    let Ok(w) = first.checked_add((n * 7 - back).days()) else { break };
                    let all = (0..7).filter_map(|i| w.checked_add(i64::from(i).days()).ok());
                    (w, all.filter(|d| month_ok(*d) && if self.days.is_empty() { d.weekday() == first.weekday() } else { self.days.iter().any(|(_, w)| *w == d.weekday()) }).collect())
                }
                Every::Month => {
                    let Ok(m) = first.first_of_month().checked_add(n.months()) else { break };
                    (m, if month_ok(m) { self.in_month(m, first) } else { vec![] })
                }
                Every::Year => {
                    let Ok(y) = first.first_of_year().checked_add(n.years()) else { break };
                    let of = |m: i8| Date::new(y.year(), m, 1).ok();
                    let days: Vec<Date> = if self.months.is_empty() && !self.days.is_empty() && self.month_days.is_empty() {
                        // (the 20th Monday of the year)
                        let all: Vec<Date> = (0..i64::from(y.days_in_year())).filter_map(|i| y.checked_add(i.days()).ok()).collect();
                        self.days.iter().flat_map(|(n, w)| nth(all.iter().copied().filter(|d| d.weekday() == *w).collect(), *n)).collect()
                    } else {
                        let months: Vec<i8> = if !self.months.is_empty() { self.months.clone() } else if !self.month_days.is_empty() { (1..=12).collect() } else { vec![first.month()] };
                        months.into_iter().filter_map(of).flat_map(|m| self.in_month(m, first)).collect()
                    };
                    (y, days)
                }
            };
            here.sort();
            if !self.set.is_empty() {
                let len = here.len() as i32;
                here = self.set.iter().filter_map(|p| here.get(usize::try_from(if *p < 0 { len + p } else { p - 1 }).ok()?).copied()).collect();
                here.sort();
            }
            out.extend(here.into_iter().filter(|d| *d > first && *d <= last));
            if begins > last || self.count.is_some_and(|c| out.len() >= c) {
                break;
            }
        }
        out.truncate(self.count.unwrap_or(usize::MAX));
        out
    }
}

/// The how-manieth of these (0: all, -1: the last).
fn nth(all: Vec<Date>, n: i8) -> Vec<Date> {
    match n {
        0 => all,
        n if n > 0 => all.get(n as usize - 1).copied().into_iter().collect(),
        n => all.len().checked_sub(usize::from(n.unsigned_abs())).and_then(|i| all.get(i).copied()).into_iter().collect(),
    }
}

/// An appointment on its day, in the time of this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub start: DateTime,
    pub end: DateTime,
    pub all_day: bool,
    pub title: String,
    pub place: String,
    pub notes: String,
    pub calendar: String,
    /// It is one of many.
    pub again: bool,
}

/// What takes place from one day to another (both belong to it), in order.
pub fn between(events: &[Event], from: Date, to: Date) -> Vec<Entry> {
    let mut out = Vec::new();
    for e in events.iter().filter(|e| !e.cancelled) {
        let lasts = e.start.duration_until(e.end);
        let again = !e.rules.is_empty() || !e.also.is_empty() || e.instead_of.is_some();
        // (a day more on both sides: elsewhere it may be another day already)
        let last = to.saturating_add(1.day());
        let mut starts: Vec<DateTime> = if e.rules.is_empty() { vec![e.start] } else {
            e.rules.iter().flat_map(|r| {
                let until = r.until.map(|(t, utc)| match (&e.zone, utc) {
                    (Some(z), true) => t.to_zoned_datetime(TimeZone::UTC).map(|u| u.with_time_zone(z.clone()).datetime()).unwrap_or(t),
                    _ => t,
                });
                r.dates(e.start.date(), last).into_iter().map(|d| d.to_datetime(e.start.time())).filter(move |t| until.is_none_or(|u| *t <= u))
            }).collect()
        };
        starts.extend(&e.also);
        starts.sort();
        starts.dedup();
        let moved: Vec<DateTime> = events.iter().filter(|x| x.uid == e.uid && !e.uid.is_empty()).filter_map(|x| x.instead_of).collect();
        for s in starts {
            let gone = e.except.iter().any(|x| *x == s || x.date() == s.date() && x.time() == Time::midnight());
            if gone || e.instead_of.is_none() && moved.contains(&s) {
                continue;
            }
            let f = s.checked_add(lasts).unwrap_or(s);
            let (a, b) = if e.all_day { (s, f) } else { (when::local(s, e.zone.as_ref()), when::local(f, e.zone.as_ref())) };
            // (what ends at midnight doesn't belong to the next day)
            let ends = if b > a && b.time() == Time::midnight() { b.date().yesterday().unwrap_or(b.date()) } else { b.date() };
            if a.date() <= to && ends >= from {
                out.push(Entry { start: a, end: b, all_day: e.all_day, title: e.title.clone(), place: e.place.clone(), notes: e.notes.clone(), calendar: e.calendar.clone(), again });
            }
        }
    }
    out.sort_by(|a, b| a.start.date().cmp(&b.start.date()).then(b.all_day.cmp(&a.all_day)).then(a.start.cmp(&b.start)).then(a.title.cmp(&b.title)));
    out.dedup_by(|a, b| a.start == b.start && a.end == b.end && a.title == b.title);
    out
}

/// One line of a calendar: `DTSTART;TZID=Europe/Berlin:20270107T090000`
struct Line<'a> {
    name: String,
    more: &'a str,
    value: &'a str,
}

fn split(l: &str) -> Option<Line<'_>> {
    let (mut quote, mut at) = (false, None);
    for (i, c) in l.char_indices() {
        match c {
            '"' => quote = !quote,
            ':' if !quote => { at = Some(i); break }
            _ => {}
        }
    }
    let (head, value) = (&l[..at?], &l[at? + 1..]);
    let (name, more) = head.split_once(';').unwrap_or((head, ""));
    Some(Line { name: name.trim().to_ascii_uppercase(), more, value })
}

fn says(s: &str) -> String {
    s.replace("\\n", "\n").replace("\\N", "\n").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\").trim().to_string()
}

/// A line's moments in the event's own zone. -> (them, the zone, only days)
fn moments(l: &Line, like: Option<&TimeZone>) -> (Vec<DateTime>, Option<TimeZone>, bool) {
    let named = l.more.split(';').find_map(|p| p.strip_prefix("TZID=")).and_then(when::zone);
    let (mut out, mut zone, mut day) = (Vec::new(), named, false);
    for v in l.value.split(',') {
        let Some((t, utc, d)) = moment(v.split('/').next().unwrap_or("")) else { continue };
        day |= d;
        if utc {
            zone = Some(TimeZone::UTC);
        }
        out.push(match (&zone, like) {
            (Some(z), Some(l)) if !d => t.to_zoned_datetime(z.clone()).map(|x| x.with_time_zone(l.clone()).datetime()).unwrap_or(t),
            _ => t,
        });
    }
    (out, zone, day)
}

/// `P1DT2H30M`
fn lasts(v: &str) -> i64 {
    let (mut n, mut s) = (0i64, 0i64);
    for c in v.chars() {
        match c {
            '0'..='9' => n = (n * 10 + i64::from(c as u8 - b'0')).min(100_000_000),
            'W' => s += std::mem::take(&mut n) * 604_800,
            'D' => s += std::mem::take(&mut n) * 86_400,
            'H' => s += std::mem::take(&mut n) * 3600,
            'M' => s += std::mem::take(&mut n) * 60,
            'S' => s += std::mem::take(&mut n),
            _ => {}
        }
    }
    if v.starts_with('-') { 0 } else { s }
}

/// What repeats an event, one line of it (`RRULE:…`, `EXDATE…`, `RDATE…`).
pub fn repeats(e: &mut Event, line: &str) {
    let Some(l) = split(line) else { return };
    match l.name.as_str() {
        "RRULE" => e.rules.extend(Rule::parse(l.value)),
        "EXDATE" => e.except.extend(moments(&l, e.zone.as_ref()).0),
        "RDATE" => e.also.extend(moments(&l, e.zone.as_ref()).0),
        _ => {}
    }
}

/// The appointments in an iCalendar text.
pub fn read(text: &str, calendar: &str) -> Vec<Event> {
    // (a long line goes on behind a space)
    let text = text.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let (mut out, mut lines, mut deep) = (Vec::new(), None::<Vec<&str>>, 0);
    for l in text.lines() {
        let up = l.trim_end();
        if up.eq_ignore_ascii_case("BEGIN:VEVENT") {
            (lines, deep) = (Some(Vec::new()), 0);
        } else if up.eq_ignore_ascii_case("END:VEVENT") {
            out.extend(lines.take().and_then(|l| event(&l, calendar)));
        } else if let Some(all) = &mut lines {
            // (an alarm inside has a text of its own)
            if up.to_ascii_uppercase().starts_with("BEGIN:") { deep += 1; }
            if deep == 0 { all.push(l); }
            if up.to_ascii_uppercase().starts_with("END:") { deep -= 1; }
        }
    }
    out
}

fn event(lines: &[&str], calendar: &str) -> Option<Event> {
    let all: Vec<Line> = lines.iter().filter_map(|l| split(l)).collect();
    let get = |n: &str| all.iter().find(|l| l.name == n);
    let text = |n: &str| get(n).map(|l| says(l.value)).unwrap_or_default();
    let (starts, zone, all_day) = moments(get("DTSTART")?, None);
    let start = *starts.first()?;
    let end = get("DTEND").and_then(|l| moments(l, zone.as_ref()).0.first().copied())
        .or_else(|| get("DURATION").and_then(|l| start.checked_add(lasts(l.value).seconds()).ok()))
        .unwrap_or_else(|| if all_day { start.checked_add(1.day()).unwrap_or(start) } else { start });
    let mut e = Event { place: text("LOCATION"), notes: text("DESCRIPTION"), all_day, zone: zone.filter(|_| !all_day), calendar: calendar.into(),
                        cancelled: text("STATUS").eq_ignore_ascii_case("CANCELLED"), ..Event::new(&text("UID"), &text("SUMMARY"), start, end.max(start)) };
    e.instead_of = get("RECURRENCE-ID").and_then(|l| moments(l, e.zone.as_ref()).0.first().copied());
    lines.iter().filter(|l| ["RRULE", "EXDATE", "RDATE"].iter().any(|k| l.to_ascii_uppercase().starts_with(k))).for_each(|l| repeats(&mut e, l));
    Some(e)
}

/// The days as a person's calendar shows them.
pub fn told(all: &[Entry], from: Date, to: Date) -> String {
    let mut out = String::new();
    let mut d = from;
    let clock = |t: DateTime| format!("{:02}:{:02}", t.hour(), t.minute());
    while d <= to {
        let here: Vec<&Entry> = all.iter().filter(|e| {
            let ends = if e.end > e.start && e.end.time() == Time::midnight() { e.end.date().yesterday().unwrap_or(e.end.date()) } else { e.end.date() };
            e.start.date() <= d && ends >= d
        }).collect();
        if !here.is_empty() {
            out.push_str(&when::day(d));
            out.push('\n');
        }
        for e in here {
            let time = if e.all_day { "all day    ".to_string() } else {
                format!("{}-{}", if e.start.date() == d { clock(e.start) } else { "…".into() }, if e.end.date() == d { clock(e.end) } else { "…".into() })
            };
            let place = if e.place.is_empty() { String::new() } else { format!(" ({})", e.place.replace('\n', ", ")) };
            out.push_str(&format!("  {time}  {}{place}{}\n", if e.title.is_empty() { "(no title)" } else { &e.title }, if e.again { " ↻" } else { "" }));
        }
        let Ok(next) = d.tomorrow() else { break };
        d = next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn days(rule: &str, first: Date, to: Date) -> String {
        Rule::parse(rule).unwrap().dates(first, to).iter().map(|d| format!("{}.{}", d.day(), d.month())).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_comes_again_falls_on_the_right_days() {
        let (f, end) = (date(2027, 1, 5), date(2027, 6, 30)); // a Tuesday
        for (r, is) in [("FREQ=WEEKLY;COUNT=3", "5.1 12.1 19.1"), ("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;COUNT=5", "5.1 7.1 19.1 21.1 2.2"), ("FREQ=DAILY;INTERVAL=10;COUNT=4", "5.1 15.1 25.1 4.2"),
                        ("FREQ=MONTHLY;COUNT=3", "5.1 5.2 5.3"), ("FREQ=MONTHLY;BYDAY=1TU;COUNT=3", "5.1 2.2 2.3"), ("FREQ=MONTHLY;BYDAY=-1FR;COUNT=4", "5.1 29.1 26.2 26.3"),
                        ("FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=4", "5.1 31.1 28.2 31.3"), ("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=3", "5.1 29.1 26.2"), ("FREQ=MONTHLY;BYMONTHDAY=31", "5.1 31.1 31.3 31.5"),
                        ("FREQ=YEARLY;BYMONTH=3;BYDAY=2SU", "5.1 14.3"), ("FREQ=DAILY;BYDAY=SA,SU;COUNT=4", "5.1 9.1 10.1 16.1")] {
            assert_eq!(days(r, f, end), is, "{r}");
        }
        assert_eq!(days("FREQ=YEARLY", date(2024, 2, 29), date(2029, 1, 1)), "29.2 29.2", "only where there is one");
        assert!(Rule::parse("FREQ=HOURLY").is_none() && Rule::parse("").is_none());
        assert_eq!(days("FREQ=WEEKLY", date(2027, 1, 5), date(2027, 1, 5)), "5.1");
    }

    const CAL: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Team\\, weekly mee\r\n ting\r\nDTSTART;TZID=Europe/Berlin:20261103T140000\r\nDTEND;TZID=Europe/Berlin:20261103T153000\r\nRRULE:FREQ=WEEKLY;UNTIL=20270127T000000Z\r\n\
        EXDATE;TZID=Europe/Berlin:20270119T140000\r\nBEGIN:VALARM\r\nSUMMARY:no\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID;TZID=Europe/Berlin:20270112T140000\r\nSUMMARY:Team (later)\r\n\
        DTSTART;TZID=Europe/Berlin:20270112T160000\r\nDURATION:PT1H\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20270108\r\nDTEND;VALUE=DATE:20270111\r\nEND:VEVENT\r\n\
        BEGIN:VEVENT\r\nUID:c\r\nSUMMARY:Off\r\nSTATUS:CANCELLED\r\nDTSTART:20270108T100000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn a_calendar_is_laid_out_on_its_days() {
        let all = between(&read(CAL, "home"), date(2027, 1, 1), date(2027, 2, 28));
        let here = |t: DateTime| when::local(t, when::zone("Europe/Berlin").as_ref());
        let is: Vec<(DateTime, &str)> = all.iter().map(|e| (e.start, e.title.as_str())).collect();
        assert_eq!(is, [(here(date(2027, 1, 5).at(14, 0, 0, 0)), "Team, weekly meeting"), (date(2027, 1, 8).at(0, 0, 0, 0), "Holiday"), (here(date(2027, 1, 12).at(16, 0, 0, 0)), "Team (later)"),
                        (here(date(2027, 1, 26).at(14, 0, 0, 0)), "Team, weekly meeting")]);
        assert_eq!(all[2].end, here(date(2027, 1, 12).at(17, 0, 0, 0)));
        // three days, and not the fourth
        let t = told(&all, date(2027, 1, 7), date(2027, 1, 12));
        assert_eq!(t.matches("Holiday").count(), 3, "{t}");
        assert!(t.starts_with("Fri 8 Jan 2027\n  all day      Holiday\n") && !t.contains("Mon 11"), "{t}");
    }

    #[test]
    fn broken_calendars_never_break_the_reader() {
        for i in 0..CAL.len() {
            let _ = between(&read(&CAL[..i], ""), date(2027, 1, 1), date(2027, 2, 1));
            let _ = between(&read(&CAL[i..], ""), date(2027, 1, 1), date(2027, 2, 1));
        }
    }
}
