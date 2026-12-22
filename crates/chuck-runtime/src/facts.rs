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
static NOWADAYS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:latest|newest|most recent|current(?:ly)?|as of|right now|today|at the moment|these days)\b").unwrap());
static GONE_BY_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:no|not|n't|without|missing|deleted|removed|gone|never|would|could|should|e\.g\.|example|create|if you)\b|n’t\b").unwrap());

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
    /// May it look things up?
    pub has_web: bool,
    /// The last command that was to change something failed, and nothing has
    /// worked since: that command.
    pub failed: Option<&'a str>,
    /// The user's words that started the job.
    pub ask: &'a str,
    /// Folders a path in the answer may be meant from.
    pub places: Vec<PathBuf>,
}

/// What in `answer` nothing seen bears out, each as a line for the one who
/// wrote it. `dead`: which of these links lead nowhere (asked of the web).
pub fn doubts(answer: &str, seen: &Seen, dead: &dyn Fn(&[String]) -> Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let strange: Vec<String> = links(answer).into_iter().filter(|l| !seen.text.contains(l.trim_end_matches('/'))).take(8).collect();
    if !strange.is_empty() {
        let gone = dead(&strange);
        if !gone.is_empty() {
            out.push(format!("these links lead nowhere (tried just now), and nothing you read had them: {}. Find the real ones, or leave them out",
                             gone.join(" , ")));
        }
    }
    if !seen.used_tools {
        // (in answer to "what did you do?" the past is a fair subject)
        let supposed = |at: usize| answer[..at].trim_end().rsplit([' ', '\n']).next().is_some_and(|w| ["if", "when", "once", "after", "unless", "until",
            "whether", "before", "as"].contains(&w.to_lowercase().as_str()));
        if let Some(c) = CLAIM.captures_iter(answer).find(|c| !supposed(c.get(0).unwrap().start()) && !seen.ask.to_lowercase().contains("did you")) {
            out.push(format!("you wrote \"I {}\", but nothing has run or been read in this job: do it now with the tools, or don't say it", c[1].trim()));
        }
        if seen.has_web && !seen.used_web {
            if let Some(s) = of_today(answer) {
                out.push(format!("\"{}\" is something that changes, and you said it from memory: ```search``` it, and name the source",
                                 chuck_core::evidence::clip(s.trim(), 140)));
            }
        }
        return out;
    }
    if let Some(cmd) = seen.failed.filter(|_| !ADMITS.is_match(answer)) {
        out.push(format!("the last thing you ran to change something failed (`{}`), nothing has worked since, and the answer doesn't say so. Put it \
                          right, or tell the user what didn't work and why", chuck_core::evidence::clip(cmd, 120)));
    }
    let lost = missing_files(answer, seen);
    if !lost.is_empty() {
        out.push(format!("not on this computer, and not in anything you read: {}. Look for the real name, make it, or leave it out", lost.join(", ")));
    }
    let sums = unseen_numbers(answer, &[seen.text, seen.own]);
    if !sums.is_empty() {
        out.push(format!("these numbers are in nothing you ran or read: {}. If you worked them out in your head, compute them with a command; if you \
                          remember them, say so or look them up", sums.join(", ")));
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

/// Numbers worth a check (three digits that mean something, or more) that
/// are in nothing it saw, as they are or in other units.
fn unseen_numbers(answer: &str, seen: &[&str]) -> Vec<String> {
    let bare = CODE.replace_all(answer, " ");
    let bare = LINK.replace_all(&bare, " ");
    let bare = TICKED.replace_all(&bare, " ");
    let wanted: Vec<(String, f64, usize, f64)> = numbers(&bare).into_iter().filter(|(_, v, sig, _)| *sig >= 3 && !(1900.0..2101.0).contains(v)).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let known: Vec<f64> = seen.iter().flat_map(|s| numbers(s)).map(|(_, v, ..)| v).filter(|v| *v > 0.0).collect();
    let mut out: Vec<String> = Vec::new();
    for (said, v, _, place) in wanted {
        // as exact as it was written: 12.3 stands for 12.2 to 12.4 (rounded, or cut off)
        let slack = if place < 1.0 { place } else { place * 0.5 };
        let near = |k: f64, u: f64| (k / u - v).abs() <= (if u == 1.0 || slack > 0.0 { slack } else { 1.0 }) * 1.0001;
        let units = [1.0, 1e3, 1e6, 1e9, 1024.0, 1048576.0, 1073741824.0, 1e-3, 1.0 / 1024.0, 100.0, 0.01, 60.0, 3600.0];
        if !known.iter().any(|k| units.iter().any(|u| near(*k, *u))) && !out.contains(&said) {
            out.push(said);
        }
    }
    out.truncate(6);
    out
}

/// The numbers in a text: as written, their value, how many digits of it
/// mean something, and what the last of those stands for (12.3: a tenth).
fn numbers(text: &str) -> Vec<(String, f64, usize, f64)> {
    let b = text.as_bytes();
    NUMBER.find_iter(text).filter_map(|m| {
        // part of a name, a version, a date or a time
        let before = m.start().checked_sub(1).map(|i| b[i] as char);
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
        Seen { text, own: "", used_tools: used, used_web: false, has_web: true, failed: None, ask: "do it", places: vec![std::env::temp_dir()] }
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
            assert!(unseen_numbers(fine, &[s]).is_empty(), "{fine}: {:?}", unseen_numbers(fine, &[s]));
        }
        assert_eq!(unseen_numbers("Together 74,127 €, up 18.4 %.", &[s]), ["74,127", "18.4"]);
        assert!(unseen_numbers("`74127` in the file", &[s]).is_empty(), "what is quoted is its own");
    }
}
