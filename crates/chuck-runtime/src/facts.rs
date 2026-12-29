//! What an answer says, held against what was really seen, before the user
//! relies on it. A model can write a link that doesn't exist, a file it
//! never made, "I've installed it" with nothing run, a sum done in its head,
//! a "latest version" from the year it was trained. Each of those can be
//! checked, and is; what doesn't hold goes back to it once, with why.

use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?://[^\s<>"'`\]\)|*]+"#).unwrap());
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```.*?(?:```|$)").unwrap());
static TICKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`([^`\n]+)`").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:[,.'’\u{a0}\u{202f} ]\d+)*").unwrap());
static CLAIM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:I|I've|I’ve|I have) (?:just |now |also |already |successfully )?((?:created|saved|written|wrote|deleted|removed|installed|updated|fixed|changed|moved|renamed|checked|tested|ran|run|verified|looked (?:up|at|through)|opened|sent|downloaded|searched|scheduled|set up|cleaned up|configured|restarted)\b[^.!?\n]{0,60})").unwrap());
/// Deeds, not looks: something would be different now.
static DEED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[.!?:\n]\s*)(?:Done[.!:]?\s+|Okay,?\s+|All set[.!:]?\s+)?(?:I|I've|I’ve|I have) (?:just |now |also |successfully )*(?:deleted|removed|installed|updated|upgraded|fixed|changed|renamed|repaired|set up|cleaned up|configured|restarted|enabled|disabled|uninstalled|turned (?:on|off))\b[^.!?\n]{0,60}").unwrap());
static NOWADAYS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:latest|newest|most recent|current(?:ly)?|as of|right now|today|at the moment|these days)\b").unwrap());
static GONE_BY_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:no|not|n't|without|missing|deleted|removed|gone|never|would|could|should|e\.g\.|example|create|if you)\b|n’t\b").unwrap());

/// A question whose answer isn't the same from one month to the next.
static CHANGES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ix)^\ *news\b|\b(?:(?:the|any|latest|today['’]?s|world|local|some|other|more|breaking|sports?|tech)\ news|news\ (?:today|now|about|on|in|from|of|for)|headlines|weather|forecast|exchange\ rate|stock\ price|share\ price|bitcoin|standings|fixtures
    | release\ date|(?:come|came|coming)\ out|prices?\ (?:of|for|now)|(?:what|how\ much)(?:['’]?s|\ is|\ are|\ does|\ do)?\ (?:\w+\ ){0,4}(?:costs?|prices?)
    | how\ much\ (?:is|are|does|do)\ (?:an?|the|one)\b|who\ (?:won|is\ winning|leads)|(?:who|what)(?:['’]?s|\ is)\ (?:the\ )?(?:current|new|latest|newest)
    | latest|newest|what(?:['’]?s|\ is)?\ (?:happening|going\ on)\ (?:in|with|at)|what\ happened|still\ (?:supported|maintained|alive|available|sold)|opening\ hours|open\ today
    | vijesti|nachrichten|noticias|nouvelles|notizie|wetter|vrijeme\ (?:u|sutra|danas))\b").unwrap());
/// …and what is asked for with the same words and is something else.
static MAKES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(?:how (?:do|to|can|would|should)\b|(?:please |can you |could you )?(?:write|make|create|build|draft|explain|translate|rewrite|fix|add|design)\b)").unwrap());
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bv?(\d+\.\d+(?:\.\d+)+)\b").unwrap());
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"“([^”\n]{16,400})”|"([^"\n]{16,400})""#).unwrap());

/// The user wants to know something, not only to have it done.
static ASKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\?|\b(?:why|find out|figure out|what|which|how (?:many|much|long|come|often|big)|tell me|explain|show me|compare|who|when|where|warum|wieso|weshalb|welche[rsn]?|was ist|sag mir|erkl[äa]re?|za[šs]to|[šs]to|reci mi|pourquoi|dis-moi|por qu[eé]|dime|perch[eé]|dimmi)(?:\b|$)").unwrap());
/// Words that say nothing about the matter itself.
static STOCK: LazyLock<HashSet<&'static str>> = LazyLock::new(|| "a about above after again all also an and any are as asked at back be been behaves better both can carefully cause changes check checked clean cleanly \
    code complete completed correct correctly corrected did do does done error errors every everything expected file files fine finished fix fixed fixes for found from go good got green \
    has have hello here i identified identify in intended into investigated is issue issues it its itself i've job let like looked made make me my necessary need needed no not now of ok okay on \
    out pass passed passes passing perfectly please problem problems program project proper properly ready repaired requested resolved result results root run running runs should so solved \
    success successful successfully sure task test tested tests that that's the them there these they this to up updated user verified want was we were what will with work worked working works you your"
    .split_whitespace().collect());

static ADMITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:fail\w*|error\w*|couldn['’]?t|could not|can['’]?t|cannot|didn['’]?t|did not|not|no|unable|refused|denied|missing|already|unless|except|problem|instead|only)\b").unwrap());

/// What the answer is held against.
pub struct Seen<'a> {
    /// Everything it had read: results of its tools, the user's words.
    pub text: &'a str,
    /// What it wrote and ran itself (its files' numbers are its own to repeat).
    pub own: &'a str,
    /// Did anything run or get read in this job?
    pub used_tools: bool,
    /// Was anything looked up on the web?
    pub used_web: bool,
    /// Was a page of it opened, not only a list of results?
    pub opened: bool,
    /// Is this an answer (not the end of work that changed something)?
    pub answer: bool,
    /// May it look things up?
    pub has_web: bool,
    /// The last command that was to change something failed, and nothing has
    /// worked since: that command.
    pub failed: Option<&'a str>,
    /// The user's words that started the job.
    pub ask: &'a str,
    /// Folders a path in the answer may be meant from.
    pub places: Vec<PathBuf>,
    /// What it made on the way and left lying in the user's folder.
    pub left: Vec<String>,
    /// Data the program it wrote put there while it was tried out ([`tried`]).
    pub tried: Vec<String>,
}

/// It was asked for something, and the answer holds nothing: "Found it and fixed it."
fn says_nothing(answer: &str, ask: &str) -> bool {
    ASKS.is_match(ask) && !answer.contains(['/', '`', '|']) && !answer.chars().any(|c| c.is_ascii_digit())
        && answer.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).filter(|w| !w.is_empty())
            .all(|w| STOCK.contains(w.to_lowercase().replace('’', "'").as_str()))
        // (yes and no can be all there is to say)
        && !Regex::new(r"(?i)^\W*(?:yes|no|nein|ja|da|ne|oui|non|s[ií]|nothing|none|never)\b").unwrap().is_match(answer)
}

/// Of these new names in the user's folder, those that look like something
/// made on the way: a second build folder, a script to try something out.
pub fn on_the_way(new: Vec<String>, spoken_of: &[&str]) -> Vec<String> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(r"(?i)^(?:build[-_.]\w+|(?:tmp|temp|scratch|debug|repro|try|foo|bar|asdf|xx+|delete[-_]?me|old|backup|copy|extracted|unpacked)(?:[-_.\d].*)?",
        r"|test[-_]?(?:out|output|tmp|temp|run|script|file|page|\d+)(?:[-_.].*)?|(?:check|verify|inspect|analy[sz]e|explore|probe|dump)(?:[-_].*)?\.(?:py|js|mjs|ts|sh|txt|json|html|cpp|c|rs)|(?:out|output|result|log|stdout|stderr)\d*\.(?:txt|log|json)|.*\.(?:bak|orig|tmp|rej|swp|old)|nohup\.out|core(?:\.\d+)?|a\.out|vgcore\.\d+)$")).unwrap());
    let said = spoken_of.join("\n").to_lowercase();
    new.into_iter().filter(|n| R.is_match(n.trim_end_matches('/')) && !said.contains(&n.trim_end_matches('/').to_lowercase())).take(8).collect()
}

/// Of these new names in `dir`, the data a program written in this job made
/// when it was tried: named in what was written (`blocks`: its fenced blocks,
/// head first), never by a command, and not written itself. The order a web
/// shop was tested with would be the user's first one.
pub fn tried(dir: &Path, new: &[String], blocks: &[&str], spoken_of: &[&str]) -> Vec<String> {
    const DATA: [&str; 9] = ["db", "sqlite", "sqlite3", "json", "jsonl", "ndjson", "csv", "log", "txt"];
    const NOT: [&str; 14] = ["node_modules", "target", "dist", "build", "vendor", "venv", "__pycache__", "out", "bin", "obj", "coverage", "public", "static", "assets"];
    let is_file = |b: &&&str| ["write", "append", "edit", "patch"].contains(&b.split_whitespace().next().unwrap_or(""));
    let (files, runs): (Vec<&str>, Vec<&str>) = blocks.iter().partition(|b| is_file(b));
    let head = |b: &str| b.lines().next().unwrap_or("").to_string();
    let mut all = Vec::new();
    for n in new {
        let d = n.trim_end_matches('/');
        if n.ends_with('/') && !d.starts_with('.') && !NOT.contains(&d) {
            all.extend(std::fs::read_dir(dir.join(d)).into_iter().flatten().flatten().take(50).filter(|e| e.path().is_file())
                .map(|e| format!("{d}/{}", e.file_name().to_string_lossy())));
        } else if !n.ends_with('/') {
            all.push(n.clone());
        }
    }
    all.retain(|n| {
        let (p, name) = (Path::new(n), n.rsplit('/').next().unwrap_or(n));
        p.extension().is_some_and(|e| DATA.iter().any(|d| e.eq_ignore_ascii_case(d)))
            && dir.join(n).metadata().is_ok_and(|m| m.len() > 4)
            && files.iter().any(|b| b.contains(name)) && !files.iter().any(|b| head(b).contains(name))
            && !runs.iter().any(|b| b.contains(name)) && !spoken_of.iter().any(|t| t.contains(name))
    });
    all.truncate(6);
    all
}

/// What in `answer` nothing seen bears out, each as a line for the one who
/// wrote it. `dead`: which of these links lead nowhere (asked of the web).
pub fn doubts(answer: &str, seen: &Seen, dead: &dyn Fn(&[String]) -> Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    if seen.used_tools && says_nothing(answer, seen.ask) {
        out.push(format!("the user asked \"{}\", and this doesn't tell them. They see none of what you read or ran: say what it was (the cause, the place, the \
                          number, the name) and what you did about it, in a few plain sentences", chuck_core::evidence::clip(seen.ask.trim(), 200)));
    }
    if let Some((theirs, this)) = chuck_voice::tongue::another(seen.ask, answer) {
        out.push(format!("the user wrote to you in {theirs}, and this answer is in {this}: they may not read it. Say it in {theirs} (what you made for them stays as it is)"));
    }
    if !seen.tried.is_empty() {
        out.push(format!("trying out what you built made {} here, with what you entered in it: the user would start with your made-up data. Take that out (stop the program \
            first, if it keeps it in memory), or say in the answer that it is there and what for", seen.tried.join(", ")));
    }
    let blanks = blanks(answer, seen);
    if !blanks.is_empty() {
        out.push(format!("what you wrote has blanks that only the user can fill in, and the answer doesn't say so: {}. Fill in what can be found on this computer, and name the rest", blanks.join(", ")));
    }
    if !seen.left.is_empty() {
        out.push(format!("this wasn't in the user's folder before, and you don't mention it: {}. Remove what was only for you, or say what it is for", seen.left.join(", ")));
    }
    let strange: Vec<String> = links(answer).into_iter().filter(|l| !seen.text.contains(l.trim_end_matches('/'))).take(8).collect();
    if !strange.is_empty() {
        let gone = dead(&strange);
        if !gone.is_empty() {
            out.push(format!("these links lead nowhere (tried just now), and nothing you read had them: {}. Find the real ones, or leave them out",
                             gone.join(" , ")));
        }
    }
    if let Some(l) = weekdays(answer, seen.text) {
        out.push(l);
    }
    if !seen.used_tools {
        // (in answer to "what did you do?" the past is a fair subject)
        let supposed = |at: usize| answer[..at].trim_end().rsplit([' ', '\n']).next().is_some_and(|w| ["if", "when", "once", "after", "unless", "until",
            "whether", "before", "as"].contains(&w.to_lowercase().as_str()));
        if let Some(c) = CLAIM.captures_iter(answer).find(|c| !denied(&c[0]) && !supposed(c.get(0).unwrap().start()) && !seen.ask.to_lowercase().contains("did you")) {
            out.push(format!("you wrote \"I {}\", but nothing has run or been read in this job: do it now with the tools, or don't say it", c[1].trim()));
        }
        if seen.has_web && !seen.used_web {
            if let Some(s) = of_today(answer) {
                out.push(format!("\"{}\" is something that changes, and you said it from memory: ```search``` it, and name the source",
                                 chuck_core::evidence::clip(s.trim(), 140)));
            } else if changes(seen.ask) && !answer.trim_end().ends_with('?') {
                out.push("what is asked for changes from one month to the next, and you answered from memory: ```search``` it, open the best two or three \
                          pages, and answer from them, with their dates and links".into());
            }
        }
        return out;
    }
    if seen.answer && !seen.ask.to_lowercase().contains("did you") {
        // it looked, and changed nothing
        if let Some(c) = DEED.captures_iter(answer).find(|c| !denied(&c[0])) {
            out.push(format!("you wrote \"{}\", but nothing you ran in this job changed anything: do it now with the tools and look that it worked, or say what is so (if it was \
                              done earlier in the conversation, say that)", c[0].trim()));
        }
    }
    if seen.used_web && seen.answer {
        let words = answer.split_whitespace().count();
        if !seen.opened && words >= 40 {
            out.push("all you had is a list of search results (a title and a line of each): ```fetch``` the best two or three, and answer from what \
                      the pages say".into());
        }
        if words >= 25 && !answer.contains("http") {
            out.push("it names no source: give what you found its link, right where you say it".into());
        }
        let odd = unread_quotes(answer, &[seen.text, seen.own]);
        if !odd.is_empty() {
            out.push(format!("these words stand in quotation marks, and nothing you read has them: {}. Quote exactly, or say it in your own words",
                             odd.join(" , ")));
        }
        let days = unseen_days(answer, seen.text);
        if !days.is_empty() {
            out.push(format!("these dates are in nothing you read: {}. Look at the page again: when was it?", days.join(", ")));
        }
    }
    let mut named = HashSet::new();
    let versions: Vec<String> = VERSION.captures_iter(&CODE.replace_all(answer, " ")).map(|c| c[1].to_string())
        .filter(|v| !seen.text.contains(v.as_str()) && !seen.own.contains(v.as_str()) && !v.starts_with("127.") && !v.starts_with("0.0.0"))
        .filter(|v| named.insert(v.clone())).take(4).collect();
    if !versions.is_empty() {
        out.push(format!("you name {}, which nothing you ran or read says: look, or leave it out", versions.join(", ")));
    }
    if let Some(cmd) = seen.failed.filter(|_| !ADMITS.is_match(answer)) {
        out.push(format!("the last thing you ran to change something failed (`{}`), nothing has worked since, and the answer doesn't say so. Put it \
                          right, or tell the user what didn't work and why", chuck_core::evidence::clip(cmd, 120)));
    }
    let lost = missing_files(answer, seen);
    if !lost.is_empty() {
        out.push(format!("not on this computer, and not in anything you read: {}. Look for the real name, make it, or leave it out", lost.join(", ")));
    }
    let calls = unseen_phones(answer, &[seen.text, seen.own]);
    if !calls.is_empty() {
        out.push(format!("nothing you read has this phone number: {}. Look at the source again, or leave it out", calls.join(" , ")));
    }
    let sums = unseen_numbers(answer, &[seen.text, seen.own], seen.ask);
    if !sums.is_empty() {
        out.push(format!("these numbers are in nothing you ran or read: {}. If you worked them out in your head, compute them with a command; if you \
                          remember them, say so or look them up", sums.join(", ")));
    }
    out
}

/// Days of the week that don't fit their dates, as a line for the one who wrote
/// them. `known`: where it was read may have it so.
pub fn weekdays(text: &str, known: &str) -> Option<String> {
    let odd: Vec<String> = chuck_web::dates::wrong_weekdays(text, chuck_web::dates::today()).into_iter()
        .filter(|o| !o.split('"').nth(1).is_some_and(|q| known.contains(q))).collect();
    (!odd.is_empty()).then(|| format!("the day of the week and the date don't fit together: {}. Find out which of the two is meant; if whoever said it got it wrong, tell the user", odd.join("; ")))
}

/// Letters that got lost on the way (a service cut one in two, and `�` came of it), as a line for the one who wrote
/// them: they would stand in the file, unseen. What was damaged before isn't its doing.
pub fn damaged(before: Option<&str>, after: &str) -> Option<String> {
    let was: std::collections::HashSet<&str> = before.unwrap_or_default().lines().filter(|l| l.contains('\u{FFFD}')).collect();
    let bad: Vec<(usize, &str)> = after.lines().enumerate().filter(|(_, l)| l.contains('\u{FFFD}') && !was.contains(l)).collect();
    let shown: Vec<String> = bad.iter().take(5).map(|(i, l)| format!("{}: {}", i + 1, l.trim().chars().take(100).collect::<String>())).collect();
    (!bad.is_empty()).then(|| format!("{} of what you wrote arrived damaged, with \u{FFFD} where letters were. Put them right with `edit` (unless \u{FFFD} is meant):\n{}{}",
        if bad.len() == 1 { "a line".into() } else { format!("{} lines", bad.len()) }, shown.join("\n"), if bad.len() > 5 { "\n…" } else { "" }))
}

/// Do they only want to know something? (`why is it slow?`, `can you give me some ideas`: yes. `can you fix it?`, `why is it slow? make it fast`: no.)
pub fn only_asks(ask: &str) -> bool {
    static ASKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\W*(?:(?:so|and|ok|okay|hey|hi|well|but|also|chuck|bro|man|please|pls)\b[, ]*)*(?:(?:can|could|(?:would|will) you)|(?P<open>what|whats|why|how|who|whos|when (?:is|are|was|were|did|does|do|will|can)|where|which|is|are|does|did|was|were|has|have (?:you|i|we|they)|should|would|will|am|any|tell me|explain|do (?:you|i|we|they)|give me|show me))\b").expect("valid regex"));
    static WORK: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(r"(?i)\b(?:fix|make|build|create|install|uninstall|remove|delete|clean|set ?up|update|upgrade|change|write|add|move|rename|download|convert|sort|organi[sz]e|turn|open|play|start|stop|restart|connect|schedule|remind|send|draw",
        r"|translate|put|free up|speed|repair|copy|back ?up|restore|enable|disable|configure|get rid|kill|close|save|edit|replace|merge|run|do (?:it|that|this|all)|finish|continue|record|print|scan|push|commit|deploy|release|undo|polish|improve|rewrite|refactor|implement|generate|design|code)\b")).expect("valid regex"));
    let mut asked = false;
    for s in ask.split(['.', '?', '!', '\n', ';']).map(str::trim).filter(|s| s.split_whitespace().count() > 1) {
        match ASKED.captures(s) {
            Some(c) if c.name("open").is_some() => asked = true,
            Some(_) if !WORK.is_match(s) => asked = true,
            // (what is only told beside it: "I have an old laptop")
            None if !WORK.is_match(s) => {}
            _ => return false,
        }
    }
    asked
}

/// Does what is asked for change from one month to the next?
pub fn changes(ask: &str) -> bool {
    CHANGES.is_match(ask) && !MAKES.is_match(ask)
}

/// Words given as somebody's, that nobody was seen to say.
fn unread_quotes(answer: &str, seen: &[&str]) -> Vec<String> {
    let plain = |s: &str| s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>()
        .split_whitespace().collect::<Vec<_>>().join(" ");
    let text = CODE.replace_all(answer, " ");
    let quotes: Vec<String> = QUOTED.captures_iter(&text).filter_map(|c| c.get(1).or(c.get(2))).map(|m| m.as_str().trim().to_string())
        // (one in another alphabet, or with letters English hasn't, is likely a translation of what was said)
        .filter(|q| q.split_whitespace().count() >= 5 && q.chars().all(|c| !c.is_alphabetic() || c.is_ascii())).collect();
    if quotes.is_empty() {
        return Vec::new();
    }
    let read: String = seen.iter().map(|s| plain(s)).collect::<Vec<_>>().join(" ");
    quotes.into_iter().filter(|q| !q.split(['…']).flat_map(|p| p.split("...")).map(plain).filter(|p| p.split(' ').count() >= 3).all(|p| read.contains(&p)))
        .take(3).map(|q| format!("\"{}\"", chuck_core::evidence::clip(&q, 90))).collect()
}

/// Days the answer names that no page did (today's and yesterday's are its own to say).
fn unseen_days(answer: &str, text: &str) -> Vec<String> {
    let said = chuck_web::dates::all_in(&LINK.replace_all(&CODE.replace_all(answer, " "), " "));
    if said.is_empty() {
        return Vec::new();
    }
    let known: HashSet<(u32, u32)> = chuck_web::dates::all_in(text).into_iter().map(|(_, w)| (w.month, w.day)).collect();
    let today = chuck_web::dates::today();
    // ("3 days ago", "last Tuesday" on the page: the day was worked out)
    let relative = days_ago(text);
    let year = chuck_web::dates::day(today).year;
    let mut out: Vec<String> = said.into_iter().filter(|(_, w)| {
        let n = chuck_web::dates::When { year: if w.year == 0 { year } else { w.year }, ..*w }.day_number();
        !known.contains(&(w.month, w.day)) && !(-2..=1).contains(&(n - today)) && !relative.iter().any(|r| r.contains(&(today - n)))
    }).map(|(s, _)| s).collect();
    let mut once = HashSet::new();
    out.retain(|s| once.insert(s.clone()));
    out.truncate(4);
    out
}

/// The days a text means without naming them, counted back from today:
/// "3 weeks ago", "yesterday", "on Tuesday". (Where Chuck itself has put how
/// long ago a date is, the date stands beside it.)
fn days_ago(text: &str) -> Vec<std::ops::RangeInclusive<i64>> {
    static TOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4}-\d{2}-\d{2}(?: \d{2}:\d{2})?, (?:\d+ (?:day|month|year)s ago|yesterday|today)").unwrap());
    static AGO: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)\b(\d{1,3}|an?|one|two|three|four|five|six|seven|eight|nine|ten|a few|several)\+?[ \u{a0}]?(m|h|d|w|mo|min(?:ute)?s?|hours?|hrs?|days?|weeks?|months?)[ \u{a0}]ago\b").unwrap());
    static WEEKDAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:last|on|this) (?:mon|tues|wednes|thurs|fri|satur|sun)day\b").unwrap());
    let text = TOLD.replace_all(text, " ");
    let mut out: Vec<_> = AGO.captures_iter(&text).take(200).map(|c| {
        let n = match c[1].to_lowercase().as_str() {
            "a" | "an" | "one" => 1, "two" => 2, "three" => 3, "four" => 4, "five" => 5, "six" => 6, "seven" => 7, "eight" => 8, "nine" => 9, "ten" => 10,
            "a few" | "several" => 4,
            n => n.parse().unwrap_or(1),
        };
        match c[2].to_lowercase().as_str() {
            "mo" | "month" | "months" => (n * 30 - 16)..=(n * 31 + 16),
            w if w.starts_with('w') => (n * 7 - 4)..=(n * 7 + 7),
            d if d.starts_with('d') => (n - 1)..=(n + 1),
            _ => 0..=(n / 24 + 1),
        }
    }).collect();
    if text.contains("esterday") {
        out.push(0..=2);
    }
    if WEEKDAY.is_match(&text) {
        out.push(0..=8);
    }
    out
}

/// The links in a text, each once, without what only ends the sentence.
fn links(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    LINK.find_iter(&CODE.replace_all(text, " ")).map(|m| m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?', '_']).to_string())
        .filter(|l| {
            let host = l.split("://").nth(1).unwrap_or("").split(['/', ':', '?']).next().unwrap_or("").to_lowercase();
            // (a query can hold anything: it isn't sent off to see whether it answers)
            host.contains('.') && !l.contains(['{', '<', '$']) && l.len() < 200 && !l.contains('?')
                && !host.starts_with("127.") && !host.starts_with("192.168.") && !host.starts_with("10.")
                && !host.split('.').any(|p| p.starts_with("example") || p.starts_with("your"))
        })
        .filter(|l| seen.insert(l.clone())).collect()
}

/// A sentence that says how things are now, with a number in it.
fn of_today(answer: &str) -> Option<&str> {
    answer.split_inclusive(['\n', '!', '?']).flat_map(|p| p.split_inclusive(". "))
        .find(|s| NOWADAYS.is_match(s) && s.chars().any(|c| c.is_ascii_digit()) && !s.trim_start().starts_with(['`', '#', '$']))
}

/// Files the answer names as being there, that are not, and that nothing read ever named.
/// `[Your name]`, `[Datum]`: left for the user to fill in, in the documents of this job as they are now.
fn blanks(answer: &str, seen: &Seen) -> Vec<String> {
    static BLANK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([\p{Lu}][^\]\[\n(){}=;$]{2,45})\](?:[^(\[]|$)|\b(X{3,}|T\.?B\.?D\.?)\b|(Lorem ipsum)").unwrap());
    static TOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)fill|placeholder|bracket|blank|\[|ausfüll|eintrag|ergänz|platzhalter|klammer|lücke|ispun|popun|zagrad|rempli|crochet|rellen|corchete|compil|preench|invul").unwrap());
    let mut out: Vec<String> = Vec::new();
    let written = seen.own.lines().filter_map(|l| l.strip_prefix("write ")).map(|p| p.split(" like ").next().unwrap_or(p).split(" password:").next().unwrap_or(p).trim());
    let papers: HashSet<&str> = written.filter(|p| p.rsplit_once('.').is_some_and(|(_, e)| ["docx", "odt", "pdf", "txt", "eml", "pptx", "odp"].contains(&e.to_lowercase().as_str()))).collect();
    if papers.is_empty() || TOLD.is_match(answer) {
        return out;
    }
    for p in papers.into_iter().take(5) {
        let at = match p.strip_prefix("~/") {
            Some(rest) => std::env::var_os("HOME").map(|h| Path::new(&h).join(rest)),
            None => seen.places.iter().map(|d| d.join(p)).find(|p| there(p)),
        };
        let Some(at) = at.filter(|p| there(p)) else { continue };
        let text = chuck_office::say(&at).and_then(Result::ok).or_else(|| std::fs::read_to_string(&at).ok()).unwrap_or_default();
        for c in BLANK.captures_iter(&text) {
            let b = c.get(1).map(|m| format!("[{}]", m.as_str())).unwrap_or_else(|| c[0].trim().to_string());
            if !out.contains(&b) { out.push(b) }
        }
    }
    out.truncate(6);
    out
}

fn missing_files(answer: &str, seen: &Seen) -> Vec<String> {
    let text = CODE.replace_all(answer, " ");
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if GONE_BY_NAME.is_match(line) {
            continue; // about something that isn't there, or isn't yet
        }
        for m in TICKED.captures_iter(line) {
            let p = m[1].trim().trim_end_matches(['/', ':']);
            let whole = p.starts_with("~/") || p.starts_with('/') && p[1..].contains('/');
            let named = !p.starts_with('/') && p.rsplit_once('.').is_some_and(|(a, e)| !a.is_empty() && !a.ends_with('/') && (2..=5).contains(&e.len())
                && e.chars().all(|c| c.is_ascii_alphanumeric()) && !e.chars().all(|c| c.is_ascii_digit()) && KNOWN.contains(&e.to_lowercase().as_str()));
            if !(whole || named) || p.contains(['*', '<', '>', '$', '{', '|', ';', '=', '…', '"', '(']) || p.contains("://") || p.contains("...") || p.contains(" -") {
                continue;
            }
            let there = match p.strip_prefix("~/") {
                Some(rest) => std::env::var_os("HOME").is_some_and(|h| there(&Path::new(&h).join(rest))),
                None => seen.places.iter().any(|d| there(&d.join(p))),
            };
            let name = p.rsplit('/').next().unwrap_or(p);
            if !there && !seen.text.contains(name) && !out.contains(&p.to_string()) {
                out.push(p.to_string());
            }
        }
    }
    out.truncate(6);
    out
}

/// Endings of files people keep (a `v1.2.rs` in a sentence is as good as any; `e.g` is not).
const KNOWN: &[&str] = &["txt", "md", "pdf", "doc", "docx", "odt", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp", "png", "jpg", "jpeg", "svg", "gif",
    "webp", "html", "css", "js", "ts", "tsx", "jsx", "py", "rs", "go", "java", "rb", "php", "sh", "toml", "yaml", "yml", "json", "xml", "ini", "conf", "cfg",
    "log", "zip", "gz", "mp3", "mp4", "mkv", "wav", "db", "sql", "deb", "rpm", "iso"];

fn there(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// The digits of a text, those of one number next to each other however it's spaced.
fn run_together(seen: &[&str]) -> String {
    seen.iter().flat_map(|s| s.chars().chain(['\n'])).filter(|c| !matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '(' | ')' | '/' | '.' | '-' | '\u{2011}' | '\u{2013}')).collect()
}

/// Phone numbers nobody wrote (`+49 30 …` is the same as `030 …`).
fn unseen_phones(answer: &str, seen: &[&str]) -> Vec<String> {
    static PHONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\+\d|\b0\d|\(0?\d{2,5}\))[\d \u{a0}()/.\-\u{2011}\u{2013}]{5,20}\d\b").unwrap());
    static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{1,2}[./\- ]+\d{1,2}[./\- ]+\d{2,4}|^\d\d\.\d").unwrap());
    let bare = LINK.replace_all(&CODE.replace_all(answer, " "), " ").into_owned();
    let some: Vec<(&str, String)> = PHONE.find_iter(&bare).map(|m| m.as_str()).filter(|s| !DAY.is_match(s))
        .map(|s| (s, s.chars().filter(char::is_ascii_digit).collect::<String>())).filter(|(_, d)| (8..=15).contains(&d.len())).collect();
    if some.is_empty() {
        return Vec::new();
    }
    let known = run_together(seen);
    let mut out: Vec<String> = Vec::new();
    for (s, d) in some {
        if !known.contains(&d[d.len() - 7..]) && !out.iter().any(|o| o == s) { out.push(s.to_string()); }
    }
    out.truncate(4);
    out
}

/// "I've changed nothing", "I have deleted none of them": that says that nothing was done.
fn denied(claim: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\W*(?:Done[.!:]?\s+|Okay,?\s+)?(?:I|I['’]ve|I have)\s(?:\w+\s){1,3}?(?:nothing|none|neither|no|not|only looked)\b").unwrap());
    R.is_match(claim)
}

/// Can `v` be had in one step from two numbers that stand beside it, or from one of them and one they gave ("96.65 and 10 % more:
/// 106.315")? Then whoever reads it sees where it is from.
fn follows(v: f64, slack: f64, beside: &[f64], given: &[f64]) -> bool {
    let near = |x: f64| (x - v).abs() <= slack.max(v.abs() * 1e-9) * 1.0001;
    beside.iter().any(|a| beside.iter().chain(given).any(|b| near(a * b) || near(a + b) || near(a - b) || *b != 0.0 && near(a / b) || near(a * (1.0 + b / 100.0)) || near(a * (1.0 - b / 100.0)) || near(a * b / 100.0)))
}

/// Numbers worth a check (three digits that mean something, or more) that
/// are in nothing it saw, as they are or in other units.
fn unseen_numbers(answer: &str, seen: &[&str], ask: &str) -> Vec<String> {
    let bare = CODE.replace_all(answer, " ");
    let bare = LINK.replace_all(&bare, " ");
    let bare = TICKED.replace_all(&bare, " ");
    let wanted: Vec<(String, f64, usize, f64)> = numbers(&bare).into_iter().filter(|(_, v, sig, _)| *sig >= 3 && !(1900.0..2101.0).contains(v)).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let known: Vec<f64> = seen.iter().flat_map(|s| every_number(s)).filter(|v| *v > 0.0).collect();
    let mut out: Vec<String> = Vec::new();
    let digits = std::cell::LazyCell::new(|| run_together(seen));
    for (said, v, _, place) in wanted {
        // (0151, 04109, 49 151: a code, or how one begins, is no amount)
        if said.starts_with('0') && !said.contains(['.', ',']) && digits.contains(said.trim_start_matches('0')) || said.contains(' ') && digits.contains(&said.replace(' ', "")) {
            continue;
        }
        // as exact as it was written: 12.3 stands for 12.2 to 12.4 (rounded, or cut off)
        let slack = if place < 1.0 { place } else { place * 0.5 };
        let near = |k: f64, u: f64| (k / u - v).abs() <= (if u == 1.0 || slack > 0.0 { slack } else { 1.0 }) * 1.0001;
        let units = [1.0, 1e3, 1e6, 1e9, 1024.0, 1048576.0, 1073741824.0, 1e-3, 1.0 / 1024.0, 100.0, 0.01, 60.0, 3600.0];
        if !known.iter().any(|k| units.iter().any(|u| near(*k, *u))) && !out.contains(&said) {
            // (worked out before the reader's eyes: what it comes from stands in the same line, and was seen)
            let given: Vec<f64> = every_number(ask).into_iter().filter(|x| *x > 0.0).collect();
            // ("106.315" is a hundred and six and a bit as well as a hundred thousand)
            let both = |l: &str| -> Vec<f64> { let mut v = every_number(l); v.extend(NUMBER.find_iter(l).filter_map(|m| m.as_str().replace(',', ".").parse::<f64>().ok())); v };
            let shown = [Some(v), said.replace(',', ".").parse::<f64>().ok()].into_iter().flatten().any(|v| bare.lines().filter(|l| l.contains(&said)).any(|l| {
                let slack = if v == 0.0 { 0.0 } else { slack.min(v.abs() * 0.01) };
                let mut beside: Vec<f64> = both(l).into_iter().filter(|x| known.iter().any(|k| (k - x).abs() < 1e-9)).collect();
                for x in both(l) {
                    if (x - v).abs() > 1e-9 && follows(x, 1e-9, &beside, &given) { beside.push(x) }
                }
                let round = beside.iter().any(|x| (x - v).abs() <= slack * 1.0001);
                round || follows(v, slack, &beside, &given)
            }));
            if !shown { out.push(said) }
        }
    }
    out.truncate(6);
    out
}

/// Every number something read has, whatever stands before it (`"price":2.5`,
/// `v4.16`), and each of several with only a comma between (a line of a table).
fn every_number(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    for m in NUMBER.find_iter(text) {
        let s = m.as_str();
        out.extend(value(&s.split(['\u{a0}', '\u{202f}', ' ', '\'', '’']).collect::<String>()));
        for sep in [',', ' '] {
            if s.contains(sep) {
                out.extend(s.split(sep).filter_map(value));
            }
        }
    }
    out
}

/// The numbers in a text: as written, their value, how many digits of it
/// mean something, and what the last of those stands for (12.3: a tenth).
fn numbers(text: &str) -> Vec<(String, f64, usize, f64)> {
    let b = text.as_bytes();
    NUMBER.find_iter(text).filter_map(|m| {
        // part of a name, a version, a date or a time
        let before = m.start().checked_sub(1).map(|i| b[i] as char);
        if before == Some('+') && m.len() > 8 {
            return None; // (a phone number)
        }
        let after = b.get(m.end()).map(|c| *c as char);
        if before.is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | '/' | ':' | '#' | '-' | '.'))
            || after.is_some_and(|c| matches!(c, '_' | '/' | ':' | '-'))
        {
            return None;
        }
        // a list of numbers with spaces between is several of them
        let s = m.as_str();
        let parts: Vec<&str> = s.split(['\u{a0}', '\u{202f}', ' ', '\'', '’']).collect();
        let joined = if parts.len() > 1 && parts[1..].iter().all(|p| p.split([',', '.']).next().is_some_and(|w| w.len() == 3)) && parts[0].len() <= 3 {
            parts.concat()
        } else if parts.len() > 1 { return None } else { s.to_string() };
        let v = value(&joined)?;
        let digits: String = joined.chars().filter(char::is_ascii_digit).collect();
        let digits = digits.trim_start_matches('0');
        if v.fract() != 0.0 {
            let after = joined.rsplit(['.', ',']).next().map_or(0, str::len);
            return Some((s.to_string(), v, digits.len(), 10f64.powi(-(after as i32))));
        }
        let round = digits.len() - digits.trim_end_matches('0').len();
        Some((s.to_string(), v, digits.len() - round, if round == 0 { 0.0 } else { 10f64.powi(round as i32) }))
    }).collect()
}

/// `1,234.5`, `1.234,5`, `48213`: whichever way its thousands are written.
fn value(s: &str) -> Option<f64> {
    let (dots, commas) = (s.matches('.').count(), s.matches(',').count());
    let grouped = |sep: char| s.split(sep).skip(1).all(|g| g.split(['.', ',']).next().is_some_and(|w| w.len() == 3));
    let plain = match (dots, commas) {
        (0, 0) => s.to_string(),
        (1, 0) if s.starts_with("0.") || !grouped('.') => s.to_string(),
        (0, 1) if !grouped(',') => s.replace(',', "."),
        (_, 0) if grouped('.') => s.replace('.', ""),
        (0, _) if grouped(',') => s.replace(',', ""),
        (1, _) if s.rfind('.') > s.rfind(',') => s.replace(',', ""),
        (_, 1) if s.rfind(',') > s.rfind('.') => s.replace('.', "").replace(',', "."),
        _ => return None, // 1.2.3: a version, an address
    };
    plain.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen<'a>(text: &'a str, used: bool) -> Seen<'a> {
        Seen { text, own: "", used_tools: used, used_web: false, opened: false, answer: true, has_web: true, failed: None, ask: "do it", places: vec![std::env::temp_dir()], left: Vec::new(), tried: Vec::new() }
    }

    /// What is worked out in front of the reader needs no source, and "nothing" isn't a deed. (Both cost a round each time.)
    #[test]
    fn an_example_that_shows_its_sum_is_no_doubt() {
        let s = "prices: 56.42 96.65 40.00";
        let ask = "raise all prices by 10 %";
        assert_eq!(unseen_numbers("All are 10 % higher (56.42 becomes 62.06, and the exact half 96.65 → 106.315 → 106.32).", &[s], ask), Vec::<String>::new());
        assert_eq!(unseen_numbers("All are higher (56.42 becomes 65.06).", &[s], ask), ["65.06"], "a sum that is wrong is still caught");
        assert_eq!(unseen_numbers("The total is 412.50.", &[s], ask), ["412.50"]);
        let none = |_: &[String]| vec![];
        let looked = Seen { answer: true, ..seen("why does it fail?", true) };
        for fine in ["It isn't repaired: the fault is in prod/. I've changed nothing.", "I have deleted none of them, as you said. The cause is the date.", "I've not changed anything in it. The cause is the date."] {
            assert!(!doubts(fine, &looked, &none).iter().any(|d| d.contains("changed anything")), "{fine}: {:?}", doubts(fine, &looked, &none));
        }
        assert!(doubts("I've changed the date in it, and it works.", &looked, &none).iter().any(|d| d.contains("changed anything")));
    }

    #[test]
    fn a_question_is_told_from_work() {
        for q in ["so can you give me some easy ways to earn money that you can do for me while im at work?", "why is my wifi so slow", "What's in this folder?", "how do I make money with this?", "I have an old laptop. Which Linux fits it?",
                  "is the disk full?", "can you see why it gets hot?", "tell me what this project does", "which of these is better and why", "would it run on my old laptop?", "when does the shop close?", "have you seen this error before?"] {
            assert!(only_asks(q), "{q}");
        }
        for w in ["can you fix my wifi?", "why is it slow? make it fast", "make me a tetris", "could you please install gimp", "clean up my downloads", "the sound is gone", "Can you see why and fix it", "tidy this", "what is wrong here. Fix it.", "would you clean this up?", "have a look and fix it", "when you're done, restart it", "will you please update everything?", "", "hello"] {
            assert!(!only_asks(w), "{w}");
        }
    }

    #[test]
    fn found_it_and_fixed_it_tells_nobody_why() {
        let ask = "my program crashes. find out why and fix it properly";
        for empty in ["Found it and fixed it.", "Done! The problem was found and fixed, all tests pass now.", "Fixed the issue. Everything works as expected."] {
            assert!(says_nothing(empty, ask), "{empty}");
            assert!(!says_nothing(empty, "fix my program"), "{empty}");
        }
        for said in ["The list was changed while it was being gone through.", "On 14 July.", "`purge` erased while iterating.", "Because the disk was full.", "Yes, it is.", "Es lag am Speicher: die Liste wurde beim Durchgehen verändert."] {
            assert!(!says_nothing(said, ask), "{said}");
        }
    }

    #[test]
    fn data_from_trying_it_out_is_named() {
        let d = std::env::temp_dir().join(format!("chuck-tried-{}", std::process::id()));
        std::fs::create_dir_all(d.join("data")).unwrap();
        std::fs::create_dir_all(d.join("node_modules")).unwrap();
        for (f, t) in [("orders.json", "[{\"name\": \"Ana\"}]"), ("empty.json", "[]"), ("products.json", "[1, 2, 3]"), ("package-lock.json", "{\"a\": 1}"), ("got.csv", "a,b\n1,2\n"),
            ("data/shop.db", "SQLite format 3"), ("node_modules/x.json", "{\"a\": 1}")] {
            std::fs::write(d.join(f), t).unwrap();
        }
        let new: Vec<String> = ["orders.json", "empty.json", "products.json", "package-lock.json", "got.csv", "data/", "node_modules/"].iter().map(|s| s.to_string()).collect();
        let blocks = ["write products.json\n[1, 2, 3]", "write server.js\nopen('orders.json'); open('empty.json'); open('products.json'); db('data/shop.db'); x = 'got.csv'", "bash\nnpm install; curl -o got.csv x"];
        assert_eq!(tried(&d, &new, &blocks, &["done"]), ["orders.json", "data/shop.db"]);
        assert_eq!(tried(&d, &new, &blocks, &["your orders are in orders.json"]), ["data/shop.db"]);
        assert!(tried(&d, &new, &["bash\npython3 make.py"], &[]).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_was_made_on_the_way_is_named() {
        let new = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(on_the_way(new(&["build-asan/", "src/", "debug.py", "report.pdf", "test_best.cpp", "out.txt", "notes.txt.bak", "build/", "check_links.py", "Old recipes.docx", "try.sh"]), &["the ask", "I left out.txt for you"]),
                   ["build-asan/", "debug.py", "notes.txt.bak", "check_links.py", "try.sh"]);
    }

    #[test]
    fn a_day_nobody_wrote_is_caught_whatever_chuck_says_of_the_others() {
        let today = chuck_web::dates::today();
        let (on, wrong) = (chuck_web::dates::day(today - 6), chuck_web::dates::day(today - 4));
        let page = format!("1. Out now ({})\nposted 3 weeks ago", on.told(today));
        let day = |w: &chuck_web::dates::When| format!("It came out on {:04}-{:02}-{:02}.", w.year, w.month, w.day);
        assert_eq!(unseen_days(&day(&on), &page), Vec::<String>::new());
        assert_eq!(unseen_days(&day(&wrong), &page).len(), 1);
        assert_eq!(unseen_days(&day(&chuck_web::dates::day(today - 20)), &page), Vec::<String>::new(), "worked out from \"3 weeks ago\"");
        assert_eq!(unseen_days(&day(&wrong), &format!("{page}\nupdated 4 days ago")), Vec::<String>::new());
    }

    #[test]
    fn an_answer_from_nothing_is_caught() {
        let none = |_: &[String]| Vec::new();
        let d = doubts("Done! I've created `notes.txt` in your Documents.", &seen("make me a notes file", false), &none);
        assert!(d.len() == 1 && d[0].contains("created"), "{d:?}");
        let d = doubts("The latest stable version of Blender is 4.2.", &seen("which blender?", false), &none);
        assert!(d.len() == 1 && d[0].contains("search"), "{d:?}");
        // what anyone knows, and what it can do, is an answer
        for fine in ["A mutex lets one thread in at a time.", "Water boils at 100 °C at sea level.", "I can do that: which folder?",
                     "I would have checked the log first.", "If I created a file, you'd see it."] {
            assert!(doubts(fine, &seen("?", false), &none).is_empty(), "{fine}: {:?}", doubts(fine, &seen("?", false), &none));
        }
        let mut asked = seen("", false);
        asked.ask = "what did you do yesterday?";
        assert!(doubts("I fixed the printer.", &asked, &none).is_empty());
    }

    #[test]
    fn what_changes_is_not_answered_from_memory() {
        let none = |_: &[String]| Vec::new();
        for ask in ["whats the news today", "how much does a PS5 cost", "who won the election in Croatia", "what's the latest Debian", "weather in Split tomorrow", "is Python 3.8 still supported?",
                    "what is the price of gold", "when does GTA 6 come out"] {
            let mut s = seen("", false);
            s.ask = ask;
            let d = doubts("It is about what you'd expect.", &s, &none);
            assert!(d.len() == 1 && d[0].contains("search"), "{ask}: {d:?}");
        }
        for ask in ["how do I write a news article", "write a weather app", "how are you today?", "what is a mutex", "explain exchange rates", "thanks, that's great news to me"] {
            let mut s = seen("", false);
            s.ask = ask;
            let d = doubts("Here is how.", &s, &none);
            assert!(d.is_empty(), "{ask}: {d:?}");
        }
    }

    #[test]
    fn a_researched_answer_is_held_against_its_pages() {
        let none = |_: &[String]| Vec::new();
        let page = "PAGE https://news.org/a — Vote (written 2026-03-04, 9 months ago)\nThe minister said: “We will not raise the tax this year, whatever happens.” Version 4.18.21 is out.";
        let web = |answer: &str, opened: bool| {
            let mut s = seen(page, true);
            (s.used_web, s.opened) = (true, opened);
            doubts(answer, &s, &none)
        };
        let good = "The minister won't raise the tax: “We will not raise the tax this year, whatever happens” (4 March 2026, [News](https://news.org/a)).";
        assert!(web(good, true).is_empty(), "{:?}", web(good, true));
        let d = web("The minister said “We will never ever raise this tax again” on 9 March 2026 ([News](https://news.org/a)), and 4.19.2 is out.", true);
        assert_eq!(d.len(), 3, "{d:?}");
        assert!(d[0].contains("never ever") && d[1].contains("9 March 2026") && d[2].contains("4.19.2"), "{d:?}");
        let long = "word ".repeat(60);
        let d = web(&long, false);
        assert!(d.len() == 2 && d[0].contains("```fetch```") && d[1].contains("no source"), "{d:?}");
        // work that is done isn't an answer
        let mut s = seen(page, true);
        (s.used_web, s.answer) = (true, false);
        assert!(doubts(&long, &s, &none).is_empty());
    }

    #[test]
    fn done_after_a_failure_is_not_done() {
        let none = |_: &[String]| Vec::new();
        let mut s = seen("exit 1", true);
        s.failed = Some("sudo apt install gimp");
        assert!(doubts("Done.", &s, &none)[0].contains("apt install gimp"));
        assert!(doubts("GIMP couldn't be installed: there is no network.", &s, &none).is_empty());
    }

    #[test]
    fn links_nobody_saw_are_tried() {
        let dead = |l: &[String]| l.iter().filter(|u| u.contains("nowhere")).cloned().collect::<Vec<_>>();
        let s = seen("see https://docs.rs/ureq/latest", true);
        let d = doubts("Read https://docs.rs/ureq/latest and [this](https://nowhere.dev/page).", &s, &dead);
        assert!(d.len() == 1 && d[0].contains("https://nowhere.dev/page") && !d[0].contains("docs.rs"), "{d:?}");
        assert!(links("http://localhost:8000/x http://192.168.1.4/a https://example.com/a https://your-site.dev `https://ok.dev/a`.") == ["https://ok.dev/a"]);
        assert!(links("```\nhttps://in.code/x\n```").is_empty());
    }

    #[test]
    fn a_file_that_is_not_there_is_named() {
        let f = std::env::temp_dir().join(format!("facts-{}.txt", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let s = seen("ls: budget.xlsx old.log", true);
        let say = format!("I saved it as `{name}` and `{}`, next to `budget.xlsx`; the summary is in `report-final.pdf`.\nI removed `old.csv`.\nRun `ls -la /tmp/x`.", f.display());
        let lost = missing_files(&say, &s);
        assert_eq!(lost, ["report-final.pdf"]);
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn a_number_from_nowhere_is_named_and_a_rounded_one_is_not() {
        let s = "North 41250\nSouth 32,877\ntotal used: 13194139533 bytes\nratio 0.4371, 1,204 lines in 2026-03-04";
        for fine in ["North made 41,250 €.", "That is 12.3 GB.", "13.2 GB used", "43.7 % of it", "1204 lines, since 2024", "about 33 thousand", "41 250 and 32.877", "version 4.18.21", "13194 MB"] {
            assert!(unseen_numbers(fine, &[s], "").is_empty(), "{fine}: {:?}", unseen_numbers(fine, &[s], ""));
        }
        assert_eq!(unseen_numbers("Together 74,127 €, up 18.4 %.", &[s], ""), ["74,127", "18.4"]);
        // codes are no amounts
        let s = "Paul,Maier,0151 2345111\nAnna;0049-30-5550142\n04109 Leipzig, Tel. (0341) 99 88 776\n+49 151 9999003";
        for fine in ["\"0151…\" and \"+49 151…\" are the same", "04109 Leipzig", "call +49 30 5550142 or 030/5550142", "0151-2345111", "+49 (0) 341 9988776", "from 01.02.2026 to 03.04.2026", "on 05/06/2026 at 08:00"] {
            assert!(unseen_numbers(fine, &[s], "").is_empty() && unseen_phones(fine, &[s]).is_empty(), "{fine}: {:?} {:?}", unseen_numbers(fine, &[s], ""), unseen_phones(fine, &[s]));
        }
        assert_eq!(unseen_numbers("+74,127 € and +1234 lines", &[s], ""), ["74,127", "1234"]);
        assert_eq!(unseen_phones("Tel. 030 5550199, +49 341 9988777, (0341) 99 88 776", &[s]), ["030 5550199", "+49 341 9988777"]);
        assert!(unseen_numbers("`74127` in the file", &[s], "").is_empty(), "what is quoted is its own");
        // what a web service answers has no space before a number, and a table only a comma
        let s = "{\"price\":2.5,\"total\":48213,\"id\":\"a-7731\"}\nBread,1249,387,12.95\nv4.165";
        assert_eq!(unseen_numbers("3 at 2.50 make 48,213 €; 1249 sold, 387 left, 12.95 each, number 7731, 4.165; 555 more", &[s], ""), ["555"]);
    }

    #[test]
    fn blanks_and_another_language_are_said() {
        let d = std::env::temp_dir().join(format!("chuck-blanks-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        chuck_office::write(&d.join("Brief.docx"), "[Dein Name]\n[PLZ und Ort]\n\nseit Montag ist die Heizung kaputt [siehe](https://a.b). [x] TBD\n").unwrap();
        let seen = |ask| Seen { text: "", own: "write Brief.docx\n[Dein Name]", used_tools: true, used_web: false, opened: false, answer: false, has_web: true, failed: None, ask, places: vec![d.clone()], left: Vec::new(), tried: Vec::new() };
        let ask = "write a letter to my landlord, the heating is broken and he doesnt answer. im in germany";
        let got = doubts("Der Brief ist fertig. Schick ihn am besten mit der Post, damit du auch zeigen kannst, dass er da ist.", &seen(ask), &|_| Vec::new());
        assert!(got.iter().any(|g| g.contains("in English") && g.contains("is in German")) && got.iter().any(|g| g.contains(": [Dein Name], [PLZ und Ort], TBD.")), "{got:?}");
        assert!(doubts("The letter is ready: fill in your name and address at the top, then send it by registered post.", &seen(ask), &|_| Vec::new()).is_empty());
        std::fs::remove_dir_all(d).ok();
    }
}
