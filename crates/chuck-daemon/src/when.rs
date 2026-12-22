//! When a daemon wakes. Triggers are kept as the Python app writes them (so
//! both read the same daemons.json):
//!
//! ```text
//! in 20m / at 17:30 / tomorrow at 9am     {"at": epoch}
//! every 30m / every 2h / every day        {"every": seconds}
//! daily 08:30 / every day at 8:30         {"daily": "08:30"}
//! every sunday at 19:00 / weekdays at 8   {"daily": "19:00", "on": ["sun"]}
//! every month on the 1st at 9             {"daily": "09:00", "mday": 1}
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

/// As `tm_wday` counts them.
const DAYS: [(&str, &str); 7] = [("sun", "Sunday"), ("mon", "Monday"), ("tue", "Tuesday"), ("wed", "Wednesday"), ("thu", "Thursday"), ("fri", "Friday"), ("sat", "Saturday")];
const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const NUMBERS: [&str; 13] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];

const SAY_WHEN: &str = "say when: 'in 20m', 'at 17:30', 'tomorrow at 9am', 'friday at 15:00', '24 december at 9', \
    'every 30m', 'daily 08:30', 'every sunday at 19:00', 'weekdays at 8', 'every month on the 1st at 9', \
    'when ~/src changes', 'when a service fails', 'when disk / is above 90%' or 'when `cmd` changes'";

// ── local time ──────────────────────────────────────────────────────────

pub fn localtime(t: f64) -> libc::tm {
    let tt = t as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        libc::localtime_r(&tt, &mut tm);
    }
    tm
}

/// Local midnight-relative time built from the calendar (so the day the
/// clocks change is still one day).
pub fn local_at(year: i32, mon0: i32, mday: i32, h: i32, mi: i32) -> f64 {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = year - 1900;
    tm.tm_mon = mon0;
    tm.tm_mday = mday;
    tm.tm_hour = h;
    tm.tm_min = mi;
    tm.tm_isdst = -1;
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

/// A time and the days it is meant for, in the words people use.
fn day_and_time(t: &str, now: f64) -> Result<Value, String> {
    let words: Vec<&str> = t.split_whitespace().collect();
    let odd = |w: &str| format!("'{w}' isn't part of a time I know: {SAY_WHEN}");
    let none = || String::from("that time doesn't exist");
    let clock = regex::Regex::new(r"^(\d{1,2})(?:[:.h](\d\d))?(am|pm)?h?$").unwrap();
    let (mut every, mut next, mut on, mut mday, mut ahead) = (false, false, Vec::<usize>::new(), None::<u32>, None::<i32>);
    // (year, month from 0, day); (hour, minute, is it clear which half of the day)
    let (mut date, mut time, mut part) = (None::<(Option<i32>, i32, i32)>, None::<(i32, i32, bool)>, None::<&str>);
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
        if let Some((a, b)) = w.split_once('-').and_then(|(a, b)| Some((weekday(a)?.0, weekday(b)?.0))) {
            on.extend((0..7).map(|k| (a + k) % 7).take_while(|k| *k != (b + 1) % 7));
            every = true;
            continue;
        }
        let said = |c: &str| ["st", "nd", "rd", "th"].iter().find_map(|e| c.strip_suffix(e)).unwrap_or(c).trim_end_matches('.').parse::<i32>().ok().filter(|d| (1..=31).contains(d));
        // 24 december, december 24th, 2026-12-24, 24.12.2026
        if let (Some(d), Some(m)) = (said(w), month(after)) {
            date = Some((None, m, d));
            i += 1;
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
        } else if let Some(c) = clock.captures(w).filter(|_| time.is_none()) {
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
            time = Some((h, mi, ampm.is_some()));
        } else {
            match w {
                "every" | "each" | "daily" | "weekly" | "monthly" => every = true,
                "weekday" | "weekdays" | "workday" | "workdays" => (every, on) = (true, (1..6).collect()),
                "weekend" | "weekends" => (every, on) = (every || w == "weekends", vec![6, 0]),
                "today" => ahead = Some(0),
                "tonight" => (ahead, part) = (Some(0), Some("night")),
                "tomorrow" => ahead = Some(if before == "after" { 2 } else { 1 }),
                "morning" | "afternoon" | "evening" | "night" => part = Some(w),
                "mornings" | "afternoons" | "evenings" | "nights" => (every, part) = (true, Some(&w[..w.len() - 1])),
                "noon" | "midday" => time = Some((12, 0, true)),
                "midnight" => time = Some((24, 0, true)),
                "next" => next = true,
                "at" | "on" | "the" | "of" | "in" | "and" | "around" | "about" | "a" | "to" | "-" | "until" | "through" | "day" | "days" | "week" | "month" | "this"
                    | "after" | "once" | "o'clock" | "oclock" | "&" | "+" | "always" => {}
                _ => return Err(odd(w)),
            }
        }
    }
    let known = time.is_some();
    let (mut h, mi, sure) = time.unwrap_or(match part { None | Some("morning") => (9, 0, true), Some("afternoon") => (15, 0, true), Some("evening") => (19, 0, true), _ => (21, 0, true) });
    if !sure && matches!(part, Some("afternoon" | "evening" | "night")) && (1..=12).contains(&h) && !(part == Some("night") && h < 5) {
        h += if h == 12 && part == Some("afternoon") { 0 } else { 12 }; // "at 8 tonight"; 12 at night is the end of the day
    }
    let monthly = every && mday.is_some() || words.contains(&"month") || words.contains(&"monthly");
    if every || monthly {
        let d = format!("{:02}:{mi:02}", h % 24);
        on.sort_unstable();
        on.dedup();
        return if date.is_some() || ahead.is_some() || !on.is_empty() && monthly {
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
    let lt = localtime(now);
    let at = if let Some((y, m, d)) = date {
        let year = y.unwrap_or(lt.tm_year + 1900);
        if !(0..12).contains(&m) || !(1..=month_days(if y.is_none() && m == 1 { 2028 } else { year }, m)).contains(&d) {
            return Err("that day doesn't exist".into());
        }
        let at = local_at(year, m, d, h, mi);
        if at <= now && y.is_none() { local_at(year + 1, m, d, h, mi) } else { at }
    } else if let Some(d) = mday {
        let on = |k: i32| local_at(lt.tm_year + 1900, lt.tm_mon + k, (d as i32).min(month_days(lt.tm_year + 1900, lt.tm_mon + k)), h, mi);
        if on(0) > now { on(0) } else { on(1) }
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
    if at <= now {
        return Err(format!("{} has passed: say a time that is still to come", describe(&json!({"at": at})).trim_start_matches("at ")));
    }
    Ok(json!({"at": at}))
}

fn expand(p: &str) -> String {
    match (p.strip_prefix('~'), std::env::var("HOME")) {
        (Some(rest), Ok(home)) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => p.to_string(),
    }
}

/// What people write -> a trigger. Err: what to write instead.
pub fn parse_when(text: &str, now: f64) -> Result<Value, String> {
    let raw = text.trim().trim_end_matches([':', ',']).trim();
    let t = raw.to_lowercase();
    let re = |p: &str| regex::Regex::new(p).unwrap();
    if !t.starts_with("when") {
        let t = t.replace("a.m.", "am").replace("p.m.", "pm").replace(',', " ").replace('\u{2013}', "-");
        let words: Vec<&str> = t.split_whitespace().collect();
        let every = |n: u64| if n < 60 { Err("the shortest interval is a minute".to_string()) } else { Ok(json!({"every": n})) };
        return match words[..] {
            ["in", ref rest @ ..] if span(rest).is_some() => Ok(json!({"at": now + span(rest).unwrap_or(0) as f64})),
            ["hourly"] => every(3600),
            ["every" | "each", "other", u] if unit(u).is_some() => every(2 * unit(u).unwrap_or(1)),
            ["every" | "each", ref rest @ ..] if span(rest).is_some() => every(span(rest).unwrap_or(0)),
            _ => day_and_time(&t, now),
        };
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

/// The last time a `daily` trigger was for, and the next one.
fn around(when: &Value, hh: i32, mm: i32, now: f64) -> (Option<f64>, Option<f64>) {
    let (on, mday, lt) = (on_days(when), when.get("mday").and_then(Value::as_u64).map(|d| d as i32), localtime(now));
    // hh:mm from the calendar, not "now minus the wall-clock difference":
    // on the day the clocks go back that fired twice
    let is = |k: i32| {
        let t = localtime(local_at(lt.tm_year + 1900, lt.tm_mon, lt.tm_mday + k, 12, 0));
        (on.is_empty() || on.contains(&(t.tm_wday as usize))) && mday.is_none_or(|d| t.tm_mday == d.min(month_days(t.tm_year + 1900, t.tm_mon)))
    };
    let at = |k: i32| local_at(lt.tm_year + 1900, lt.tm_mon, lt.tm_mday + k, hh, mm);
    ((0..=31).map(|k| -k).filter(|k| is(*k)).map(at).find(|t| *t <= now), (0..=31).filter(|k| is(*k)).map(at).find(|t| *t > now))
}

pub fn describe(trig: &Value) -> String {
    if let Some(n) = trig.get("every").and_then(Value::as_u64) {
        for (name, sec) in [("week", 604800), ("day", 86400), ("hour", 3600), ("minute", 60)] {
            if n % sec == 0 {
                let k = n / sec;
                return if k == 1 { format!("every {name}") } else { format!("every {k} {name}s") };
            }
        }
        return format!("every {n}s");
    }
    if let Some(d) = trig.get("daily").and_then(Value::as_str) {
        let on: Vec<usize> = on_days(trig);
        return match (trig.get("mday").and_then(Value::as_u64), &on[..]) {
            (Some(31), _) => format!("on the last day of every month at {d}"),
            (Some(n), _) => format!("on the {n}{} of every month at {d}", match n { 1 | 21 => "st", 2 | 22 => "nd", 3 | 23 => "rd", _ => "th" }),
            (_, []) => format!("daily at {d}"),
            (_, [1, 2, 3, 4, 5]) => format!("every weekday at {d}"),
            (_, days) => format!("every {} at {d}", in_words(&days.iter().map(|k| DAYS[*k].1).collect::<Vec<_>>())),
        };
    }
    if let Some(at) = trig.get("at").and_then(Value::as_f64) {
        return format!("at {}", chuck_store::ledger::stamp_at(at as i64, "%a %d %b %H:%M"));
    }
    if let Some(w) = trig.get("watch").and_then(Value::as_str) {
        return format!("when {w} changes");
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
}

fn same_day(a: f64, b: f64) -> bool {
    let (a, b) = (localtime(a), localtime(b));
    (a.tm_year, a.tm_yday) == (b.tm_year, b.tm_yday)
}

fn sha1(s: &str) -> String {
    chuck_store::checkpoint::sha1_hex(s.as_bytes())
}

/// Is this daemon due? -> (due, why, its new state). No model call.
pub fn check(when: &Value, state: &Value, last_run: f64, now: f64, probe: &dyn Probe) -> (bool, String, Value) {
    let mut st: Map<String, Value> = state.as_object().cloned().unwrap_or_default();
    if let Some(n) = when.get("every").and_then(Value::as_f64) {
        return (now - last_run >= n, describe(when), Value::Object(st));
    }
    if let Some(at) = when.get("at").and_then(Value::as_f64) {
        return (now >= at && last_run < at, "it's time".into(), Value::Object(st));
    }
    if let Some(d) = when.get("daily").and_then(Value::as_str) {
        let (hh, mm) = d.split_once(':').map_or((0, 0), |(h, m)| (h.parse().unwrap_or(0), m.parse().unwrap_or(0)));
        // one missed while the computer was off is made up for, unless the
        // next is nearly here anyway
        let (last, next) = around(when, hh, mm, now);
        let due = last.is_some_and(|at| last_run < at && (now - at < 3600.0 || next.is_none_or(|n| n - now > 6.0 * 3600.0) || same_day(at, now)));
        return (due, format!("it's {d}"), Value::Object(st));
    }
    if let Some(w) = when.get("watch").and_then(Value::as_str) {
        let sig = probe.signature(w);
        let prev = st.insert("sig".into(), json!(sig));
        return (prev.is_some_and(|p| p != json!(sig)), format!("{w} changed"), Value::Object(st));
    }
    if when.get("unit_failed").and_then(Value::as_bool) == Some(true) {
        let mut units = probe.failed_units();
        units.sort();
        let prev: Option<Vec<String>> = st.get("units").and_then(|v| serde_json::from_value(v.clone()).ok());
        st.insert("units".into(), json!(units));
        let new: Vec<&String> = units.iter().filter(|u| !prev.as_ref().is_some_and(|p| p.contains(u))).collect();
        let why = format!("failed: {}", new.iter().take(5).map(|s| s.as_str()).collect::<Vec<_>>().join(", "));
        return (prev.is_some() && !new.is_empty(), why, Value::Object(st));
    }
    if let Some(d) = when.get("disk").and_then(Value::as_str) {
        let above = when.get("above").and_then(Value::as_f64).unwrap_or(90.0);
        let pct = probe.disk_percent(d);
        let was = st.get("above").and_then(Value::as_bool).unwrap_or(false);
        let now_above = pct.is_some_and(|p| p > above);
        st.insert("above".into(), json!(now_above));
        // edge-triggered, and again every 6 hours while it stays above
        let due = now_above && (!was || now - last_run >= 6.0 * 3600.0);
        return (due, pct.map(|p| format!("disk {d} is {p:.0}% full")).unwrap_or_default(), Value::Object(st));
    }
    if let Some(c) = when.get("command").and_then(Value::as_str) {
        // a command (checkupdates asks the mirrors) runs every few minutes, not every tick
        let poll = when.get("poll").and_then(Value::as_f64).unwrap_or(COMMAND_POLL);
        if now - st.get("polled").and_then(Value::as_f64).unwrap_or(0.0) < poll {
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
    }

    #[test]
    fn what_people_write() {
        let now = local_at(2026, 2, 10, 10, 0); // Tue 10 Mar 2026, 10:00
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
            ("on 2026-12-24 at 09:00", "at Thu 24 Dec 09:00"), ("24.12.2026 at 9.30", "at Thu 24 Dec 09:30"), ("on the 1st at 10", "at Wed 01 Apr 10:00"), ("3 march at 9", "at Wed 03 Mar 09:00"),
            ("in half an hour", "at Tue 10 Mar 10:30"), ("in 1h30m", "at Tue 10 Mar 11:30"), ("in an hour and a half", "at Tue 10 Mar 11:30"), ("in two days", "at Thu 12 Mar 10:00"),
            ("in 2 hours and 15 minutes", "at Tue 10 Mar 12:15"), ("every half an hour", "every 30 minutes"), ("hourly", "every hour"), ("every other day", "every 2 days"),
            ("when my disk gets full", "when disk / is above 90%"), ("at midnight", "at Wed 11 Mar 00:00"), ("every hour:", "every hour"),
        ] {
            assert_eq!(says(w), d, "{w}");
        }
        for (w, e) in [("today at 9", "has passed"), ("31 february at 9", "doesn't exist"), ("2025-01-01 at 9", "has passed"), ("every blue moon", "'blue'"), ("9", "say when"), ("every friday tomorrow", "say when")] {
            assert!(says(w).starts_with("! ") && says(w).contains(e), "{w}: {}", says(w));
        }
        for bad in ["every 10s", "daily 25:00", "sometime", ""] {
            let e = parse_when(bad, now).unwrap_err();
            assert!(e.contains("say when") || e.contains("minute") || e.contains("exist"), "{bad}: {e}");
        }
        assert_eq!(describe(&json!({"every": 7200})), "every 2 hours");
        assert_eq!(describe(&json!({"every": 86400})), "every day");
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
        assert!(check(&watch, &st, 0.0, 0.0, &p).0);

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
}
