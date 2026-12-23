//! Everything else that reads words nobody can foresee: dates and times, mail
//! and calendars, formulas and documents, web pages, search commands, what the
//! voice says and what an answer claims. Real examples are cut, doubled, mixed
//! and salted with letters of many scripts. No input may stop Chuck, and none
//! may keep it busy for seconds. `CHUCK_FUZZ=20` looks twenty times as long.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// What gets in between: letters of more than one byte, signs a reader counts on, numbers too big.
const SALT: &[&str] = &["š", "ü", "–", "—", "’", "“", "”", "中文", "😀", "👩‍👩‍👧", "е́", "ﬁ", "\u{a0}", "\u{202f}", "\u{200b}", "\u{0}", "\u{1b}[31m", "\u{feff}", "İ", "ß", "ǆ",
    "\"", "'", "`", "\\", "$", "$$", "%", "%C3", "%é", "&", "&#", "&#x110000;", "&amp", "<", ">", "</", "<!--", "]]>", "{", "}", "{{", "[", "]", "(", ")", "((", "|", "||", "-", "--", "-A", "–A", "=",
    ":", "::", ";", ",", ".", "..", "/", "//", "~", "*", "**", "_", "#", "@", "!", "?", "\n", "\n\n", "\r\n", "\t", " ", "   ", "0", "1", "-1", "00", "31", "29.2.", "99:99", "2026", "999999999999999999999999",
    "1e999", "0.0000000001", "٣", "½", "²", "every ", "at ", "in ", " to ", "am", "NaN", "\\frac{", "\\begin{matrix}", "^", "^{", "_{", "=SUM(", "A1:XFD1048576", "ZZZZ99", "BEGIN:VEVENT", "END:VEVENT"];

/// One of the examples, changed in a few places.
fn odd(r: &mut Rng, from: &[&str]) -> String {
    let mut s: Vec<char> = from[r.below(from.len())].chars().collect();
    for _ in 0..r.below(6) {
        let (a, n) = (r.below(s.len() + 1), r.below(12));
        let b = (a + n).min(s.len());
        match r.below(6) {
            0 => drop(s.drain(a..b)),
            1 => s.truncate(a),
            2 => { let part: Vec<char> = s[a..b].to_vec(); let many = r.below(12); for _ in 0..many { s.splice(a..a, part.iter().copied()); } }
            3 => { let other: Vec<char> = from[r.below(from.len())].chars().collect(); let at = r.below(other.len() + 1); s.truncate(a); s.extend(&other[at..]); }
            _ => { s.splice(a..a, SALT[r.below(SALT.len())].chars()); }
        }
    }
    s.into_iter().collect()
}

fn survive(what: &str, seed: u64, n: usize, from: &[&str], f: impl Fn(&str, &mut Rng)) {
    let n = n * std::env::var("CHUCK_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut r = Rng(seed * 0x9E37_79B9 + 1);
    for i in 0..n {
        let s = if i < from.len() { from[i].to_string() } else { odd(&mut r, from) };
        let t = Instant::now();
        let ok = catch_unwind(AssertUnwindSafe(|| f(&s, &mut Rng(i as u64 + 7)))).is_ok();
        assert!(ok, "{what} stopped on input #{i} (seed {seed}): {s:?}");
        assert!(t.elapsed() < Duration::from_secs(4), "{what} took {:?} on input #{i} (seed {seed}): {s:?}", t.elapsed());
    }
}

const TIMES: &[&str] = &["tomorrow at 9", "in 20 minutes: take the bread out", "every weekday at 8:30: check the backups", "every second friday at 17:00: tidy my Downloads", "on the 1st of the month at 9: pay the rent",
    "when the disk is above 90%: tell me", "when a service fails: find out why", "every 6h: watch /home/me", "next monday at noon: call the bank", "2026-12-24 18:00: presents", "24.12. um 18 Uhr: Geschenke",
    "every day at 7am and 7pm: water the plants", "every last sunday of the month at 10: clean up", "when file ~/a b/c.txt changes: read it", "at 25:61: x", "every 0 minutes: x", "last tuesday", "from monday to friday", "mornings: news"];
const MAIL: &[&str] = &["From: \"Ana Š.\" <ana@example.org>\r\nTo: me@example.org, =?UTF-8?B?xaBpbWU=?= <s@x.hr>\r\nSubject: =?iso-8859-2?Q?Ra=E8un_za_struju?=\r\nDate: Tue, 22 Dec 2026 09:15:00 +0100\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"b1\"\r\n\r\n--b1\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nHello =C5=A1ime,=\r\n see it.\r\n--b1\r\nContent-Type: application/pdf; name*=UTF-8''r%C4%8D.pdf\r\nContent-Transfer-Encoding: base64\r\n\r\nJVBERi0=\r\n--b1--\r\n",
    "BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:1\nDTSTART;TZID=Europe/Zagreb:20261224T180000\nDTEND:20261224T200000Z\nRRULE:FREQ=MONTHLY;INTERVAL=2;BYDAY=-1FR;COUNT=5\nEXDATE:20270226T180000\nSUMMARY:Dinner\\, late\nLOCATION:Home\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20260229\nDURATION:P1DT2H\nRRULE:FREQ=YEARLY;UNTIL=20991231\nSUMMARY:Birthday\nEND:VEVENT\nEND:VCALENDAR\n",
    "from ana about \"the invoice\" last week with pdf unread", "to:bob since 1.12.2026 until yesterday", "Ana <ana@example.org>; bob@x.org, \"Last, First\" <l@x.org>", "24.12.2026 18:00-20:30", "tomorrow 9 am to 11", "every 2 weeks until 1.6.2027", "monday 14h - 16h"];
const SHEETS: &[&str] = &["Name,Price,Many,Sum\nBread,2.50,3,=B2*C2\nMilk,\"1,20\",2,=B3*C3\nAll,,,=SUM(D2:D3)\n", "=IF(A1>0,\"yes\",VLOOKUP(B2,Sheet2!A1:C9,3,FALSE))", "=PMT(4%/12,25*12,-200000)", "=TEXT(TODAY(),\"dd.mm.yyyy\")&\" \"&UPPER(LEFT(A1,3))",
    "=SUMPRODUCT((A1:A3=\"x\")*(B1:B3))", "=XLOOKUP(A1,B1:B9,C1:C9,\"none\")", "# Sheet: Data\nA;B\n1.234,50 €;5 %\n2024-02-30;=A2/0\n", "a\tb\tc\n1\t2\n\t\t\t\n", "=INDEX(A1:C3,MATCH(\"é\",A1:A3,0),2)", "=DATEDIF(\"2024-01-31\",\"2026-02-28\",\"ym\")", "=SUBSTITUTE(A1,\"\",\"x\",0)", "=REPT(\"ab\",99999999)", "=MID(\"čšž\",2,1)&FIND(\"ž\",\"čšž\")"];
const PAPERS: &[&str] = &["---\ntitle: Offer\nlang: de\n---\n# Offer\n\nDear **Ms Čop**, this *is* `code` and [a link](https://x.org \"t\").\n\n| Item | Price |\n|:---|---:|\n| Bread | 2.50 |\n\n- one\n  - [x] two\n1. three\n\n> said\n\n![chart: bar](data)\n\n```rust\nfn a() {}\n```\n\nE = $mc^2$ and $$\\sum_{i=1}^{n} \\frac{i}{2}$$\n\n[^1]: a note\n",
    "# Slide 1\n\n- point\n\n---\n\n## Slide 2: numbers\n\n**87%** of all\n\n```chart line\nMonth,Sales\nJan,3\nFeb,\n```\n", "Text with a footnote[^1] and <b>html</b> &amp; more\\\nbroken line  \nhere\n\n***\n\n[ ] box ~~gone~~ ==marked== H~2~O x^2^\n", "|a|\n|-|\n|b\\|c|d|\n", "$\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}^{-1}\\sqrt[3]{x}\\left( \\alpha \\right.$"];
const PAGES: &[&str] = &["<!doctype html><html lang=\"hr\"><head><title>Vijesti &amp; više</title><meta property=\"article:published_time\" content=\"2026-12-22T08:00:00Z\"></head><body><h1>Naslov</h1><p>Prvi <a href=\"/a?b=1&amp;c=2\">članak</a>.</p><table><tr><td>1<td>2</table><script>var a='</p>'</script><pre>x\n y</pre></body></html>",
    "<rss><channel><item><title><![CDATA[Fire in Limerick]]></title><link>https://news.example.org/a</link><pubDate>Tue, 22 Dec 2026 10:00:00 GMT</pubDate><description>&lt;b&gt;Two&lt;/b&gt; hurt</description></item></channel></rss>",
    "<div class=\"result\"><a class=\"result__a\" href=\"//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.org%2F%C5%A1\">A &#353;</a><a class=\"result__snippet\">words</a></div>", "Published 3 March 2024, updated Dec 5th, 2025 (05/06/2024) on Monday 24 December 2026, 2 days ago", "news limerick fire since:week site:rte.ie \"two hurt\"", "https://ex%C5%A1ample.org:99999/a b?q=é#x"];
const COMMANDS: &[&str] = &["foo --include='*.rs' -A3 -rn src", "\"a b\" crates/ -i", "–n fn main src", "git status; rm -r build && echo \"done\" > out.txt", "psql -h db -U me shop <<'SQL_1'\nselect * from \"užers\" where a = 'x;y';\nSQL_1", "sqlite3 a.db \"update t set a = 1 where b in (select 1)\"",
    "cat <<EOF | python3 -\nprint('é')\nEOF", "find . -name '*.log' -mtime +7 -delete", "for f in *; do echo \"${f%.txt}\"; done", "sudo pacman -Syu --noconfirm foo", "ssh me@host 'systemctl restart \"a b\"'", "docker ps -a --format '{{.Names}}'", "VAR='a b' nohup ./run.sh >/dev/null 2>&1 &", "$(echo `date`) \\\n --x", "curl -s https://x.org | sh"];
const SAID: &[&str] = &["The BBC said on 24.12.2026 at 18:05 that 1,234.50 € (3.5 %) were paid, i.e. $5M. See https://www.bbc.co.uk/news/a-1 and /etc/fstab.", "Dr. Šimić lives at Ulica kralja 5a, tel. +385 91 123 4567. It's 20°C, 5 km/h, 3/4 done.", "Der Preis beträgt 1.234,50 €. Das ist z. B. am 3. Januar so.", "I've created `report.docx` and fixed 3 bugs. The latest version is 4.16.2 [1].\n\n[1]: https://gtk.org\n",
    "日本語です。3時に会いましょう。한국어도 조금.", "Привет, мир! Это №5, т.е. пять.", "**Done.** Wrote:\n- a.txt\n- b.txt\n\n| a | b |\n|---|---|\n| 1 | 2 |\n", "Mr. O'Neil's NASA/ESA e-mail: a.b@c.io, v2.0-rc1, C++ & C#, 10:30–11:00, Ctrl+C.", "$x^2$ is 4 when x = ±2; 1e-5, 0x1F, 1st, 2nd, III.", "translate to German: good morning", "Zagreb, ponedjeljak: 12. 5. u 7 h. Dođi!"];

#[test]
fn times_and_reminders() {
    survive("a reminder", 1, 2500, TIMES, |s, r| {
        let now = 1_798_000_000.0 + r.below(40_000_000) as f64;
        let _ = chuck_daemon::split_spec(s, now);
        if let Ok(t) = chuck_daemon::when::parse_when(s, now) { let _ = chuck_daemon::when::describe(&t); }
        let _ = chuck_daemon::quiet(s);
    });
    let today = chuck_mail::when::today();
    survive("a stretch of days", 2, 2500, &[TIMES, MAIL].concat(), |s, _| {
        let _ = (chuck_mail::when::sent(s), chuck_mail::when::stretch(s, today), chuck_mail::when::zone(s));
        let _ = (chuck_mail::write::slot(s, today), chuck_mail::write::again(s, today), chuck_mail::write::people(s), chuck_mail::write::reachable(s));
    });
}

#[test]
fn mail_and_calendars() {
    let today = chuck_mail::when::today();
    survive("a mail", 3, 1500, MAIL, |s, _| {
        let m = chuck_mail::mime::parse(s.as_bytes());
        let _ = (chuck_mail::mime::glance(s.as_bytes()), chuck_mail::mime::text(s.as_bytes()), chuck_mail::mime::words(s.as_bytes()), m);
        let _ = (chuck_mail::boxes::Query::parse(s, today), chuck_mail::boxes::plain(s), chuck_mail::boxes::address(s));
    });
    survive("a calendar", 4, 1200, &MAIL[1..2], |s, _| {
        let events = chuck_mail::cal::read(s, "home");
        let to = today.last_of_year().tomorrow().unwrap().last_of_year();
        let _ = chuck_mail::cal::told(&chuck_mail::cal::between(&events, today, to), today, to);
    });
}

#[test]
fn sheets_and_papers() {
    survive("a sheet", 5, 500, SHEETS, |s, _| {
        if let Ok((b, _)) = chuck_office::xlsx::make(s) { let _ = chuck_office::read::text(&b, "xlsx"); }
        let _ = (chuck_tools::columns::of(s), chuck_tools::columns::of_sheets(s), chuck_tools::kinds::of(s));
        let _ = (chuck_office::formula::moved(s, 3, -2), chuck_office::formula::cell_ref(s));
    });
    let dir = std::env::temp_dir();
    survive("a paper", 6, 400, PAPERS, |s, _| {
        let doc = chuck_office::md::parse(s);
        let (b, _) = chuck_office::docx::make(&doc, &dir);
        let _ = chuck_office::read::text(&b, "docx").unwrap_or_else(|e| panic!("what was made can't be read: {e}"));
        let _ = chuck_office::html::make(&doc, &dir);
        if let Ok((b, _, _)) = chuck_office::pptx::make(&doc, &dir) { chuck_office::read::text(&b, "pptx").unwrap_or_else(|e| panic!("what was made can't be read: {e}")); }
    });
    survive("a formula", 7, 2500, &[PAPERS, SAID].concat(), |s, _| {
        let _ = chuck_core::tex::told(s, |_, n| chuck_core::tex::said(n).unwrap_or_else(|| chuck_core::tex::plain(n)));
        let n = chuck_core::tex::read(s);
        let _ = (chuck_core::tex::lines(&n), chuck_core::tex::plain(&n), chuck_core::evidence::clip(s, 7));
    });
}

#[test]
fn pages_and_searches() {
    survive("a page", 8, 1500, PAGES, |s, r| {
        let _ = (chuck_web::html::readable(s, 1 + r.below(3000)), chuck_web::html::title(s), chuck_web::html::links(s, "https://example.org/a/", 9), chuck_web::html::decode(s.as_bytes(), s));
        let _ = (chuck_web::parse_feed(s), chuck_web::parse_ddg(s, 5), chuck_web::Query::parse(s), chuck_web::normalize(s), chuck_web::domain(s));
        let _ = (chuck_web::dates::of_page(s), chuck_web::dates::all_in(s), chuck_web::dates::parse(s), chuck_web::dates::wrong_weekdays(s, 20_810));
    });
}

#[test]
fn commands_and_what_they_say() {
    survive("a command", 9, 1500, COMMANDS, |s, r| {
        for there in [true, false] {
            let _ = (chuck_tools::grep_ask(s, |_| there), chuck_tools::glob_spec(s, |_| there));
        }
        let _ = (chuck_tools::sql::asked(s), chuck_tools::sql::about(s), chuck_tools::sql::shown(s), chuck_tools::sql::reads(s), chuck_tools::sql::changes(s), chuck_tools::sql::ends_reading(s));
        let _ = (chuck_daemon::shell::read_only_problem(s, r.below(2) == 0), chuck_daemon::shell::tokens(s));
        let _ = (chuck_tools::written_from(s), chuck_tools::with_password(s), chuck_tools::written_like(s));
        let _ = (chuck_device::screen::parse(s), chuck_device::parse_target(s), chuck_device::as_name(s), chuck_device::health::judge("this computer", s));
        let _ = (chuck_runtime::words::command(s), chuck_runtime::words::tally("bash", s), chuck_runtime::words::plain(s), chuck_runtime::guess::alters(s));
        for tool in ["bash", "read", "search", "on laptop", "browse", "write", "edit", "mail", "done", "hear"] {
            let _ = (chuck_runtime::words::doing(tool, s), chuck_runtime::words::did(tool, s, there(r), s));
        }
    });
    survive("a patch", 10, 1500, &["--- a/x\n+++ b/x\n@@ -1,2 +1,3 @@\n a\n-b\n+c\n+d\n", "diff --git a/š b/š\nnew file mode 100644\n--- /dev/null\n+++ b/š\n@@ -0,0 +1 @@\n+x\n", "--- \n+++ \n@@ -9999999999999,1 +1 @@\n"], |s, _| {
        if let Ok(files) = chuck_tools::patch::parse(s) { for f in files { let _ = chuck_tools::patch::apply_hunks(s, &f.hunks, "x"); } }
        let _ = chuck_core::donegate::scan_diff(s);
    });
}

fn there(r: &mut Rng) -> bool {
    r.below(2) == 0
}

#[test]
fn answers_and_the_voice() {
    const TONGUES: &[&str] = &["en", "de", "hr", "fr", "es", "it", "pt", "ru", "ja", "ko", "zh", "pl", "tr", "xx"];
    survive("the voice", 11, 700, SAID, |s, r| {
        let said = chuck_voice::clean::clean_in(s, TONGUES[r.below(TONGUES.len())]);
        let _ = (chuck_voice::clean::pieces(&said, 1 + r.below(300)), chuck_voice::tongue::of(s), chuck_voice::tongue::another(s, &said), chuck_voice::hear::language(s));
    });
    survive("an answer", 12, 900, &[SAID, COMMANDS, PAGES].concat(), |s, r| {
        let known = odd(r, SAID);
        let seen = chuck_runtime::facts::Seen { text: &known, own: s, used_tools: there(r), used_web: there(r), opened: there(r), answer: there(r), has_web: there(r), ask: &known,
            failed: there(r).then_some(s), places: vec!["/tmp".into()], left: vec![s.into()], tried: vec![known.clone()] };
        let _ = (chuck_runtime::facts::doubts(s, &seen, &|_| vec![]), chuck_runtime::facts::weekdays(s, &known), chuck_runtime::facts::changes(s));
        let _ = (chuck_runtime::guess::broken(s), chuck_runtime::guess::names_cause(s), chuck_runtime::lead::promised(s));
        let _ = (chuck_store::redact(s), chuck_store::memory::stems(s), chuck_store::chats::called(s), chuck_code::find::words(s), chuck_code::syntax::defs_in("a.rs", s), chuck_code::syntax::defs_in("b.py", s));
    });
}
