//! Where the calendars of this computer are, and all that is in them.

use crate::boxes::{evolution, profiles};
use crate::cal::{self, Event};
use crate::db::Db;
use crate::when;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A time as Thunderbird keeps it: microseconds, and the zone's name beside it.
fn moment(us: i64, zone: Option<&TimeZone>) -> Option<jiff::civil::DateTime> {
    Timestamp::from_microsecond(us).ok().map(|t| t.to_zoned_datetime(zone.cloned().unwrap_or(TimeZone::UTC)).datetime())
}

/// The names the user gave them, and those switched off.
fn named(profile: &Path) -> (HashMap<String, String>, Vec<String>) {
    let prefs = std::fs::read(profile.join("prefs.js")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let (mut names, mut off) = (HashMap::new(), Vec::new());
    for l in prefs.lines().filter_map(|l| l.strip_prefix("user_pref(\"calendar.registry.")) {
        let Some((key, value)) = l.split_once("\", ") else { continue };
        let value = value.trim_end_matches([')', ';', ' ']).trim_matches('"').replace("\\\"", "\"");
        match key.rsplit_once('.') {
            Some((id, "name")) => { names.insert(id.to_string(), value); }
            Some((id, "disabled")) if value == "true" => off.push(id.to_string()),
            _ => {}
        }
    }
    (names, off)
}

fn thunderbird(db: &Path, names: &HashMap<String, String>, off: &[String], out: &mut Vec<Event>) {
    let Some(db) = Db::open(db) else { return };
    let mut lines: HashMap<String, Vec<String>> = HashMap::new();
    let mut more: HashMap<(String, String), String> = HashMap::new();
    db.rows("cal_recurrence", |r| {
        lines.entry(r.get("item_id").text()).or_default().extend(r.get("icalString").text().lines().map(|l| l.trim().to_string()));
    });
    db.rows("cal_properties", |r| {
        let key = r.get("key").text();
        if matches!(key.as_str(), "LOCATION" | "DESCRIPTION") && r.get("recurrence_id").int().is_none() {
            more.insert((r.get("item_id").text(), key), r.get("value").text());
        }
    });
    const ALL_DAY: i64 = 8;
    db.rows("cal_events", |r| {
        let (id, cal) = (r.get("id").text(), r.get("cal_id").text());
        if off.contains(&cal) { return }
        let all_day = r.get("flags").int().unwrap_or(0) & ALL_DAY != 0;
        let zone = |k: &str| when::zone(&r.get(k).text()).filter(|_| !all_day);
        let (z, e) = (zone("event_start_tz"), zone("event_end_tz"));
        let Some(start) = r.get("event_start").int().and_then(|t| moment(t, z.as_ref())) else { return };
        // (its end is told in the zone it began in)
        let end = r.get("event_end").int().and_then(|t| moment(t, z.as_ref().or(e.as_ref()))).unwrap_or(start);
        let title = r.get("title").text();
        // (a whole day begins and ends at midnight, whatever else is said about it)
        let midnight = |t: jiff::civil::DateTime| t.time() == jiff::civil::Time::midnight();
        let days = all_day || z.is_none() && midnight(start) && midnight(end) && end > start;
        let get = |k: &str| more.get(&(id.clone(), k.to_string())).cloned().unwrap_or_default();
        let mut x = Event { place: get("LOCATION"), notes: get("DESCRIPTION"), all_day: days, zone: z, calendar: names.get(&cal).cloned().unwrap_or_default(),
                            cancelled: r.get("ical_status").text().eq_ignore_ascii_case("CANCELLED"), ..Event::new(&id, &title, start, end.max(start)) };
        match r.get("recurrence_id").int() {
            Some(t) => x.instead_of = moment(t, x.zone.as_ref()),
            None => lines.get(&id).into_iter().flatten().for_each(|l| cal::repeats(&mut x, l)),
        }
        out.push(x);
    });
}

fn files(at: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() && deep < 5 { files(&p, deep + 1, out) } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ics")) { out.push(p) }
    }
}

/// Everything in every calendar here, and how many calendars there are.
pub fn all(home: &Path) -> (Vec<Event>, usize) {
    let (mut out, mut count) = (Vec::new(), 0);
    for p in profiles(home) {
        let (names, off) = named(&p);
        for db in ["calendar-data/local.sqlite", "calendar-data/cache.sqlite"].map(|d| p.join(d)).iter().filter(|d| d.exists()) {
            count += 1;
            thunderbird(db, &names, &off, &mut out);
        }
    }
    let mut ics = Vec::new();
    for e in evolution(home) {
        files(&e.join("calendar"), 0, &mut ics);
        for d in std::fs::read_dir(e.join("calendar")).into_iter().flatten().flatten() {
            if let Some(db) = Db::open(&d.path().join("cache.db")) {
                count += 1;
                db.rows("ECacheObjects", |r| out.extend(cal::read(&r.get("ECacheOBJ").text(), "")));
            }
        }
    }
    for d in [".calendars", ".calendar", ".local/share/calendars", ".local/share/khal/calendars", ".local/share/vdirsyncer", ".vdirsyncer/calendars", ".local/share/korganizer", ".local/share/apps/korganizer"] {
        files(&home.join(d), 0, &mut ics);
    }
    let folders: std::collections::HashSet<&Path> = ics.iter().filter_map(|p| p.parent()).collect();
    count += folders.len();
    for p in &ics {
        let Ok(b) = std::fs::read(p) else { continue };
        let name = p.parent().and_then(|d| std::fs::read_to_string(d.join("displayname")).ok()).unwrap_or_default();
        out.extend(cal::read(&String::from_utf8_lossy(&b), name.trim()));
    }
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn appointments_are_read_from_thunderbird_and_from_files() {
        let h = std::env::temp_dir().join(format!("chuck-days-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        let p = h.join(".thunderbird/x.default");
        std::fs::create_dir_all(p.join("calendar-data")).unwrap();
        std::fs::write(p.join("prefs.js"), "user_pref(\"calendar.registry.c1.name\", \"Home\");\nuser_pref(\"calendar.registry.c2.disabled\", true);\n").unwrap();
        std::fs::create_dir_all(h.join(".calendars/work")).unwrap();
        std::fs::write(h.join(".calendars/work/a.ics"), "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:w\nSUMMARY:Review\nDTSTART:20270107T170000\nEND:VEVENT\nEND:VCALENDAR\n").unwrap();
        let made = std::process::Command::new("python3").args(["-I", "-c", r#"
import sqlite3, sys, datetime as d
c = sqlite3.connect(sys.argv[1])
c.execute('CREATE TABLE cal_events (cal_id TEXT, id TEXT, time_created INTEGER, title TEXT, ical_status TEXT, flags INTEGER, event_start INTEGER, event_end INTEGER, event_start_tz TEXT, event_end_tz TEXT, recurrence_id INTEGER)')
c.execute('CREATE TABLE cal_recurrence (item_id TEXT, cal_id TEXT, icalString TEXT)')
c.execute('CREATE TABLE cal_properties (item_id TEXT, key TEXT, value BLOB, recurrence_id INTEGER, cal_id TEXT)')
us = lambda *a: int(d.datetime(*a, tzinfo=d.timezone.utc).timestamp() * 1e6)
def ev(cal, id, title, a, b, tz, flags=0, status=None, rec=None): c.execute('INSERT INTO cal_events VALUES (?,?,0,?,?,?,?,?,?,?,?)', (cal, id, title, status, flags, a, b, tz, tz, rec))
ev('c1', 'dentist', 'Dentist', us(2027,1,7,8), us(2027,1,7,9), 'Europe/Berlin')
ev('c1', 'team', 'Team', us(2026,11,3,13), us(2026,11,3,14), 'Europe/Berlin', 16)
c.execute("INSERT INTO cal_recurrence VALUES ('team','c1','RRULE:FREQ=WEEKLY')"); c.execute("INSERT INTO cal_recurrence VALUES ('team','c1','EXDATE;TZID=Europe/Berlin:20270112T140000')")
ev('c1', 'team', 'Team, late', us(2027,1,5,15), us(2027,1,5,16), 'Europe/Berlin', 0, None, us(2027,1,5,13))
ev('c1', 'mum', 'Mum', us(2027,1,12), us(2027,1,13), 'floating', 8)
ev('c1', 'off', 'Off', us(2027,1,7,8), us(2027,1,7,9), 'UTC', 0, 'CANCELLED'); ev('c2', 'hid', 'Hidden', us(2027,1,7,8), us(2027,1,7,9), 'UTC')
c.execute("INSERT INTO cal_properties VALUES ('dentist','LOCATION','Main St 1',NULL,'c1')")
c.commit(); print('ok')
"#]).arg(p.join("calendar-data/local.sqlite")).output();
        if made.is_ok_and(|o| o.stdout == b"ok\n") {
            let (all, count) = super::all(&h);
            assert_eq!(count, 2);
            let e = cal::between(&all, date(2027, 1, 1), date(2027, 1, 20));
            let b = when::zone("Europe/Berlin");
            let here = |d, h| when::local(date(2027, 1, d).at(h, 0, 0, 0), b.as_ref());
            assert_eq!(e.iter().map(|e| (e.start, e.title.as_str())).collect::<Vec<_>>(), [(here(5, 16), "Team, late"), (here(7, 9), "Dentist"), (date(2027, 1, 7).at(17, 0, 0, 0), "Review"),
                       (date(2027, 1, 12).at(0, 0, 0, 0), "Mum"), (here(19, 14), "Team")]);
            assert!(e[1].place == "Main St 1" && e[1].calendar == "Home" && e[3].all_day && e[4].again);
        }
        let _ = std::fs::remove_dir_all(&h);
    }
}
