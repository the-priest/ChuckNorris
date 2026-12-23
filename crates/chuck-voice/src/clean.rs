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
    let code = code.trim();
    if code.is_empty() {
        return " ".into();
    }
    // a file is called by its name, an address is a link
    if rx!(r"^https?://\S+$").is_match(code).unwrap_or(false) {
        return format!(" {} ", w.link);
    }
    let code = if code.contains('/') && !code.contains(' ') { sub(rx!(r"^.*/(?=.)"), code.trim_end_matches('/'), "") } else { code.to_string() };
    if code.chars().count() > 32 || code.contains('\n') {
        // (words with a space between them that start small: a command)
        let cmd = rx!(r"^(?:\$ ?)?(?:\./)?[a-z][\w.-]*(?: |$)");
        return format!(" {} ", if cmd.is_match(&code).unwrap_or(false) { w.command } else { w.code });
    }
    format!(" {} ", sub(rx!(r"[-_=<>{}()\[\];$`\\|]+"), &code, " ").trim())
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
    (r"(?<=\d)\s?mins?\b(?:\.(?=\s+[a-z]))?", " minutes"), (r"(?<=\d)\s?h(?:rs?)?\b(?:\.(?=\s+[a-z]))?", " hours"),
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
    ("MHz", "megahertz"), ("mAh", "milliamp hours"), ("km/h", "kilometres an hour"), ("mph", "miles an hour"), ("fps", "frames a second"),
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
    s = sub_with(rx!(r"\b\d+(?:\.\d+){2,}\b"), &s, |c| c[0].replace('.', " point "));
    s = sub(rx!(r"(?<=[\p{L}\d_-])\.(?=\p{L}[\p{L}\d_-]|[a-z]\b|\d+\p{L})(?<!\b[A-Z]\.)"), &s, " dot ");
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
    s = sub_with(rx!(r"(?<=\d)(\+)?\s?(KiB|MiB|GiB|TiB|[KkMGT]B|Mbps|Gbps|[MG]bit/s|[MG]b/s|ms|[μµ]s|GHz|MHz|kHz|Hz|mAh|km/h|mph|fps|FPS|rpm|RPM|kWh|Wh|[kMG]W|W|V|km|cm|mm|nm|kg|mg|lbs?|oz|ft|m[lL]|dB|MP|s)(/s)?(?![\w/&'])"), &s, |c| {
        let said = UNITS.iter().find(|(u, _)| *u == &c[2]).map_or("", |(_, s)| s);
        format!("{} {said}{}", if c.get(1).is_some() { " or more" } else { "" }, if c.get(3).is_some() { " per second" } else { "" })
    });
    s = sub(rx!(r"(?<=\d)\+(?!\w)"), &s, " or more");
    s = sub(rx!(r"(?<![\d.,])(1 (?:kilobyte|megabyte|gigabyte|terabyte|millisecond|second|minute|hour|day|week|year|kilometer|centimeter|millimeter|kilogram|milligram|pound|ounce|milliliter|watt|volt|decibel|degree|time))s\b"), &s, "$1");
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
        let item = rx!(r"^(?:[-*+•]|\d{1,3}[.)])\s+(?:\[[ xX]\]\s*)?(.+)$").captures(line).ok().flatten().map(|c| c[1].to_string());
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

/// The abbreviations and signs of an English text.
fn english(mut s: String) -> String {
    // 2026-12-22 is December 22nd
    s = sub_with(rx!(r"(?<![\w-])(1\d{3}|20\d{2})-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])(?![\w-])(,?)"), &s, |c| {
        let n = |i: usize| c[i].parse::<usize>().unwrap_or(1);
        format!("{} {}, {}{}", MONTHS[n(2) - 1], n(3), &c[1], &c[4])
    });
    s = sub(rx!(r"\b24/7\b"), &s, "24 7");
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
    s = sub(rx!(r"(?<![\w.$€£])(\d+(?:\.\d+)?)[kK](?!\w)"), &s, "$1 thousand");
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
    s = sub(rx!(r"[ \t]+-{1,3}[ \t]+"), &s, " — ");
    s = sub(rx!(r"(?<![\w/])~[ \t]?(?=\d)"), &s, "about ");
    s = sub(rx!(r"(?i)\bversion v(?=\d)"), &s, "version ");
    s = sub(rx!(r"\bv(\d+(?:\.\d+)+)\b"), &s, "version $1");
    s = sub(rx!(r"(?<=\d)[ \t]?[–-][ \t]?(?=\d+(?:[ \t]?(?:%|[A-Za-z]))?(?![\d-]))(?<!\d-\d{2}-)(?<!\d{4}-)"), &s, " to ");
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

/// Who is meant by a name in brackets after a piece of news.
const PAPERS: &str = r"(?:(?:The )?(?:BBC(?: News| World)?|Reuters|AP(?: News)?|Associated Press|AFP|CNN|CNBC|(?:CBS|NBC|ABC|Fox|Sky|Yahoo|Google) News|CBS|NBC|ABC|NPR|PBS|Guardian|New York Times|NYT|Washington Post|WSJ|Wall Street Journal|Bloomberg|Al Jazeera|DW|Deutsche Welle|Politico|Axios|Euronews|France ?24|Financial Times|FT|Economist|Independent|Telegraph|Times|Spiegel|Der Spiegel|Tagesschau|Le Monde|El País|Forbes|Verge|Ars Technica|TechCrunch|Wired|Engadget|Phoronix|Wikipedia|ArchWiki|Arch Wiki|Reddit|Hacker News|HRT|N1|Index|Jutarnji|Večernji|24sata|B92|RTS)|(?:www\.)?[a-z\d-]+(?:\.[a-z\d-]+)*\.(?:com|org|net|co\.uk|io|gov|edu|eu|de|fr|es|it|hr|rs|ba|si|pl|nl|info|news|tv))";

/// Where something is from is for the eye: nobody reads "bracket, B B C,
/// bracket" out. Takes away the marks that only say so (the links after a
/// sentence, footnote numbers, a list of sources at the end); a name or a
/// link that is part of the sentence stays.
fn uncited(text: &str) -> String {
    const LINK: &str = r"(?:\[[^\]\n]*\]\([^)\n]*\)|<?https?://[^\s<>()\[\]]+>?)";
    const SOURCES: &str = r"(?i:sources?(?: used| and further reading)?|references?|citations?|further reading|read more|links|quellen?|fuentes?|fontes?|fonti|izvori?|bronn?en|źródła|zdroje|viri|källor|kilder|lähteet|források|surse|kaynaklar|джерела|источники|извори|出典|来源|參考)";
    static R: OnceLock<[Regex; 7]> = OnceLock::new();
    let r = R.get_or_init(|| [
        // footnotes: [1], [1, 2], [^1], [1](https://…), ¹
        re(r"(?:(?<=\S)[ \t]?|(?<=\s))\[\^?\d{1,2}(?:[ \t]*[,–-][ \t]*\^?\d{1,2})*\](?:\([^)\n]*\))?(?!:)|(?<=[\p{L}.,;!?\d])[¹⁴-⁹⁰]+|(?<=[\p{L}.,;!?])[²³]"),
        re(r"(?m)^[ \t]*\[\^?\d{1,2}\]:?[ \t].*$"),
        // the list at the end, with its title
        re(&format!(r"(?m)^[ \t]*(?:#{{1,6}}[ \t]*|[*_]{{1,3}})?{SOURCES}(?:[*_]{{0,3}}[ \t]*:?[*_]{{0,3}}[ \t]*#*[ \t]*$(?:\n[ \t]*(?:\n|(?:[-*+•]|\d{{1,2}}[.)])[ \t].*|\[.*|<?https?://.*|{PAPERS}.*))*|[*_]{{0,3}}:[*_]{{0,3}}[ \t].*$)")),
        // (BBC), ([BBC](https://…), [Reuters](https://…)), [via BBC, 3 hours ago]
        re(&format!(r"(?<!\])[ \t]*[(\[][ \t]*(?:(?:{SOURCES}|(?i:via|from|see|per))[: \t]+)?(?:[*_]{{0,2}}(?:{LINK}|{PAPERS})[*_]{{0,2}})(?:[ \t]*(?:,|;|/|&|·|\||\+|and|und|y|i|e|et)?[ \t]*[*_]{{0,2}}(?:{LINK}|{PAPERS})[*_]{{0,2}})*(?:[,;·]?[ \t]*(?:\d[^()\[\]\n]{{0,24}}|today|yesterday|(?:{m})[a-z]*\.?[ \t]+\d[^()\[\]\n]{{0,10}}))?[ \t]*[)\]](?!\()", m = "Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec")),
        // a link or a paper's name after the last sentence of a line, or after a dash
        re(&format!(r"(?m)(?:(?<=[.!?…])[ \t]+|[ \t]+[—–-]{{1,2}}[ \t]+|[ \t]*→[ \t]*)[*_]{{0,2}}(?:{SOURCES}:?[ \t]*)?(?:{LINK}|{PAPERS})(?:[ \t]*(?:,|;|/|&|·|\||and)?[ \t]*(?:{LINK}|{PAPERS}))*[*_]{{0,2}}\.?[ \t]*$")),
        // "Read more: https://…" within a line
        re(&format!(r"[ \t]*[(]?(?i:sources?|read more|more(?: here)?|details)[ \t]*:[ \t]*{LINK}(?:[ \t]*(?:,|;|·|and)?[ \t]*{LINK})*[)]?")),
        re(r"[ \t]*\(\s*\)"),
    ]);
    let mut s = text.to_string();
    for (i, r) in r.iter().enumerate() {
        s = sub(r, &s, if i == 0 || i > 2 { "" } else { "\n" });
    }
    // "3 people were hurt [AP](https://…).": a paper's name that isn't part of the sentence
    static NAMED: OnceLock<Regex> = OnceLock::new();
    let named = NAMED.get_or_init(|| re(&format!(r"(?m)([\p{{L}}\d%'’”\x22]+)([,:]?)(?:[ \t]+\[{PAPERS}\]\([^)\n]*\),?)+(?=[.!?]?[ \t]*$)")));
    const LEADS_ON: &[&str] = &["by", "from", "to", "on", "in", "at", "via", "the", "see", "and", "or", "with", "of", "per", "check", "read", "visit", "open", "is",
        "are", "was", "a", "an", "try", "use", "like", "as", "for", "than", "told", "called", "said", "says", "according"];
    sub_with(named, &s, |c| if !c[2].is_empty() || LEADS_ON.contains(&c[1].to_lowercase().as_str()) { c[0].to_string() } else { c[1].to_string() })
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

/// The same in the language of that code.
pub fn clean_in(text: &str, lang: &str) -> String {
    if lang == "sr" {
        return clean_in(&crate::other::latin(text), "hr");
    }
    let w = crate::other::says(lang);
    let text = text.replace('\r', "");
    // code blocks: a fence closes only with one as long (```` holds ```), and
    // one left open (a reply cut short) runs to the end
    let mut s = formulas(&text, lang);
    if lang == "en" {
        // "run:" and then a block nobody reads out: it says where to look
        s = sub(rx!(r"(?i)\b(run|type|enter|use|try|paste|execute|with|do|add|is)( (?:this|these|it|the following))?[ \t]*[:：][*_]{0,2}[ \t]*(?=\n\s*(?:`{3,}|~{3,}))"), &s, "$1 what is on the screen.");
        s = sub(rx!(r"[ \t]*[:：][*_]{0,2}[ \t]*(?=\n\s*(?:`{3,}|~{3,}|\|[^\n]*\|[ \t]*\n[ \t]*\|?[ \t]*:?-{3,}))"), &s, ": it's on the screen.");
    }
    s = sub(rx!(r"(?ms)^[ \t]*(`{3,}|~{3,}).*?(?:^[ \t]*\1[ \t]*$|\z)"), &s, "\n");
    s = sub(rx!(r"(?s)```.*?```"), &s, " ");
    s = sub_with(rx!(r"`([^`]*)`"), &s, |c| say_code(&c[1], w));
    s = uncited(&s);
    s = sub(rx!(r"(?m)^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)+\|?\s*$"), &s, "");
    s = sub(rx!(r"(?m)^\s*\|.*\|\s*$"), &s, "");
    s = sub(rx!(r"(?m)^[ \t]*(?:-{3,}|\*{3,}|_{3,}|={3,})[ \t]*$"), &s, "");
    s = sub(rx!(r"(?m)^[ \t]*>+[ \t]?"), &s, "");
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
const PARAGRAPH: f64 = 0.75;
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

/// What [`clean`] made, in pieces to be said one after another. Sentences of
/// one paragraph are said together up to `together` characters (0: each on
/// its own): short ones sound better in company.
pub fn pieces(clean: &str, together: usize) -> Vec<Piece> {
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
                0 | 1 => 60.min(together),
                2 => 130.min(together),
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
    // a long first sentence: its first half is said while the rest is made
    if let Some(p) = out.first().filter(|p| char_len(&p.text) > FIRST).cloned() {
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
            ("Then `rm -rf ~/.cache/pip ~/.cache/thumbnails` frees it, incl. the file(s) in ~/.cache.", "Then the command shown frees it, including the files in dot cache."),
            ("16:9 at 60+ fps; Q&A with AT&T, N/A.", "16 to 9 at 60 or more frames a second; Q and A with A T and T, not available."),
            ("Run `pip install --upgrade some-long-package-name-here` then restart.", "Run the command shown then restart."),
            ("Version 2 (new) — read/write, TCP/IP.", "Version 2 (new) — read write, TCP IP."),
            ("Done! 🎉 It works ✅.", "Done! It works."),
            ("So \\(E = mc^2\\), and \\(x_1\\) is $\\frac{1}{2}$.", "So E equals m c squared, and x 1 is one half."),
            ("It is \\(ax^2 + b \\le 5\\):\n\n\\[\nx = \\begin{pmatrix} 1 \\\\ 2 \\end{pmatrix}\n\\]\n\nThen stop.", "It is A x squared plus b is at most 5:\n\nthe formula on the screen.\n\nThen stop."),
        ] {
            assert_eq!(said(written), want, "{written:?}");
        }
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
            ("Pick one (1 or 2), see step [3].", "Pick one (1 or 2), see step."),
        ] {
            assert_eq!(said(written), want, "{written:?}");
        }
    }

    #[test]
    fn every_line_ends_where_it_was_meant_to() {
        assert_eq!(said("## What I did\nThe disk was full because the package cache had never been\ncleaned since the install.\n\n**Freed**\n- Old packages\n- [x] Logs, 2 GB\n  and their copies\n1. First\n\n---\nAll good"),
            "What I did.\n\nThe disk was full because the package cache had never been cleaned since the install.\n\nFreed.\nOld packages.\nLogs, 2 gigabytes and their copies.\nFirst.\n\nAll good.");
        assert_eq!(said("Look:\n```python\nimport os\n```\n| a | b |\n|---|---|\n| 1 | 2 |\nThen stop."), "Look: it's on the screen.\n\nThen stop.");
        assert_eq!(said("To undo it, run:\n\n```bash\nx\n```\nThe sizes:\n\n| a | b |\n|---|---|\n| 1 | 2 |\n"), "To undo it, run what is on the screen.\n\nThe sizes: it's on the screen.");
        assert_eq!(said("````md\n```python\nx\n```\n````\nAfter."), "After.");
        assert_eq!(said("Look:\n```python\nimport os"), "Look: it's on the screen.");
        for nothing in ["", "   ", "\n\n", "```\nx\n```", "---", "🎉"] {
            assert_eq!(said(nothing), "", "{nothing:?}");
        }
    }

    #[test]
    fn it_pauses_at_the_end_of_a_sentence_and_nowhere_else() {
        let t = clean("Your disk was almost full because the package cache had never been cleaned since you installed the system. I removed the old packages. \
            That freed four gigabytes.\n\nEverything else looks healthy. The drive is fine.\n- One\n- Two");
        let p = pieces(&t, 200);
        let all: Vec<(&str, f64)> = p.iter().map(|p| (p.text.as_str(), p.pause)).collect();
        assert_eq!(all, [
            ("Your disk was almost full because the package cache had never been cleaned since you installed the system.", SENTENCE),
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
}
