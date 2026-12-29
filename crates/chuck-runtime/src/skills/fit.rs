//! Which skill an ask is about, found out by code: no round trip for it, and
//! it isn't left to the model to think of looking.
//!
//! A skill says in `metadata.when` what it listens for, separated by commas:
//!   `no sound`                      these words, in this order (endings and
//!                                   small words between them don't count)
//!   `sound/speakers + @broken`      one of the first and one of the second,
//!                                   near each other, whichever comes first
//! `@broken` and the like are the lists of words below; a part may have both
//! (`printer + @broken/blank pages`). `=deleted` is that very word: not "delete".

use super::{Skill, From};
use regex::Regex;
use std::sync::LazyLock;

/// Words that say the same in every ask.
const SETS: &[(&str, &str)] = &[
    ("broken", "doesnt/didnt/wont/cant/cannot/dont work/not/isnt/arent/stopped/stops/broken/broke/gone/dead/error/problem/issue/trouble/wrong/fix/repair/missing/lost/\
        weird/strange/crash/fail/keeps/nothing/never/no longer/anymore/suddenly/disappear/stuck/hang/freeze/froze/bad/disconnect/drops/black/slow/unusable/only"),
    ("make", "make/create/write/build/design/draw/generate/need/want/give me/prepare/develop/program/set up/help me with/put together/come up with/draft/compose"),
    ("check", "check/review/audit/look over/go over/look at/look through/inspect/analyse/analyze/any good/find mistakes/go through/examine/verify/watch out/tell me"),
    ("get", "get/install/set up/setup/use/want/need/add/run/find/configure/connect/try/enable"),
    ("better", "improve/better/nicer/optimize/optimise/fix/speed up/faster/rework/polish/refine/tune/clean up"),
    ("big", "too big/huge/big/large/smaller/shrink/reduce/bloated"),
    ("pc", "computer/pc/laptop/notebook/machine/system/desktop/thinkpad/macbook"),
    ("month", "january/february/march/april/may/june/july/august/september/october/november/december/summer/autumn/winter/spring/next month/next week/next year/this year/weekend"),
];
/// Small words that may stand between two that belong together.
const SMALL: &[&str] = &["a", "an", "the", "my", "your", "our", "his", "her", "their", "its", "this", "that", "these", "those", "some", "any", "all", "really", "just", "so", "very", "too", "own", "new", "old", "of",
    "whole", "complete", "short", "little", "small", "nice", "good", "please", "me", "us", "for"];
/// How far apart the words of one rule may stand.
const NEAR: usize = 14;
/// What a word that says it all by itself (`kubernetes`, `npm audit`) counts more than two that meet.
const ALONE: usize = 6;
/// What must be behind a second skill.
const SECOND: usize = 14;
/// … and so much for one to be put before the agent without its asking.
const PLAIN: usize = 8;

/// A word without its endings: "printing", "prints", "printed" -> "print".
pub(super) fn stem(w: &str) -> String {
    let mut s = w.to_string();
    if w.is_ascii() && w.len() > 3 {
        for (end, least) in [("ing", 6), ("ed", 5), ("s", 4)] {
            if w.len() >= least && w.ends_with(end) && !["ss", "us", "is", "eed"].iter().any(|x| w.ends_with(x)) {
                s.truncate(w.len() - end.len());
                break;
            }
        }
        if s.len() > 3 && s.ends_with('e') {
            s.pop();
        }
        if s.len() > 3 && s.ends_with('y') {
            s.pop();
            s.push('i');
        }
        let b = s.as_bytes();
        // (stopped -> stopp -> stop, but not "call", "less")
        if b.len() > 3 && b.len() < w.len() && b[b.len() - 1] == b[b.len() - 2] && !b"lsz".contains(&b[b.len() - 1]) {
            s.pop();
        }
    }
    s
}

/// A word as it was said, and as it is compared.
struct Word {
    said: String,
    stem: String,
}

/// The words of a text: "My Wi-Fi won’t …" -> [my, wifi, wont].
fn words(t: &str) -> Vec<Word> {
    let t = t.to_lowercase().replace(['’', '\'', '`'], "").replace("c++", " cpp ").replace("c#", " csharp ").replace(".net ", " dotnet ").replace("wi-fi", "wifi").replace("e-mail", "email")
        .replace("web site", "website").replace('%', " percent ").replace("web page", "webpage").replace("web shop", "webshop");
    // ("2gb" is two words)
    let mut apart = String::with_capacity(t.len() + 8);
    let mut last = ' ';
    for c in t.chars() {
        if last.is_ascii_digit() && matches!(c, 'g' | 'm' | 't' | 'k') {
            apart.push(' ');
        }
        apart.push(c);
        last = c;
    }
    apart.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| Word { said: w.into(), stem: stem(w) }).collect()
}

/// The words of a rule: their stems, or `=` and the very word.
fn meant(t: &str) -> Vec<String> {
    let exact = t.starts_with('=');
    words(t).into_iter().map(|w| if exact { format!("={}", w.said) } else { w.stem }).collect()
}

/// What only is called so isn't what it is about: the group "garden", rename "kitchen" to "bath", a button `Print`. (An error in
/// quotes says very well what it is about: that has no such word before it.)
fn unnamed(t: &str) -> String {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\b(groups?|projects?|files?|folders?|server|names?d?|called|label|buttons?|columns?|fields?|tables?|branch|users?|lists?|categor(?:y|ies)|tags?|words?|setting|key|section|copy|commit|rename|move|note|to)(:?\s+)(?:"[^"\n]{1,40}"|“[^”\n]{1,40}”|`[^`\n]{1,40}`)"#).expect("valid regex"));
    R.replace_all(t, "$1$2").into_owned()
}

/// Work on a file with data or a program in it, or a page that lies open. How plants are watered or prices are made has no
/// place there, whatever words stand in it.
fn at_work_on(ask: &str) -> bool {
    static FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[\s(`'\x22])[\w./*-]*[\w*]\.(?:json|csv|tsv|py|db|sqlite|ini|toml|sh|js|ts|yaml|yml|log|sql|dat|env|rs|go|c|h|cfg|conf)\b|`[^`\n]+\s[^`\n]+`|https?://").expect("valid regex"));
    // (what is to be written, designed or thought up anew is about its subject, wherever it is to go)
    static ANEW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:design|draft|advice|advise|help me|ideas?|tips|how (?:do|can|should|much should)|plan (?:a|my|our)|should i|worth|what (?:should|would))\b").expect("valid regex"));
    FILE.is_match(ask) && !ANEW.is_match(ask)
}

/// Is it about how a page is made or why it doesn't work, and not about using it?
fn of_its_making(ask: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:slow\w*|broken|fast\w*|why|fix|repair|debug|error|crash\w*|audit|review|seo|rank\w*|test|accessib\w*|design|redesign|improve|scrap\w*|crawl|build|rebuild|copy of|clone|down|doesn['’]?t (?:work|load|open)|won['’]?t|can['’]?t|video|subtitles?|podcast|scam|fake|legit|real|safe|trust|summar\w*|translate|download|recipe|compare)\b").expect("valid regex"));
    R.is_match(ask)
}

/// Names of files say what kind they are, not what is wanted: "notes.txt" -> "txt".
fn no_names(t: &str) -> String {
    // (a program that is called like a file)
    let t = unnamed(t).to_lowercase().replace("llama.cpp", "llamacpp").replace("whisper.cpp", "whispercpp").replace("discord.py", "discordpy").replace("a/b test", "ab test");
    t.split_inclusive(char::is_whitespace).map(|w| {
        let bare = w.trim().trim_matches(|c: char| !c.is_alphanumeric());
        match bare.rsplit_once('.') {
            Some((n, end)) if !n.is_empty() && !w.contains("://") && (1..=5).contains(&end.len()) && end.chars().all(|c| c.is_ascii_alphanumeric()) && end.contains(|c: char| c.is_ascii_alphabetic())
                && !matches!(end, "js" | "net" | "io") => format!("{end} "),
            _ => w.to_string(),
        }
    }).collect()
}

/// One rule: every part must be there, by one of its ways of saying it.
#[derive(Debug)]
pub struct Rule(Vec<Part>);
#[derive(Debug)]
struct Part {
    /// (the words, are they out of a common list: those say little about which skill it is)
    ways: Vec<(Vec<String>, bool)>,
}

fn set(name: &str) -> Option<&'static str> {
    SETS.iter().find(|s| s.0 == name).map(|s| s.1)
}

pub(super) fn rule(t: &str) -> Rule {
    Rule(t.split(" + ").map(|p| {
        let ways = p.split('/').map(str::trim).flat_map(|w| match w.strip_prefix('@') {
            Some(n) => set(n).unwrap_or("").split('/').map(|w| (meant(w), true)).collect(),
            None => vec![(meant(w), false)],
        });
        Part { ways: ways.filter(|w| !w.0.is_empty()).collect() }
    }).collect())
}

/// Is every rule in it one that can be met? (what is wrong with it)
pub(super) fn wrong(when: &str) -> Option<String> {
    if let Some(w) = when.split(" + ").flat_map(|p| p.split('/')).map(str::trim).find(|w| w.is_empty() || w.strip_prefix('@').map_or(w.contains(['@', '+']), |n| set(n).is_none())) {
        return Some(format!("`{when}`: there is no `{w}`"));
    }
    let r = rule(when);
    (r.0.iter().any(|p| p.ways.is_empty()) || r.0.iter().all(|p| p.ways.iter().all(|w| w.1))).then(|| format!("`{when}` says nothing"))
}

/// Do these words stand here? -> where they end
fn stands(said: &[Word], at: usize, way: &[String]) -> Option<usize> {
    let (mut i, mut n) = (at, 0);
    while n < way.len() {
        let w = said.get(i)?;
        if way[n].strip_prefix('=').map_or(w.stem == way[n], |x| w.said == x) {
            n += 1;
        } else if n == 0 || !SMALL.contains(&w.stem.as_str()) {
            return None;
        }
        i += 1;
    }
    Some(i)
}

/// Where a rule is met, and how much that says. -> (weight, the words it stands on)
fn met(said: &[Word], r: &Rule) -> Option<(usize, Vec<usize>)> {
    let found: Vec<Vec<(usize, usize, usize)>> = r.0.iter().map(|p| {
        let mut v = vec![];
        for (w, common) in &p.ways {
            let worth = if *common { 2 } else { w.iter().map(|x| if SMALL.contains(&x.as_str()) { 1 } else { x.chars().count().clamp(2, 8) }).sum() };
            v.extend((0..said.len()).filter_map(|i| stands(said, i, w).map(|e| (i, e, worth))));
        }
        v.sort_by_key(|x| std::cmp::Reverse(x.2));
        v.truncate(12);
        v
    }).collect();
    if found.iter().any(Vec::is_empty) {
        return None;
    }
    fn go(found: &[Vec<(usize, usize, usize)>], had: &mut Vec<(usize, usize, usize)>, best: &mut Option<(usize, Vec<usize>)>) {
        let Some(part) = found.get(had.len()) else {
            let (from, to) = (had.iter().map(|x| x.0).min().unwrap_or(0), had.iter().map(|x| x.1).max().unwrap_or(0));
            let between = to - from - had.iter().map(|x| x.1 - x.0).sum::<usize>();
            let worth = (had.iter().map(|x| x.2).sum::<usize>() + if had.len() == 1 { ALONE } else { 3 * (had.len() - 1) }).saturating_sub(between).max(1);
            if to - from <= NEAR && best.as_ref().is_none_or(|b| worth > b.0) {
                *best = Some((worth, had.iter().flat_map(|x| x.0..x.1).collect()));
            }
            return;
        };
        for x in part {
            if had.iter().all(|h| x.1 <= h.0 || h.1 <= x.0) {
                had.push(*x);
                go(found, had, best);
                had.pop();
            }
        }
    }
    let mut best = None;
    go(&found, &mut vec![], &mut best);
    best
}

/// The words of the user in what a job was given: no code, no pasted log, no notes by Chuck.
fn own_words(ask: &str) -> String {
    let mut o = String::new();
    for (i, part) in ask.split("```").enumerate() {
        if i % 2 == 0 {
            o.extend(part.lines().take_while(|l| !l.starts_with('[')).flat_map(|l| [l, "\n"]));
        }
    }
    let n = o.chars().count();
    if n <= 700 {
        return o;
    }
    format!("{}\n{}", o.chars().take(450).collect::<String>(), o.chars().skip(n - 250).collect::<String>())
}

/// "what is a printer", "what does CV mean", "is the printer on", "open the presentation from yesterday":
/// a word is asked about, or a thing is looked for. No how-to is needed for that.
fn a_small_thing(ask: &str) -> bool {
    let low = ask.to_lowercase().replace(['’', '\''], "");
    let s: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let n = s.len();
    let has = |v: &[&str]| s.iter().any(|w| v.contains(w));
    let mine = has(&["my", "our", "wrong", "best", "i", "we", "should", "these", "this"]);
    let last = |v: &[&str]| s.last().is_some_and(|w| v.contains(w));
    match s.as_slice() {
        ["what" | "who", "is" | "are" | "was" | "were", rest @ ..] | ["whats" | "whos", rest @ ..] if !mine => match rest {
            ["a" | "an" | "the", r @ ..] => r.len() <= 2,
            r => r.len() <= 1,
        },
        ["did", ..] => !mine && !has(&["really", "actually", "ever"]),
        ["how", "do" | "does" | "did", ..] if !mine => last(&["work"]),
        ["what", "do" | "does" | "did", ..] if !mine => n <= 7 && last(&["mean", "for", "do"]),
        ["how", "full" | "big" | "large" | "hot" | "warm" | "fast" | "new" | "old", ..] => n <= 6,
        ["how", "much" | "many", "did", ..] => true,
        ["how", "much" | "many" | "far" | "high" | "tall" | "long", ..] | ["who" | "when" | "whose", ..] => !mine,
        ["whats" | "what", "my", ..] | ["what", "is", "my", ..] => n <= 5,
        ["show" | "list", ..] if n <= 4 => !has(&["how"]),
        ["which", ..] if last(&["installed", "running", "open", "changed", "connected"]) => true,
        ["which", "version" | "branch" | "folder" | "file" | "day" | "song" | "year", ..] => true,
        ["is" | "are", "the" | "my" | "our" | "it", ..] => n <= 6 && last(&["on", "up", "off", "open", "there", "running", "done", "ready", "closed", "online"]),
        ["empty" | "find" | "open" | "sort" | "check" | "print" | "sum", ..] if n <= 3 => true,
        ["open" | "rename" | "list" | "count", ..] => n <= 9 && !has(&["all", "every", "always", "default", "automatically", "these", "pr", "pull", "issue"]),
        ["find" | "show" | "where" | "read" | "send" | "copy" | "move" | "print", ..] => n <= 12 && (low.contains("i wrote") || low.contains("i saved") || low.contains("i made") || low.contains("from yesterday") || low.contains("from last") || low.contains("you made")),
        ["translate", ..] => n <= 6 && !has(&["this", "these", "those", "my", "our", "the", "it", "all", "letter", "text", "document"]),
        _ => false,
    }
}

/// "make me a little web app to track my workouts": something is to be built, and the rest says what it is for, as does what stands before the thing ("a workout
/// tracker"). -> the thing between the two, where the rest begins, and is it a script?
fn its_purpose(said: &[Word]) -> Option<(std::ops::Range<usize>, usize, bool)> {
    let at = |from: usize, room: usize, v: &[&str]| (from..said.len().min(from + room)).find(|i| v.contains(&said[*i].said.as_str()));
    let made = at(0, 8, &["make", "build", "create", "write", "develop", "code", "program", "making", "building"])?;
    // (a video, a play or a podcast has a script, too, and that is no program)
    if said.iter().any(|w| ["video", "videos", "film", "movie", "youtube", "tiktok", "podcast", "play", "sketch", "scene", "trailer", "reel"].contains(&w.said.as_str())) && !said.iter().any(|w| ["app", "website", "game", "tool", "bot"].contains(&w.said.as_str())) {
        return None;
    }
    let thing = at(made + 1, 7, &["app", "application", "webapp", "website", "site", "webpage", "tool", "script", "bot", "program", "extension", "plugin", "game", "dashboard", "widget", "api",
        "tracker", "calculator", "timer", "generator", "converter"])?;
    let rest = at(thing + 1, 2, &["to", "for", "that", "which", "where", "so", "with", "about", "like"]).map_or(said.len(), |i| i + 1);
    // ("a screencast of this program" is no program)
    let of = said[made + 1..thing].iter().any(|w| ["of", "from", "in", "on", "with", "for", "this", "that", "my", "our", "to"].contains(&w.said.as_str()));
    Some((if of { thing..thing } else { made + 1..thing }, rest, said[thing].said == "script"))
}

/// What all the skills listen for.
pub(super) struct Ears<'a>(Vec<(&'a Skill, &'a [Rule])>);

impl<'a> Ears<'a> {
    pub(super) fn of(skills: &'a [Skill]) -> Ears<'a> {
        Ears(skills.iter().filter(|k| !k.off && !k.asked_only).map(|k| (k, k.rules())).collect())
    }

    /// Every skill that hears something in an ask, the best first: (how much that says, on which words, the skill).
    pub(super) fn heard(&self, ask: &str) -> Vec<(usize, Vec<usize>, &'a Skill)> {
        let own = own_words(ask);
        let said = words(&no_names(&own));
        if said.is_empty() || a_small_thing(&own) {
            return vec![];
        }
        let what_for = its_purpose(&said);
        let (on_a_file, page) = (at_work_on(&own), own.contains("http://") || own.contains("https://"));
        // (a page that lies open and is to be used isn't one that is to be built)
        let elsewhere = |k: &Skill| k.from == From::Chuck && on_a_file && (matches!(k.group.as_str(), "life" | "think" | "write") || k.group == "work" && k.name != "spreadsheets"
            || page && what_for.is_none() && !of_its_making(&own));
        // (an app that tracks workouts is about an app, and there is none to install; a script that backs up photos is about backups, too)
        let beside = |k: &Skill, at: &[usize]| k.from == From::Chuck && what_for.as_ref().is_some_and(|(before, p, script)| {
            (*p < said.len() || !at.is_empty() && at.iter().all(|i| before.contains(i))) && (k.name == "install-software"
                || k.group != "code" && !(*script && k.group == "computer") && at.iter().all(|i| i >= p || before.contains(i)))
        });
        let mut v: Vec<(usize, Vec<usize>, &Skill)> = self.0.iter().filter(|(k, _)| !elsewhere(k))
            .filter_map(|(k, rules)| rules.iter().filter_map(|r| met(&said, r)).filter(|x| !beside(k, &x.1)).max_by_key(|x| x.0).map(|(n, at)| (n, at, *k))).collect();
        v.sort_by_key(|x| (std::cmp::Reverse(x.0), x.2.from, x.1.first().copied()));
        v
    }

    /// Those that fit an ask, the best first: one, or two where it is about two things. Is that plain?
    /// (not where little was said, nor where another one has as much to say for itself on the same words)
    pub(super) fn fits(&self, ask: &str) -> (Vec<&'a Skill>, bool) {
        let v = self.heard(ask);
        let Some(first) = v.first() else { return (vec![], false) };
        let mut out = vec![first.2];
        let apart = |x: &&(usize, Vec<usize>, &Skill)| x.1.iter().all(|i| !first.1.contains(i));
        if let Some(x) = v[1..].iter().find(|x| x.0 >= SECOND && apart(x)) {
            out.push(x.2);
        }
        let rival = v[1..].iter().find(|x| x.0 + 1 >= first.0 && !apart(x)).map(|x| x.2);
        let plain = first.0 >= PLAIN && rival.is_none();
        if let Some(r) = rival.filter(|r| out.iter().all(|k| k.name != r.name)) {
            out.insert(1, r);
            out.truncate(2);
        }
        (out, plain)
    }
}

/// Is `path` such a file: `dockerfile`, `*.tf`, `.github/workflows/*`?
pub(super) fn like_path(pat: &str, path: &str) -> bool {
    let path = path.to_lowercase();
    let (pat, path): (Vec<&str>, Vec<&str>) = (pat.split('/').collect(), path.split('/').collect());
    path.len() >= pat.len() && pat.iter().zip(&path[path.len() - pat.len()..]).all(|(p, s)| match p.split_once('*') {
        Some((a, b)) => s.len() > a.len() + b.len() && s.starts_with(a) && s.ends_with(b),
        None => p == s,
    })
}

/// What one from elsewhere listens for: its name, and what its description puts in quotation marks
/// ("use when the user says "write my changelog"").
pub(super) fn guessed(name: &str, about: &str, from: From) -> Vec<String> {
    if from == From::Chuck {
        return vec![];
    }
    let mut v = vec![];
    let plain = name.replace('-', " ");
    if plain.len() >= 9 && plain.contains(' ') {
        v.push(plain);
    }
    let marks = about.replace(['“', '”'], "\"").replace(" '", " \"").replace("' ", "\" ").replace("',", "\",").replace("'.", "\".");
    v.extend(marks.split('"').skip(1).step_by(2).take(24).map(|q| q.trim().trim_matches(['.', ',', '/']).to_lowercase())
        .filter(|q| q.len() >= 9 && q.len() <= 60 && q.split_whitespace().count() >= 2 && !q.contains([',', '/', '+', '@', ':', '<'])));
    v.dedup();
    v
}
