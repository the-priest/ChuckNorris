//! A reply, made worth listening to. First [`clean`]: no code, tables or
//! markup, and what people write but never say spelled out (abbreviations,
//! file names, times, sizes) — so that every full stop left in it is the end
//! of a sentence. Then [`pieces`]: whole sentences to synthesise one after
//! another, each with the silence that belongs after it. A sentence is broken
//! only when it is very long, and then where a speaker would breathe.

use crate::other::Says;
use fancy_regex::{Captures, Regex};
use std::sync::OnceLock;

pub(crate) fn re(p: &str) -> Regex {
    Regex::new(p).expect("valid regex")
}

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| re($p))
    }};
}

pub(crate) fn sub(r: &Regex, s: &str, rep: &str) -> String {
    r.replace_all(s, rep).into_owned()
}

pub(crate) fn sub_with(r: &Regex, s: &str, f: impl Fn(&Captures<'_, str>) -> String) -> String {
    r.replace_all(s, |c: &Captures<'_, str>| f(c)).into_owned()
}

/// Short inline code is part of the sentence ("run `make test` first"):
/// keep its words, drop the symbols nobody says aloud.
fn say_code(code: &str, w: &Says) -> String {
    let said = spelled(code, w);
    let cmd = rx!(r"^(?:\$ ?)?(?:\./)?[a-z][\w.-]*(?: |$)");
    let long = said.trim().chars().count();
    if long <= 32 || long <= COMMAND && !code.contains('\n') && cmd.is_match(code.trim()).unwrap_or(false) {
        return said;
    }
    // (words with a space between them that start small: a command)
    format!(" {} ", if cmd.is_match(code.trim()).unwrap_or(false) { w.command } else { w.code })
}

/// The words of a piece of code, whatever its length.
fn spelled(code: &str, w: &Says) -> String {
    let code = code.trim();
    if code.is_empty() {
        return " ".into();
    }
    // a file is called by its name, an address is a link
    if rx!(r"^https?://\S+$").is_match(code).unwrap_or(false) {
        return format!(" {} ", w.link);
    }
    // (what a program answers, and a commit's number, are there to be read)
    if rx!(r"^[\[{].*[\]}]$").is_match(code).unwrap_or(false) && code.contains(['"', ':', ',']) || rx!(r"^(?=[a-f]*\d)(?=\d*[a-f])[0-9a-f]{7,40}$").is_match(code).unwrap_or(false) {
        return format!(" {} ", w.code);
    }
    // (the top of the disk; and C:\Users\me\notes.txt goes by its name too)
    let en = std::ptr::eq(w, crate::other::says("en"));
    let mut said = sub(rx!(WINDOWS), code, "$1");
    if en {
        // `src/a.tsx:42`: a line of it; `+12 −3`: what came in, and what went; `localStorage` is two words
        said = sub_with(rx!(r"^\+(\d+)(?:[ ,/]*[−–-](\d+))?$"), &said, |c| went(&c[1], c.get(2).map_or("0", |m| m.as_str())));
        if !said.contains(['.', '/', ' ', '-', '_', '(']) {
            said = sub(rx!(r"(?<=[a-z]{2})(?=[A-Z][a-z]{2})"), &said, " ");
        }
        said = sub_with(rx!(r"(?<= )(={1,3}|!==?|&&|\|\||[<>]=?)(?= )"), &said, |c| match &c[1] {
            "&&" => "and", "||" => "or", "!=" | "!==" => "is not", "<" => "less than", ">" => "greater than", "<=" => "at most", ">=" => "at least", _ => "equals",
        }.into());
        if said.contains(['*', '.', '~', '/']) {
            // `git add .`: that dot ends no sentence
            said = sub(rx!(r"(?:^|(?<=[ /]))\\?\*\.(?=\w)"), &sub(rx!(r"(?:^|(?<= ))\./\*(?= |$)"), &said, "dot slash star"), "star dot ");
            said = sub_with(rx!(r"(?:^|(?<= ))(?:(/)|(~/?)|(\.\./?)|(\.)|\*)(?= |$)"), &said, |c| match (1..5).find(|i| c.get(*i).is_some()) { Some(1) => "slash", Some(2) => "home", Some(3) => "dot dot", Some(4) => "dot", _ => "star" }.into());
        }
    }
    let code = if said.contains('/') && !said.contains(' ') && said.len() > 1 { sub(rx!(r"^.*/(?=.)"), said.trim_end_matches('/'), "") } else { said };
    let code = if en { sub(rx!(r"(?<=\.\w{1,5}):(\d+)(?::\d+)?$"), &code, ", line $1") } else { code };
    format!(" {} ", sub(rx!(r"(?<! )=|=(?! )|[-_<>{}()\[\];$`\\|#]+"), &code, " ").trim())
}

/// Lines of a file: "12 lines added, 3 removed".
fn went(came: &str, gone: &str) -> String {
    let line = |n: &str| if n == "1" { "line" } else { "lines" };
    match (came, gone) {
        (c, "0") => format!("{c} {} added", line(c)),
        ("0", g) => format!("{g} {} removed", line(g)),
        (c, g) => format!("{c} {} added and {g} removed", line(c)),
    }
}

/// A path as Windows writes it, and what it is of.
const WINDOWS: &str = r#"(?<![\w\\])(?:[A-Za-z]:|\\\\[\w.-]+|%\w+%)\\(?:[^\\\n\x22<>|?*:`]+\\)*([^\\\s\x22<>|?*:`]+)\\?"#;

/// The backslash of `\*` and `\_` is for whoever draws the text, and so are the tags and `&amp;`.
fn unwrapped(s: String) -> String {
    let mut s = sub(rx!(WINDOWS), &s, " $1");
    if s.contains('\\') {
        s = sub(rx!(r"(?<=[\w)])[ \t]?\\\*[ \t]?(?=[\w(])"), &s, " × ");
        s = sub(rx!(r"\\[*`]|\\(?=\n|$)"), &s, "");
        s = sub(rx!(r#"\\([!\x22#$%&'()+,./:;<=>?@\[\\\]^_{|}~-])"#), &s, "$1");
    }
    if s.contains('<') {
        s = sub(rx!(r"(?i)<br\s*/?>"), &s, " ");
    }
    // (x<sup>2</sup>, H~2~O, ==so==, a page's [!NOTE]; a footnote is no word)
    if ["<su", "[!", "==", "^", "~"].iter().any(|m| s.contains(m)) {
        s = s.split('\n').map(|l| if l.contains("[^") { l.into() } else { chuck_core::tags::read(l) }).collect::<Vec<_>>().join("\n");
    }
    // (what is crossed out isn't said, unless there is nothing else)
    if s.contains("~~") {
        s = s.split('\n').map(|l| {
            let rest = sub(rx!(r"~~(?=\S)[^~\n]+(?<=\S)~~[ \t]*"), l, "");
            if rest.contains(char::is_alphanumeric) { rest } else { l.to_string() }
        }).collect::<Vec<_>>().join("\n");
    }
    if s.contains('<') {
        s = sub(rx!(r"(?i)</?(?:b|i|u|s|em|strong|code|kbd|samp|var|sub|sup|mark|small|big|span|div|p|hr|details|summary|a|img|center|font|del|ins|h[1-6]|[uo]l|li|abbr|cite|q)(?:\s[^<>\n]*)?/?>"), &s, "");
    }
    if s.contains('&') {
        for (e, c) in [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&apos;", "'"), ("&ndash;", "–"), ("&mdash;", "—"), ("&hellip;", "…"), ("&times;", "×"), ("&deg;", "°"), ("&euro;", "€"), ("&amp;", "&")] {
            s = s.replace(e, c);
        }
    }
    s
}

/// What is written short and said long. A dot left in one of these would be
/// read as the end of a sentence.
const ABBR: &[(&str, &str)] = &[
    (r"(?i)\be\.\s?g\.,?", "for example"), (r"(?i)\bi\.\s?e\.,?", "that is"),
    (r"\b(?i:etc)\.(?=\s+[A-Z]|\s*$)", "et cetera."), (r"(?i)\betc\.?(?!\w)", "et cetera"),
    (r"(?i)\bvs\.?(?=\s)", "versus"), (r"(?i)\bapprox\.", "approximately"), (r"(?i)\bw/o\b", "without"),
    (r"(?i)\bw/(?=\s)", "with"), (r"(?i)\ba\.?k\.?a\.?(?=\s)", "also known as"), (r"(?i)\bincl\.?(?=\s)", "including"),
    (r"(?i)\bexcl\.?(?=\s)", "excluding"), (r"(?i)\bmax\.(?=\s)", "at most"), (r"(?i)\bmin\.(?=\s+\d)", "at least"), (r"(?i)\bavg\b\.?(?=\s)", "average"),
    (r"(?i)\besp\.(?=\s)", "especially"), (r"(?i)\bca\.(?=\s+\d)", "about"), (r"(?i)\best\.(?=\s+\d)", "established"), (r"(?i)\bgovt\b\.?", "government"),
    (r"(?i)\bdept\.(?=\s)", "department"), (r"\bYoY\b", "year over year"), (r"\bMoM\b", "month over month"), (r"\bQoQ\b", "quarter over quarter"),
    (r"\bAT&T\b", "A T and T"), (r"(?<=[A-Z])&(?=[A-Z])", " and "), (r"(?<=\p{L})\(s\)", "s"), (r"\bN/A\b", "not available"),
    (r"(?i)\bfyi\b", "for your information"), (r"(?i)\bimo\b", "in my opinion"),
    (r"(?i)\btl;dr\b:?", "in short,"),
    (r"\bDr\.(?=\s+[A-Z])", "Doctor"), (r"\bMr\.(?=\s)", "Mister"), (r"\bMrs\.(?=\s)", "Missus"), (r"\bMs\.(?=\s)", "Miz"),
    (r"\bProf\.(?=\s)", "Professor"), (r"\bSt\.(?=\s+[A-Z])", "Saint"), (r"\bJr\.(?=\s+[a-z])", "Junior"), (r"\bSr\.(?=\s+[a-z])", "Senior"),
    (r"\b(?:No|Nr)\.\s*(?=\d)", "number "), (r"\b[Ff]ig\.\s*(?=\d)", "figure "), (r"\b[Vv]ol\.\s*(?=\d)", "volume "),
    (r"\b[Pp]p?\.\s*(?=\d)", "page "), (r"\b[Cc]h\.\s*(?=\d)", "chapter "), (r"\b[Ss]ec\.\s*(?=\d)", "section "),
    (r"\bSen\.(?=\s+[A-Z])", "Senator"), (r"\bRep\.(?=\s+[A-Z])", "Representative"), (r"\bGov\.(?=\s+[A-Z])", "Governor"),
    (r"\bGen\.(?=\s+[A-Z])", "General"), (r"\bCapt\.(?=\s+[A-Z])", "Captain"), (r"\bLt\.(?=\s+[A-Z])", "Lieutenant"),
    (r"\bSgt\.(?=\s+[A-Z])", "Sergeant"), (r"\bCol\.(?=\s+[A-Z])", "Colonel"), (r"\bRev\.(?=\s+[A-Z])", "Reverend"),
    (r"\bInc\.(?=\s+[a-z])", "Inc"), (r"\bLtd\.(?=\s+[a-z])", "Limited"), (r"\bCo\.(?=\s+[a-z])", "Company"), (r"\bCorp\.(?=\s+[a-z])", "Corporation"),
    (r"\bJan(?:\.(?=\s)|(?=\s+\d)|(?<=\d Jan)\b)", "January"), (r"\bFeb(?:\.(?=\s)|(?=\s+\d)|(?<=\d Feb)\b)", "February"),
    (r"\bMar(?:\.?(?=\s+\d)|(?<=\d Mar)\b)", "March"), (r"\bApr(?:\.(?=\s)|(?=\s+\d)|(?<=\d Apr)\b)", "April"),
    (r"\bJun(?:\.(?=\s)|(?=\s+\d)|(?<=\d Jun)\b)", "June"), (r"\bJul(?:\.(?=\s)|(?=\s+\d)|(?<=\d Jul)\b)", "July"),
    (r"\bAug(?:\.(?=\s)|(?=\s+\d)|(?<=\d Aug)\b)", "August"), (r"\bSept?(?:\.(?=\s)|(?=\s+\d)|(?<=\d Sep)\b)", "September"),
    (r"\bOct(?:\.(?=\s)|(?=\s+\d)|(?<=\d Oct)\b)", "October"), (r"\bNov(?:\.(?=\s)|(?=\s+\d)|(?<=\d Nov)\b)", "November"),
    (r"\bDec(?:\.(?=\s)|(?=\s+\d)|(?<=\d Dec)\b)", "December"),
    (r"\b(\d+)\s?(?i:a\.m\.)(?=\s+[a-z\d(])", "$1 AM"), (r"\b(\d+)\s?(?i:p\.m\.)(?=\s+[a-z\d(])", "$1 PM"),
    (r"(?i)\b(\d+)\s?a\.m\.", "$1 AM."), (r"(?i)\b(\d+)\s?p\.m\.", "$1 PM."),
    (r"(?<=\d)\s?mins?\b(?:\.(?=\s+[a-z]|[,;)]))?", " minutes"), (r"(?<=\d)\s?h(?:rs?)?\b(?:\.(?=\s+[a-z]))?", " hours"),
    (r"(?<=\d)\s?secs?\b(?:\.(?=\s+[a-z]))?", " seconds"), (r"(?<=\d)\s?yrs?\b(?:\.(?=\s+[a-z]))?", " years"), (r"(?<=\d)\s?wks?\b", " weeks"),
    (r"(?i)\bhrs\b", "hours"), (r"(?i)\byrs\b", "years"), (r"(?i)\bmins\b", "minutes"), (r"(?i)\bsecs\b", "seconds"),
    (r"(?<=\d hours )(\d+)m\b", "$1 minutes"), (r"(?<![\w.$€£])(\d+)m (?=\d+(?:\.\d+)?s\b)", "$1 minutes "), (r"(?<![\w.$€£])(\d+)m(?= (?:ago|later|left)\b)", "$1 minutes"),
    (r"(?<=\d)d(?= (?:ago|later|left|\d+ hours)\b)", " days"),
];

/// Units after a number, and how they are said.
const UNITS: &[(&str, &str)] = &[
    ("KB", "kilobytes"), ("kB", "kilobytes"), ("KiB", "kilobytes"), ("MB", "megabytes"), ("MiB", "megabytes"), ("GB", "gigabytes"),
    ("GiB", "gigabytes"), ("TB", "terabytes"), ("TiB", "terabytes"), ("Mbps", "megabits per second"), ("Mbit/s", "megabits per second"),
    ("Gbps", "gigabits per second"), ("Gbit/s", "gigabits per second"), ("ms", "milliseconds"), ("s", "seconds"), ("GHz", "gigahertz"),
    ("MHz", "megahertz"), ("mAh", "milliamp hours"), ("km/h", "kilometers an hour"), ("km/s", "kilometers per second"), ("m/s", "meters per second"), ("m/s²", "meters per second squared"), ("kcal", "kilocalories"), ("tbsp", "tablespoons"), ("tsp", "teaspoons"), ("L", "liters"), ("l", "liters"), ("mph", "miles an hour"), ("fps", "frames a second"),
    ("rpm", "revolutions a minute"), ("FPS", "frames a second"), ("RPM", "revolutions a minute"), ("km", "kilometers"), ("cm", "centimeters"),
    ("mm", "millimeters"), ("kg", "kilograms"), ("mg", "milligrams"), ("lbs", "pounds"), ("lb", "pounds"), ("oz", "ounces"), ("ft", "feet"),
    ("ml", "milliliters"), ("mL", "milliliters"), ("kWh", "kilowatt hours"), ("Wh", "watt hours"), ("kW", "kilowatts"), ("MW", "megawatts"),
    ("GW", "gigawatts"), ("W", "watts"), ("V", "volts"), ("Hz", "hertz"), ("kHz", "kilohertz"), ("dB", "decibels"), ("nm", "nanometers"),
    ("μs", "microseconds"), ("µs", "microseconds"), ("Mb/s", "megabits per second"), ("Gb/s", "gigabits per second"), ("MP", "megapixels"),
];

fn abbr() -> &'static [(Regex, &'static str)] {
    static A: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    A.get_or_init(|| ABBR.iter().map(|(p, r)| (re(p), *r)).collect())
}

/// Dots, colons and slashes inside a word or a number are said, not paused at.
fn say_inside(s: String) -> String {
    let s = money(s);
    let mut s = sub_with(rx!(r"\b([01]?\d|2[0-3]):([0-5]\d)(?::[0-5]\d)?\b"), &s, |c| {
        let h = c[1].trim_start_matches('0');
        let h = if h.is_empty() { "0" } else { h };
        match &c[2] {
            "00" => if rx!(r"(?i)^\s?[ap]\.?m\b").is_match(&s[c.get(0).unwrap().end()..]).unwrap_or(false) { h.to_string() } else { format!("{h} o'clock") },
            m if m.starts_with('0') => format!("{h} oh {}", &m[1..]),
            m => format!("{h} {m}"),
        }
    });
    s = sub(rx!(r"(?<![\w.:])(\d{1,2}):(\d{1,2})(?![\w:])"), &s, "$1 to $2");
    // an address, a version, then any dotted name
    s = sub_with(rx!(r"\b\d{1,3}(?:\.\d{1,3}){3}\b"), &s, |c| c[0].replace('.', " dot "));
    s = sub_with(rx!(r"\b\d+(?:\.\d+){2,}\b"), &s, |c| sub(rx!(r"\.0(?=\d)"), &c[0], " oh ").replace('.', " point "));
    s = sub(rx!(r"(?<=[\p{L}\d_-])\.(?=\p{L}[\p{L}\d_-]|[a-z]\b)(?<!\b[A-Z]\.)|(?<=\p{L})\.(?=\d+\p{L})"), &s, " dot ");
    s = sub(rx!(r"(?<=\s)\.(?=\p{L}{2,})"), &s, "dot ");
    // U.S.A., J. R. Hartley: letters, not sentences
    s = sub_with(rx!(r"\b(?:[A-Z]\.){2,}(\s+[A-Z]|\s*$)?"), &s, |c| {
        let end = c.get(1).map_or("", |m| m.as_str());
        let letters: Vec<String> = c[0][..c[0].len() - end.len()].split('.').filter(|l| !l.is_empty()).map(String::from).collect();
        // at the end of the text its last dot ends the sentence too
        format!("{}{}{end}", letters.join(" "), if end.trim().is_empty() && c.get(1).is_some() { "." } else { "" })
    });
    s = sub(rx!(r"(?<![\p{L}\d] )(?<=\b[A-Z])\.(?=\s+[A-Z][a-z])(?<!\b(?:[Pp]lan|[Tt]ype|[Pp]art|[Ss]tep|[Cc]ase|[Tt]eam) [A-Z]\.)"), &s, "");
    s = sub(rx!(r"(?<=[\p{L}\d]):(?=[\p{L}\d])"), &s, " ");
    s = sub_with(rx!(r"(?<=\d)(\+)?\s?(KiB|MiB|GiB|TiB|[KkMGT]B|Mbps|Gbps|[MG]bit/s|[MG]b/s|ms|[μµ]s|GHz|MHz|kHz|Hz|mAh|km/h|km/s|m/s²|m/s(?!²)|mph|fps|FPS|rpm|RPM|kWh|Wh|[kMG]W|W|V|km|cm|mm|nm|kg|mg|lbs?|oz|ft|m[lL]|[lL]|kcal|tbsp|tsp|dB|MP|s)(/s)?(?![\w/&'])"), &s, |c| {
        let said = UNITS.iter().find(|(u, _)| *u == &c[2]).map_or("", |(_, s)| s);
        format!("{} {said}{}", if c.get(1).is_some() { " or more" } else { "" }, if c.get(3).is_some() { " per second" } else { "" })
    });
    s = sub(rx!(r"(?<=\d)\+(?!\w)"), &s, " or more");
    // (3g and 5g are networks)
    s = sub(rx!(r"(?:(?<=\d\d|\.\d)g|(?<=\d) g)(?![\w/&'])"), &s, " grams");
    s = sub(rx!(r"(?<![\d.,])(1 (?:kilobyte|megabyte|gigabyte|terabyte|millisecond|second|minute|hour|day|week|year|kilometer|centimeter|millimeter|kilogram|milligram|pound|ounce|milliliter|watt|volt|decibel|degree|time|gram|liter|tablespoon|teaspoon|kilocalorie|(?:square|cubic) (?:kilo|centi|milli)?meter|square mile))s\b"), &s, "$1");
    s = sub(rx!(r"(?<=\d)( (?:gigabyte|terabyte|megabyte))s(?= (?:SSD|HDD|NVMe|USB|RAM|SD|hard|solid|external|drive|disk|stick|card|file|model|partition|limit|swap|download)\b)"), &s, "$1");
    // "a 16 gigabyte stick", but "16 gigabytes"
    s = sub(rx!(r"(?i)\b(an?|your|my|this|that|its|each|every|another|the)( (?:new |old |second |first |big |small )?\d+(?:\.\d+)?) (gigabyte|megabyte|terabyte|kilobyte|watt|volt|kilowatt|kilometer|centimeter|millimeter|kilogram|gigahertz|megahertz|megapixel|pound|ounce|minute|hour|second|day|week|year)s(?= (?!of|free|used|left|ago|long|and|or|to|in|on|at|is|was|are|were|per|a|the|for|from|with|later|away|more|less|than|total|it|that)[a-z])"), &s, "$1$2 $3");
    sub(rx!(r"(?<=\p{L})/(?=\p{L})"), &s, " ")
}

fn ends_a_sentence(s: &str) -> bool {
    s.trim_end_matches(['"', '\'', '”', '’', ')', ']', ' ']).ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

/// The lines as they were meant: a paragraph wrapped over several lines is
/// one again, and a title, an item or a line standing alone ends like a
/// sentence. Blocks are parted by a blank line, items by a line break.
fn blocks(text: &str) -> String {
    let mut out: Vec<(String, bool)> = Vec::new(); // (the block, a blank line before it)
    let (mut blank, mut open) = (false, false);
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            (blank, open) = (true, false);
            continue;
        }
        let head = rx!(r"^#{1,6}\s+(.+?)[\s#]*$").captures(line).ok().flatten().map(|c| c[1].to_string());
        let item = rx!(r"^(?:[-*+•]|(\d{1,3})[.)])\s+(?:\[[ xX]\]\s*)?(.+)$").captures(line).ok().flatten()
            // (the number of a step is said: "do the third one" is what comes next)
            .map(|c| c.get(1).map_or(String::new(), |n| format!("{}: ", n.as_str())) + &c[2]);
        if let Some(h) = head {
            out.push((h.trim_end_matches(['.', ':']).to_string(), true));
            (blank, open) = (true, false);
        } else if let Some(i) = item {
            out.push((i, blank));
            (blank, open) = (false, true);
        } else {
            let goes_on = open && out.last().is_some_and(|(p, _)| ends_a_sentence(p) || p.ends_with([',', ';', '-', '—']) || p.chars().count() >= 60
                || line.starts_with(|c: char| c.is_lowercase()));
            match out.last_mut() {
                Some((p, _)) if goes_on => {
                    p.push(' ');
                    p.push_str(line);
                }
                _ => out.push((line.to_string(), blank)),
            }
            (blank, open) = (false, true);
        }
    }
    let mut s = String::new();
    for (b, apart) in out {
        let b = b.trim();
        // markup around the last mark doesn't hide it
        let bare = b.trim_end_matches(['*', '_', '~']);
        if bare.trim().is_empty() {
            continue;
        }
        if !s.is_empty() {
            s.push_str(if apart { "\n\n" } else { "\n" });
        }
        s.push_str(b);
        if !ends_a_sentence(bare) && !bare.ends_with([':', ';', ',', '—']) {
            s.push('.');
        }
    }
    s
}

/// What parts of a number are called: 3/4, 1/2.
fn fraction(up: u32, down: u32) -> Option<String> {
    let name = match down { 2 => "half", 3 => "third", 4 => "quarter", 5 => "fifth", 8 => "eighth", 16 => "sixteenth", _ => return None };
    match up {
        1 => Some(if down == 8 { "an eighth".into() } else { format!("a {name}") }),
        _ if up < down => Some(format!("{up} {name}s")),
        _ => None,
    }
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// 1990 and an s are the nineteen nineties, not that many seconds.
fn decade(n: &str) -> String {
    let tens = |n: usize| ["hundreds", "tens", "twenties", "thirties", "forties", "fifties", "sixties", "seventies", "eighties", "nineties"][n % 10];
    let n: usize = n.parse().unwrap_or(0);
    match n {
        2000 => "two thousands".into(),
        1100.. => format!("{} {}", match n / 100 { 11 => "eleven", 12 => "twelve", 13 => "thirteen", 14 => "fourteen", 15 => "fifteen", 16 => "sixteen", 17 => "seventeen", 18 => "eighteen", 19 => "nineteen", _ => "twenty" }, tens(n / 10)),
        _ => tens(n / 10).into(),
    }
}

/// What a Roman number is, up to 39.
fn roman(s: &str) -> u32 {
    let v = |c: char| match c { 'X' => 10, 'V' => 5, _ => 1 };
    let c: Vec<u32> = s.chars().map(v).collect();
    (0..c.len()).map(|i| if c.get(i + 1).is_some_and(|n| *n > c[i]) { -(c[i] as i32) } else { c[i] as i32 }).sum::<i32>() as u32
}

/// Dates, decades, powers, measures, keys and signs that are read by what they mean.
fn figures(mut s: String) -> String {
    // 24.12.2026, 24/12/2026 and 12/24/2026, where only one reading is a date
    s = sub_with(rx!(r"(?<![\w./-])(\d{1,2})([./])(\d{1,2})\2((?:19|20)\d\d)(?![\w/-]|\.\d)"), &s, |c| {
        let (a, b) = (c[1].parse::<usize>().unwrap_or(0), c[3].parse::<usize>().unwrap_or(0));
        let (d, m) = if &c[2] == "." || a > 12 { (a, b) } else if b > 12 { (b, a) } else { return c[0].to_string() };
        if (1..=12).contains(&m) && (1..=31).contains(&d) { format!("{} {d}, {}", MONTHS[m - 1], &c[4]) } else { c[0].to_string() }
    });
    s = sub_with(rx!(r"(?i)(?<![\w.])['’]?(19\d0|20\d0|(?<=the |early |late |mid-| mid )1[1-8]\d0)['’]?s\b(?! (?:timeout|limit|delay|pause|cap))"), &s, |c| decade(&c[1]));
    s = sub_with(rx!(r"(?i)(?:(?<![\w’'])['’]([1-9]0)|(?<=\bthe |\bhis |\bher |\btheir |\bmy |\byour |\bour |early |early-| late |late-| mid |mid-)([1-9]0))['’]?s\b(?! (?:timeout|time|limit|mark|delay|wait|window|interval|video|clip|pause|break|countdown|timer|cap))"), &s,
        |c| decade(c.get(1).or(c.get(2)).map_or("", |m| m.as_str())));
    s = sub_with(rx!(r"(?<=ties|tens)(,? (?:and|or|to) |, )['’]?([1-9]0)s\b"), &s, |c| format!("{}{}", &c[1], decade(&c[2])));
    // days and months, by themselves and from one to the other
    s = sub_with(rx!(r"\b(Mon|Tue|Tues|Wed|Thu|Thur|Thurs|Fri|Sat|Sun|Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sept?|Oct|Nov|Dec)\.?[ \t]?[–-][ \t]?(Mon|Tue|Wed|Thu|Fri|Sat|Sun|Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)(?:t|s|rs?)?\b\.?(?![ \t]*$)"), &s, |c| {
        let full = |t: &str| DAYS.iter().chain(&MONTHS).find(|d| d.starts_with(&t[..3])).map_or(t.to_string(), |d| d.to_string());
        format!("{} to {}", full(&c[1]), full(&c[2]))
    });
    s = sub_with(rx!(r"\b(?:(Mon|Tue|Thu|Fri)(?:s|rs?)?(?=\.?(?:[,;:)]|$| (?:at|and|or|to|until|morning|noon|afternoon|evening|night|\d|(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec))))|(Wed|Sat|Sun)(?=\.?,? (?:\d|at \d|(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec))))\b\.?"), &s, |c| {
        let t = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        DAYS.iter().find(|d| d.starts_with(t)).map_or(c[0].to_string(), |d| d.to_string())
    });
    // measures of ground and room, then powers
    s = sub(rx!(r"(?i)\bsq\.? ?(ft|m|km)\b\.?"), &s, "$1²");
    s = sub_with(rx!(r"(?<=(\d)|([ /]))([ \t]?)(km|cm|mm|m|ft|in|mi)(?:([²³])|\^([23])|(?<=\d [cmk]m|\d m)([23]))(?![\w^])"), &s, |c| {
        let kind = if [5, 6, 7].iter().any(|i| c.get(*i).is_some_and(|m| matches!(m.as_str(), "²" | "2"))) { "square" } else { "cubic" };
        let (one, many) = match &c[4] { "km" => ("kilometer", "kilometers"), "cm" => ("centimeter", "centimeters"), "mm" => ("millimeter", "millimeters"), "m" => ("meter", "meters"), "ft" => ("foot", "feet"), "in" => ("inch", "inches"), _ => ("mile", "miles") };
        let after = c.get(1).is_some() || s[..c.get(0).unwrap().start()].trim_end().ends_with(|c: char| c.is_ascii_digit());
        format!("{}{kind} {}", if c.get(1).is_some() { " " } else { &c[3] }, if after { many } else { one })
    });
    s = sub(rx!(r"(?<=\w)/(?=(?:square|cubic) )"), &s, " per ");
    s = s.replace("(²)", "").replace("(³)", "");
    s = sub_with(rx!(r"(?<=[\p{L}\d)])(?:([⁻⁺]?)([⁰¹²³⁴-⁹]+)|(?<!\p{L}\p{L}\p{L})\^\(?([-−+]?)(\d+|[a-z]\b)\)?)"), &s, |c| {
        let n: String = c.get(2).or(c.get(4)).map_or("", |m| m.as_str()).chars().map(|c| match c { '¹' => '1', '²' => '2', '³' => '3', '⁰' => '0', '⁴'..='⁹' => (b'4' + (c as u32 - '⁴' as u32) as u8) as char, c => c }).collect();
        let less = c.get(1).or(c.get(3)).is_some_and(|m| matches!(m.as_str(), "⁻" | "-" | "−"));
        match (n.as_str(), less) { ("2", false) => " squared".into(), ("3", false) => " cubed".into(), _ => format!(" to the power of {}{n}", if less { "minus " } else { "" }) }
    });
    s = sub(rx!(r"(?<=\d) m(?![\w/²³'^])(?<!hours \d m)(?<!hours \d\d m)(?<!hour \d m)(?<!hour \d\d m)(?<!\d h \d m)(?<!\d h \d\d m)(?<!\dh \d m)(?<!\dh \d\d m)"), &s, " meters");
    s = s.chars().map(|c| match c { '₀'..='₉' => (b'0' + (c as u32 - '₀' as u32) as u8) as char, c => c }).collect();
    // parts of one
    s = sub(rx!(r"½(?= (?!of|the|an?\b)\p{L})(?<!\d½)(?<!\d ½)"), &s, "half a");
    s = sub_with(rx!(r"(\d ?)?([½⅓⅔¼¾⅛])"), &s, |c| {
        let part = match &c[2] { "½" => "a half", "⅓" => "a third", "⅔" => "2 thirds", "¼" => "a quarter", "¾" => "3 quarters", _ => "an eighth" };
        c.get(1).map_or(part.to_string(), |n| format!("{} and {part}", n.as_str().trim_end()))
    });
    // 5'11", a 27" screen, §4
    s = sub(rx!(r#"(?<![\w'’])([3-8])['’′][ \t]?(\d{1,2})[\x22”″]"#), &s, "$1 foot $2");
    s = sub(rx!(r#"(?<=\d)(?:″|[\x22”](?= (?:\w+ )?(?:monitor|screen|display|laptop|TV|panel|tablet|disk|drive|pipe|pizza|wheel)s?\b))"#), &s, " inch");
    s = sub(rx!(r"§§?[ \t]*(?=\d)"), &s, "section ");
    // keys pressed together
    s = sub(rx!(r"\b(?:Ctrl|CTRL)\b"), &s, "Control");
    s = sub_with(rx!(r"\b(Control|Alt|Shift|Super)(?:\+| \+ )([,.+−–=/-])(?=[ ;:)]|$)"), &s, |c| {
        format!("{} {}", &c[1], match &c[2] { "," => "comma", "." => "period", "+" => "plus", "=" => "equals", "/" => "slash", _ => "minus" })
    });
    s = sub_with(rx!(r"\b(?:Control|ctrl)[+-](?=[\w`+-])|\b(Alt|Shift|Super|Meta|Cmd|Win|AltGr|Fn|Tab)\+(?=\w)"), &s, |c| format!("{} ", c.get(1).map_or("Control", |m| match m.as_str() { "Cmd" => "Command", "Win" => "Windows", o => o })));
    s = sub(rx!(r"(?<=\b(?:press|hold|hit|then|and|or|Press|Hold|Hit|Then|the|Alt|ift|rol|Tab) )(?:(Esc)|(Del))\b"), &s, "${1}${2}key");
    s = s.replace("Esckey", "Escape").replace("Delkey", "Delete");
    // an address, a mention, a number with its mark
    s = sub(rx!(r"(?<=[\w])@(?=[\w-]+)"), &s, " at ");
    s = sub(rx!(r"(?<![\w@])@(?=\w)"), &s, "");
    s = sub(rx!(r"(?i)\b(issues?|PRs?|requests?|tickets?|bugs?|number|no\.?|step|item|line|part) #(?=\d)"), &s, "$1 ");
    s = sub(rx!(r"(?<![\w&#])#(?=\d+\b)"), &s, "number ");
    s = sub(rx!(r"(?<![\w&#])#(?=\p{L})"), &s, "");
    // what it costs, and for how long or how much
    s = sub_with(rx!(r"(?<=[\d€£kKM])/(1?M|1?[kK]|mo|month|yr|year|hr|hour|h|day|d|wk|week|min|minute|night|user|person|seat|token|request|image|unit|item|piece|kWh|kg|lb|GB|TB)\b(?!/|\.\w)(?:(?<=mo|yr|hr|wk)\.(?=\s+[a-z]))?"), &s, |c| match &c[1] {
        "mo" | "month" => " a month", "yr" | "year" => " a year", "h" | "hr" | "hour" => " an hour", "d" | "day" => " a day", "wk" | "week" => " a week", "min" | "minute" => " a minute", "night" => " a night",
        "M" | "1M" => " per million", "k" | "K" | "1k" | "1K" => " per thousand", "kWh" => " per kilowatt hour", "kg" => " per kilogram", "lb" => " per pound", "GB" => " per gigabyte", "TB" => " per terabyte",
        o => return format!(" per {o}"),
    }.into());
    // Rocky IV, World War II; Henry VIII is the eighth
    s = s.replace("WWII", "World War 2");
    s = sub_with(rx!(r"\b(\p{Lu}[\p{L}'’]{2,})( )(X{0,3}(?:IX|IV|VI{1,3}|V|I{1,3})|XX?)\b(?!['’.-]\w)"), &s, |c| {
        const KINGS: &str = "Elizabeth Charles Henry Louis George William Edward James Richard Philip Felipe Frederick Friedrich Wilhelm Napoleon Paul John Benedict Pius Leo Gregory Clement Innocent Urban Francis Catherine Nicholas Alexander Alexandra Peter Mary Harald Haakon Carlos Gustaf Rama Ramesses Ramses Margrethe Christian Albert Otto Ivan Theodosius Constantine Ptolemy Darius Cyrus";
        let king = KINGS.split(' ').any(|k| k == &c[1]);
        let not = matches!(&c[1], "The" | "This" | "That" | "Your" | "With" | "Use" | "Open" | "Run" | "And" | "But" | "Vim" | "Size" | "Can" | "Should" | "Then" | "When" | "What" | "How" | "For" | "Vitamin" | "Plan" | "Did" | "Was" | "Now" | "May" | "Also" | "Yes" | "Well");
        // (one letter is a number only after what is counted)
        let counted = matches!(&c[1], "Chapter" | "Part" | "Volume" | "Phase" | "Section" | "Act" | "Type" | "War" | "Level" | "Stage" | "Title" | "Article" | "Class" | "Tier" | "Mark" | "Episode" | "Bowl");
        // ("the part I wrote" is no part one)
        let me = &c[3] == "I" && &c[1] != "War" && rx!(r"^ [a-z]").is_match(&s[c.get(0).unwrap().end()..]).unwrap_or(false);
        if not || me || c[3].len() < 2 && !(counted || king && &c[3] != "I") {
            return c[0].to_string();
        }
        let n = roman(&c[3]);
        if !king {
            return format!("{} {n}", &c[1]);
        }
        format!("{} the {n}{}", &c[1], match (n, n % 10) { (11..=13, _) => "th", (_, 1) => "st", (_, 2) => "nd", (_, 3) => "rd", _ => "th" })
    });
    s = sub(rx!(r"\biPhone (\d)s\b"), &s, "iPhone $1 S");
    if s.contains("buntu") {
        s = sub(rx!(r"(?<![\w.$€£])([12]\d)\.04(?:\.(\d))?(?![\w%]|\.\d)"), &s, "$1 oh 4 $2");
    }
    s = sub(rx!(r"(?<!\d)(?<!\d )\bkm/h\b"), &s, "kilometers an hour");
    for (sign, said) in [("±", " plus or minus "), ("≠", " is not "), ("÷", " divided by "), ("√", " the square root of "), ("∞", " infinity "), ("™", ""), ("®", ""), ("©", ""), (" • ", ", "), (" · ", ", ")] {
        if s.contains(sign) {
            s = s.replace(sign, said);
        }
    }
    sub(rx!(r"(?<=\w) / (?=\w)"), &s, ", ")
}

/// The abbreviations and signs of an English text.
fn english(mut s: String) -> String {
    // 2026-12-22 is December 22nd
    s = sub_with(rx!(r"(?<![\w-])(1\d{3}|20\d{2})-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])(?![\w-])(,?)"), &s, |c| {
        let n = |i: usize| c[i].parse::<usize>().unwrap_or(1);
        format!("{} {}, {}{}", MONTHS[n(2) - 1], n(3), &c[1], &c[4])
    });
    s = sub(rx!(r"\b(24/7|50/50)\b"), &sub(rx!(r"\b50/50\b"), &sub(rx!(r"\b24/7\b"), &s, "24 7"), "50 50"), "$1");
    s = figures(s);
    s = sub_with(rx!(r"(?<![\w/.])(\d+)[ \t]+([1357])/(2|4|8|16)(?![\w/])"), &s, |c| {
        fraction(c[2].parse().unwrap_or(0), c[3].parse().unwrap_or(0)).map_or(c[0].to_string(), |f| format!("{} and {f}", &c[1]))
    });
    s = sub_with(rx!(r"(?<![\w/.])(\d+)/(\d+)(?![\w/])"), &s, |c| {
        let (a, b) = (c[1].parse().unwrap_or(0u32), c[2].parse().unwrap_or(0u32));
        fraction(a, b).unwrap_or(if a <= b { format!("{a} out of {b}") } else { format!("{a} {b}") })
    });
    s = sub(rx!(r"(?<![\w/.])(\d+\.\d+|\d+)/(\d+\.\d+|\d+)(?![\w/.]\d|/)(?=[ \t]?(?:[KMGT]i?B|%))"), &s, "$1 of $2");
    s = sub(rx!(r"(?<![\w/.])(\d+\.\d+)/(\d+(?:\.\d+)?)(?![\w/]|\.\d)"), &s, "$1 of $2");
    s = sub(rx!(r"(?<![\w<>=])(?<!\b\w )(?<!\) )<[ \t]?(?=[$€£]?\d)"), &s, "under ");
    s = sub(rx!(r"(?<![\w<>=-])(?<!\b\w )(?<!\) )>[ \t]?(?=[$€£]?\d)"), &s, "over ");
    s = sub(rx!(r"(?:<=|≤)[ \t]?(?=[$€£]?\d)"), &s, "at most ");
    s = sub(rx!(r"(?:>=|≥)[ \t]?(?=[$€£]?\d)"), &s, "at least ");
    s = sub(rx!(r"[≈≃~∼][ \t]?(?=[$€£]?\d)"), &s, "about ");
    s = sub(rx!(r"(?<=\d)[ \t]?°[ \t]?C\b"), &s, " degrees Celsius");
    s = sub(rx!(r"(?<=\d)[ \t]?°[ \t]?F\b"), &s, " degrees Fahrenheit");
    s = sub(rx!(r"(?<=\d)[ \t]?°(?!\w)"), &s, " degrees");
    s = sub(rx!(r"(?<![^\s(])[-−](?=\d)"), &s, "minus ");
    s = sub(rx!(r"(?<![\w.])(\d{3,})[ \t]?[x×][ \t]?(?=\d{3,}(?!\w))"), &s, "$1 by ");
    s = sub(rx!(r"(?<![\w.])(\d+(?:\.\d+)?)[x×](?!\w)"), &s, "$1 times");
    s = sub(rx!(r"(?<![\w.$€£-])([2458])K(?!\w)"), &s, "$1 K");
    s = sub(rx!(r"(?<![\w.$€£-])(\d+(?:\.\d+)?)[kK](?!\w)"), &s, "$1 thousand");
    s = sub(rx!(r"(?<![\w.$€£-])(64|128|256|512|768|1024|2048|4096)M(?![\w/])"), &s, "$1 megabytes");
    s = sub(rx!(r"(?<![\w.$€£-])(\d+(?:\.\d+)?)M(?![\w/])"), &s, "$1 million");
    s = sub(rx!(r"(?<![\w.$€£-])(\d{2,}|[16-9])G(?![\w/])"), &s, "$1 gigabytes");
    s = sub(rx!(r"(?<![\w.$€£-])(\d+(?:\.\d+)?)(?:bn|B(?= (?:people|users|parameters|params|tokens|rows|views|records|dollars|euros|years)\b)|(?<=\.\d)B)(?!\w)"), &s, "$1 billion");
    for (r, rep) in abbr() {
        s = sub(r, &s, rep);
    }
    s = sub_with(rx!(r"(?<![\w.:])(the )?([12]?\d|3[01])(?:st|nd|rd|th)?(?: of)? (January|February|March|April|May|June|July|August|September|October|November|December)\b(?! \d{1,2}\b)"), &s, |c| {
        let n = &c[2];
        let nth = match (n, n.as_bytes().last()) { ("11" | "12" | "13", _) => "th", (_, Some(b'1')) => "st", (_, Some(b'2')) => "nd", (_, Some(b'3')) => "rd", _ => "th" };
        format!("the {n}{nth} of {}", &c[3])
    });
    s = sub(rx!(r"[ \t]*(?:->|=>|→)[ \t]*"), &s, ", then ");
    s = sub(rx!("[\u{2190}-\u{21FF}]"), &s, " ");
    s = sub(rx!(r"[ \t]+&[ \t]+"), &s, " and ");
    s = sub(rx!(r"(?<=[\w)])[ \t]+\+[ \t]+(?=[\w(])"), &s, " plus ");
    s = sub(rx!(r"[ \t]+-{1,3}[ \t]+"), &s, " — ");
    s = sub(rx!(r"(?<![\w/])~[ \t]?(?=\d)"), &s, "about ");
    s = sub(rx!(r"(?i)\bversion v(?=\d)"), &s, "version ");
    s = sub(rx!(r"\bv(\d+(?:\.\d+)+)\b"), &s, "version $1");
    s = sub(rx!(r"\b((?:1[5-9]|20)\d\d)[ \t]?[–-][ \t]?(?=(?:1[5-9]|20)\d\d(?![\w-])|(?:1[3-9]|[2-9]\d)(?![\w-]))"), &s, "$1 to ");
    s = sub(rx!(r"(?i)((?:\)|\b(?:phone|call|tel|mobile|dial|number)):?[ \t]*\d{3})-(?=\d{4}(?![\d-]))"), &s, "$1 ");
    s = sub(rx!(r"(?<![\p{L}\d_.,-])(\d+(?:[.,]\d+)*)[ \t]?[–-][ \t]?(?=\d+(?:[ \t]?(?:%|[A-Za-z]))?(?![\d-]))(?<!\d-\d{2}-)(?<!\d{4}-)"), &s, "$1 to ");
    s = sub(rx!(r"(?<=[\w)])[ \t]+>=[ \t]+(?=[\w(])"), &s, " at least ");
    s = sub(rx!(r"(?<=[\w)])[ \t]+<=[ \t]+(?=[\w(])"), &s, " at most ");
    s = sub(rx!(r"(?<=[\w)])[ \t]+>[ \t]+(?=[\w(])"), &s, " greater than ");
    s = sub(rx!(r"(?<=[\w)])[ \t]+<[ \t]+(?=[\w(])"), &s, " less than ");
    s = sub(rx!(r"(?<=\d)[ \t]*[*×][ \t]*(?=\d)"), &s, " times ");
    s = sub(rx!(r"(?<=\w)[ \t]+=[ \t]+(?=\w)"), &s, " equals ");
    s = sub(rx!(r"\b([CF])#"), &s, "$1 sharp");
    s = sub(rx!(r"\bC\+\+"), &s, "C plus plus");
    s
}

/// Money before other numbers: "$5", "€12.99", "£3 million" are said the other way round.
fn money(s: String) -> String {
    let name = |sign: &str, one: bool| match (sign, one) {
        ("$" | "US$" | "USD", true) => ("dollar", "cent"), ("$" | "US$" | "USD", false) => ("dollars", "cents"),
        ("£" | "GBP", true) => ("pound", "penny"), ("£" | "GBP", false) => ("pounds", "pence"),
        ("¥", _) => ("yen", ""), (_, true) => ("euro", "cent"), _ => ("euros", "cents"),
    };
    let say = |sign: &str, n: &str, step: &str| {
        let bare = n.replace(',', "");
        if !step.is_empty() {
            return format!("{n} {} {}", step.to_lowercase(), name(sign, false).0);
        }
        match bare.split_once('.') {
            // (a price to the cent; $0.0011 is a number)
            Some((a, b)) if b.len() == 2 && !name(sign, false).1.is_empty() => {
                let (whole, cents) = (a.parse::<u64>().unwrap_or(0), b.parse::<u64>().unwrap_or(0));
                let big = n.rsplit_once('.').map_or(n, |x| x.0);
                match (whole, cents) {
                    (0, c) => format!("{c} {}", name(sign, c == 1).1),
                    (w, 0) => format!("{big} {}", name(sign, w == 1).0),
                    (w, c) => format!("{big} {} and {c} {}", name(sign, w == 1).0, name(sign, c == 1).1),
                }
            }
            _ => format!("{n} {}", name(sign, bare == "1").0),
        }
    };
    let s = sub_with(rx!(r"(?<![\w$])(US\$|\$|€|£|¥|USD |EUR |GBP )\s?(\d+(?:,\d{3})*(?:\.\d+)?)(?:\s?([Mm]illion|[Bb]illion|[Tt]rillion|thousand|[KkMmBbTt]n?)\b)?(?!\d)"), &s, |c| {
        let step = match c.get(3).map_or("", |m| m.as_str()) {
            "k" | "K" | "kn" | "Kn" => "thousand", "M" | "Mn" | "m" | "mn" => "million", "B" | "Bn" | "b" | "bn" => "billion",
            "T" | "Tn" | "t" | "tn" => "trillion", o => o,
        };
        say(c[1].trim(), &c[2], step)
    });
    sub_with(rx!(r"(?<![\w.,])(\d+(?:,\d{3})*(?:\.\d+)?)\s?(€|£|EUR|USD|GBP)(?!\w)"), &s, |c| say(&c[2], &c[1], ""))
}

/// Turn a chat reply into something worth listening to: blocks of whole
/// sentences, parted by line breaks.
pub fn clean(text: &str) -> String {
    clean_in(text, "en")
}

/// Formulas as somebody would say them; one too long for an ear is on the screen.
fn formulas(text: &str, lang: &str) -> String {
    use chuck_core::tex::{plain, said, told};
    told(text, |f, n| {
        let end = if f.alone { ".\n" } else { " " };
        match if lang == "en" { said(n) } else { Some(plain(n)).filter(|p| p.chars().count() <= 40) } {
            // (a letter is a letter: "a" is no word here)
            Some(t) => format!(" {}{end}", if lang == "en" { t.split(' ').map(|w| if w == "a" { "A" } else { w }).collect::<Vec<_>>().join(" ") } else { t }),
            None if lang == "en" => format!(" the formula on the screen{end}"),
            None => end.into(),
        }
    })
}

/// A block between two fences: as long a fence closes it, and one left open runs to the end.
const FENCE: &str = r"(?ms)^[ \t]*(`{3,}|~{3,})([^\n`]*)\n?(.*?)(?:^[ \t]*\1[ \t]*$|\z)";
/// A command longer than this isn't spelled out.
const COMMAND: usize = 90;

/// What stands between fences and is no code is read like everything else: a letter, a mail, a poem, a line or two to type.
fn fenced(text: &str, w: &Says) -> String {
    if !text.contains("```") && !text.contains("~~~") {
        return text.to_string();
    }
    sub_with(rx!(FENCE), text, |c| {
        let (kind, body) = (c[2].trim().to_lowercase(), c[3].trim_matches('\n'));
        let lines: Vec<&str> = body.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() {
            return "\n".into();
        }
        let plain = matches!(kind.as_str(), "" | "text" | "txt" | "plain" | "plaintext" | "md" | "markdown" | "mail" | "email" | "letter" | "message" | "note" | "poem");
        if plain && is_prose(&lines) {
            return format!("\n\n{}\n\n", body.lines().map(str::trim).collect::<Vec<_>>().join("\n"));
        }
        let typed = plain || matches!(kind.as_str(), "sh" | "bash" | "zsh" | "fish" | "shell" | "console" | "terminal" | "powershell" | "cmd");
        if typed && lines.len() <= 3 && lines.iter().all(|l| l.chars().count() <= COMMAND && l.chars().any(char::is_alphanumeric)) {
            let said: Vec<String> = lines.iter().map(|l| spelled(l.trim_start_matches(['$', '#', '>', ' ']), w).trim().to_string()).collect();
            return format!("\n\n{}.\n\n", said.join(".\n"));
        }
        c[0].to_string()
    })
}

/// Are these lines written for somebody to read, and not for a machine?
fn is_prose(lines: &[&str]) -> bool {
    let all = lines.join(" ");
    let (words, letters) = (all.split_whitespace().count(), all.chars().count());
    let plain = all.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace() || ".,;:!?'\"’‘“”„«»()-–—…€$%&#*/@".contains(*c)).count();
    words >= 5 && words >= 3 * lines.len() && plain * 100 >= letters * 97 && all.chars().find(|c| c.is_alphanumeric()).is_some_and(|c| !c.is_lowercase())
        && !lines.iter().any(|l| l.starts_with(['$', '>', '{', '}', '/', '<']) || l.ends_with(['{', ';', '\\', '=']))
        && lines.iter().any(|l| l.contains(['.', ',', '!', '?', ':']))
}

/// The same in the language of that code.
pub fn clean_in(text: &str, lang: &str) -> String {
    if lang == "sr" {
        return clean_in(&crate::other::latin(text), "hr");
    }
    let w = crate::other::says(lang);
    let text = text.replace('\r', "");
    // code blocks: a fence closes only with one as long (```` holds ```), and
    // one left open (a reply cut short) runs to the end
    let mut s = formulas(&crate::tables::read_out(&fenced(&text, w), lang), lang);
    if lang == "en" {
        // "run:" and then a block nobody reads out: it says where to look
        s = sub(rx!(r"(?i)\b(run|type|enter|use|try|paste|execute|with|do|add|is)( (?:this|these|it|the following))?[ \t]*[:：][*_]{0,2}[ \t]*(?=\n\s*(?:`{3,}|~{3,}))"), &s, "$1 what is on the screen.");
        s = sub(rx!(r"[ \t]*[:：][*_]{0,2}[ \t]*(?=\n\s*(?:`{3,}|~{3,}))"), &s, ": it's on the screen.");
    }
    // (nothing is passed over in silence: what isn't spelled out is named)
    let told = s.clone();
    s = sub_with(rx!(FENCE), &s, |c| if w.code.is_empty() || told[..c.get(0).map_or(0, |m| m.start())].trim_end().ends_with("on the screen.") { "\n".into() } else {
        if lang == "en" { return "\n\nThe code is on the screen.\n\n".into() }
        let mut l = w.code.chars();
        format!("\n\n{}{}.\n\n", l.next().map(|f| f.to_uppercase().to_string()).unwrap_or_default(), l.as_str())
    });
    s = sub(rx!(r"(?s)```.*?```"), &s, " ");
    s = sub_with(rx!(r"`([^`]*)`"), &s, |c| say_code(&c[1], w));
    s = unwrapped(crate::cited::uncited(&s));
    if lang == "en" {
        s = sub_with(rx!(r"(?<![\w+−–-])\+(\d+)[ ,/]*[−–-](\d+)(?![\w%.])"), &s, |c| went(&c[1], &c[2]));
        // (a line that begins with its own name is a sentence of its own: `Path: …`, and under it `Size: …`)
        s = sub(rx!(r"(?m)(?<=[\w)\x22'%])[ \t]*\n(?=[*_]{0,2}[A-Z][\w'-]*(?: [\w'-]+){0,3}:[*_]{0,2} )"), &s, ".\n");
    }
    s = sub(rx!(r"(?m)^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)+\|?\s*$"), &s, "");
    s = sub(rx!(r"(?m)^\s*\|.*\|\s*$"), &s, "");
    s = sub(rx!(r"(?m)^[ \t]*(?:-{3,}|\*{3,}|_{3,}|={3,})[ \t]*$"), &s, "");
    s = sub(rx!(r"(?m)^[ \t]*(?:>+[ \t]?|:[ \t]+)"), &s, "");
    s = sub(rx!(r"<((?:https?|ftp)://[^>\s]+)>"), &s, "$1");
    s = sub(rx!(r"!\[[^\]]*\]\([^)]*\)"), &s, " ");
    s = sub(rx!(r"\[([^\]]+)\]\([^)]*\)"), &s, "$1");
    s = sub_with(rx!(r"https?://\S+|www\.\S+"), &s, |c| {
        let tail = rx!(r"[.,;:!?)\]]*$").find(&c[0]).ok().flatten().map(|m| m.as_str().to_string()).unwrap_or_default();
        format!(" {}{tail} ", w.link)
    });
    s = sub_with(rx!(r"(?<![\w.])(?:~|\.{1,2})?(?:/[\w.+-]+){2,}/?"), &s, |c| {
        let end = if c[0].ends_with('.') { "." } else { "" };
        format!(" {}{end} ", c[0].trim_end_matches(['/', '.']).rsplit('/').next().unwrap_or(""))
    });
    s = sub(rx!(r"(?<![\w.])~/(?=[\w.])"), &s, "");
    s = sub(rx!("[\u{1F000}-\u{1FAFF}\u{2600}-\u{27BF}\u{FE0F}\u{200D}\u{2300}-\u{23FF}\u{2B00}-\u{2BFF}]"), &s, " ");
    // a checksum, a commit's or a device's whole number: nobody listens to forty letters
    s = sub_with(rx!(r"(?<![\w-])(?:[0-9a-fA-F]{8}-(?:[0-9a-fA-F]{4}-){3}[0-9a-fA-F]{12}|(?=[a-fA-F]*\d)(?=\d*[a-fA-F])[0-9a-fA-F]{16,}|(?=[\w+/-]*\d)(?=[\w+/-]*[A-Z])(?=[\w+/-]*[a-z])[\w+/-]{33,}={0,2})(?![\w-])"), &s, |_| w.code.into());
    s = blocks(&s);
    s = sub(rx!(r"\.{3,}|(?:\. ){2,}\."), &s, "…");
    s = if lang == "en" { english(s) } else {
        let s = sub(rx!(r"[ \t]*(?:->|=>|→)[ \t]*"), &s, ", ");
        let s = sub(rx!("[\u{2190}-\u{21FF}]"), &s, " ");
        sub(rx!(r"[ \t]+-{1,3}[ \t]+"), &s, " — ")
    };
    s = sub(rx!(r"(\*\*|__|~~)(.+?)\1"), &s, "$2");
    s = sub(rx!(r"(?<!\w)[*_](\S(?:.*?\S)?)[*_](?!\w)"), &s, "$1");
    s = if lang == "en" { say_inside(s) } else { crate::other::spoken(s, lang) };
    s = s.replace(['|', '_'], " ");
    s = sub(rx!(r"(?<!\w)[*#~`](?!\w)|[*`]+"), &s, " ");
    s = sub(rx!(r"[ \t]+(?=[.,!?;:)…])"), &s, "");
    s = sub(rx!(r"\([ \t]*\)|\[[ \t]*\]"), &s, "");
    s = sub(rx!(r"\([ \t]+"), &s, "(");
    s = sub(rx!(r"(?<=\w)\.(?=[,;])"), &s, "");
    s = sub(rx!(r"([.!?])[.,;:]+(?=[ \n]|$)"), &s, "$1");
    s = sub(rx!(r",(?:[ \t]*,)+"), &s, ",");
    s = sub(rx!(r"[ \t]+"), &s, " ");
    s = sub(rx!(r" ?\n ?"), &s, "\n");
    // a line of punctuation alone says nothing
    let lines: Vec<&str> = s.split('\n').map(|l| l.trim_start_matches([',', '.', ';', ' '])).map(|l| if l.chars().any(char::is_alphanumeric) { l } else { "" }).collect();
    sub(rx!(r"\n{3,}"), lines.join("\n").trim(), "\n\n")
}

/// Something to say in one breath, and the silence that belongs after it.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub text: String,
    /// Seconds, at normal speed.
    pub pause: f64,
    /// It ends in the middle of a sentence: what follows mustn't be late.
    pub mid: bool,
}

/// Between two sentences, two items, two paragraphs.
pub const SENTENCE: f64 = 0.42;
const ITEM: f64 = 0.55;
const PARAGRAPH: f64 = 0.8;

/// How long somebody pauses between these two sentences: longer after a long one, and before one. (rhythm.py does the
/// same within a piece.)
fn between(said: &str, next: &str) -> f64 {
    let share = |s: &str| (char_len(s) as f64 / 75.0).min(1.0);
    let last = sentences(said).last().copied().unwrap_or(said);
    let first = sentences(next).first().copied().unwrap_or(next);
    0.30 + 0.18 * share(last) + 0.12 * share(first) + if last.trim_end_matches(['"', '”', ')']).ends_with(['?', '…']) { 0.04 } else { 0.0 }
}
/// No sentence longer than this is said in one go (the model takes ~500 sounds).
const LONGEST: usize = 330;
/// Shorter than this, a line isn't said by itself.
const SHORT: usize = 28;
/// The first piece is kept short, so that speech starts soon.
const FIRST: usize = 110;

fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// Where a speaker would breathe in `s`, within `from..to` characters: after
/// a semicolon, colon or dash, else a comma, else before a joining word.
/// -> the byte where the second part starts, and the pause.
fn breath(s: &str, from: usize, to: usize) -> Option<(usize, f64)> {
    let at = |n: usize| s.char_indices().nth(n).map_or(s.len(), |(i, _)| i);
    let (from, to) = (at(from), at(to));
    let marks: [(&Regex, f64); 3] = [(rx!(r"[;:—][)”\x22]?\s+"), 0.3), (rx!(r",[)”\x22]?\s+(?!\d)"), 0.18),
                                     (rx!(r"\s+(?=(?:and|but|or|because|which|so|while|where|when|if|then|that)\s)"), 0.06)];
    marks.iter().find_map(|(r, pause)| {
        let ends: Vec<usize> = r.find_iter(s).flatten().map(|m| m.end()).filter(|e| *e > from && *e <= to && *e < s.len()).collect();
        ends.last().map(|e| (*e, *pause))
    })
}

/// A sentence that is too long, in parts of at most `most` characters.
fn part(s: &str, most: usize, out: &mut Vec<Piece>, pause: f64) {
    let mut s = s.trim();
    while char_len(s) > most {
        // not a crumb at either end
        let (cut, p) = breath(s, most / 4, most)
            .or_else(|| {
                let to = s.char_indices().nth(most).map_or(s.len(), |(i, _)| i);
                s[..to].rfind(' ').filter(|i| *i > 0).map(|i| (i + 1, 0.0))
            })
            .unwrap_or((s.char_indices().nth(most).map_or(s.len(), |(i, _)| i), 0.0));
        out.push(Piece { text: s[..cut].trim().to_string(), pause: p, mid: true });
        s = s[cut..].trim();
    }
    if !s.is_empty() {
        out.push(Piece { text: s.to_string(), pause, mid: false });
    }
}

fn sentences(block: &str) -> Vec<&str> {
    let (mut v, mut last) = (Vec::new(), 0);
    for m in rx!(r"(?<=[.!?…])[)”’\x22']*\s+|(?<=[。！？])").find_iter(block).flatten() {
        v.push(block[last..m.end()].trim());
        last = m.end();
    }
    v.push(block[last..].trim());
    v.retain(|s| s.chars().any(char::is_alphanumeric));
    v
}

/// A text that is made into a recording: there is no screen beside it to look at.
pub fn for_a_recording(text: &str, lang: &str) -> String {
    let s = sub(rx!(FENCE), &fenced(&text.replace('\r', ""), crate::other::says(lang)), "\n");
    let s = clean_in(&s, lang);
    if lang != "en" { return s }
    let s = s.replace(": it's on the screen.", ".").replace(" the formula on the screen", " a formula");
    sub(rx!(r"\n{3,}"), s.trim(), "\n\n")
}

/// Something said while at work, as short as one would say it with one's hands full: its first sentence (and the next one, when
/// both are short); of a long one, what stands before its first pause. Empty while that isn't written to its end yet (`done`:
/// nothing comes any more).
pub fn brief(text: &str, done: bool) -> String {
    let lang = crate::tongue::of(text).map_or("en", |l| l.0);
    let clean = clean_in(text, lang);
    let first = clean.split("\n").map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let more = clean.trim().len() > first.len();
    let mut ends: Vec<usize> = rx!(r#"[.!?…]["”')]?\s+"#).find_iter(first).flatten().filter(|m| {
        // (`e.g.`, `Dr.`, `3.` don't end one)
        let word = first[..m.start()].rsplit(char::is_whitespace).next().unwrap_or("");
        !word.contains('.') && !word.chars().all(|c| c.is_ascii_digit()) && !(word.chars().count() == 1 && word != "I")
            && !["dr", "mr", "mrs", "ms", "st", "vs", "etc", "approx", "no", "nr", "prof", "inc", "ca", "bzw", "npr", "tj"].contains(&word.to_lowercase().as_str())
    }).map(|m| m.start() + m.as_str().trim_end().len()).collect();
    if done || more { ends.push(first.len()) }
    let Some(&one) = ends.first() else { return String::new() };
    let end = ends.get(1).copied().filter(|two| *two <= 90).unwrap_or(one);
    let s = &first[..end];
    if s.chars().count() <= 150 {
        return s.trim_end_matches(':').to_string();
    }
    match rx!(r"[,;:]\s|\s[—–-]\s").find_iter(s).flatten().map(|m| m.start()).filter(|i| (40..=150).contains(i)).last() {
        Some(i) => format!("{}.", s[..i].trim_end()),
        None => s.to_string(),
    }
}

/// What [`clean`] made, in pieces to be said one after another. Sentences of
/// one paragraph are said together up to `together` characters (0: each on
/// its own): short ones sound better in company.
pub fn pieces(clean: &str, together: usize) -> Vec<Piece> {
    in_pieces(clean, together, true)
}

/// `soon`: somebody waits for the first of them, so it is a short one.
pub(crate) fn in_pieces(clean: &str, together: usize, soon: bool) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    // (a title of a word or two is said with what follows it: by itself it comes out clipped)
    let mut lines: Vec<String> = Vec::new();
    let mut short = false;
    for l in clean.split('\n') {
        if short && l.trim().is_empty() {
            continue;
        }
        match lines.last_mut() {
            Some(p) if short => {
                p.push(' ');
                p.push_str(l);
            }
            _ => lines.push(l.to_string()),
        }
        short = together > 0 && lines.last().is_some_and(|p| !p.trim().is_empty() && char_len(p.trim()) < SHORT);
    }
    for (i, block) in lines.iter().enumerate() {
        if block.trim().is_empty() {
            continue;
        }
        let after = if lines.get(i + 1).is_some_and(|l| l.trim().is_empty()) { PARAGRAPH } else { ITEM };
        let first_here = out.len();
        for s in sentences(block) {
            let len = char_len(s);
            if len > LONGEST {
                part(s, LONGEST, &mut out, SENTENCE);
                continue;
            }
            // the first ones stay short, each next one may be longer
            let room = match out.len() {
                _ if together > 0 && out[first_here..].last().is_some_and(|p| char_len(&p.text) < SHORT) => LONGEST,
                0 | 1 if soon => 60.min(together),
                2 if soon => 130.min(together),
                _ => together,
            };
            match out[first_here..].last_mut() {
                Some(p) if !p.mid && char_len(&p.text) + len < room => {
                    p.text.push(' ');
                    p.text.push_str(s);
                }
                _ => out.push(Piece { text: s.to_string(), pause: SENTENCE, mid: false }),
            }
        }
        if let Some(p) = out[first_here..].last_mut() {
            // "Here is what I did:" leads into what follows
            p.pause = if p.text.ends_with(':') { ITEM } else { after };
        }
    }
    for i in 1..out.len() {
        if !out[i - 1].mid && out[i - 1].pause == SENTENCE {
            out[i - 1].pause = between(&out[i - 1].text, &out[i].text);
        }
    }
    // a long first sentence: its first half is said while the rest is made
    if let Some(p) = out.first().filter(|p| soon && char_len(&p.text) > FIRST).cloned() {
        if let Some((cut, pause)) = breath(&p.text, 30, FIRST).filter(|(c, pause)| *pause > 0.1 && char_len(&p.text[*c..]) > 25) {
            out[0] = Piece { text: p.text[cut..].trim().to_string(), ..p.clone() };
            out.insert(0, Piece { text: p.text[..cut].trim().to_string(), pause, mid: true });
        }
    }
    if let Some(p) = out.last_mut() {
        p.pause = 0.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(s: &str) -> String {
        clean(s)
    }

    #[test]
    fn what_is_written_short_is_said_in_full() {
        let mut wrong: Vec<String> = Vec::new();
        for (written, want) in [
            ("Open `src/main.rs`, then node.js and github.com.", "Open main dot rs, then node dot js and github dot com."),
            ("Dr. Smith met Mr. Jones at 10:30, not 9:05 or 8:00.", "Doctor Smith met Mister Jones at 10 30, not 9 oh 5 or 8 o'clock."),
            ("The U.S. economy vs. the E.U.", "The U S economy versus the E U."),
            ("It is v16.0.0 now, from 3.5 at 192.168.1.1.", "It is version 16 point 0 point 0 now, from 3.5 at 192 dot 168 dot 1 dot 1."),
            ("Freed ~4 GB (e.g. caches) at 120 MB/s in 3ms.", "Freed about 4 gigabytes (for example caches) at 120 megabytes per second in 3 milliseconds."),
            ("Shoes, socks, etc. Then go.", "Shoes, socks, et cetera. Then go."),
            ("It takes 5-10 minutes - maybe more... we'll see.", "It takes 5 to 10 minutes — maybe more… we'll see."),
            ("Call J. Smith. Use plan B. Then stop.", "Call J Smith. Use plan B. Then stop."),
            ("See [the wiki](https://x.org/a) or https://example.com/a?b=1.", "See the wiki or the link."),
            ("Set KEY=value in ~/.config/app/settings.json.", "Set KEY=value in settings dot json."),
            ("a >= b, x < 5 and 5 * 3 = 15 in C#, snake_case too.", "a at least b, x less than 5 and 5 times 3 equals 15 in C sharp, snake case too."),
            ("On 2026-12-22 it ran at 2 p.m. and ended at 3 p.m. Fine.", "On December 22, 2026 it ran at 2 PM and ended at 3 PM. Fine."),
            ("It is 95°C, -5 °C outside, 2x faster at 1920x1080.", "It is 95 degrees Celsius, minus 5 degrees Celsius outside, 2 times faster at 1920 by 1080."),
            ("Add 1 1/2 cups and 3/4 of it; 614/614 tests passed, open 24/7.", "Add 1 and a half cups and 3 quarters of it; 614 out of 614 tests passed, open 24 7."),
            ("Sen. Smith has 10k followers.", "Senator Smith has 10 thousand followers."),
            ("They signed off on €193.3bn, then $5m and £2.5 million.", "They signed off on 193.3 billion euros, then 5 million dollars and 2.5 million pounds."),
            ("It has 28.1 GiB free, uses 6.2/16 GB and 1 GB of swap.", "It has 28.1 gigabytes free, uses 6.2 of 16 gigabytes and 1 gigabyte of swap."),
            ("Normal is <85 °C, >100 is bad, ≈1.3 yrs old, 11,432 hrs on.", "Normal is under 85 degrees Celsius, over 100 is bad, about 1.3 years old, 11,432 hours on."),
            ("From Jan 15 to 3 Mar, or on the 22 December 2026.", "From January 15 to the 3rd of March, or on the 22nd of December 2026."),
            ("It took 3h 20m, 5 min ago; a 450W supply, 12 km away, 1 kg.", "It took 3 hours 20 minutes, 5 minutes ago; a 450 watt supply, 12 kilometers away, 1 kilogram."),
            ("I saved `~/.config/faugus-launcher/games.json` and `~/.steam/steam/compatibilitytools.d/`.", "I saved games dot json and compatibilitytools dot d."),
            ("Then `rm -rf ~/.cache/pip ~/.cache/thumbnails` frees it, incl. the file(s) in ~/.cache.", "Then rm rf pip thumbnails frees it, including the files in dot cache."),
            ("16:9 at 60+ fps; Q&A with AT&T, N/A.", "16 to 9 at 60 or more frames a second; Q and A with A T and T, not available."),
            ("Run `pip install --upgrade some-long-package-name-here` then restart.", "Run pip install upgrade some long package name here then restart."),
            ("Version 2 (new) — read/write, TCP/IP.", "Version 2 (new) — read write, TCP IP."),
            ("Done! 🎉 It works ✅.", "Done! It works."),
            // years are no seconds, and seconds no years
            ("In the 1990s, the early '80s and 2020s; he is in his 40s or 50s.", "In the nineteen nineties, the early eighties and twenty twenties; he is in his forties or fifties."),
            ("It took 90s, the 30s timeout is 1800s.", "It took 90 seconds, the 30 second timeout is 1800 seconds."),
            ("x² + y² = z² on 100 m², 1 m² or 10 m³ at €9/m²; 10⁶ or 2^10.", "x squared plus y squared equals z squared on 100 square meters, 1 square meter or 10 cubic meters at 9 euros per square meter; 10 to the power of 6 or 2 to the power of 10."),
            ("The mayor said so.² Nobody knew³ in 2024⁴.", "The mayor said so. Nobody knew in 2024."),
            ("Use 2 \\* 3 \\= 6 and \\_this\\_\\.", "Use 2 times 3 equals 6 and this."),
            ("Press Ctrl+Shift+T, Ctrl-C, Ctrl+, or `Alt+F4`, then Esc.", "Press Control Shift T, Control C, Control comma or Alt F4, then Escape."),
            ("`/` is 91% full: `git add .`, then `cmake ..` and `rm *.log`.", "slash is 91% full: git add dot, then cmake dot dot and rm star dot log."),
            ("If `x == 1 && y != 2`, open C:\\Users\\me\\My Files\\a.txt.", "If x equals 1 and y is not 2, open a dot txt."),
            ("~~$10~~ $5 now, H~2~O and 10<sup>6</sup>, ==this== one.", "5 dollars now, H2O and 10 to the power of 6, this one."), ("- ~~Buy milk~~\n- Pay", "Buy milk.\nPay."),
            ("> [!NOTE]\n> Back it up.", "Note.\nBack it up."),
            ("<kbd>Ctrl</kbd>+<kbd>C</kbd> is <b>bold</b> &amp; x<sup>2</sup>.<br>Next.", "Control C is bold and x squared. Next."),
            ("Commit 6b9fb51a0c3d4e5f60718293a4b5c6d7e8f90123, id 550e8400-e29b-41d4-a716-446655440000.", "Commit the code shown, id the code shown."),
            ("Mail me@example.com about issue #42, #7 by @ana.", "Mail me at example dot com about issue 42, number 7 by ana."),
            ("Rocky IV, World War II and Henry VIII; an IV drip, the CLI, the part I wrote.", "Rocky 4, World War 2 and Henry the 8th; an IV drip, the CLI, the part I wrote."),
            ("It's $20/month, €9.99/mo. or $0.04/M tokens for 1.2M people with 512M.", "It's 20 dollars a month, 9 euros and 99 cents a month or 4 cents per million tokens for 1.2 million people with 512 megabytes."),
            ("Open Mon–Fri, 9–5, and Jan–Mar 2026; from 2019-2021. Mon amour.", "Open Monday to Friday, 9 to 5, and January to March 2026; from 2019 to 2021. Mon amour."),
            ("He's 5'11\", took ½ cup, 200 g and 0.5 L for 25 min., on a 27\" screen in 4K.", "He's 5 foot 11, took half a cup, 200 grams and 0.5 liters for 25 minutes, on a 27 inch screen in 4 K."),
            ("On 24.12.2026 or 12/24/2026, not 3/4/2026, at 50/50.", "On December 24, 2026 or December 24, 2026, not 3/4/2026, at 50 50."),
            ("It ran 0.6s at 3.5mm, 5 m/s, i7-12700K on Ubuntu 24.04.1; ±2%, √16.", "It ran 0.6 seconds at 3.5 millimeters, 5 meters per second, i7-12700K on Ubuntu 24 oh 4 1; plus or minus 2%, the square root of 16."),
            ("So \\(E = mc^2\\), and \\(x_1\\) is $\\frac{1}{2}$.", "So E equals m c squared, and x 1 is one half."),
            ("It is \\(ax^2 + b \\le 5\\):\n\n\\[\nx = \\begin{pmatrix} 1 \\\\ 2 \\end{pmatrix}\n\\]\n\nThen stop.", "It is A x squared plus b is at most 5:\n\nthe formula on the screen.\n\nThen stop."),
        ] {
            if said(written) != want {
                wrong.push(format!("{written}\n  {}\n  {want}", said(written)));
            }
        }
        assert!(wrong.is_empty(), "written, said, wanted:\n{}", wrong.join("\n"));
    }

    #[test]
    fn what_is_there_to_be_read_is_not_spelled_out() {
        for (t, is) in [("The commit is `a3f9c2e`.", "The commit is the code shown."), ("It says `{\"ok\": true, \"items\": []}`.", "It says the code shown."), ("It is kept in `localStorage`.", "It is kept in local Storage."),
                        ("The error is in `src/List.tsx:42`.", "The error is in List dot tsx, line 42."), ("I changed it (+12 −3).", "I changed it (12 lines added and 3 removed)."), ("That is `+1`.", "That is 1 line added."),
                        ("Name: Sam\nSize: 4 GB", "Name: Sam. Size: 4 gigabytes."), ("It is 5-3 now, and +5 to +10 degrees.", "It is 5 to 3 now, and +5 to +10 degrees."), ("Use `facade` and `decade`.", "Use facade and decade.")] {
            assert_eq!(clean(t), is, "{t}");
        }
    }

    #[test]
    fn a_reply_is_read_to_its_end() {
        // a letter between fences is there to be heard, and a line to type too; pages of code are named
        assert_eq!(clean("Here is the mail:\n\n```\nDear Ana,\n\nthe roof is done. Can you come on Friday?\n\nBest,\nSam\n```\n\nShall I send it?"),
            "Here is the mail:\n\nDear Ana,\n\nthe roof is done. Can you come on Friday?\n\nBest, Sam.\n\nShall I send it?");
        assert_eq!(clean("Type this:\n\n```bash\nsudo pacman -S gimp\n```\n\nThen open it."), "Type this:\n\nsudo pacman S gimp.\n\nThen open it.");
        assert_eq!(clean("I wrote it.\n\n```python\nimport os\nfor f in os.listdir():\n    print(f)\nprint(1)\n```\n\nIt works."), "I wrote it.\n\nThe code is on the screen.\n\nIt works.");
        assert_eq!(clean("```\n{\"a\": [1, 2], \"b\": {\"c\": true}}\n{\"a\": [1, 2]}\nx=1;\ny=2;\n```"), "The code is on the screen.");
        // every row of a table, however many there are and however wide it is
        let rows: String = (1..=30).map(|n| format!("| Item {n} | {n} | red | big | {n}0 | here | new |\n")).collect();
        let t = clean(&format!("The list:\n\n| Name | Count | Colour | Size | Price | Place | State |\n|---|---|---|---|---|---|---|\n{rows}\nThat is all."));
        assert!((1..=30).all(|n| t.contains(&format!("Item {n}: count {n}; colour, red"))) && t.ends_with("That is all.") && !t.contains("on the screen"), "{t}");
        // steps keep their numbers
        assert_eq!(clean("1. Open it\n2. Click **Save**"), "1: Open it.\n2: Click Save.");
        // and no word of a long reply is lost
        let long: Vec<String> = (0..400).map(|n| format!("Sentence number {n} tells of word{n}x and goes on for a while.")).collect();
        let t = clean(&long.join(" "));
        assert!((0..400).all(|n| t.contains(&format!("word{n}x"))));
    }

    #[test]
    fn where_it_is_from_is_not_read_out() {
        for (written, want) in [
            ("Prices fell to 3.2% ([BBC](https://bbc.com/x)).", "Prices fell to 3.2%."),
            ("Prices fell ([BBC](https://bbc.com/x), [Reuters](https://r.com/y)) in May.", "Prices fell in May."),
            ("Prices fell (BBC, Reuters). Rents rose (BBC, 3 hours ago).", "Prices fell. Rents rose."),
            ("Prices fell. [BBC News](https://bbc.com/x)", "Prices fell."),
            ("- **Prices fell** — BBC\n- Rents rose — [Reuters](https://r.com)", "Prices fell.\nRents rose."),
            ("It is so.[1] And so [2](https://x.org), and this¹ too.[3, 4]", "It is so. And so, and this too."),
            ("All good.\n\nSources: [BBC](https://bbc.com), [Reuters](https://r.com)", "All good."),
            ("All good.\n\n**Sources:**\n- [BBC: prices](https://bbc.com)\n- https://r.com/a\n\nAnything else?", "All good.\n\nAnything else?"),
            ("All good.\n\n## Sources\n1. [BBC](https://bbc.com)\n2. [CNN](https://cnn.com)", "All good."),
            ("Fell again (source: https://bbc.com/x).", "Fell again."),
            ("Fell (bbc.com, reuters.com).", "Fell."),
            ("3 people were hurt [AP](https://apnews.com/x).", "3 people were hurt."),
            ("It was first reported by [AP](https://apnews.com/x).", "It was first reported by AP."),
            // part of the sentence: it stays
            ("The BBC says so, and [Reuters](https://r.com) agrees.", "The BBC says so, and Reuters agrees."),
            ("The World Health Organization (WHO) says so.", "The World Health Organization (WHO) says so."),
            ("Sources of noise: the fan, the disk.", "Sources of noise: the fan, the disk."),
            ("The power source is fine.", "The power source is fine."),
            ("See [the guide](https://x.org) first.", "See the guide first."),
            ("Pick one (1 or 2), see step [3].", "Pick one (1 or 2), see step 3."),
        ] {
            assert_eq!(said(written), want, "{written:?}");
        }
    }

    #[test]
    fn every_line_ends_where_it_was_meant_to() {
        assert_eq!(said("## What I did\nThe disk was full because the package cache had never been\ncleaned since the install.\n\n**Freed**\n- Old packages\n- [x] Logs, 2 GB\n  and their copies\n1. First\n\n---\nAll good"),
            "What I did.\n\nThe disk was full because the package cache had never been cleaned since the install.\n\nFreed.\nOld packages.\nLogs, 2 gigabytes and their copies.\n1: First.\n\nAll good.");
        assert_eq!(said("Look:\n```python\nimport os\n```\n| a | b |\n|---|---|\n| 1 | 2 |\nThen stop."), "Look: it's on the screen.\n\n1: b 2.\n\nThen stop.");
        assert_eq!(said("To undo it, run:\n\n```bash\nx\n```\nThe sizes:\n\n| Folder | Size |\n|---|---|\n| Games | 40 GB |\n| Videos | — |\n"), "To undo it, run:\n\nx.\n\nThe sizes:\n\nGames: size 40 gigabytes.\nVideos.");
        let big = format!("The sizes:\n\n| Folder | Size |\n|---|---|\n{}", "| Games | 40 GB |\n".repeat(30));
        assert_eq!(said(&big), format!("The sizes:\n\n{}", ["Games: size 40 gigabytes."].iter().chain([&"Games: 40 gigabytes."; 29]).copied().collect::<Vec<_>>().join("\n")));
        assert_eq!(said("````md\n```python\nx\n```\n````\nAfter."), "The code is on the screen.\n\nAfter.");
        assert_eq!(said("Look:\n```python\nimport os"), "Look: it's on the screen.");
        for nothing in ["", "   ", "\n\n", "```\n```", "---", "🎉"] {
            assert_eq!(said(nothing), "", "{nothing:?}");
        }
    }

    #[test]
    fn it_pauses_at_the_end_of_a_sentence_and_nowhere_else() {
        let t = clean("Your disk was almost full because the package cache had never been cleaned since you installed the system. I removed the old packages. \
            That freed four gigabytes.\n\nEverything else looks healthy. The drive is fine.\n- One\n- Two");
        let p = pieces(&t, 200);
        let all: Vec<(&str, f64)> = p.iter().map(|p| (p.text.as_str(), (p.pause * 100.0).round() / 100.0)).collect();
        assert_eq!(all, [
            ("Your disk was almost full because the package cache had never been cleaned since you installed the system.", 0.52),
            ("I removed the old packages. That freed four gigabytes.", PARAGRAPH),
            ("Everything else looks healthy. The drive is fine.", ITEM), ("One. Two.", 0.0)]);
        let p = pieces("World.\n\nPrices fell again in May, for the third time.\nRents rose.", 200);
        assert_eq!(p.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["World. Prices fell again in May, for the third time.", "Rents rose."]);
        // each on its own, for an engine that doesn't pause between them by itself
        assert!(pieces(&t, 0).iter().all(|p| p.text.matches(". ").count() == 0));
    }

    #[test]
    fn a_very_long_sentence_breathes_at_a_comma() {
        let long = "When the update finished it restarted the printer service and the network manager, which had both been waiting for the new library since last week, \
            and it checked that every one of the shared folders could be reached again from the other computers in the house, because two of them had \
            been missing since the last time the power went out and nobody had noticed until the backup failed on Sunday night.";
        let p = pieces(&clean(long), 200);
        assert!(p.len() >= 3, "{p:?}");
        for x in &p[..p.len() - 1] {
            assert!(x.mid && x.text.ends_with(',') && x.pause > 0.1, "{x:?}");
        }
        assert_eq!(p.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" "), clean(long), "not a word lost");
        // no comma anywhere: at a space, without a pause
        let p = pieces(&"word ".repeat(200), 200);
        assert!(p.iter().all(|x| x.pause == 0.0 && char_len(&x.text) <= LONGEST), "{p:?}");
    }

    /// Any reply is cleaned and cut up without a panic, no word lost, every piece within its size.
    #[test]
    fn any_reply_is_spoken_in_pieces_that_fit() {
        const P: &[&str] = &["```", "```py\n", "\n", "\n\n", " ", "|", "| a | b |\n", "|---|---|\n", "**", "*", "_", "`", "#", "## ", "- ", "1. ", "> ",
            "[t](https://x.org)", "https://a.org/b?c=1", "/home/u/a/b/c.rs", "~/x", "->", "=>", "&", " >= ", " < ", "3*4", "C#", "v1.2.3", "Dr.", "U.S.",
            "e.g.", ".", "!", "?", ":", ";", ",", "é", "😀", "中文。", "\u{0}", "\u{200d}", "\r", "\t", "word", "Sentence one.", "10:30", "4 GB", "J.",
            "verylongwordwithoutanyspaces"];
        std::thread::scope(|s| for part in 0..4u64 {
        s.spawn(move || {
        let mut x = 0x9e3779b97f4a7c15u64 ^ (part << 40);
        let mut below = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n as u64) as usize };
        for i in 0..1500 {
            let n = below(40) + 1;
            let s: String = (0..n).map(|_| {
                let p = P[below(P.len())];
                if below(12) == 0 { p.repeat(below(50) + 1) } else { p.to_string() }
            }).collect();
            let c = std::panic::catch_unwind(|| clean(&s)).unwrap_or_else(|_| panic!("clean panicked on #{i}: {s:?}"));
            for together in [0, 200] {
                let ps = std::panic::catch_unwind(|| pieces(&c, together)).unwrap_or_else(|_| panic!("pieces panicked on #{i}: {c:?}"));
                assert!(ps.iter().all(|p| char_len(&p.text) <= LONGEST && !p.text.contains('\n') && !p.text.is_empty()), "#{i}: {ps:?}");
                let words = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
                assert_eq!(words(&ps.iter().map(|p| p.text.as_str()).collect::<String>()), words(&c), "#{i}: {c:?}");
            }
        }
        });
        });
    }

    #[test]
    fn a_word_on_the_way_is_short() {
        let b = |t: &str| brief(t, true);
        assert_eq!(b("I'll solve the Wordle now. The first guess is **crane**, since it has the letters that come up most, and after that I look at the colours."), "I'll solve the Wordle now.");
        assert_eq!(b("Good. The login works."), "Good. The login works.");
        assert_eq!(b("The build is broken because `main.rs` still calls the function that I removed a moment ago, so I'll put the call right, and then I'll run every test once more to see whether that was all of it."), "The build is broken because main dot rs still calls the function that I removed a moment ago, so I'll put the call right.");
        assert_eq!(b("Let me look at the logs:\n\n- the system's\n- the program's"), "Let me look at the logs");
        assert_eq!((brief("I'll look at", false).as_str(), brief("I'll look at the logs. Then", false).as_str()), ("", "I'll look at the logs."), "half a sentence isn't one yet");
        assert_eq!(b(""), "");
    }
}
