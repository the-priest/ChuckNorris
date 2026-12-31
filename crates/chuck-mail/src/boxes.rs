//! Where the mail programs of this computer keep what they fetched, and
//! finding a mail in it. Only read, never written; nothing is asked of any
//! server, so what a program hasn't fetched isn't here.

use crate::mime::{self, Mail};
use crate::when;
use jiff::civil::Date;
use std::collections::{HashMap, HashSet};
use std::fs::File;
#[cfg(windows)]
use chuck_win::fs::FileExt;
#[cfg(unix)]
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Inbox,
    Sent,
    Drafts,
    Trash,
    Junk,
    Other,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// All in one file, one after the other.
    Mbox,
    /// A file for each.
    Files,
    /// Geary's own.
    Geary,
}

#[derive(Clone, Debug)]
pub struct Folder {
    /// `INBOX (imap.gmx.net)`
    pub name: String,
    pub role: Role,
    /// Whose it is: `Thunderbird`.
    pub program: &'static str,
    path: PathBuf,
    kind: Kind,
}

#[derive(Clone)]
enum Place {
    Part(u64, u64),
    File(PathBuf),
    Here(Arc<Vec<u8>>),
}

/// A mail that was found: who, when and what about, and where the rest is.
#[derive(Clone)]
pub struct Entry {
    pub head: Mail,
    pub folder: usize,
    place: Place,
}

/// All the mail there is on this computer, the newest first.
pub struct Post {
    pub folders: Vec<Folder>,
    pub all: Vec<Entry>,
    /// There is more than the time allowed to look at.
    pub cut: bool,
}

/// What was looked for.
#[derive(Default, Debug, PartialEq)]
pub struct Query {
    words: Vec<String>,
    from: Vec<String>,
    to: Vec<String>,
    subject: Vec<String>,
    folder: Vec<String>,
    files: bool,
    days: Option<(Date, Date)>,
}

pub struct Hit {
    /// Its place in [`Post::all`].
    pub at: usize,
    /// The line of its text the words are in.
    pub line: String,
}

/// Without capitals and accents: `Krüger` is found as `kruger`.
pub fn plain(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a', 'ç' | 'ć' | 'č' => 'c', 'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e', 'ì'..='ï' | 'ī' | 'ı' => 'i', 'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o', 'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u', 'ý' | 'ÿ' => 'y', 'š' | 'ś' | 'ş' | 'ș' => 's', 'ž' | 'ź' | 'ż' => 'z', 'đ' | 'ď' => 'd',
        'ť' | 'ţ' | 'ț' => 't', 'ř' => 'r', 'ł' => 'l', 'ğ' => 'g', c => c,
    }).collect()
}

impl Query {
    /// `heating from:"anna lindner" has:file | past month`
    pub fn parse(said: &str, today: Date) -> Result<Query, String> {
        let (words, days) = match said.rsplit_once('|') {
            Some((w, d)) => (w, Some(when::stretch(d, today).ok_or(format!("`{}` is no stretch of days: say `past month`, `december`, `2026-11-01..2026-11-30`", d.trim()))?)),
            None => (said, None),
        };
        let mut q = Query { days, ..Query::default() };
        let (mut word, mut quote, mut all) = (String::new(), false, Vec::new());
        for c in words.trim().chars().chain([' ']) {
            match c {
                '"' | '“' | '”' | '„' => quote = !quote,
                c if c.is_whitespace() && !quote => if !word.is_empty() { all.push(std::mem::take(&mut word)) },
                c => word.push(c),
            }
        }
        if !word.trim().is_empty() {
            all.push(word); // (a quote that was never closed)
        }
        for w in all {
            let w = plain(w.trim());
            let (k, v) = w.split_once(':').filter(|(_, v)| !v.is_empty()).unwrap_or(("", &w));
            match k {
                "from" => q.from.push(v.into()),
                "to" => q.to.push(v.into()),
                "subject" => q.subject.push(v.into()),
                "in" | "folder" => q.folder.push(v.into()),
                "has" => q.files = true,
                _ => q.words.push(w),
            }
        }
        Ok(q)
    }

    fn told_by_head(&self, m: &Mail, folder: &Folder) -> bool {
        let has = |all: &[String], t: &str| all.is_empty() || { let t = plain(t); all.iter().all(|w| t.contains(w.as_str())) };
        has(&self.from, &m.from) && has(&self.to, &format!("{} {}", m.to, m.cc)) && has(&self.subject, &m.subject) && has(&self.folder, &folder.name)
            && self.days.is_none_or(|(a, b)| when::at(m.date).is_some_and(|z| (a..=b).contains(&z.date())))
    }
}

/// What a folder is, by its name in any of the usual languages.
fn role(name: &str) -> Role {
    let n = plain(name);
    let any = |all: &[&str]| all.iter().any(|w| n.contains(w));
    if any(&["trash", "deleted", "papierkorb", "geloscht", "corbeille", "papelera", "cestino", "prullenbak", "smece", "otpad", "lixeira"]) || matches!(n.as_str(), "kosz" | "kos") { Role::Trash }
    else if any(&["junk", "spam", "bulk", "werbung", "indesirable", "nezeljen", "neprejeto"]) { Role::Junk }
    else if any(&["draft", "entwurf", "brouillon", "borrador", "bozze", "concept", "skice", "osnutki", "templates", "vorlagen", "unsent", "outbox", "postausgang"]) { Role::Drafts }
    else if any(&["sent", "gesendet", "envoye", "enviad", "inviat", "verzonden", "poslan", "wyslane"]) { Role::Sent }
    else if any(&["inbox", "posteingang", "boite de reception", "bandeja de entrada", "in arrivo", "postvak in"]) { Role::Inbox }
    else { Role::Other }
}

fn dirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

/// The folders of mail below a place, in any way it can be kept.
fn below(root: &Path, at: &Path, program: &'static str, account: &str, deep: usize, out: &mut Vec<Folder>) {
    if deep > 8 || out.len() > 2000 {
        return;
    }
    let named = |p: &Path| {
        let rel = chuck_win::names::slashed(p.strip_prefix(root).unwrap_or(p)).split('/').map(|x| x.trim_end_matches(".sbd").trim_start_matches('.'))
            .filter(|x| !matches!(*x, "" | "folders" | "subfolders" | "Local Folders" | "INBOX.sbd") && !x.ends_with(".directory")).collect::<Vec<_>>().join("/");
        // (a mail folder that is the root itself is where new mail comes in)
        let name = if rel.is_empty() { "Inbox".to_string() } else { rel };
        (role(&name), if account.is_empty() { name } else { format!("{name} ({account})") })
    };
    let mut add = |p: &Path, kind| {
        let (role, name) = named(p);
        out.push(Folder { name, role, program, path: p.into(), kind });
    };
    if at.join("cur").is_dir() {
        add(at, Kind::Files);
    }
    let mut numbers = false;
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let (p, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if p.is_file() {
            numbers |= name.bytes().all(|b| b.is_ascii_digit());
            if name.contains('.') && !p.with_file_name(format!("{name}.msf")).exists() && !name.ends_with(".mbox") {
                continue;
            }
            let mut b = [0u8; 5];
            if File::open(&p).and_then(|f| f.read_exact_at(&mut b, 0)).is_ok() && &b == b"From " {
                add(&p, Kind::Mbox);
            }
        }
    }
    if numbers {
        add(at, Kind::Files);
    }
    for d in dirs(at).iter().filter(|d| !d.file_name().is_some_and(|n| matches!(n.to_str(), Some("cur" | "new" | "tmp")))) {
        below(root, d, program, account, deep + 1, out);
    }
}

/// The folders where Thunderbird (however it was installed) has its profiles.
pub(crate) fn profiles(home: &Path) -> Vec<PathBuf> {
    [".thunderbird", ".betterbird", ".var/app/org.mozilla.Thunderbird/.thunderbird", ".var/app/org.mozilla.thunderbird/.thunderbird", ".var/app/net.thunderbird.Thunderbird/.thunderbird",
     ".var/app/eu.betterbird.Betterbird/.thunderbird", "snap/thunderbird/common/.thunderbird"]
        .iter().flat_map(|d| dirs(&home.join(d))).filter(|d| d.join("prefs.js").exists() || d.join("Mail").exists() || d.join("ImapMail").exists() || d.join("calendar-data").exists()).collect()
}

/// Where Evolution keeps what is its own, and what it fetched.
pub(crate) fn evolution(home: &Path) -> Vec<PathBuf> {
    [".local/share/evolution", ".cache/evolution", ".var/app/org.gnome.Evolution/data/evolution", ".var/app/org.gnome.Evolution/cache/evolution"].iter().map(|d| home.join(d)).collect()
}

/// Every folder of mail on this computer.
pub fn folders(home: &Path) -> Vec<Folder> {
    let mut out = Vec::new();
    for p in profiles(home) {
        for account in ["Mail", "ImapMail"].iter().flat_map(|d| dirs(&p.join(d))) {
            let name = account.file_name().unwrap_or_default().to_string_lossy().into_owned();
            below(&account, &account, "Thunderbird", if name == "Local Folders" { "" } else { &name }, 0, &mut out);
        }
    }
    for e in evolution(home) {
        for account in dirs(&e.join("mail")).iter().filter(|a| a.file_name().is_some_and(|n| n != "trash")) {
            below(account, account, "Evolution", "", 0, &mut out);
        }
    }
    for g in [".local/share/geary", ".var/app/org.gnome.Geary/data/geary"].iter().flat_map(|d| dirs(&home.join(d))) {
        let db = g.join("geary.db");
        if db.exists() {
            out.push(Folder { name: g.file_name().unwrap_or_default().to_string_lossy().into_owned(), role: Role::Inbox, program: "Geary", path: db, kind: Kind::Geary });
        }
    }
    for (d, program) in [(".local/share/local-mail", "KMail"), (".claws-mail/imapcache", "Claws Mail"), ("Maildir", ""), ("Mail", ""), (".mail", ""), (".local/share/mail", "")] {
        let d = home.join(d);
        below(&d, &d, program, "", 0, &mut out);
    }
    let own = PathBuf::from("/var/mail").join(home.file_name().unwrap_or_default());
    if std::fs::metadata(&own).is_ok_and(|m| m.is_file() && m.len() > 0) {
        out.push(Folder { name: "this computer's own mail".into(), role: Role::Other, program: "", path: own, kind: Kind::Mbox });
    }
    out
}

/// How much of a mail its headers are looked for in.
const HEAD: usize = 24 << 10;

fn read_at(f: &File, at: u64, most: usize) -> Vec<u8> {
    let mut b = vec![0u8; most];
    let mut n = 0;
    while n < most {
        match f.read_at(&mut b[n..], at + n as u64) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
    }
    b.truncate(n);
    b
}

/// Does a mail begin here (after `From …` comes a header, not a sentence)?
fn begins(b: &[u8]) -> bool {
    b.starts_with(b"From ") && memchr::memchr(b'\n', &b[..b.len().min(1000)]).is_some_and(|n| {
        let l = &b[n + 1..b.len().min(n + 200)];
        let name = l.iter().take_while(|c| c.is_ascii_graphic() && **c != b':').count();
        name > 0 && l.get(name) == Some(&b':')
    })
}

/// Without the line that only divides a file of mails.
fn undivided(b: &[u8]) -> &[u8] {
    if b.starts_with(b"From ") { memchr::memchr(b'\n', b).map_or(b, |n| &b[n + 1..]) } else { b }
}

/// Is it marked as thrown away (Thunderbird leaves it in the file until it tidies up)?
fn thrown(head: &[u8]) -> bool {
    let at = memchr::memmem::find(head, b"X-Mozilla-Status: ");
    at.and_then(|i| std::str::from_utf8(head.get(i + 18..i + 22)?).ok()).and_then(|h| u32::from_str_radix(h, 16).ok()).is_some_and(|s| s & 8 != 0)
}

struct Clock {
    until: Instant,
    cut: AtomicBool,
}

impl Clock {
    fn up(&self) -> bool {
        let up = Instant::now() > self.until;
        if up { self.cut.store(true, Ordering::Relaxed); }
        up
    }
}

/// The mails in one file: from its end, where the newest are.
fn scan(path: &Path, folder: usize, clock: &Clock, out: &mut Vec<Entry>) {
    const PIECE: u64 = 4 << 20;
    let Ok(f) = File::open(path) else { return };
    let size = f.metadata().map_or(0, |m| m.len());
    let finder = memchr::memmem::Finder::new(b"\nFrom ");
    let mut end = size; // where the mail before the last one seen ends
    for k in (0..size.div_ceil(PIECE)).rev() {
        if clock.up() { return }
        // (with the byte before it, and enough after it for the headers of what begins at its end)
        let from = k * PIECE;
        let back = u64::from(k > 0);
        let b = read_at(&f, from - back, PIECE as usize + 1 + HEAD);
        let mut starts: Vec<usize> = if k == 0 && begins(&b) { vec![0] } else { vec![] };
        starts.extend(finder.find_iter(&b).map(|i| i + 1).take_while(|i| (*i as u64) < PIECE + back).filter(|i| begins(&b[*i..])));
        for i in starts.into_iter().rev() {
            let at = from - back + i as u64;
            let head = undivided(&b[i..b.len().min(i + HEAD)]);
            if !thrown(head) {
                out.push(Entry { head: mime::glance(head), folder, place: Place::Part(at, end - at) });
            }
            end = at;
        }
    }
}

/// The mails in a folder of files.
fn list(path: &Path, folder: usize, clock: &Clock, out: &mut Vec<Entry>) {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut take = |d: &Path, numbers: bool| for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        if e.path().is_file() && (!numbers || e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())) {
            files.push(e.path());
        }
    };
    if path.join("cur").is_dir() {
        for d in ["cur", "new"].map(|d| path.join(d)) {
            take(&d, false);
            dirs(&d).iter().for_each(|d| take(d, false)); // (Evolution sorts them into more folders)
        }
    } else {
        take(path, true);
    }
    // the newest first: a file's name begins with when it came
    files.sort_by_cached_key(|p| std::cmp::Reverse(p.file_name().and_then(|n| n.to_str()).and_then(|n| n.split(['.', '_', ':']).next()?.parse::<u64>().ok()).unwrap_or(0)));
    for p in files {
        // (`:2,ST`: seen, thrown away)
        if p.file_name().and_then(|n| n.to_str()).and_then(|n| n.rsplit_once(":2,").or_else(|| n.rsplit_once(";2,"))).is_some_and(|(_, f)| f.contains('T')) { continue }
        if clock.up() { return }
        let Ok(f) = File::open(&p) else { continue };
        let b = read_at(&f, 0, HEAD);
        let head = mime::glance(undivided(&b));
        if !head.from.is_empty() || !head.subject.is_empty() {
            out.push(Entry { head, folder, place: Place::File(p) });
        }
    }
}

fn geary(path: &Path, folder: usize, out: &mut Vec<Entry>) {
    const MOST: usize = 200 << 20;
    let mut held = 0;
    if let Some(db) = crate::db::Db::open(path) {
        db.rows("MessageTable", |r| {
            let mut raw = r.get("header").text().into_bytes();
            if raw.is_empty() || held > MOST { return }
            if !raw.ends_with(b"\r\n\r\n") { raw.extend_from_slice(b"\r\n"); }
            raw.extend(match r.get("body") { crate::db::Cell::Blob(b) => b.clone(), c => c.text().into_bytes() });
            held += raw.len();
            out.push(Entry { head: mime::glance(&raw), folder, place: Place::Here(Arc::new(raw)) });
        });
    }
}

fn hands() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4)
}

/// A line, or of a long one the stretch the word stands in.
fn around(line: &str, word: &str) -> String {
    const LONG: usize = 200;
    let c: Vec<char> = line.chars().collect();
    if c.len() <= LONG {
        return line.to_string();
    }
    let piece = |at: usize| c[at..c.len().min(at + LONG)].iter().collect::<String>();
    let at = (0..c.len()).step_by(LONG / 2).find(|&at| plain(&piece(at)).contains(word)).unwrap_or(0);
    format!("{}{}{}", if at > 0 { "…" } else { "" }, piece(at).trim(), if at + LONG < c.len() { "…" } else { "" })
}

impl Post {
    /// Look through everything there is, for as long as this at most.
    pub fn open(home: &Path, most: Duration) -> Post {
        let folders = folders(home);
        let (clock, next, all) = (Clock { until: Instant::now() + most, cut: AtomicBool::new(false) }, AtomicUsize::new(0), Mutex::new(Vec::new()));
        // (where new mail comes in, first)
        let mut order: Vec<usize> = (0..folders.len()).collect();
        order.sort_by_key(|i| match folders[*i].role { Role::Inbox => 0, Role::Sent => 1, Role::Other => 2, _ => 3 });
        std::thread::scope(|s| for _ in 0..hands() {
            s.spawn(|| loop {
                let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) else { return };
                let mut found = Vec::new();
                match folders[i].kind {
                    Kind::Mbox => scan(&folders[i].path, i, &clock, &mut found),
                    Kind::Files => list(&folders[i].path, i, &clock, &mut found),
                    Kind::Geary => geary(&folders[i].path, i, &mut found),
                }
                all.lock().unwrap_or_else(|e| e.into_inner()).extend(found);
            });
        });
        let mut all = all.into_inner().unwrap_or_else(|e| e.into_inner());
        // the same mail in two folders (`All Mail`) is one, where one would look for it
        let place = |e: &Entry| match folders[e.folder].role { Role::Inbox => 0, Role::Sent => 1, Role::Other => 2, Role::Drafts => 3, _ => 4 };
        all.sort_by(|a, b| b.head.date.cmp(&a.head.date).then_with(|| place(a).cmp(&place(b))));
        let mut seen = HashSet::new();
        all.retain(|e| e.head.id.is_empty() || seen.insert(e.head.id.clone()));
        Post { folders, all, cut: clock.cut.load(Ordering::Relaxed) }
    }

    /// The mail as it was sent.
    pub fn raw(&self, i: usize) -> Option<Vec<u8>> {
        let e = self.all.get(i)?;
        let b = match &e.place {
            Place::Part(at, len) => read_at(&File::open(&self.folders[e.folder].path).ok()?, *at, usize::try_from(*len).ok()?.min(200 << 20)),
            Place::File(p) => std::fs::read(p).ok()?,
            Place::Here(b) => b.to_vec(),
        };
        let b = undivided(&b).to_vec();
        // (the program tidied its file up meanwhile: this is another one)
        (mime::glance(&b[..b.len().min(HEAD)]).id == e.head.id).then_some(b)
    }

    /// What came in last. (Not what was sent, thrown away or sorted out.)
    pub fn latest(&self, most: usize) -> Vec<Hit> {
        let came = |e: &&(usize, &Entry)| matches!(self.folders[e.1.folder].role, Role::Inbox | Role::Other);
        self.all.iter().enumerate().collect::<Vec<_>>().iter().filter(came).take(most).map(|(at, _)| Hit { at: *at, line: String::new() }).collect()
    }

    /// The mails with all of these words, the newest first. -> (some of them, whether it looked at all of them)
    pub fn find(&self, q: &Query, most: usize, time: Duration) -> (Vec<Hit>, bool) {
        let until = Instant::now() + time;
        let hidden = |r: Role| matches!(r, Role::Trash | Role::Junk);
        let mut maybe: Vec<usize> = (0..self.all.len()).filter(|&i| q.told_by_head(&self.all[i].head, &self.folders[self.all[i].folder])).collect();
        // (what was thrown away comes last)
        maybe.sort_by_key(|&i| hidden(self.folders[self.all[i].folder].role));
        let mut out: Vec<Hit> = Vec::new();
        for block in maybe.chunks(800) {
            if out.len() >= most || Instant::now() > until {
                return (out, false);
            }
            let (next, found) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
            std::thread::scope(|s| for _ in 0..hands() {
                s.spawn(|| while let Some(&i) = block.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| Instant::now() < until + Duration::from_secs(1)) {
                    if let Some(line) = self.has(i, q) {
                        found.lock().unwrap_or_else(|e| e.into_inner()).push(Hit { at: i, line });
                    }
                });
            });
            let mut found = found.into_inner().unwrap_or_else(|e| e.into_inner());
            found.sort_by_key(|h| (hidden(self.folders[self.all[h.at].folder].role), h.at));
            out.extend(found);
        }
        let more = out.len() > most;
        out.truncate(most);
        (out, !more)
    }

    fn has(&self, i: usize, q: &Query) -> Option<String> {
        let m = &self.all[i].head;
        let head = plain(&format!("{} {} {} {}", m.from, m.to, m.cc, m.subject));
        let left: Vec<&str> = q.words.iter().map(String::as_str).filter(|w| !head.contains(w)).collect();
        if left.is_empty() && !q.files {
            return Some(String::new());
        }
        let raw = self.raw(i)?;
        if q.files && mime::parse(&raw).files.is_empty() {
            return None;
        }
        let text = if left.is_empty() { return Some(String::new()) } else { mime::text(&raw) };
        let flat = plain(&text);
        left.iter().all(|w| flat.contains(w)).then(|| text.lines().find(|l| plain(l).contains(left[0])).map(|l| around(l.trim(), left[0])).unwrap_or_default())
    }

    /// The others of the same conversation, in the order they were written.
    pub fn talk(&self, i: usize) -> Vec<usize> {
        let Some(e) = self.all.get(i) else { return vec![] };
        let bare = |s: &str| {
            let mut s = plain(s);
            while let Some(r) = ["re:", "aw:", "fw:", "fwd:", "wg:", "antw:", "sv:", "vs:", "odp:", "rif:", "tr:", "r:"].iter().find_map(|p| s.strip_prefix(p)) { s = r.trim().to_string(); }
            s
        };
        let by_id: HashMap<&str, usize> = self.all.iter().enumerate().filter(|(_, e)| !e.head.id.is_empty()).map(|(i, e)| (e.head.id.as_str(), i)).collect();
        // from answer to answer, both ways
        let mut group = HashSet::from([i]);
        let mut ids: HashSet<&str> = e.head.answers.iter().map(String::as_str).chain([e.head.id.as_str()]).filter(|x| !x.is_empty()).collect();
        for _ in 0..6 {
            let before = group.len();
            group.extend(ids.iter().filter_map(|x| by_id.get(x)));
            group.extend(self.all.iter().enumerate().filter(|(_, o)| o.head.answers.iter().any(|a| ids.contains(a.as_str()))).map(|(j, _)| j));
            for &j in &group {
                ids.extend(self.all[j].head.answers.iter().map(String::as_str).chain([self.all[j].head.id.as_str()]).filter(|x| !x.is_empty()));
            }
            if group.len() == before { break }
        }
        // and the ones about the same with the same people, that don't say what they answer
        let (about, who) = (bare(&e.head.subject), address(&e.head.from));
        if about.len() > 5 {
            let near = |o: &Entry| (o.head.date - e.head.date).abs() < 60 * 86_400 && bare(&o.head.subject) == about;
            let house = |a: &str| a.rsplit('@').next().unwrap_or("").to_string();
            group.extend(self.all.iter().enumerate().filter(|(_, o)| near(o) && (house(&address(&o.head.from)) == house(&who) || o.head.to.contains(&who) || e.head.to.contains(&address(&o.head.from)))).map(|(j, _)| j));
        }
        group.remove(&i);
        let mut v: Vec<usize> = group.into_iter().filter(|j| !matches!(self.folders[self.all[*j].folder].role, Role::Trash | Role::Junk)).collect();
        v.sort_by_key(|j| self.all[*j].head.date);
        v
    }

    /// The programs it is from.
    pub fn programs(&self) -> Vec<&'static str> {
        let mut p: Vec<&str> = self.folders.iter().map(|f| f.program).filter(|p| !p.is_empty()).collect();
        p.sort_unstable();
        p.dedup();
        p
    }
}

/// `"Anna" <a@b.de>` → `a@b.de`
pub fn address(who: &str) -> String {
    let a = who.rsplit('<').next().unwrap_or(who);
    a.split('>').next().unwrap_or(a).trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn mail(from: &str, subject: &str, day: i64, id: &str, more: &str, text: &str) -> String {
        let d = jiff::Timestamp::from_second(1_797_861_600 - day * 86_400).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
        format!("From: {from}\r\nTo: Sam <sam@x.de>\r\nSubject: {subject}\r\nDate: {d}\r\nMessage-ID: <{id}>\r\n{more}\r\n{text}\r\n")
    }

    fn home(name: &str) -> PathBuf {
        let h = std::env::temp_dir().join(format!("chuck-mail-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        h
    }

    const LOOK: Duration = Duration::from_secs(20);

    #[test]
    fn mail_is_found_where_thunderbird_and_others_keep_it() {
        let h = home("find");
        let t = h.join(".thunderbird/abc.default-release");
        let put = |p: PathBuf, all: &[String]| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, all.iter().map(|m| format!("From - Mon Dec 21 15:00:00 2026\r\nX-Mozilla-Status: 0001\r\n{m}\r\n")).collect::<String>()).unwrap();
        };
        let a = mail("Anna Lindner <a@hv.de>", "Heizung - Termin", 3, "1@hv", "", "Wir schlagen vor:\r\nFrom Monday on we are there.\r\n\r\nFrom the desk of Anna\r\nDonnerstag um 9 in der Wohnung bei Krüger");
        put(t.join("ImapMail/imap.x.de/INBOX"), &[mail("Shop <s@shop.de>", "Sale", 1, "2@s", "", "shoes"), a.clone(), mail("HV <info@hv.de>", "Re: Heizung - Termin", 2, "3@hv", "References: <1@hv>\r\n", "doch um 10")]);
        std::fs::write(t.join("ImapMail/imap.x.de/INBOX.msf"), "x").unwrap();
        put(t.join("ImapMail/imap.x.de/[Gmail].sbd/All Mail"), &[a]);
        put(t.join("ImapMail/imap.x.de/Trash"), &[mail("Old <o@o.de>", "gone", 0, "4@o", "", "shoes")]);
        put(t.join("Mail/Local Folders/Sent"), &[mail("Sam <sam@x.de>", "Lunch", 9, "5@x", "", "at 12?")]);
        std::fs::write(t.join("prefs.js"), "").unwrap();
        // one that was thrown away, and is still in the file
        let f = t.join("Mail/Local Folders/Archive");
        std::fs::write(&f, format!("From - x\r\nX-Mozilla-Status: 0009\r\n{}\r\n", mail("Gone <g@g.de>", "deleted", 0, "6@g", "", "x"))).unwrap();
        // and a folder of files
        std::fs::create_dir_all(h.join("Maildir/cur")).unwrap();
        std::fs::write(h.join(if cfg!(windows) { "Maildir/cur/1797000000.1.host;2,S" } else { "Maildir/cur/1797000000.1.host:2,S" }), mail("Mia <m@w.de>", "Hi", 5, "7@w", "", "long time no see")).unwrap();

        let p = Post::open(&h, LOOK);
        let subjects = |v: &[Hit]| v.iter().map(|x| p.all[x.at].head.subject.clone()).collect::<Vec<_>>().join("|");
        assert_eq!(p.all.len(), 6, "{:?}", p.all.iter().map(|e| (&e.head.subject, &p.folders[e.folder].name)).collect::<Vec<_>>());
        assert_eq!(subjects(&p.latest(9)), "Sale|Re: Heizung - Termin|Heizung - Termin|Hi");
        assert_eq!((p.programs(), p.cut), (vec!["Thunderbird"], false));
        let find = |q: &str| { let (v, all) = p.find(&Query::parse(q, date(2026, 12, 22)).unwrap(), 9, LOOK); assert!(all); (subjects(&v), v.first().map(|h| h.line.clone()).unwrap_or_default()) };
        assert_eq!(find("wohnung KRUGER"), ("Heizung - Termin".into(), "Donnerstag um 9 in der Wohnung bei Krüger".into()));
        assert_eq!(find("shoes").0, "Sale|gone", "what was thrown away comes last");
        assert_eq!(find("from:lindner termin").0, "Heizung - Termin");
        assert_eq!(find("termin | 2026-12-19..2026-12-19").0, "Re: Heizung - Termin");
        assert_eq!(find("\"no see\"").0, "Hi");
        assert_eq!(find("nothing like it").0, "");
        let long = format!("{} der Schlüssel liegt {}", "a b ".repeat(300), "c d ".repeat(300));
        let s = around(&long, &plain("Schlüssel liegt"));
        assert!(s.starts_with('…') && s.ends_with('…') && s.contains("Schlüssel liegt") && s.chars().count() < 210, "{s}");
        // the whole conversation, from either end
        let at = p.all.iter().position(|e| e.head.id == "1@hv").unwrap();
        assert!(p.folders[p.all[at].folder].name.starts_with("INBOX"), "{}", p.folders[p.all[at].folder].name);
        assert_eq!(p.talk(at).iter().map(|i| p.all[*i].head.id.as_str()).collect::<Vec<_>>(), ["3@hv"]);
        let m = mime::parse(&p.raw(at).unwrap());
        assert!(m.text.contains("From Monday on") && m.text.ends_with("bei Krüger"), "a sentence that begins with From divides nothing: {}", m.text);
        assert!(p.raw(99).is_none());
        // a file that changed since doesn't pass another mail off as this one
        std::fs::write(t.join("ImapMail/imap.x.de/INBOX"), "From - x\r\nSubject: other\r\n\r\nx").unwrap();
        assert!(p.raw(at).is_none());
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn a_big_box_is_looked_through_in_pieces_and_nothing_is_lost_between_them() {
        let h = home("big");
        let f = h.join(".thunderbird/a.b/Mail/Local Folders/Inbox");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        let mut all = String::new();
        for i in 0..900i64 {
            all.push_str(&format!("From - Mon Dec 21 15:00:00 2026\n{}\n", mail("A <a@b.c>", &format!("nr {i}"), i / 10, &format!("{i}@b"), "", &"word ".repeat((i as usize * 37) % 4000))));
        }
        assert!(all.len() > 8 << 20);
        std::fs::write(&f, &all).unwrap();
        let p = Post::open(&h, LOOK);
        assert_eq!(p.all.len(), 900);
        for i in (0..900).step_by(41) {
            let n: i64 = p.all[i].head.subject[3..].parse().unwrap();
            assert_eq!(mime::parse(&p.raw(i).unwrap()).text.split_whitespace().count(), (n as usize * 37) % 4000);
        }
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn what_is_looked_for() {
        let q = Query::parse("Heizung from:\"Anna Lindner\" has:file | past month", date(2026, 12, 22)).unwrap();
        assert_eq!(q, Query { words: vec!["heizung".into()], from: vec!["anna lindner".into()], files: true, days: Some((date(2026, 11, 22), date(2026, 12, 22))), ..Query::default() });
        assert!(Query::parse("x | whenever", date(2026, 12, 22)).is_err());
        assert_eq!((role("Gesendete Objekte"), role("INBOX"), role("Papierkorb"), role("Kosten")), (Role::Sent, Role::Inbox, Role::Trash, Role::Other));
    }
}
