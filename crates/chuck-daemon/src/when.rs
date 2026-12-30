//! When a daemon wakes. Triggers are kept as the Python app writes them (so
//! both read the same daemons.json):
//!
//! ```text
//! in 20m / at 17:30 / tomorrow at 9am     {"at": epoch}
//! every 30m / every 2h / every day        {"every": seconds}
//! daily 08:30 / every day at 8:30         {"daily": "08:30"}
//! every sunday at 19:00 / weekdays at 8   {"daily": "19:00", "on": ["sun"]}
//! every hour from 9 to 11 on weekdays     {"daily": "09:00", "also": ["10:00", "11:00"], "on": [...]}
//! every month on the 1st at 9             {"daily": "09:00", "mday": 1}
//! every second friday at 9                {"daily": "09:00", "on": ["fri"], "weeks": 2, "from": week}
//! the last friday of every month          {"daily": "09:00", "on": ["fri"], "nth": 31}
//! every quarter / every year on 24 dec    {"daily": "09:00", "mday": 1, "months": [0, 3, 6, 9]}
//! when ~/proj/src changes                 {"watch": path}
//! when a service fails                    {"unit_failed": true}
//! when disk / is above 90%                {"disk": "/", "above": 90}
//! when `checkupdates` changes             {"command": "...", "changes": true}
//! ```
//!
//! Checking one is free: plain code looks at the clock, a file's mtime,
//! the failed units, the disk, a command's output. Only a trigger that
//! fires wakes an agent.

use serde_json::{json, Map, Value};

pub const COMMAND_POLL: f64 = 300.0;

const UNITS: &[(&str, u64)] = &[("s", 1), ("sec", 1), ("second", 1), ("m", 60), ("min", 60), ("minute", 60), ("h", 3600), ("hr", 3600), ("hour", 3600),
    ("d", 86400), ("day", 86400), ("w", 604800), ("week", 604800)];

fn unit(u: &str) -> Option<u64> {
    UNITS.iter().find(|(n, _)| *n == u || u.strip_suffix('s') == Some(n)).map(|(_, s)| *s)
}

/// A pattern, made once.
fn re(p: &str) -> regex::Regex {
    use std::sync::{LazyLock, Mutex};
    static KEPT: LazyLock<Mutex<std::collections::HashMap<String, regex::Regex>>> = LazyLock::new(Default::default);
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).entry(p.to_string()).or_insert_with(|| regex::Regex::new(p).unwrap()).clone()
}

/// As `tm_wday` counts them.
const DAYS: [(&str, &str); 7] = [("sun", "Sunday"), ("mon", "Monday"), ("tue", "Tuesday"), ("wed", "Wednesday"), ("thu", "Thursday"), ("fri", "Friday"), ("sat", "Saturday")];
const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const NUMBERS: [&str; 13] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];

const SAY_WHEN: &str = "say when: 'in 20m', 'at 17:30', 'tomorrow at 9am', 'friday at 15:00', '24 december at 9', \
    'every 30m', 'every hour from 9 to 17 on weekdays', 'daily 08:30', 'every sunday at 19:00', 'weekdays at 8', 'every month on the 1st at 9', \
    'every second friday', 'the last friday of every month', 'every year on 24 december', \
    'when ~/src changes', 'when a service fails', 'when disk / is above 90%' or 'when `cmd` changes'";

// ── local time ──────────────────────────────────────────────────────────

#[cfg(windows)]
use chuck_win::clock;
#[cfg(unix)]
use libc as clock;

/// The moment these are by the world's clock.
fn the_worlds(t: &mut clock::tm) -> i64 {
    #[cfg(windows)]
    return clock::timegm(t);
    // SAFETY: a value of our own
    #[cfg(unix)]
    unsafe { libc::timegm(t) as i64 }
}

pub fn localtime(t: f64) -> clock::tm {
    #[cfg(windows)]
    return clock::localtime(t as i64);
    #[cfg(unix)]
    {
        let tt = t as _;
        // SAFETY: a value of our own, which it fills
        unsafe {
            let mut tm: clock::tm = std::mem::zeroed();
            libc::localtime_r(&tt, &mut tm);
            tm
        }
    }
}

/// Local midnight-relative time built from the calendar (so the day the
/// clocks change is still one day).
pub fn local_at(year: i32, mon0: i32, mday: i32, h: i32, mi: i32) -> f64 {
    let mut tm: clock::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = year - 1900;
    tm.tm_mon = mon0;
    tm.tm_mday = mday;
    tm.tm_hour = h;
    tm.tm_min = mi;
    tm.tm_isdst = -1;
    #[cfg(windows)]
    return clock::mktime(&mut tm) as f64;
    #[cfg(unix)]
    unsafe { libc::mktime(&mut tm) as f64 }
}

fn at_day(offset: i32, h: i32, mi: i32, now: f64) -> f64 {
    let lt = localtime(now);
    local_at(lt.tm_year + 1900, lt.tm_mon, lt.tm_mday + offset, h, mi)
}

fn weekday(w: &str) -> Option<(usize, bool)> {
    let one = w.strip_suffix('s').filter(|o| o.ends_with("day")).unwrap_or(w);
    DAYS.iter().position(|(short, long)| one == *short || one == long.to_lowercase() || (one.len() == 4 || one.len() == 5) && long.to_lowercase().starts_with(one) && one.starts_with(short))
        .map(|d| (d, one != w))
}

fn number(w: &str) -> Option<u32> {
    w.parse().ok().or_else(|| NUMBERS.iter().position(|n| *n == w).map(|n| n as u32)).or(match w { "a" | "an" => Some(1), _ => None })
}

/// 1st, 22nd, third, last → the day of the month (31: whatever its last is)
fn ordinal(w: &str) -> Option<u32> {
    const SAID: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];
    ["st", "nd", "rd", "th"].iter().find_map(|e| w.strip_suffix(e)).and_then(|n| n.parse().ok()).filter(|n| (1..=31).contains(n))
        .or_else(|| SAID.iter().position(|n| *n == w).map(|n| n as u32 + 1)).or((w == "last").then_some(31))
}

fn month(w: &str) -> Option<i32> {
    MONTHS.iter().position(|m| w.len() >= 3 && m.starts_with(w)).map(|m| m as i32)
}

fn month_days(year: i32, mon0: i32) -> i32 {
    localtime(local_at(year, mon0 + 1, 0, 12, 0)).tm_mday
}

/// `90m`, `1h30m`, `an hour and a half`, `2 hours 15 minutes` → seconds
fn span(words: &[&str]) -> Option<u64> {
    let mut all = String::new();
    for w in words {
        // 1h30m → 1 h 30 m
        let mut digit = None;
        for c in w.chars() {
            if digit.is_some_and(|d| d != c.is_ascii_digit()) {
                all.push(' ');
            }
            digit = Some(c.is_ascii_digit());
            all.push(c);
        }
        all.push(' ');
    }
    let w: Vec<&str> = all.split_whitespace().filter(|w| *w != "and").collect();
    let (mut sum, mut last, mut i) = (0, 0, 0);
    while i < w.len() {
        if w[i] == "half" {
            // half an hour; an hour and a half
            let u = w.get(i + 1).filter(|n| matches!(**n, "a" | "an")).and_then(|_| w.get(i + 2)).and_then(|u| unit(u));
            sum += u.unwrap_or(last) / 2;
            i += if u.is_some() { 3 } else { 1 };
            if sum == 0 { return None }
        } else if matches!(w[i], "a" | "an") && w.get(i + 1) == Some(&"half") {
            i += 1;
        } else {
            let (n, u) = match unit(w[i]) { Some(u) => (1, u), None => { i += 1; (number(w[i - 1])?, unit(w.get(i)?)?) } };
            last = u;
            sum += n as u64 * u;
            i += 1;
        }
    }
    (sum > 0).then_some(sum)
}

/// half past nine → 9:30, quarter to 6 → 5:45, at six → at 6, twice a day → at 9 and 21
fn clocks(t: &str) -> String {
    let t = re(r"\b(?:every|each)?\s*(once|twice|(?:three|3) times|(?:four|4) times) (?:a|per|every) day\b").replace_all(t, |c: &regex::Captures| match &c[1] {
        // (at which times is said: those, and no others)
        _ if re(r"\d|noon|midday|midnight").is_match(&t.replacen(&c[0], "", 1)) => " every day",
        "once" => " daily at 9", "twice" => " daily at 9:00 and 21:00", n if n.starts_with(['f', '4']) => " daily at 8:00 and 12:00 and 16:00 and 20:00", _ => " daily at 8:00 and 14:00 and 20:00" }.to_string());
    let t = re(r"\b(?:a )?(half|quarter|\w+)(?: minutes?| mins?)? (past|to|before) (\w+)\b").replace_all(&t, |c: &regex::Captures| {
        let m = match &c[1] { "half" => Some(30), "quarter" => Some(15), "twenty" => Some(20), n => number(n) };
        match (m, number(&c[3])) {
            (Some(m @ 1..=59), Some(h @ 1..=23)) if &c[2] == "past" => format!("{h}:{m:02}"),
            (Some(m @ 1..=59), Some(h @ 1..=23)) if matches!(&c[1], "quarter" | "twenty" | "ten" | "five") || &c[2] == "before" || c[0].contains("min") => format!("{}:{:02}", if h == 1 { 12 } else { h - 1 }, 60 - m),
            _ => c[0].to_string(),
        }
    });
    re(r"\b(at|around|about) ([a-z]+)\b").replace_all(&t, |c: &regex::Captures| match number(&c[2]).filter(|_| c[2].len() > 2) {
        Some(h) => format!("{} {h}", &c[1]), None => c[0].to_string() }).into_owned()
}

/// Every so often, for a part of the day or on some days only: `every hour on
/// weekdays`, `every 30 minutes from 9 to 5`, `hourly during the day`. None:
/// it isn't said that way.
fn within(t: &str, now: f64) -> Option<Result<Value, String>> {
    let c = re(r"\b(?:(hourly)|(?:every|each)\s+(?:(\d+|half an|half|other|[a-z]+)\s+|(\d+))?(hours?|hrs?|h|minutes?|mins?|m))\b").captures(t)?;
    let said = c.get(0)?;
    let rest = format!("{} {}", &t[..said.start()], &t[said.end()..]).trim().to_string();
    if rest.is_empty() {
        return None;
    }
    let u = if c.get(1).is_some() || c[4].starts_with('h') { 60 } else { 1 };
    let step = match c.get(2).or(c.get(3)).map(|n| n.as_str()) { None => u, Some("half an" | "half") => u / 2, Some("other") => 2 * u, Some(n) => number(n)? * u };
    // the part of the day
    let clock = r"(?:at )?(\d{1,2}(?:[:.]\d\d)?\s?(?:am|pm)?|noon|midday|midnight)(?: o'?clock)?";
    let span = re(&format!(r"\b(?:(?:from|between)\s+)?{clock}\s*(?:to|and|until|till|-)\s*{clock}(?:\s|$)"));
    let named = re(r"\b(?:(?:during|in|within) (?:the )?|at |over )?(day ?time|day|work(?:ing)? hours|office hours|business hours|mornings?|afternoons?|evenings?|nights?)\b");
    let at = |s: &str, after: Option<i32>| -> Option<i32> {
        let (n, half) = match s { "noon" | "midday" => ("12", None), "midnight" => ("24", None), s => match s.strip_suffix("pm") { Some(n) => (n, Some(12)), None => s.strip_suffix("am").map_or((s, None), |n| (n, Some(0))) } };
        let (h, m) = n.trim().split_once([':', '.']).unwrap_or((n.trim(), "0"));
        let (h, m): (i32, i32) = (h.parse().ok()?, m.parse().ok()?);
        let h = match half { Some(add) if h <= 12 => h % 12 + add, Some(_) => return None, None => h };
        let v = h * 60 + m;
        // (9 to 5 ends at 17)
        let v = if half.is_none() && after.is_some_and(|a| v < a && v + 720 > a && h < 12 && a < 720) { v + 720 } else { v };
        (h <= 24 && m < 60 && v <= 1440).then_some(v)
    };
    let (from, to, days) = if let Some(s) = span.captures(&rest) {
        let (Some(a), whole) = (at(s[1].trim(), None), s.get(0)?) else { return Some(Err("that time doesn't exist".into())) };
        let Some(b) = at(s[2].trim(), Some(a)) else { return Some(Err("that time doesn't exist".into())) };
        (a, b, format!("{} {}", &rest[..whole.start()], &rest[whole.end()..]))
    } else if let Some(s) = named.captures(&rest).filter(|s| !rest[..s.get(0).map_or(0, |m| m.start())].ends_with("every ") || s[1].ends_with('s')) {
        let whole = s.get(0)?;
        let (a, b) = match &s[1] { w if w.contains("hours") => (540, 1020), w if w.starts_with("day") => (480, 1200), w if w.starts_with("morning") => (360, 720), w if w.starts_with("afternoon") => (720, 1080), w if w.starts_with("evening") => (1080, 1380), _ => (1320, 360) };
        (a, b, format!("{} {}", &rest[..whole.start()], &rest[whole.end()..]))
    } else {
        (0, 1440 - 1, rest.clone())
    };
    // the days: whatever a time could be said for
    let days = days.split_whitespace().filter(|w| !matches!(*w, "every" | "each" | "on" | "day")).collect::<Vec<_>>().join(" ");
    let mut t = if days.is_empty() {
        if (from, to) == (0, 1439) { return None }
        json!({})
    } else {
        match day_and_time(&format!("every {days} at 00:00"), now) {
            Ok(t) if t.get("on").is_some() && t.as_object().is_some_and(|o| o.len() == 2) => json!({"on": t["on"]}),
            _ => return None,
        }
    };
    if step < 5 {
        return Some(Err("for a part of the day or some days, 5 minutes is the shortest: 'every 5 minutes from 9 to 17'".into()));
    }
    let last = if to <= from { to + 1440 } else { to };
    let mut all: Vec<i32> = (0..).map(|k| from + k * step as i32).take_while(|m| *m <= last).map(|m| m % 1440).collect();
    all.sort_unstable();
    all.dedup();
    let mut all: Vec<String> = all.iter().map(|m| format!("{:02}:{:02}", m / 60, m % 60)).collect();
    t["daily"] = json!(all.remove(0));
    if !all.is_empty() {
        t["also"] = json!(all);
    }
    Some(Ok(t))
}

/// More times a day than are worth naming, as far apart as each other:
/// `every hour from 09:00 to 17:00`.
fn regular(times: &[&str]) -> Option<String> {
    let m: Vec<i32> = times.iter().filter_map(|t| t.split_once(':')).filter_map(|(h, m)| Some(h.parse::<i32>().ok()? * 60 + m.parse::<i32>().ok()?)).collect();
    if m.len() < 5 {
        return None;
    }
    let gaps: Vec<i32> = (0..m.len()).map(|i| (m[(i + 1) % m.len()] - m[i]).rem_euclid(1440)).collect();
    let step = *gaps.iter().min()?;
    let each = match step { 60 => "every hour".to_string(), s if s % 60 == 0 => format!("every {} hours", s / 60), s => format!("every {s} minutes") };
    let odd: Vec<usize> = (0..m.len()).filter(|i| gaps[*i] != step).collect();
    match odd[..] {
        [] => Some(each),
        // (the one longer gap is the rest of the day; the first time after it begins the stretch)
        [i] if i + 1 == m.len() && m[0] == 0 && gaps[i] < 2 * step => Some(each),
        [i] => Some(format!("{each} from {} to {}", times[(i + 1) % m.len()], times[i])),
        _ => None,
    }
}

/// Ways to say a time that mean a plainer one: christmas eve, 24/12/2026, once
/// a week, first thing on monday, in 1.5 hours.
fn plainer(t: &str) -> Result<String, String> {
    const DAYS_WITH_A_NAME: [(&str, &str); 8] = [("christmas eve", "24 december"), ("boxing day", "26 december"), ("christmas(?: day)?", "25 december"), ("new year'?s? eve", "31 december"),
        ("(?:last day|end) of (?:the|this) year", "31 december"), ("new year'?s?(?: day)?", "1 january"), ("valentine'?s?(?: day)?", "14 february"), ("halloween", "31 october")];
    if re(r"^(?:right |just )?now$|^immediately$|^right away$|^in (?:0|zero) \w+$").is_match(t) {
        return Err("that is now: ask for it without a time, and it is done at once".into());
    }
    let mut t = t.replace('\u{2019}', "'");
    for (name, day) in DAYS_WITH_A_NAME {
        t = re(&format!(r"\b(?:(every|each) )?{name}\b")).replace_all(&t, |c: &regex::Captures| format!("{}{day}", if c.get(1).is_some() { "every year on " } else { "" })).into_owned();
    }
    for (said, means) in [(r"\b(?:once|one time) (?:an?|per|every|each) (hour|week|fortnight|month|year)\b", "every $1"), (r"^(?:once )?daily$", "every day"), (r"\bnightly\b", "every night"),
        (r"\bfirst thing(?: in the morning)?\b", "morning"), (r"\blunch(?: ?time| ?break)?\b", "noon"), (r"\b(?:at )?(?:the )?end of (?:the )?(?:work(?:ing)? ?)?day\b", "at 17:00"),
        (r"\b(every|each) half hour\b", "$1 half an hour"), (r"\b(?:a )?couple(?: of)? ", "2 "), (r"\b(?:a )?few (minutes|mins)\b", "5 $1"), (r"\bin (?:a )?few ", "in 3 "),
        (r"\bfrom ((?:mon|tue|wed|thu|fri|sat|sun)[a-z]* (?:to|until|till|through|-) )", "$1")] {
        t = re(said).replace_all(&t, means).into_owned();
    }
    // in 1.5 hours ("at 9.30 h" is a time of the day)
    t = re(r"\b(in|every) (\d{1,4})[.,](\d{1,2}) ?(hours?|hrs?|h|days?|weeks?)\b").replace_all(&t, |c: &regex::Captures| {
        let n = format!("{}.{}", &c[2], &c[3]).parse::<f64>().unwrap_or(0.0);
        format!("{} {} minutes", &c[1], (n * unit(&c[4]).unwrap_or(0) as f64 / 60.0).round())
    }).into_owned();
    // 24/12/2026, 2026/12/24; and 5/1/2027, which is one day here and another there
    let slashes = re(r"\b(\d{1,4})/(\d{1,2})(?:/(\d{1,4}))?\b");
    if let Some(c) = slashes.captures(&t) {
        let n = |k: usize| c.get(k).and_then(|m| m.as_str().parse::<i32>().ok());
        let (a, b, y) = (n(1).unwrap_or(0), n(2).unwrap_or(0), n(3).map(|y| if y < 100 { 2000 + y } else { y }));
        let day = |y: Option<i32>, m: i32, d: i32| match (y, MONTHS.get((m - 1) as usize)) { (_, None) => Err("that day doesn't exist".to_string()), (Some(y), _) => Ok(format!("{y}-{m:02}-{d:02}")), (None, Some(m)) => Ok(format!("{d} {m}")) };
        let one = match (a, b) {
            (a, b) if a > 31 => day(Some(a), b, y.map_or(0, |d| d - if d >= 2000 { 2000 } else { 0 })),
            (d, m) if d > 12 || d == m => day(y, m, d),
            (m, d) if d > 12 => day(y, m, d),
            _ => Err(format!("{} can be read as two different days: write it as 2027-01-05, or as 5 january", &c[0])),
        }?;
        t = t.replacen(&c[0], &one, 1);
    }
    Ok(t)
}

/// 2027-01-05T09:30:00+01:00, as programs write it.
fn exact(t: &str, now: f64) -> Option<Result<Value, String>> {
    let c = re(r"^(?:on |at )?(\d{4})-(\d{1,2})-(\d{1,2})(?:t| )\s*(\d{1,2}):(\d\d)(?::\d\d(?:\.\d+)?)?\s?(z|utc|gmt|([+-])(\d\d):?(\d\d))?$").captures(t)?;
    let n = |k: usize| c.get(k).and_then(|m| m.as_str().parse::<i32>().ok()).unwrap_or(0);
    let (y, m, d, h, mi) = (n(1), n(2) - 1, n(3), n(4), n(5));
    if !(1970..2400).contains(&y) || !(0..12).contains(&m) || !(1..=month_days(y, m)).contains(&d) {
        return Some(Err("that day doesn't exist".into()));
    } else if h > 23 || mi > 59 {
        return Some(Err("that time doesn't exist".into()));
    }
    let at = if c.get(6).is_none() { local_at(y, m, d, h, mi) } else {
        let mut tm = localtime(0.0);
        (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec, tm.tm_isdst) = (y - 1900, m, d, h, mi, 0, 0);
        let ahead = (n(8) * 60 + n(9)) * if &c[6][..1] == "-" { -60 } else { 60 };
        the_worlds(&mut tm) as f64 - f64::from(ahead)
    };
    Some(to_come(at, now))
}

fn to_come(at: f64, now: f64) -> Result<Value, String> {
    if at <= now {
        return Err(format!("{} has passed: say a time that is still to come", said_at(&json!({"at": at}), now).trim_start_matches("at ")));
    }
    Ok(json!({"at": at}))
}

/// Counted from today or from another day: `in 2 weeks at 9`, `in a month`,
/// `friday in two weeks`, `3 days after 24 december at 10`. None: it isn't said that way.
fn from_now(t: &str, now: f64) -> Option<Result<Value, String>> {
    let lt = localtime(now);
    let on = |days: i32, months: i32| {
        let (y, m) = (lt.tm_year + 1900 + (lt.tm_mon + months) / 12, (lt.tm_mon + months) % 12);
        localtime(local_at(y, m, if months > 0 { lt.tm_mday.min(month_days(y, m)) } else { lt.tm_mday + days }, 12, 0))
    };
    let count = |w: &str| number(w).filter(|n| (1..=1200).contains(n)).map(|n| n as i32);
    // (which day of the week it is to be, in the week that many weeks from this one)
    let that_day = |weeks: i32, d: usize| 7 * weeks - (lt.tm_wday + 6) % 7 + (d as i32 + 6) % 7;
    let (day, rest) = if let Some(c) = re(r"^(?:on )?([a-z]+) in (\S+) weeks?(?: (.+))?$").captures(t) {
        (on(that_day(count(&c[2])?, weekday(&c[1])?.0), 0), c.get(3).map(|m| m.as_str().to_string()))
    } else if let Some(c) = re(r"^(?:(in) )?(\S+) (day|week|month|year)s?( from (?:now|today))?(?: (.+))?$").captures(t).filter(|c| c.get(1).or(c.get(4)).is_some()) {
        let n = count(&c[2])?;
        let rest = c.get(5).map(|m| m.as_str().to_string());
        let named = rest.as_deref().and_then(|r| re(r"^(?:on )?([a-z]+)(?: (.+))?$").captures(r).and_then(|c| Some((weekday(&c[1])?.0, c.get(2).map(|m| m.as_str().to_string())))));
        match (&c[3], named) {
            ("week", Some((d, rest))) => (on(that_day(n, d), 0), rest),
            (_, Some(_)) => return Some(Err(SAY_WHEN.into())),
            ("day", _) => (on(n, 0), rest),
            ("week", _) => (on(7 * n, 0), rest),
            ("month", _) => (on(0, n), rest),
            _ => (on(0, 12 * n), rest),
        }
    } else {
        // a week from friday
        let c = re(r"^(?:in )?(\S+) (day|week)s? (?:from|after) (.+)$").captures(t)?;
        let n = count(&c[1])? * if &c[2] == "week" { 7 } else { 1 };
        return Some(read(&c[3], now, 1).and_then(|t| match t["at"].as_f64() {
            Some(at) => { let l = localtime(at); Ok(json!({"at": local_at(l.tm_year + 1900, l.tm_mon, l.tm_mday + n, l.tm_hour, l.tm_min)})) }
            None => Err(SAY_WHEN.into()),
        }));
    };
    let (y, m, d) = (day.tm_year + 1900, day.tm_mon, day.tm_mday);
    Some(match rest {
        // (to the minute, as "in 2 hours" is)
        None if weekday(t.trim_start_matches("on ").split(' ').next().unwrap_or("")).is_none() => Ok(json!({"at": local_at(y, m, d, lt.tm_hour, lt.tm_min)})),
        rest => read(&format!("{y}-{:02}-{d:02} {}", m + 1, rest.unwrap_or_default()), now, 1),
    })
}

/// A time and the days it is meant for, in the words people use.
fn day_and_time(t: &str, now: f64) -> Result<Value, String> {
    read(t, now, 0)
}

/// (`deep`: how often it was taken apart already)
fn read(t: &str, now: f64, deep: u8) -> Result<Value, String> {
    if deep > 3 {
        return Err(SAY_WHEN.into());
    }
    let t = clocks(t);
    let words: Vec<&str> = t.split_whitespace().collect();
    let odd = |w: &str| format!("'{w}' isn't part of a time I know: {SAY_WHEN}");
    let none = || String::from("that time doesn't exist");
    // on the 1st of March and September: that day of the month, in those months
    let mut named: Vec<i32> = words.iter().filter_map(|w| month(w)).collect();
    if named.len() > 1 {
        let rest: Vec<&str> = words.iter().copied().filter(|w| month(w).is_none() && !matches!(*w, "of" | "and" | "year" | "every" | "each" | "in")).collect();
        let mut t = read(&format!("every month {}", rest.join(" ")), now, deep + 1)?;
        if t.get("mday").is_none() || t.as_object().is_none_or(|o| o.keys().any(|k| !matches!(k.as_str(), "daily" | "also" | "mday"))) {
            return Err(SAY_WHEN.into());
        }
        named.sort_unstable();
        named.dedup();
        t["months"] = json!(named);
        return Ok(t);
    }
    let clock = re(r"^(\d{1,2})(?:[:.h](\d\d))?(am|pm)?h?$");
    let (mut every, mut next, mut on, mut mday, mut ahead) = (false, false, Vec::<usize>::new(), None::<u32>, None::<i32>);
    // (year, month from 0, day); (hour, minute, is it clear which half of the day)
    let (mut date, mut time, mut part) = (None::<(Option<i32>, i32, i32)>, None::<(i32, i32, bool)>, None::<&str>);
    // every so many weeks; which of its kind in the month ("the first Monday"); every so many months
    let (mut weeks, mut nth, mut months) = (1u32, None::<u32>, None::<u32>);
    // every so many days; the times after the first; next week, next month
    let (mut days, mut more, mut later) = (1u32, Vec::<(i32, i32, bool)>::new(), None::<&str>);
    let of_month = words.iter().any(|w| w.starts_with("month"));
    let (mut bare, mut exactly) = (false, false);
    let this_year = localtime(now).tm_year + 1900;
    let mut in_year = None::<i32>;
    let mut i = 0;
    while i < words.len() {
        let (w, after, before) = (words[i], words.get(i + 1).copied().unwrap_or(""), if i > 0 { words[i - 1] } else { "" });
        i += 1;
        if let Some((d, many)) = weekday(w) {
            every |= many;
            match on.last().copied().filter(|_| matches!(before, "to" | "-" | "until" | "through")) {
                Some(from) => on.extend((1..7).map(|k| (from + k) % 7).take_while(|k| *k != (d + 1) % 7)),
                None => on.push(d),
            }
            continue;
        }
        let often = matches!(before, "every" | "each");
        let count = if w == "other" { Some(2) } else { ordinal(w).or(number(w)).filter(|n| (1..=31).contains(n)) };
        // the first monday of the month · every second friday, every 2 weeks · every 3 months, every other month
        if let Some(n) = count.filter(|n| *n < 6 || *n == 31).filter(|_| of_month && weekday(after).is_some()) {
            nth = Some(n);
            continue;
        }
        if let Some(n) = count.filter(|n| often && (2..=26).contains(n)).filter(|_| weekday(after).is_some() || after.starts_with("week") && !after.starts_with("weekd") && !after.starts_with("weeke")) {
            (weeks, every) = (n, true);
            continue;
        }
        if let Some(n) = count.filter(|n| often && [2, 3, 4, 6].contains(n) && after.starts_with("month")) {
            (months, every) = (Some(n), true);
            continue;
        }
        if let Some(n) = count.filter(|n| often && !of_month && w != "last" && (2..=31).contains(n) && matches!(after, "day" | "days")) {
            (days, every) = (n, true);
            continue;
        }
        if often && count.is_some_and(|n| n > 1) && after.starts_with("month") {
            return Err("every 2, 3, 4 or 6 months: those I can keep apart".into());
        }
        if let Some((a, b)) = w.split_once('-').and_then(|(a, b)| Some((weekday(a)?.0, weekday(b)?.0))) {
            on.extend((0..7).map(|k| (a + k) % 7).take_while(|k| *k != (b + 1) % 7));
            every = true;
            continue;
        }
        let said = |c: &str| ["st", "nd", "rd", "th"].iter().find_map(|e| c.strip_suffix(e)).unwrap_or(c).trim_end_matches('.').parse::<i32>().ok().filter(|d| (1..=31).contains(d));
        let spelled = said(w).or(ordinal(w).filter(|n| *n < 6).map(|n| n as i32));
        let of = usize::from(after == "of");
        // 24 december, the first of january, december 24th, 2026-12-24, 24.12.2026
        if let (Some(d), Some(m)) = (spelled, words.get(i + of).and_then(|m| month(m))) {
            date = Some((None, m, d));
            i += 1 + of;
        } else if let (Some(m), Some(d)) = (month(w), said(after)) {
            date = Some((None, m, d));
            i += 1;
        } else if let Some(y) = w.parse::<i32>().ok().filter(|y| (2020..2200).contains(y)) {
            date = date.map(|d| (Some(y), d.1, d.2));
        } else if w.matches('-').count() == 2 || w.matches('.').count() == 2 {
            let n: Vec<i32> = w.split(['-', '.']).filter_map(|n| n.parse().ok()).collect();
            date = Some(match n[..] {
                [y, m, d] if y > 31 => (Some(y), m - 1, d),
                [d, m, y] => (Some(if y < 100 { 2000 + y } else { y }), m - 1, d),
                [d, m] => (None, m - 1, d),
                _ => return Err(odd(w)),
            });
        } else if let Some(d) = ordinal(w) {
            mday = Some(d);
        } else if let Some(c) = clock.captures(w).filter(|_| !matches!(before, "to" | "-" | "until" | "every" | "each")) {
            let ampm = c.get(3).map(|m| m.as_str()).or(Some(after).filter(|a| matches!(*a, "am" | "pm")));
            i += usize::from(c.get(3).is_none() && ampm.is_some());
            // (a bare number is a time after "at", or with a day beside it)
            if c.get(2).is_none() && ampm.is_none() && words.len() == 1 {
                return Err(SAY_WHEN.into());
            }
            let (mut h, mi): (i32, i32) = (c[1].parse().unwrap_or(99), c.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(99)));
            match ampm { Some("pm") if h < 12 => h += 12, Some("am") if h == 12 => h = 0, _ => {} }
            if h > 23 || mi > 59 {
                return Err(none());
            }
            // (nobody means five in the night by "at 5"; 05:00 is what it says)
            bare |= ampm.is_none() && (1..=11).contains(&h) && !w.starts_with('0');
            exactly |= c.get(2).is_some();
            match time { None => time = Some((h, mi, ampm.is_some())), Some(_) => more.push((h, mi, ampm.is_some())) }
        } else {
            match w {
                "every" | "each" | "daily" | "weekly" | "monthly" => every = true,
                "next" | "this" if after == "year" => {}
                "year" if matches!(before, "next" | "this") => in_year = Some(this_year + i32::from(before == "next")),
                "year" | "yearly" | "annually" | "years" => every = true,
                "fortnight" | "fortnightly" | "biweekly" => (weeks, every) = (2, true),
                "quarter" | "quarterly" => (months, every) = (Some(3), true),
                "weekday" | "weekdays" | "workday" | "workdays" => (every, on) = (true, (1..6).collect()),
                "weekend" | "weekends" => (every, on) = (every || w == "weekends", vec![6, 0]),
                "today" => ahead = Some(0),
                "tonight" => (ahead, part) = (Some(0), Some("night")),
                "tomorrow" => ahead = Some(if before == "after" { 2 } else { 1 }),
                "morning" | "afternoon" | "evening" | "night" => part = Some(w),
                "mornings" | "afternoons" | "evenings" | "nights" => (every, part) = (true, Some(&w[..w.len() - 1])),
                "noon" | "midday" => time = Some((12, 0, true)),
                "midnight" => time = Some((24, 0, true)),
                "next" if matches!(after, "week" | "month") => later = Some(after),
                "next" => next = true,
                "this" if matches!(after, "morning" | "afternoon" | "evening") => ahead = Some(0),
                "end" if words.iter().any(|w| w.starts_with("month")) => mday = Some(31),
                "at" | "on" | "the" | "of" | "in" | "and" | "around" | "about" | "a" | "to" | "-" | "until" | "through" | "day" | "days" | "week" | "weeks" | "month" | "months" | "this"
                    | "after" | "once" | "o'clock" | "oclock" | "&" | "+" | "always" => {}
                _ => return Err(odd(w)),
            }
        }
    }
    if let Some(y) = in_year {
        date = Some(date.map(|d| (d.0.or(Some(y)), d.1, d.2)).ok_or("say the day, too: '3 march next year'")?);
    }
    // monday, wednesday and friday at 18: each of them, every week
    let two = on.iter().any(|d| *d != on[0]) && !words.contains(&"weekend");
    if two && !every && date.is_none() && mday.is_none() && ahead.is_none() && later.is_none() {
        if next || words.contains(&"this") {
            return Err("that is more than one day: 'every monday and friday at 9', or one of them for each".into());
        }
        every = true;
    }
    let known = time.is_some();
    let half = |h: i32, sure: bool| if !sure && matches!(part, Some("afternoon" | "evening" | "night")) && (1..=12).contains(&h) && !(part == Some("night") && h < 5) {
        h + if h == 12 && part == Some("afternoon") { 0 } else { 12 } // "at 8 tonight"; 12 at night is the end of the day
    } else { h };
    let (h, mi, sure) = time.unwrap_or(match part { None | Some("morning") => (9, 0, true), Some("afternoon") => (15, 0, true), Some("evening") => (19, 0, true), _ => (21, 0, true) });
    let h = half(h, sure);
    // Once, and only an hour: "at 5" is the next five o'clock there is, "tomorrow at 5" the one in the afternoon.
    let once = !every && !of_month && more.is_empty() && bare && part.is_none();
    let any_day = date.is_none() && mday.is_none() && on.is_empty() && later.is_none();
    let h = if once && any_day && ahead.is_none_or(|a| a == 0) && at_day(0, h, mi, now) <= now && at_day(0, h + 12, mi, now) > now || once && !exactly && h < 6 && !(any_day && ahead.is_none_or(|a| a == 0)) { h + 12 } else { h };
    let lt = localtime(now);
    if let Some(what) = later.filter(|_| !every && date.is_none() && ahead.is_none() && more.is_empty()) {
        // next week (on friday), next month (on the 5th)
        let at = if what == "month" {
            if !on.is_empty() { return Err(SAY_WHEN.into()) }
            local_at(lt.tm_year + 1900, lt.tm_mon + 1, (mday.unwrap_or(1) as i32).min(month_days(lt.tm_year + 1900, lt.tm_mon + 1)), h, mi)
        } else {
            if mday.is_some() || on.len() > 1 { return Err(SAY_WHEN.into()) }
            at_day(7 - (lt.tm_wday + 6) % 7 + (on.first().map_or(0, |d| (*d as i32 + 6) % 7)), h, mi, now)
        };
        return Ok(json!({"at": at}));
    }
    let monthly = every && mday.is_some() || of_month && !words.contains(&"this") && mday.is_none_or(|_| every || words.contains(&"month") && !words.contains(&"end"));
    if (every || monthly) && !more.is_empty() {
        // at 8 and at 20: the same days, more than one time
        let one = |h: i32, mi: i32, sure: bool| format!("{:02}:{mi:02}", half(h, sure) % 24);
        let mut all: Vec<String> = more.iter().map(|m| one(m.0, m.1, m.2)).chain([one(h, mi, true)]).collect();
        all.sort();
        all.dedup();
        let first = all.remove(0);
        // (this one parsed again with its first time only, then given the others)
        // (the 10 of "10 march" is no time)
        let dated = |i: usize| words.get(i + 1).is_some_and(|m| month(m).is_some()) || i > 0 && month(words[i - 1]).is_some() && (i < 2 || !clock.is_match(words[i - 2])) || i > 0 && matches!(words[i - 1], "every" | "each");
        let again: Vec<&str> = words.iter().copied().enumerate().filter(|(i, w)| dated(*i) || !clock.is_match(w) && !matches!(*w, "am" | "pm" | "noon" | "midday" | "midnight" | "at" | "and" | "morning" | "evening" | "afternoon" | "night")).map(|w| w.1).collect();
        let mut t = read(&format!("{} at {first}", again.join(" ")), now, deep + 1)?;
        if !all.is_empty() {
            t["also"] = json!(all);
        }
        return Ok(t);
    } else if !more.is_empty() {
        return Err("one time, or 'every day at 8 and 20'".into());
    }
    if every || monthly {
        // two rules at once ("every 2 months on the first friday"): said, not half done
        if [nth.is_some(), months.is_some(), weeks > 1, days > 1, date.is_some()].into_iter().filter(|b| *b).count() > 1 || monthly && (weeks > 1 || days > 1) {
            return Err(format!("that is two rules at once: set one for each. Otherwise {SAY_WHEN}"));
        }
        let d = format!("{:02}:{mi:02}", h % 24);
        on.sort_unstable();
        on.dedup();
        return if let Some((None, m, day)) = date.filter(|_| on.is_empty() && ahead.is_none() && months.is_none()) {
            // every year on 24 december
            if !(0..12).contains(&m) || !(1..=month_days(2028, m)).contains(&day) { Err("that day doesn't exist".into()) }
                else { Ok(json!({"daily": d, "mday": day, "months": [m]})) }
        } else if let Some(n) = nth.filter(|_| on.len() == 1 && date.is_none() && ahead.is_none() && mday.is_none()) {
            Ok(json!({"daily": d, "on": [DAYS[on[0]].0], "nth": n}))
        } else if let Some(n) = months.filter(|_| on.is_empty() && date.is_none() && ahead.is_none()) {
            // (a quarter begins in January; "every 3 months" counts from this one)
            let quarter = words.iter().any(|w| w.starts_with("quarter"));
            let (from, day) = if quarter { (0, 1) } else { (lt.tm_mon as u32, lt.tm_mday as u32) };
            let mut all: Vec<u32> = (0..12 / n).map(|k| (from + k * n) % 12).collect();
            all.sort_unstable();
            Ok(json!({"daily": d, "mday": mday.unwrap_or(day), "months": all}))
        } else if days > 1 && date.is_none() && ahead.is_none() && on.is_empty() && !monthly {
            let first = around(&json!({"daily": d}), now).1.unwrap_or(now);
            Ok(json!({"daily": d, "days": days, "from": day_no(first)}))
        } else if words.contains(&"year") && date.is_none() && ahead.is_none() && on.is_empty() && mday.is_none() || words.contains(&"yearly") && words.len() == 1 {
            Ok(json!({"daily": d, "mday": lt.tm_mday, "months": [lt.tm_mon]}))
        } else if weeks > 1 && date.is_none() && ahead.is_none() && !monthly {
            let on: Vec<&str> = if on.is_empty() { vec![DAYS[1].0] } else { on.iter().map(|d| DAYS[*d].0).collect() };
            let mut t = json!({"daily": d, "on": on});
            // the first of them is the next one there is
            let first = around(&t, now).1.unwrap_or(now);
            t["weeks"] = json!(weeks);
            t["from"] = json!(week(first));
            Ok(t)
        } else if date.is_some() || ahead.is_some() || !on.is_empty() && monthly || words.iter().any(|w| w.starts_with("year")) {
            Err(SAY_WHEN.into())
        } else if monthly {
            Ok(json!({"daily": d, "mday": mday.unwrap_or(1)}))
        } else if words.contains(&"week") || words.contains(&"weekly") || !on.is_empty() {
            let on = if on.is_empty() { vec![1] } else { on };
            if on.len() == 7 { Ok(json!({"daily": d})) } else { Ok(json!({"daily": d, "on": on.iter().map(|d| DAYS[*d].0).collect::<Vec<_>>()})) }
        } else if known || part.is_some() {
            Ok(json!({"daily": d}))
        } else {
            Err(SAY_WHEN.into())
        };
    }
    let at = if let Some((y, m, d)) = date {
        let there = |y: i32| (1..=month_days(y, m)).contains(&d);
        if !(0..12).contains(&m) || !there(y.unwrap_or(2028)) {
            return Err("that day doesn't exist".into());
        }
        // (without a year: the next one there is, and the 29th of February isn't in every year)
        let at = y.map_or_else(|| (0..9).map(|k| this_year + k).filter(|y| there(*y)).map(|y| local_at(y, m, d, h, mi)).find(|at| *at > now).unwrap_or(now), |y| local_at(y, m, d, h, mi));
        its_day(at, h, &on)?
    } else if let Some(d) = mday {
        let of = |k: i32| local_at(lt.tm_year + 1900, lt.tm_mon + k, (d as i32).min(month_days(lt.tm_year + 1900, lt.tm_mon + k)), h, mi);
        its_day(if of(0) > now { of(0) } else { of(1) }, h, &on)?
    } else if !on.is_empty() {
        let to = |d: usize| (0..=7).map(|k| at_day(k, h, mi, now)).find(|t| *t > now && localtime(at_day(0, 12, 0, *t - f64::from((h / 24) * 3600))).tm_wday == d as i32
            && !(next && localtime(*t).tm_yday == lt.tm_yday)).unwrap_or(now);
        on.iter().map(|d| to(*d)).fold(f64::MAX, f64::min)
    } else if known || part.is_some() || ahead.is_some_and(|a| a > 0) {
        let at = at_day(ahead.unwrap_or(0), h, mi, now);
        // "at 9am" said at 10am means tomorrow
        if at <= now && ahead.is_none() { at_day(1, h, mi, now) } else { at }
    } else {
        return Err(SAY_WHEN.into());
    };
    to_come(at, now)
}

/// A date and a day of the week were said: do they go together?
fn its_day(at: f64, h: i32, on: &[usize]) -> Result<f64, String> {
    let day = at - f64::from((h / 24) * 3600);
    if on.iter().any(|d| *d as i32 != localtime(day).tm_wday) {
        return Err(format!("{}: which of the two is it?", chuck_store::ledger::stamp_at(day as i64, "%-d %B %Y is a %A")));
    }
    Ok(at)
}

fn expand(p: &str) -> String {
    match (p.strip_prefix('~'), std::env::var("HOME")) {
        (Some(rest), Ok(home)) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => p.to_string(),
    }
}

/// when I log in, every time the computer starts
fn starts(t: &str) -> bool {
    re(r"^(?:when|every time|each time)\s+(?:i\s+(?:turn on|start|boot|switch on)\s+(?:the|my|this)\s+(?:computer|pc|laptop|machine)|i\s+log\s*in|(?:the|my|this)\s+(?:computer|pc|laptop|machine)\s+(?:starts|boots|is turned on|turns on)(?:\s+up)?)$").is_match(t)
}

/// monday, tue
pub(crate) fn a_day(w: &str) -> bool {
    DAYS.iter().any(|(s, l)| w == *s || w.trim_end_matches('s').eq_ignore_ascii_case(l))
}

/// Does a date begin here: `13 january`, `june 13`, `the 13th`, `2027-01-05T09:30`, `24/12`?
pub(crate) fn a_date(w: &str, after: &str) -> bool {
    let day = |w: &str| ["st", "nd", "rd", "th"].iter().find_map(|e| w.strip_suffix(e)).unwrap_or(w).trim_end_matches('.').parse::<u32>().is_ok_and(|d| (1..=31).contains(&d));
    day(w) && a_month(after) || a_month(w) && day(after) || w == "the" && !after.ends_with(|c: char| c.is_ascii_digit()) && day(after)
        || re(r"^(?:\d{4}-\d\d?-\d\d?|\d{1,2}\.\d{1,2}\.\d{4}|\d{1,2}/\d{1,2}(?:/\d{2,4})?)").is_match(w)
}

/// A date that is one day here and another there, and what to write instead.
pub(crate) fn two_ways(t: &str) -> Option<String> {
    plainer(&t.to_lowercase()).err().filter(|e| e.contains("two different days"))
}

pub(crate) fn a_month(w: &str) -> bool {
    w.len() >= 3 && MONTHS.iter().any(|m| m.starts_with(w))
}

/// What people write -> a trigger. Err: what to write instead.
pub fn parse_when(text: &str, now: f64) -> Result<Value, String> {
    let raw = text.trim().trim_end_matches([':', ',']).trim();
    let t = raw.to_lowercase();
    if !t.starts_with("when") {
        let t = plainer(&t.split_whitespace().collect::<Vec<_>>().join(" "))?.replace("a.m.", "am").replace("p.m.", "pm").replace(',', " ").replace('\u{2013}', "-");
        let words: Vec<&str> = t.split_whitespace().collect();
        let t = words.join(" ");
        if let Some(r) = exact(&t, now).or_else(|| from_now(&t, now)) {
            return r;
        }
        let every = |n: u64| if n < 60 { Err("the shortest interval is a minute".to_string()) } else { Ok(json!({"every": n})) };
        return match words[..] {
            ["in", ref rest @ ..] if span(rest).is_some() => Ok(json!({"at": now + span(rest).unwrap_or(0) as f64})),
            ["hourly"] => every(3600),
            ["every" | "each", "other", u] if unit(u).is_some() => every(2 * unit(u).unwrap_or(1)),
            // every second day, every third week
            ["every" | "each", n, u] if ordinal(n).is_some_and(|n| n < 31) && unit(u).is_some() => every(ordinal(n).unwrap_or(1) as u64 * unit(u).unwrap_or(1)),
            ["at" | "on", "startup" | "start" | "boot" | "login"] | ["every" | "each", "startup" | "boot" | "login" | "start"] => Ok(json!({"startup": true})),
            ["every" | "each", "time", ..] if starts(&t) => Ok(json!({"startup": true})),
            ["every" | "each", ref rest @ ..] if span(rest).is_some() => every(span(rest).unwrap_or(0)),
            _ => within(&words.join(" "), now).unwrap_or_else(|| day_and_time(&t, now)),
        };
    }
    if starts(&t) {
        return Ok(json!({"startup": true}));
    }
    if let Some(c) = re(r"^when\s+(?:the\s+|my\s+)?(?:laptop'?s?\s+)?battery\s+(?:is\s+|gets\s+|goes\s+|falls\s+|drops\s+|rises\s+)*(below|under|<|above|over|>|low|full|empty|charged)(?:\s*(\d{1,3})\s*%?)?$").captures(&t) {
        let side = if matches!(&c[1], "below" | "under" | "<" | "low" | "empty") { "below" } else { "above" };
        let at = c.get(2).map_or(if side == "below" { 20 } else { 95 }, |n| n.as_str().parse::<u64>().unwrap_or(20)).clamp(1, 99);
        return Ok(json!({"battery": side, "at_percent": at}));
    }
    if re(r"^when\s+\S*(?:://|www\.)\S*\s+changes$").is_match(&t) {
        return Err("a page is looked at every so often: `every 2h: look at <address> and tell me if … changed`".into());
    }
    if re(r"^when\s+(?:the\s+|my\s+)?disk\s+(?:is|gets|runs)\s+(?:nearly\s+|almost\s+)?full$").is_match(&t) {
        return Ok(json!({"disk": "/", "above": 90}));
    }
    if let Some(c) = re(r"^when\s+(?:the\s+)?disk\s+(?:([/~]\S*)\s+)?(?:is\s+)?(?:above|over|>)\s*(\d{1,3})\s*%?$").captures(&t) {
        let above: u64 = c[2].parse::<u64>().unwrap_or(90).clamp(1, 99);
        return Ok(json!({"disk": expand(c.get(1).map_or("/", |m| m.as_str())), "above": above}));
    }
    if re(r"^when\s+(?:a|any)\s+(?:service|unit)\s+fails$").is_match(&t) {
        return Ok(json!({"unit_failed": true}));
    }
    if let Some(c) = re(r"(?i)^when\s+`([^`]+)`\s+changes$").captures(raw) {
        return Ok(json!({"command": c[1].trim(), "changes": true}));
    }
    if let Some(c) = re(r"(?i)^when\s+(.+?)\s+changes$").captures(raw) {
        return Ok(json!({"watch": expand(c[1].trim().trim_matches(['\'', '"']))}));
    }
    Err(SAY_WHEN.into())
}

/// a, b and c
fn in_words(w: &[&str]) -> String {
    match w { [] => String::new(), [one] => one.to_string(), [most @ .., last] => format!("{} and {last}", most.join(", ")) }
}

/// The weekdays of a `daily` trigger that isn't for every day.
fn on_days(trig: &Value) -> Vec<usize> {
    trig.get("on").and_then(Value::as_array).into_iter().flatten().filter_map(|d| DAYS.iter().position(|(n, _)| Some(*n) == d.as_str())).collect()
}

fn day_no(at: f64) -> i64 {
    ((at + localtime(at).tm_gmtoff as f64) / 86_400.0).floor() as i64
}

/// The number of the week a moment is in here (from Monday to Sunday).
fn week(at: f64) -> i64 {
    (day_no(at) + 3).div_euclid(7)
}

/// The times of day of a `daily` trigger, in order.
fn times(when: &Value) -> Vec<&str> {
    when.get("daily").into_iter().chain(when.get("also").and_then(Value::as_array).into_iter().flatten()).filter_map(Value::as_str).collect()
}

fn months_of(trig: &Value) -> Vec<i32> {
    trig.get("months").and_then(Value::as_array).into_iter().flatten().filter_map(|m| m.as_i64().map(|m| m as i32)).collect()
}

/// The last time a `daily` trigger was for, and the next one.
fn around(when: &Value, now: f64) -> (Option<f64>, Option<f64>) {
    let (on, mday, lt) = (on_days(when), when.get("mday").and_then(Value::as_u64).map(|d| d as i32), localtime(now));
    // hh:mm from the calendar, not "now minus the wall-clock difference":
    // on the day the clocks go back that fired twice
    let n = |k: &str| when.get(k).and_then(Value::as_i64);
    let (weeks, from, nth, months) = (n("weeks").unwrap_or(1).max(1), n("from").unwrap_or(0), n("nth"), months_of(when));
    let days = n("days").unwrap_or(1).max(1);
    let far = if !months.is_empty() { 366 } else if days > 1 { days as i32 } else if weeks > 1 { 7 * weeks as i32 } else if nth.is_some() { 62 } else { 31 };
    let is = |k: i32| {
        let noon = local_at(lt.tm_year + 1900, lt.tm_mon, lt.tm_mday + k, 12, 0);
        let t = localtime(noon);
        (on.is_empty() || on.contains(&(t.tm_wday as usize))) && (months.is_empty() || months.contains(&t.tm_mon))
            && mday.is_none_or(|d| t.tm_mday == d.min(month_days(t.tm_year + 1900, t.tm_mon)))
            && (weeks == 1 || (week(noon) - from).rem_euclid(weeks) == 0) && (days == 1 || (day_no(noon) - from).rem_euclid(days) == 0)
            && nth.is_none_or(|n| if n > 5 { t.tm_mday + 7 > month_days(t.tm_year + 1900, t.tm_mon) } else { i64::from((t.tm_mday - 1) / 7 + 1) == n })
    };
    let clock: Vec<(i32, i32)> = times(when).iter().map(|d| d.split_once(':').map_or((0, 0), |(h, m)| (h.parse().unwrap_or(0), m.parse().unwrap_or(0)))).collect();
    let at = |k: i32, (h, m): (i32, i32)| local_at(lt.tm_year + 1900, lt.tm_mon, lt.tm_mday + k, h, m);
    ((0..=far).map(|k| -k).filter(|k| is(*k)).flat_map(|k| clock.iter().rev().map(move |c| at(k, *c))).find(|t| *t <= now),
     (0..=far).filter(|k| is(*k)).flat_map(|k| clock.iter().map(move |c| at(k, *c))).find(|t| *t > now))
}

pub fn describe(trig: &Value) -> String {
    said_at(trig, crate::now())
}

fn said_at(trig: &Value, now: f64) -> String {
    if let Some(n) = trig.get("every").and_then(Value::as_u64) {
        for (name, sec) in [("week", 604800), ("day", 86400), ("hour", 3600), ("minute", 60)] {
            if n % sec == 0 {
                let k = n / sec;
                return if k == 1 { format!("every {name}") } else { format!("every {k} {name}s") };
            }
        }
        return format!("every {n}s");
    }
    if trig.get("daily").is_some() {
        if let Some(d) = regular(&times(trig)) {
            return match &on_days(trig)[..] { [] => d, [1, 2, 3, 4, 5] => format!("{d}, on weekdays"), on => format!("{d}, on {}", in_words(&on.iter().map(|k| DAYS[*k].1).collect::<Vec<_>>())) };
        }
        let d = in_words(&times(trig));
        let on: Vec<usize> = on_days(trig);
        let nth = |n: u64| match n { 31 => "last".to_string(), n => format!("{n}{}", match n { 1 | 21 => "st", 2 | 22 => "nd", 3 | 23 => "rd", _ => "th" }) };
        let (n, months) = (|k: &str| trig.get(k).and_then(Value::as_u64), months_of(trig));
        let named: Vec<String> = months.iter().filter_map(|m| MONTHS.get(*m as usize)).map(|m| m[..1].to_uppercase() + &m[1..]).collect();
        let named: Vec<&str> = named.iter().map(String::as_str).collect();
        let days = in_words(&on.iter().map(|k| DAYS[*k].1).collect::<Vec<_>>());
        if let (Some(day), true) = (n("mday"), !named.is_empty()) {
            return if named.len() == 1 { format!("every year on {day} {} at {d}", named[0]) } else {
                format!("on the {} of {} at {d}", if day == 31 { "last day".into() } else { nth(day) }, in_words(&named)) };
        }
        if let Some(k) = n("nth") {
            return format!("on the {} {days} of every month at {d}", match k { 1 => "first".into(), 2 => "second".into(), 3 => "third".into(), 4 => "fourth".into(), k => nth(k) });
        }
        if let Some(k) = n("days").filter(|k| *k > 1) {
            return if k == 2 { format!("every second day at {d}") } else { format!("every {k} days at {d}") };
        }
        if let Some(k) = n("weeks").filter(|k| *k > 1) {
            return if k == 2 { format!("every second {days} at {d}") } else { format!("every {k} weeks on {days} at {d}") };
        }
        return match (trig.get("mday").and_then(Value::as_u64), &on[..]) {
            (Some(31), _) => format!("on the last day of every month at {d}"),
            (Some(n), _) => format!("on the {n}{} of every month at {d}", match n { 1 | 21 => "st", 2 | 22 => "nd", 3 | 23 => "rd", _ => "th" }),
            (_, []) => format!("daily at {d}"),
            (_, [1, 2, 3, 4, 5]) => format!("every weekday at {d}"),
            (_, days) => format!("every {} at {d}", in_words(&days.iter().map(|k| DAYS[*k].1).collect::<Vec<_>>())),
        };
    }
    if let Some(at) = trig.get("at").and_then(Value::as_f64) {
        // (which year, when it isn't plain)
        let far = localtime(at).tm_year != localtime(now).tm_year && (at - now).abs() > 180.0 * 86400.0;
        return format!("at {}", chuck_store::ledger::stamp_at(at as i64, if far { "%a %d %b %Y %H:%M" } else { "%a %d %b %H:%M" }));
    }
    if let Some(w) = trig.get("watch").and_then(Value::as_str) {
        return format!("when {w} changes");
    }
    if trig.get("startup").is_some() {
        return "every time the computer starts".into();
    }
    if let Some(side) = trig.get("battery").and_then(Value::as_str) {
        return format!("when the battery is {side} {}%", trig.get("at_percent").and_then(Value::as_u64).unwrap_or(20));
    }
    if trig.get("unit_failed").and_then(Value::as_bool) == Some(true) {
        return "when a service fails".into();
    }
    if let Some(d) = trig.get("disk").and_then(Value::as_str) {
        return format!("when disk {d} is above {}%", trig.get("above").and_then(Value::as_u64).unwrap_or(90));
    }
    if let Some(c) = trig.get("command").and_then(Value::as_str) {
        return format!("when `{c}` changes");
    }
    "?".into()
}

/// What a trigger looks at, outside plain code: the probes are passed in,
/// so every trigger is tested without a clock or a system.
pub trait Probe {
    /// A cheap fingerprint of a file or folder ("missing" when it isn't there).
    fn signature(&self, path: &str) -> String;
    fn failed_units(&self) -> Vec<String>;
    fn disk_percent(&self, path: &str) -> Option<f64>;
    fn run(&self, cmd: &str) -> String;
    /// How full the computer's own battery is (0 to 100), and whether it is being charged.
    fn battery(&self) -> Option<(f64, bool)>;
    /// Another one each time the computer starts.
    fn boot(&self) -> String;
}

fn same_day(a: f64, b: f64) -> bool {
    let (a, b) = (localtime(a), localtime(b));
    (a.tm_year, a.tm_yday) == (b.tm_year, b.tm_yday)
}

fn sha1(s: &str) -> String {
    chuck_store::checkpoint::sha1_hex(s.as_bytes())
}

/// Seconds from `then` to now. A `then` that is still to come was written while the clock was wrong: long ago.
fn gone(then: f64, now: f64) -> f64 {
    if then > now + 120.0 { f64::INFINITY } else { now - then }
}

/// What keeps happening is told once in so many seconds, not at every look: each time wakes an AI.
const AGAIN: f64 = 300.0;
/// What never comes to rest (a day's download) is told after this long all the same.
const RESTLESS: f64 = 1800.0;

/// Is this daemon due? -> (due, why, its new state). No model call.
pub fn check(when: &Value, state: &Value, last_run: f64, now: f64, probe: &dyn Probe) -> (bool, String, Value) {
    let mut st: Map<String, Value> = state.as_object().cloned().unwrap_or_default();
    let again = |st: &Map<String, Value>| st.get("told").and_then(Value::as_f64).is_none_or(|at| gone(at, now) >= AGAIN);
    if let Some(n) = when.get("every").and_then(Value::as_f64) {
        return (gone(last_run, now) >= n, describe(when), Value::Object(st));
    }
    // (more than a day ahead: the clock was wrong then. Less can be a clock that is put right a little after each start)
    let last_run = if last_run > now + 86_400.0 { 0.0 } else { last_run };
    if let Some(at) = when.get("at").and_then(Value::as_f64) {
        return (now >= at && last_run < at, "it's time".into(), Value::Object(st));
    }
    if let Some(d) = when.get("daily").and_then(Value::as_str) {
        // one missed while the computer was off is made up for, unless the
        // next is nearly here anyway
        let (last, next) = around(when, now);
        let due = last.is_some_and(|at| last_run < at && (now - at < 3600.0 || next.is_none_or(|n| n - now > 6.0 * 3600.0) || same_day(at, now)));
        let d = last.map_or(d.to_string(), |at| chuck_store::ledger::stamp_at(at as i64, "%H:%M"));
        return (due, format!("it's {d}"), Value::Object(st));
    }
    if let Some(w) = when.get("watch").and_then(Value::as_str) {
        let sig = probe.signature(w);
        // (one an older Chuck wrote has no names in it: "newest:files:bytes")
        let same = |p: &str| p == sig || p.matches(':').count() == 2 && sig.strip_prefix(p).is_some_and(|r| r.starts_with(':'));
        let known = st.get("sig").and_then(Value::as_str).map(same);
        if known != Some(false) {
            st.insert("sig".into(), json!(sig));
            st.remove("seen");
            st.remove("since");
            return (false, String::new(), Value::Object(st));
        }
        // it changed: told when it has come to rest, as one thing (a download that goes on isn't a new one at every look)
        let rests = st.insert("seen".into(), json!(sig)).is_some_and(|p| p == json!(sig));
        let since = st.get("since").and_then(Value::as_f64).unwrap_or(now);
        st.insert("since".into(), json!(since));
        let due = (rests || gone(since, now) >= RESTLESS) && again(&st);
        if due {
            st.insert("sig".into(), json!(sig));
            st.insert("told".into(), json!(now));
            st.remove("seen");
            st.remove("since");
        }
        return (due, format!("{w} changed"), Value::Object(st));
    }
    if when.get("unit_failed").and_then(Value::as_bool) == Some(true) {
        let mut units = probe.failed_units();
        units.sort();
        let prev: Option<Vec<String>> = st.get("units").and_then(|v| serde_json::from_value(v.clone()).ok());
        let new: Vec<&String> = units.iter().filter(|u| !prev.as_ref().is_some_and(|p| p.contains(u))).collect();
        let why = format!("failed: {}", new.iter().take(5).map(|s| s.as_str()).collect::<Vec<_>>().join(", "));
        let fails = prev.is_some() && !new.is_empty();
        // (one that starts and fails, over and over: what failed since the last time told waits for the next)
        let due = fails && again(&st);
        if due {
            st.insert("told".into(), json!(now));
        }
        let told = |u: &String| due || !fails || prev.as_ref().is_some_and(|p| p.contains(u));
        st.insert("units".into(), json!(units.iter().filter(|u| told(u)).collect::<Vec<_>>()));
        return (due, why, Value::Object(st));
    }
    if when.get("startup").is_some() {
        let boot = probe.boot();
        let prev = st.insert("boot".into(), json!(boot));
        return (prev.is_some_and(|p| p != json!(boot)), "the computer started".into(), Value::Object(st));
    }
    if let Some(side) = when.get("battery").and_then(Value::as_str) {
        let at = when.get("at_percent").and_then(Value::as_f64).unwrap_or(20.0);
        let Some((pct, charging)) = probe.battery() else { return (false, String::new(), Value::Object(st)) };
        // once each time: low and not on the charger; full enough, and still on it
        // (it stays told while it goes up and down by a hundredth or two around that)
        let was = st.get("battery").and_then(Value::as_bool).unwrap_or(false);
        let near = if was { 3.0 } else { 0.0 };
        let is = if side == "below" { pct < at + near && !charging } else { pct > at - near && charging };
        st.insert("battery".into(), json!(is));
        return (is && !was, format!("the battery is at {pct:.0}%"), Value::Object(st));
    }
    if let Some(d) = when.get("disk").and_then(Value::as_str) {
        let above = when.get("above").and_then(Value::as_f64).unwrap_or(90.0);
        let pct = probe.disk_percent(d);
        let was = st.get("above").and_then(Value::as_bool).unwrap_or(false);
        // (told once, not each time it goes a little under and over)
        let now_above = pct.is_some_and(|p| p > if was { above - 2.0 } else { above });
        st.insert("above".into(), json!(now_above));
        // edge-triggered, and again every 6 hours while it stays above
        let due = now_above && (!was || pct.is_some_and(|p| p > above) && gone(last_run, now) >= 6.0 * 3600.0);
        return (due, pct.map(|p| format!("disk {d} is {p:.0}% full")).unwrap_or_default(), Value::Object(st));
    }
    if let Some(c) = when.get("command").and_then(Value::as_str) {
        // a command (checkupdates asks the mirrors) runs every few minutes, not every tick
        let poll = when.get("poll").and_then(Value::as_f64).unwrap_or(COMMAND_POLL);
        if gone(st.get("polled").and_then(Value::as_f64).unwrap_or(0.0), now) < poll {
            return (false, String::new(), Value::Object(st));
        }
        st.insert("polled".into(), json!(now));
        let out = probe.run(c);
        let h = sha1(&out);
        let prev = st.insert("hash".into(), json!(h));
        let tail: String = out.chars().rev().take(2000).collect::<Vec<_>>().into_iter().rev().collect();
        st.insert("out".into(), json!(tail));
        return (prev.is_some_and(|p| p != json!(h)), format!("`{c}` output changed"), Value::Object(st));
    }
    (false, String::new(), Value::Object(st))
}

/// What the trigger saw, for the woken agent (no need to look again).
pub fn detail(when: &Value, state: &Value) -> String {
    if let (Some(c), Some(out)) = (when.get("command").and_then(Value::as_str), state.get("out").and_then(Value::as_str)) {
        return format!("`{c}` now prints:\n{out}");
    }
    if when.get("unit_failed").and_then(Value::as_bool) == Some(true) {
        if let Some(units) = state.get("units").and_then(Value::as_array).filter(|u| !u.is_empty()) {
            return format!("Failed units now: {}", units.iter().take(20).filter_map(Value::as_str).collect::<Vec<_>>().join(", "));
        }
    }
    String::new()
}

/// The trigger's command, when it has one (it must pass the read-only check).
pub fn command(when: &Value) -> Option<&str> {
    when.get("command").and_then(Value::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        sigs: RefCell<std::collections::HashMap<String, String>>,
        units: RefCell<Vec<String>>,
        disk: RefCell<f64>,
        battery: RefCell<Option<(f64, bool)>>,
        out: RefCell<String>,
        ran: RefCell<Vec<String>>,
    }

    impl Probe for Fake {
        fn signature(&self, p: &str) -> String {
            self.sigs.borrow().get(p).cloned().unwrap_or_else(|| "s0".into())
        }
        fn failed_units(&self) -> Vec<String> {
            self.units.borrow().clone()
        }
        fn disk_percent(&self, _: &str) -> Option<f64> {
            Some(*self.disk.borrow())
        }
        fn run(&self, cmd: &str) -> String {
            self.ran.borrow_mut().push(cmd.into());
            self.out.borrow().clone()
        }
        fn battery(&self) -> Option<(f64, bool)> {
            *self.battery.borrow()
        }
        fn boot(&self) -> String {
            self.sigs.borrow().get("boot").cloned().unwrap_or_default()
        }
    }

    #[test]
    fn what_people_write() {
        let now = local_at(2026, 2, 10, 10, 0); // Tue 10 Mar 2026, 10:00
        let describe = |t: &Value| said_at(t, now);
        assert_eq!(parse_when("every 30m", now).unwrap(), json!({"every": 1800}));
        assert_eq!(parse_when("every 2 hours", now).unwrap(), json!({"every": 7200}));
        assert_eq!(parse_when("every day", now).unwrap(), json!({"every": 86400}));
        assert_eq!(parse_when("daily 08:30", now).unwrap(), json!({"daily": "08:30"}));
        assert_eq!(parse_when("every day at 7pm", now).unwrap(), json!({"daily": "19:00"}));
        assert_eq!(parse_when("daily at 12am", now).unwrap(), json!({"daily": "00:00"}));
        assert_eq!(parse_when("when a service fails", now).unwrap(), json!({"unit_failed": true}));
        assert_eq!(parse_when("when disk / is above 90%", now).unwrap(), json!({"disk": "/", "above": 90}));
        assert_eq!(parse_when("when disk is above 90%", now).unwrap(), json!({"disk": "/", "above": 90}));
        assert_eq!(parse_when("when disk /home is above 80%", now).unwrap(), json!({"disk": "/home", "above": 80}));
        assert_eq!(parse_when("when `checkupdates` changes", now).unwrap(), json!({"command": "checkupdates", "changes": true}));
        assert_eq!(parse_when("when /etc/fstab changes", now).unwrap(), json!({"watch": "/etc/fstab"}));
        assert_eq!(parse_when("in 20m", now).unwrap(), json!({"at": now + 1200.0}));
        assert_eq!(describe(&parse_when("at 9am", now).unwrap()), "at Wed 11 Mar 09:00", "9am has passed: tomorrow");
        assert_eq!(describe(&parse_when("tomorrow at 9:15", now).unwrap()), "at Wed 11 Mar 09:15");
        assert_eq!(describe(&parse_when("at 5pm", now).unwrap()), "at Tue 10 Mar 17:00");
        // days of the week, of the month, dates
        let says = |w: &str| parse_when(w, now).map(|t| describe(&t)).unwrap_or_else(|e| format!("! {e}"));
        for (w, d) in [
            ("every sunday at 19:00", "every Sunday at 19:00"), ("every sunday evening", "every Sunday at 19:00"), ("sundays at 7pm", "every Sunday at 19:00"),
            ("weekly on sunday at 7 pm", "every Sunday at 19:00"), ("every week on friday", "every Friday at 09:00"), ("weekdays at 8", "every weekday at 08:00"),
            ("every weekday at 8:15", "every weekday at 08:15"), ("mon-fri at 8", "every weekday at 08:00"), ("every monday to friday at 8am", "every weekday at 08:00"),
            ("every monday and thursday at 7", "every Monday and Thursday at 07:00"), ("every weekend at 10", "every Sunday and Saturday at 10:00"),
            ("every mon, wed, fri at 6:30", "every Monday, Wednesday and Friday at 06:30"), ("every morning", "daily at 09:00"), ("every evening at 8", "daily at 20:00"),
            ("every night at midnight", "daily at 00:00"), ("every month on the 1st at 9", "on the 1st of every month at 09:00"), ("monthly", "on the 1st of every month at 09:00"),
            ("on the 15th of every month at 18:00", "on the 15th of every month at 18:00"), ("the last day of every month at 17:00", "on the last day of every month at 17:00"),
            ("friday at 15:00", "at Fri 13 Mar 15:00"), ("on tuesday at 9", "at Tue 17 Mar 09:00"), ("next tuesday at 15:00", "at Tue 17 Mar 15:00"), ("tuesday at 3pm", "at Tue 10 Mar 15:00"),
            ("tonight at 8", "at Tue 10 Mar 20:00"), ("at 8 tonight", "at Tue 10 Mar 20:00"), ("tomorrow", "at Wed 11 Mar 09:00"), ("tomorrow evening", "at Wed 11 Mar 19:00"),
            ("the day after tomorrow at noon", "at Thu 12 Mar 12:00"), ("24 december at 9", "at Thu 24 Dec 09:00"), ("on december 24th at 9am", "at Thu 24 Dec 09:00"),
            ("on 2026-12-24 at 09:00", "at Thu 24 Dec 09:00"), ("24.12.2026 at 9.30", "at Thu 24 Dec 09:30"), ("on the 1st at 10", "at Wed 01 Apr 10:00"), ("3 march at 9", "at Wed 03 Mar 2027 09:00"),
            ("every second friday at 9", "every second Friday at 09:00"), ("every other friday", "every second Friday at 09:00"), ("every 2 weeks on friday at 9", "every second Friday at 09:00"),
            ("every three weeks on monday and thursday at 7", "every 3 weeks on Monday and Thursday at 07:00"), ("biweekly on tuesday at 10", "every second Tuesday at 10:00"),
            ("every first monday of the month", "on the first Monday of every month at 09:00"), ("on the last friday of every month at 16:00", "on the last Friday of every month at 16:00"),
            ("the 2nd tuesday of each month at 8", "on the second Tuesday of every month at 08:00"), ("every year on 24 dec", "every year on 24 December at 09:00"),
            ("yearly on december 24th at 18:00", "every year on 24 December at 18:00"), ("every quarter", "on the 1st of January, April, July and October at 09:00"),
            ("every 3 months at 10", "on the 10th of March, June, September and December at 10:00"), ("on the 1st of march and september at 9", "on the 1st of March and September at 09:00"), ("every january and july on the last day", "on the last day of January and July at 09:00"), ("every other month on the 1st", "on the 1st of January, March, May, July, September and November at 09:00"),
            ("every 6 months on the last day at 17:00", "on the last day of March and September at 17:00"), ("every month on the last day at 17:00", "on the last day of every month at 17:00"),
            ("every last day of the month at 18:00", "on the last day of every month at 18:00"), ("every second day of the month", "on the 2nd of every month at 09:00"),
            ("every 2 months on the first friday", "! that is two rules"), ("every second week of the month", "! that is two rules"),
            ("every second day at 9", "every second day at 09:00"), ("every 3 days at 8pm", "every 3 days at 20:00"), ("every second day", "every 2 days"), ("every third week", "every 3 weeks"),
            ("every day at 8 and 20", "daily at 08:00 and 20:00"), ("weekdays at 9:00, 12:30 and 18:00", "every weekday at 09:00, 12:30 and 18:00"), ("twice a day", "daily at 09:00 and 21:00"),
            ("every evening at 8 and 10", "daily at 20:00 and 22:00"), ("every second friday at 8 and 5pm", "every second Friday at 08:00 and 17:00"), ("every year", "every year on 10 March at 09:00"),
            ("next month", "at Wed 01 Apr 09:00"), ("next month on the 5th at 10", "at Sun 05 Apr 10:00"), ("next week", "at Mon 16 Mar 09:00"), ("friday next week at 14", "at Fri 20 Mar 14:00"),
            ("sunday next week", "at Sun 22 Mar 09:00"), ("at the end of the month", "at Tue 31 Mar 09:00"), ("every end of the month at 17", "on the last day of every month at 17:00"),
            ("the first of january at 0:00", "at Fri 01 Jan 2027 00:00"), ("on the 2nd of april", "at Thu 02 Apr 09:00"), ("tomorrow at half past nine", "at Wed 11 Mar 09:30"), ("at quarter to six", "at Tue 10 Mar 17:45"),
            ("today at quarter past 11", "at Tue 10 Mar 11:15"), ("at ten to 6 pm", "at Tue 10 Mar 17:50"), ("ten minutes to 6 pm", "at Tue 10 Mar 17:50"), ("tomorrow at six pm", "at Wed 11 Mar 18:00"), ("at nine o'clock tonight", "at Tue 10 Mar 21:00"),
            ("this evening", "at Tue 10 Mar 19:00"), ("this afternoon at 3", "at Tue 10 Mar 15:00"),
            ("at startup", "every time the computer starts"), ("when i log in", "every time the computer starts"), ("every time I start my computer", "every time the computer starts"), ("when my laptop starts", "every time the computer starts"),
            ("when my battery is below 20%", "when the battery is below 20%"), ("when the battery gets low", "when the battery is below 20%"), ("when my battery is over 80", "when the battery is above 80%"), ("when the battery is full", "when the battery is above 95%"),
            ("in half an hour", "at Tue 10 Mar 10:30"), ("in 1h30m", "at Tue 10 Mar 11:30"), ("in an hour and a half", "at Tue 10 Mar 11:30"), ("in two days", "at Thu 12 Mar 10:00"),
            ("in 2 hours and 15 minutes", "at Tue 10 Mar 12:15"), ("every half an hour", "every 30 minutes"), ("hourly", "every hour"), ("every other day", "every 2 days"),
            ("when my disk gets full", "when disk / is above 90%"), ("at midnight", "at Wed 11 Mar 00:00"), ("every hour:", "every hour"),
            ("every hour on weekdays", "every hour, on weekdays"), ("hourly on weekdays", "every hour, on weekdays"), ("every 30 minutes from 9 to 17", "every 30 minutes from 09:00 to 17:00"),
            ("every hour from 9 to 5 on weekdays", "every hour from 09:00 to 17:00, on weekdays"), ("on weekdays every hour from 9am to 5pm", "every hour from 09:00 to 17:00, on weekdays"),
            ("every 2 hours between 8am and 8 pm", "every 2 hours from 08:00 to 20:00"), ("every half hour during the day", "every 30 minutes from 08:00 to 20:00"), ("every 15 minutes during work hours on monday and friday", "every 15 minutes from 09:00 to 17:00, on Monday and Friday"),
            ("every other hour on weekends", "every 2 hours, on Sunday and Saturday"), ("every hour at night", "every hour from 22:00 to 06:00"), ("every hour between 22:00 and 6:00", "every hour from 22:00 to 06:00"), ("every hour, 9-17, mon-fri", "every hour from 09:00 to 17:00, on weekdays"),
            ("every 3 hours on sunday", "every 3 hours, on Sunday"), ("every 6 hours from 8 to 20", "daily at 08:00, 14:00 and 20:00"), ("every weekday, every hour from 9:30 to 12:30", "every weekday at 09:30, 10:30, 11:30 and 12:30"),
            // an hour without its half of the day (it is ten in the morning)
            ("at 5", "at Tue 10 Mar 17:00"), ("at 9", "at Tue 10 Mar 21:00"), ("at 11", "at Tue 10 Mar 11:00"), ("at 05:00", "at Wed 11 Mar 05:00"), ("at 5am", "at Wed 11 Mar 05:00"), ("today at 4", "at Tue 10 Mar 16:00"), ("today at 9", "at Tue 10 Mar 21:00"), ("at 4:30", "at Tue 10 Mar 16:30"),
            ("tomorrow at 5", "at Wed 11 Mar 17:00"), ("tomorrow at 5:30", "at Wed 11 Mar 05:30"), ("tomorrow at 7", "at Wed 11 Mar 07:00"), ("friday at 3", "at Fri 13 Mar 15:00"), ("tomorrow morning at 5", "at Wed 11 Mar 05:00"), ("every day at 5", "daily at 05:00"),
            // counted from today, and from another day
            ("in 2 weeks at 9", "at Tue 24 Mar 09:00"), ("in 3 days at 18:00", "at Fri 13 Mar 18:00"), ("in a week at 9", "at Tue 17 Mar 09:00"), ("in two weeks", "at Tue 24 Mar 10:00"), ("in 2 months", "at Sun 10 May 10:00"),
            ("in a month", "at Fri 10 Apr 10:00"), ("in a year", "at Wed 10 Mar 2027 10:00"), ("in 3 months at noon", "at Wed 10 Jun 12:00"), ("two days from now at 9", "at Thu 12 Mar 09:00"), ("a week from friday", "at Fri 20 Mar 09:00"),
            ("2 weeks after 24 december at 10", "at Thu 07 Jan 2027 10:00"), ("friday in two weeks", "at Fri 27 Mar 09:00"), ("in two weeks on friday at 14:00", "at Fri 27 Mar 14:00"), ("in 1.5 hours", "at Tue 10 Mar 11:30"), ("in 2,5 hours", "at Tue 10 Mar 12:30"),
            ("in a couple of hours", "at Tue 10 Mar 12:00"), ("in a few minutes", "at Tue 10 Mar 10:05"), ("in 0 minutes", "! that is now"), ("now", "! that is now"),
            // one year, and not every one
            ("on 24 december next year", "at Fri 24 Dec 2027 09:00"), ("next year on 3 march at 8", "at Wed 03 Mar 2027 08:00"), ("on 3 april this year", "at Fri 03 Apr 09:00"), ("3 march this year", "! Tue 03 Mar 09:00 has passed"), ("next year", "! say the day"),
            // more than one day of the week
            ("monday, wednesday and friday at 18", "every Monday, Wednesday and Friday at 18:00"), ("from monday to friday at 9", "every weekday at 09:00"), ("at the weekend", "at Sat 14 Mar 09:00"), ("next monday and tuesday at 9", "! that is more than one day"),
            // as programs write it, and with slashes
            ("2026-12-24T18:30", "at Thu 24 Dec 18:30"), ("2026-12-24 18:30:00", "at Thu 24 Dec 18:30"), ("2026-02-30T10:00", "! that day doesn't exist"), ("2026-12-24T25:00", "! that time doesn't exist"), ("2026-03-01T10:00", "! Sun 01 Mar 10:00 has passed"),
            ("24/12/2026 18:30", "at Thu 24 Dec 18:30"), ("12/24/2026 at 9", "at Thu 24 Dec 09:00"), ("2026/12/24", "at Thu 24 Dec 09:00"), ("24/12 at 7pm", "at Thu 24 Dec 19:00"), ("5/6/2026", "! 5/6/2026 can be read as two"), ("40/40/2026", "! that day doesn't exist"),
            // a date and the wrong day of the week; a day that isn't in every year
            ("friday 13 march at 9", "at Fri 13 Mar 09:00"), ("friday the 13th", "at Fri 13 Mar 09:00"), ("monday 13 march at 9", "! 13 March 2026 is a Friday"), ("on 29 february", "at Tue 29 Feb 2028 09:00"),
            // days that have a name, and other ways to say it
            ("christmas eve at 18:00", "at Thu 24 Dec 18:00"), ("on Christmas", "at Fri 25 Dec 09:00"), ("every christmas", "every year on 25 December at 09:00"), ("New Year\u{2019}s Eve at 23:55", "at Thu 31 Dec 23:55"), ("new year", "at Fri 01 Jan 2027 09:00"), ("the end of the year", "at Thu 31 Dec 09:00"),
            ("once a week", "every week"), ("once a week on sunday", "every Sunday at 09:00"), ("once a month on the 3rd", "on the 3rd of every month at 09:00"), ("once a day at 8", "daily at 08:00"), ("twice a day at 8 and 20", "daily at 08:00 and 20:00"), ("at 7am and 7pm twice a day", "daily at 07:00 and 19:00"), ("three times a day", "daily at 08:00, 14:00 and 20:00"), ("daily", "every day"), ("every half hour", "every 30 minutes"),
            ("first thing tomorrow", "at Wed 11 Mar 09:00"), ("tomorrow at lunchtime", "at Wed 11 Mar 12:00"), ("friday at the end of the day", "at Fri 13 Mar 17:00"),
            ("every hour from noon to midnight", "every hour from 12:00 to 00:00"), ("every hour from 10pm to 2am", "every hour from 22:00 to 02:00"),
        ] {
            assert!(if d.starts_with("! ") { says(w).starts_with(d) } else { says(w) == d }, "{w}: {}, not {d}", says(w));
        }
        // a time with its zone is that moment, wherever it is said
        for (w, at) in [("2026-12-24T18:30:00Z", 1798137000.0), ("2026-12-24T18:30+01:00", 1798133400.0), ("2026-12-24T18:30:15.250-0500", 1798155000.0)] {
            assert_eq!(parse_when(w, now), Ok(json!({"at": at})), "{w}");
        }
        assert_eq!(parse_when("once a day at 8", now), Ok(json!({"daily": "08:00"})));
        // when each comes round next, from Tuesday 10 March 2026
        let next = |w: &str, from: f64| chuck_store::ledger::stamp_at(around(&parse_when(w, now).unwrap(), from).1.unwrap() as i64, "%a %d %b %Y");
        for (w, first, then) in [("every second friday", "Fri 13 Mar 2026", "Fri 27 Mar 2026"), ("every first monday of the month", "Mon 06 Apr 2026", "Mon 04 May 2026"),
            ("the last friday of every month", "Fri 27 Mar 2026", "Fri 24 Apr 2026"), ("every year on 1 feb", "Mon 01 Feb 2027", "Tue 01 Feb 2028"), ("every quarter", "Wed 01 Apr 2026", "Wed 01 Jul 2026"),
            ("every other tuesday at 9", "Tue 17 Mar 2026", "Tue 31 Mar 2026"), ("every second day at 9", "Wed 11 Mar 2026", "Fri 13 Mar 2026"), ("every 10 days at 12", "Tue 10 Mar 2026", "Fri 20 Mar 2026"), ("every year on 29 feb", "Sun 28 Feb 2027", "Tue 29 Feb 2028")] {
            assert_eq!(next(w, now), first, "{w}");
            let one = around(&parse_when(w, now).unwrap(), now).1.unwrap();
            assert_eq!(next(w, one + 60.0), then, "{w}, the one after");
        }
        for (w, e) in [("every 5 months", "every 2, 3, 4 or 6"), ("friday at 8 and 20", "one time"), ("every day from 9 to 17", "'from'"), ("every minute on weekdays", "5 minutes"), ("every hour from 25 to 30", "doesn't exist"), ("every hour on fish", "'hour'"), ("when https://example.org/news changes", "every 2h: look at"), ("this morning", "has passed"), ("today at 9am", "has passed"), ("31 february at 9", "doesn't exist"), ("2025-01-01 at 9", "has passed"), ("every blue moon", "'blue'"), ("9", "say when"), ("every friday tomorrow", "say when")] {
            assert!(says(w).starts_with("! ") && says(w).contains(e), "{w}: {}", says(w));
        }
        for bad in ["every 10s", "daily 25:00", "sometime", ""] {
            let e = parse_when(bad, now).unwrap_err();
            assert!(e.contains("say when") || e.contains("minute") || e.contains("exist"), "{bad}: {e}");
        }
        assert_eq!(describe(&json!({"every": 7200})), "every 2 hours");
        assert_eq!(describe(&json!({"every": 86400})), "every day");
    }

    /// Any words at all: understood or told what to say, and what is understood
    /// is said back in words that mean the same.
    #[test]
    fn any_words_are_understood_or_refused() {
        const W: &[&str] = &["every", "each", "at", "on", "in", "from", "to", "between", "and", "the", "of", "day", "days", "hour", "hours", "minutes", "week", "month", "year", "weekdays", "weekend", "monday", "fri", "sun", "first", "second", "last", "31st", "0", "1", "2", "5",
            "9", "17", "24", "31", "99", "2026", "2400", "99999999999", "4294967295", "9am", "12am", "12pm", "17:30", "9.30", "25:61", "31.02.2026", "2026-13-45", "february", "dec", "half", "quarter", "past", "noon", "midnight", "tomorrow", "today", "tonight", "next", "morning", "night",
            "hourly", "daily", "from now", "after", "next year", "in 2", "months", "weeks", "24/12", "5/6/2026", "2026-12-24T18:30", "christmas", "once a", "tuesday", "1.5", "when", "changes", "disk", "battery", "below", "%", "é", "-", "9-17", "mon-fri", "sun-sat", "1h30m", "0m", "other", "during", "until", ","];
        let mut n = 7u64;
        let mut roll = |k: usize| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n % k as u64) as usize };
        let now = local_at(2026, 2, 10, 10, 0);
        let mut known = 0;
        for _ in 0..if cfg!(debug_assertions) { 6000 } else { 60_000 } {
            let s = (0..roll(8) + 1).map(|_| W[roll(W.len())]).collect::<Vec<_>>().join(" ");
            let t = std::panic::catch_unwind(|| parse_when(&s, now)).unwrap_or_else(|_| panic!("{s:?}"));
            match t {
                Err(e) => assert!(e.len() > 10, "{s:?}: {e:?}"),
                Ok(t) => {
                    known += 1;
                    let said = describe(&t);
                    assert!(said != "?", "{s:?}: {t}");
                    if t.get("daily").is_some() {
                        assert!(around(&t, now).1.is_some_and(|a| a > now), "{s:?} never comes: {t}");
                        if t.get("from").is_none() {
                            assert_eq!(parse_when(&said, now).map(|t| describe(&t)), Ok(said.clone()), "{s:?} is said as {said:?}");
                        }
                    }
                    let _ = check(&t, &json!({}), now - 1000.0, now, &Fake::default());
                }
            }
        }
        assert!(known > 150, "{known}");
    }

    #[test]
    fn triggers_checked_for_free() {
        let p = Fake::default();
        let every = json!({"every": 3600});
        assert!(!check(&every, &json!({}), 1000.0, 4599.0, &p).0);
        assert!(check(&every, &json!({}), 1000.0, 4600.0, &p).0);

        let midnight = local_at(2026, 0, 2, 0, 0);
        let daily = json!({"daily": "08:30"});
        assert!(!check(&daily, &json!({}), midnight - 86400.0, midnight + 8.0 * 3600.0 + 29.0 * 60.0, &p).0);
        assert!(check(&daily, &json!({}), midnight - 86400.0, midnight + 8.0 * 3600.0 + 31.0 * 60.0, &p).0);
        assert!(!check(&daily, &json!({}), midnight + 8.0 * 3600.0 + 31.0 * 60.0, midnight + 20.0 * 3600.0, &p).0,
                "not again the same day");
        assert!(check(&daily, &json!({}), midnight - 86400.0, midnight + 15.0 * 3600.0, &p).0,
                "a run missed while the computer was off happens when it's back");

        // two times a day: each once
        let two = json!({"daily": "08:00", "also": ["20:00"]});
        let at = |h: f64| midnight + h * 3600.0;
        assert_eq!(check(&two, &json!({}), at(-4.0), at(8.1), &p).1, "it's 08:00");
        assert!(check(&two, &json!({}), at(-4.0), at(8.1), &p).0 && !check(&two, &json!({}), at(8.1), at(19.9), &p).0 && check(&two, &json!({}), at(8.1), at(20.1), &p).0);
        // the battery says it once, and not on the charger; a start is told from the one before
        let low = json!({"battery": "below", "at_percent": 20});
        let mut st = json!({});
        let mut look = |b: Option<(f64, bool)>| { *p.battery.borrow_mut() = b; let r = check(&low, &st, 0.0, at(9.0), &p); st = r.2; r.0 };
        assert_eq!([look(None), look(Some((50.0, false))), look(Some((19.0, false))), look(Some((12.0, false))), look(Some((13.0, true))), look(Some((15.0, false)))], [false, false, true, false, false, true]);
        let start = json!({"startup": true});
        p.sigs.borrow_mut().insert("boot".into(), "a".into());
        let first = check(&start, &json!({}), 0.0, at(9.0), &p);
        assert!(!first.0 && !check(&start, &first.2, 0.0, at(9.1), &p).0, "not when it is set");
        p.sigs.borrow_mut().insert("boot".into(), "b".into());
        assert!(check(&start, &first.2, 0.0, at(10.0), &p).0);

        // a laptop that is shut every night still makes its backup: in the morning
        let late = json!({"daily": "23:00"});
        assert!(check(&late, &json!({}), midnight - 86400.0, midnight + 8.0 * 3600.0, &p).0);
        // Friday 2 Jan 2026. A Sunday's job, on Sunday, and on Monday when it was off then
        let (sunday, h) = (json!({"daily": "19:00", "on": ["sun"]}), 3600.0);
        assert!(!check(&sunday, &json!({}), midnight, midnight + 20.0 * h, &p).0, "not on a Friday");
        assert!(!check(&sunday, &json!({}), midnight, midnight + 66.0 * h, &p).0, "not on Sunday at 18:00");
        assert!(check(&sunday, &json!({}), midnight, midnight + 67.0 * h, &p).0 && check(&sunday, &json!({}), midnight, midnight + 80.0 * h, &p).0);
        assert!(!check(&sunday, &json!({}), midnight + 67.0 * h, midnight + 80.0 * h, &p).0, "once");
        let monthly = json!({"daily": "09:00", "mday": 31});
        let feb = local_at(2026, 1, 28, 9, 1);
        assert!(check(&monthly, &json!({}), feb - 86400.0, feb, &p).0 && !check(&monthly, &json!({}), feb - 86400.0, feb - 120.0, &p).0, "a short month's last day");

        let watch = json!({"watch": "/x"});
        let (due, _, st) = check(&watch, &json!({}), 0.0, 0.0, &p);
        assert!(!due && st["sig"] == "s0", "the first look records, doesn't fire");
        assert!(!check(&watch, &st, 0.0, 0.0, &p).0);
        p.sigs.borrow_mut().insert("/x".into(), "s1".into());
        let (due, _, st) = check(&watch, &st, 0.0, 20.0, &p);
        assert!(!due, "it may go on changing");
        let (due, why, st) = check(&watch, &st, 0.0, 40.0, &p);
        assert!(due && why == "/x changed", "it has come to rest");
        assert!(!check(&watch, &st, 0.0, 60.0, &p).0 && !check(&watch, &st, 0.0, 9e5, &p).0, "once");

        let units = json!({"unit_failed": true});
        let (_, _, st) = check(&units, &json!({}), 0.0, 0.0, &p);
        p.units.borrow_mut().push("nginx.service".into());
        let (due, why, st) = check(&units, &st, 0.0, 0.0, &p);
        assert!(due && why.contains("nginx.service"));
        assert!(!check(&units, &st, 0.0, 0.0, &p).0, "the same failure doesn't fire twice");
        assert_eq!(detail(&units, &st), "Failed units now: nginx.service");

        let disk = json!({"disk": "/", "above": 90});
        *p.disk.borrow_mut() = 95.0;
        let (due, why, st) = check(&disk, &json!({}), 0.0, 100.0, &p);
        assert!(due && why.contains("95%"), "{why}");
        assert!(!check(&disk, &st, 100.0, 200.0, &p).0);
        assert!(check(&disk, &st, 100.0, 100.0 + 6.0 * 3600.0, &p).0, "again every 6 hours while it stays full");

        let cmd = json!({"command": "checkupdates", "changes": true});
        *p.out.borrow_mut() = "linux 6.1 -> 6.2".into();
        let (_, _, st) = check(&cmd, &json!({}), 0.0, 1000.0, &p);
        *p.out.borrow_mut() = "linux 6.1 -> 6.3".into();
        p.ran.borrow_mut().clear();
        assert!(!check(&cmd, &st, 0.0, 1100.0, &p).0 && p.ran.borrow().is_empty(), "not run at every tick");
        let (due, _, st) = check(&cmd, &st, 0.0, 1300.0, &p);
        assert!(due);
        assert!(detail(&cmd, &st).contains("6.3"));
    }

    /// Looks every 20 seconds for `hours`, with the world as `then` makes it at each. -> when it was due, in seconds.
    fn a_day(when: Value, hours: f64, then: impl Fn(&Fake, f64)) -> Vec<f64> {
        let (p, from) = (Fake::default(), 1.8e9);
        let (mut st, mut last, mut due) = (json!({}), from, Vec::new());
        let mut t = 0.0;
        while t < hours * 3600.0 {
            then(&p, t);
            let r = check(&when, &st, last, from + t, &p);
            st = r.2;
            if r.0 {
                last = from + t;
                due.push(t);
            }
            t += 20.0;
        }
        due
    }

    #[test]
    fn what_goes_on_and_on_wakes_nobody_at_every_look() {
        let sig = |p: &Fake, s: String| drop(p.sigs.borrow_mut().insert("/d".into(), s));
        let watch = json!({"watch": "/d"});
        // a download of three hours, which begins after one: told now and then, and when it is there
        let due = a_day(watch.clone(), 8.0, |p, t| sig(p, format!("{}", t.clamp(3600.0, 4.0 * 3600.0))));
        assert!((2..=8).contains(&due.len()) && due[0] > 3600.0, "{due:?}");
        assert!(due.last().is_some_and(|t| (4.0 * 3600.0..4.0 * 3600.0 + 400.0).contains(t)), "the end of it: {due:?}");
        // a log that gets a line every two minutes
        let due = a_day(watch.clone(), 24.0, |p, t| sig(p, format!("{}", (t / 120.0).floor())));
        assert!(due.len() <= 24 * 12 && due.len() >= 24 * 2, "{}", due.len());
        // two files, an hour apart: each told, soon
        let due = a_day(watch.clone(), 4.0, |p, t| sig(p, format!("{}", (t / 3600.0).floor().min(2.0))));
        assert!(due.len() == 2 && due[0] <= 3660.0 && due[1] <= 7260.0, "{due:?}");
        // something that comes and goes again between two looks is nothing
        assert!(a_day(watch, 1.0, |p, t| sig(p, format!("{}", t == 600.0))).is_empty());

        let units = json!({"unit_failed": true});
        let set = |p: &Fake, on: &[(&str, bool)]| *p.units.borrow_mut() = on.iter().filter(|u| u.1).map(|u| u.0.to_string()).collect();
        // a service that dies every minute, and one that really does after an hour
        let due = a_day(units.clone(), 24.0, |p, t| set(p, &[("a", t > 0.0 && (t / 60.0) as i64 % 2 == 0)]));
        assert!(due.len() <= 24 * 12, "{}", due.len());
        let due = a_day(units, 2.0, |p, t| set(p, &[("a", t >= 3600.0), ("b", t >= 3640.0)]));
        assert!(due.len() == 2 && due[0] == 3600.0 && due[1] <= 3600.0 + AGAIN + 20.0, "the second isn't lost: {due:?}");

        // a disk that goes a little under and over its limit
        let due = a_day(json!({"disk": "/", "above": 90}), 24.0, |p, t| *p.disk.borrow_mut() = if (t / 20.0) as i64 % 2 == 0 { 90.4 } else { 89.6 });
        assert!((4..=5).contains(&due.len()), "{due:?}");
        let due = a_day(json!({"battery": "below", "at_percent": 20}), 2.0, |p, t| *p.battery.borrow_mut() = Some((20.0 - (t / 20.0) % 2.0, false)));
        assert_eq!(due.len(), 1, "{due:?}");
    }

    #[test]
    fn a_clock_that_was_wrong_silences_nothing() {
        let (p, now, year) = (Fake::default(), 1.8e9, 365.0 * 86_400.0);
        *p.out.borrow_mut() = "new".into();
        assert!(check(&json!({"every": 3600}), &json!({}), now + 9.0 * year, now, &p).0);
        assert!(check(&json!({"at": now - 60.0}), &json!({}), now + 9.0 * year, now, &p).0);
        assert!(check(&json!({"command": "x", "changes": true}), &json!({"polled": now + 9.0 * year, "hash": "old"}), 0.0, now, &p).0);
        *p.disk.borrow_mut() = 95.0;
        assert!(check(&json!({"disk": "/", "above": 90}), &json!({"above": true}), now + 9.0 * year, now, &p).0);
        // put right by an hour after the start, as beside a Windows: what was done at its time isn't done twice
        assert!(!check(&json!({"at": now - 60.0}), &json!({}), now + 3600.0, now, &p).0);
        assert!(!check(&json!({"every": 3600}), &json!({}), now + 30.0, now, &p).0);
    }

    #[test]
    fn an_older_chucks_mark_of_a_folder_is_no_change() {
        let p = Fake::default();
        p.sigs.borrow_mut().insert("/d".into(), "17:3:900:ab12".into());
        let look = |old: &str| check(&json!({"watch": "/d"}), &json!({"sig": old}), 0.0, 1.8e9, &p);
        assert!(!look("17:3:900").0 && look("17:3:900").2 == json!({"sig": "17:3:900:ab12"}));
        assert!(look("17:3:90").2.get("seen").is_some() && look("17:3:900:ab13").2.get("seen").is_some());
    }
}
