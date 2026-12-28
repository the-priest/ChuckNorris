//! No fixing by guessing. A person who knows their trade reads the error,
//! finds what causes it, and makes the one change that calls for; a model
//! left alone tries one thing after another until something happens to work,
//! and leaves the rest of its tries behind. This keeps count of changes that
//! left the same trouble, and after two of them the next has to say its
//! cause, or wait until something new was learned.

use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// Something on the computer doesn't work and is to be put right (stricter
/// than a word like "don't" somewhere in the request).
static BROKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ix)\b(?:
      fix(?:es|ed|ing)?|repair\w*|broken|brok|crash\w*|troubleshoot\w*|diagnos\w*
    | not\ (?:working|starting|booting|opening|loading|connecting|charging|responding|showing\ up|detected|recogni[sz]ed)
    | (?:won['’]?t|(?:(?:does|do|did|is|are)n|can)['’]?t|cannot|can\ not|no\ longer|does\ not|will\ not)\ (?:\w+\ )?(?:
          work|start|boot|open|load|connect|launch|print|respond|charge|turn|wake|play|run|install|update|sync|log|mount|show|detect|recogni[sz]e|find)\w*
    | stop(?:s|ped)?\ (?:working|responding)|keeps?\ (?:\w+ing|failing)|freez\w*|froze(?:n)?|hangs?|stuck|lag(?:s|gy|ging)?|stutter\w*
    | (?:an?|the|this|these|some|get(?:ting)?|got|gives?|throws?|says?)\ (?:\w+\ ){0,2}errors?|error\ (?:message|code|\d+|when|while)|fail(?:s|ed|ing|ure)?
    | no\ (?:sound|audio|internet|wi-?fi|signal|picture|network|connection)|black\ screen|blue\ screen|something(?:['’]s|\ is)?\ (?:is\ )?wrong|what['’]?s\ wrong|problems?\ with
    )\b").expect("valid regex"));
/// The cause, said: in the words the prompt asks for, or a translation of them.
static CAUSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?im)^[\s>*_#-]*(?:root |the |die |la |le |il |a |o )?(?:cause|reason|ursache|grund|uzrok|razlog|causa|cause racine|motivo|przyczyna|příčina|oorzaak|orsak|årsag|syy|причина|原因|سبب|sebep|neden)\b?[*_]*\s*[:：][*_ ]*\S.{8,}").expect("valid regex"));
/// A line that says what went wrong.
static WRONG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:\w*error\w*|\w*exception|fail\w*|fatal|panicked|cannot|can['’]t|could ?n['’]?o?t|unable|not found|no such|denied|refused|invalid|undefined|unexpected|unrecogni[sz]ed|unknown|missing|conflict\w*|unmet|timed out|unreachable|unsupported|incompatible|not permitted|segfault|segmentation|killed|mismatch\w*)\b").expect("valid regex"));

pub fn broken(ask: &str) -> bool {
    BROKEN.is_match(ask)
}

/// Does this reply say what the cause is?
pub fn names_cause(reply: &str) -> bool {
    CAUSE.is_match(&chuck_tools::prose(reply, crate::exec::LEAD_TAGS))
}

/// Did it change anything on the computer?
pub fn altered(acts: &[String], results: &[String]) -> bool {
    static RAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^(?:RAN|TEST|ON [^`]*?) ?`(.*?)` → ").expect("valid regex"));
    acts.iter().any(|a| ["write ", "append ", "edit ", "patch", "push ", "rename ", "undo "].iter().any(|t| a.starts_with(t)))
        || results.iter().filter_map(|r| RAN.captures(r)).any(|c| alters(&c[1]))
}

/// Is this a command that changes something? A program run to see what it
/// says isn't one, though nobody can promise that it changes nothing.
pub fn alters(cmd: &str) -> bool {
    static CHANGES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[\s;&|(])(?:(?:rm|mv|cp|ln|touch|mkdir|rmdir|chmod|chown|install|kill|pkill|killall|tee|dd|patch|unzip|make|crontab|xdg-settings|update-\w+)\s|sed\s+(?:-\w+\s+)*-i|(?:npm|pnpm|yarn|pip3?|pipx|cargo|gem|go)\s+(?:i|ci|install|add|remove|uninstall|update|upgrade)\b|git\s+(?:checkout|apply|reset|pull|clone|stash|merge|restore)\b|(?:gsettings|dconf|xfconf-query|kwriteconfig\d?)\s+(?:set|write|reset|--)|systemctl\s+(?:--\w+\s+)*(?:start|stop|restart|reload|enable|disable|mask|unmask|daemon-reload|edit)\b)").expect("valid regex"));
    static NOWHERE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9&]?>{1,2}\s*(?:/dev/null|&\d)").expect("valid regex"));
    static INTO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?:^|\s)[0-9&]?>{1,2}\s*["']?[\w~./$]"#).expect("valid regex"));
    chuck_sandbox::root_word(cmd).is_some() || CHANGES.is_match(cmd) || chuck_tools::sql::changes(cmd) || INTO.is_match(&NOWHERE.replace_all(cmd, " "))
        || chuck_sandbox::about_the_computer(cmd).is_some_and(|w| w.starts_with("it installs"))
}

/// What came of one reply.
pub struct Turn<'a> {
    /// It changed something (files, the computer).
    pub changed: bool,
    /// A check of its own passed, with nothing changed since.
    pub verified: bool,
    /// What it did (`read a.rs`, `pc systemctl status x`).
    pub acts: &'a [String],
    /// What came back.
    pub results: &'a [String],
}

/// What the next reply is told, and whether its changes wait.
#[derive(Debug, PartialEq)]
pub enum Say {
    Nothing,
    /// Find the cause.
    Cause(String),
    /// The same trouble after change upon change: over, from the start.
    Over(String),
}

/// The same error after this many changes: another way altogether.
const ENOUGH: u32 = 7;

#[derive(Default)]
pub struct Guesses {
    /// Changes that left it failing, and those that left the very same
    /// error, since the last time it was told (or learned something).
    misses: u32,
    same: u32,
    /// The error, as it is compared, and how often it came back in all.
    error: String,
    seen_it: u32,
    /// Something was changed and nothing has checked it yet.
    unchecked: bool,
    /// What it has looked at.
    known: HashSet<String>,
    /// How often it was told to find the cause.
    told: u32,
    /// Changes wait: for the cause to be said, or for something new to be known.
    waits: Option<Wait>,
    /// Rounds of changes with nothing looked up, for a request about something broken.
    rounds: u32,
    nudged: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Wait {
    /// Nothing was looked at yet.
    Look,
    /// Two changes that didn't help.
    Cause,
    /// It said a cause, and that wasn't it: look it up.
    Research,
}

impl Guesses {
    /// A request about something broken on this computer: the first change waits for a look.
    pub fn about(ask: &str, computer: bool) -> Guesses {
        Guesses { waits: (computer && broken(ask)).then_some(Wait::Look), ..Guesses::default() }
    }

    /// May this reply change things? Some: what it hears for each change that waits.
    pub fn hold(&mut self, reply: &str) -> Option<Hold> {
        let w = self.waits?;
        if w != Wait::Research && names_cause(reply) {
            self.waits = None;
            return None;
        }
        Some(match w {
            Wait::Look => Hold { files: false, why: "[not done yet: nothing has shown what is wrong. First see it (what you looked at in this reply is \
                in these results), then say it in a line `Cause: <what is wrong> (<what shows it>)`, with the change it calls for]".into() },
            Wait::Cause => Hold { files: true, why: "[not done: the last two changes didn't help, and this one doesn't say why it would. Find the cause \
                first, then write it in a line `Cause: <what is wrong> (<what shows it>)` in the reply that makes the change]".into() },
            Wait::Research => Hold { files: true, why: "[not done: what you took for the cause wasn't it. First look it up (```search``` the exact error \
                with the program's name and version, ```fetch``` what answers it, or read the source of what fails), then make the change that \
                follows from what you found]".into() },
        })
    }

    /// One reply is over. `web`: can it look things up?
    pub fn turn(&mut self, t: &Turn, held: bool, trouble: bool, web: bool) -> Say {
        let asked_web = t.acts.iter().any(|a| ["search ", "fetch ", "browse ", "team", "review"].iter().any(|w| a.starts_with(w)));
        let new = t.acts.iter().filter(|a| looks(a) && self.known.insert(a.trim().to_lowercase())).count() > 0;
        let learned = asked_web || new;
        // a change waits for one reply at most twice in a row: a guard that could stop a job for good would be worse than a guess
        match self.waits {
            Some(Wait::Research) if web && !asked_web && !held => {}
            Some(_) if learned || held => self.waits = None,
            _ => {}
        }
        if asked_web {
            (self.misses, self.same, self.rounds) = (0, 0, 0);
        }
        if t.verified {
            (self.misses, self.same, self.seen_it, self.rounds, self.unchecked) = (0, 0, 0, 0, false);
            self.error.clear();
            return Say::Nothing;
        }
        self.unchecked |= t.changed;
        self.rounds += u32::from(t.changed);
        let Some((line, key)) = trouble_in(t.results).filter(|_| self.unchecked) else {
            // nothing failed, and still it goes on changing things
            if trouble && web && self.rounds >= 5 && !self.nudged {
                self.nudged = true;
                return Say::Cause("[five rounds of changes, and nothing was looked up. Is the cause certain? Then say it in a line `Cause: …` and finish. If \
                    not, stop changing things: ```search``` what you see, with the program's name and version, read what answers it, and take back \
                    what didn't help]".into());
            }
            return Say::Nothing;
        };
        self.unchecked = false;
        self.misses += 1;
        if key == self.error {
            self.same += 1;
            self.seen_it += 1;
        } else {
            (self.same, self.seen_it, self.error) = (1, 1, key);
        }
        if self.seen_it >= ENOUGH {
            let n = self.seen_it;
            *self = Guesses { known: std::mem::take(&mut self.known), ..Guesses::default() };
            return Say::Over(format!("{n} changes, and the same error each time: {line}"));
        }
        if self.same < 2 && self.misses < if trouble { 3 } else { 4 } {
            return Say::Nothing;
        }
        let n = self.misses;
        (self.misses, self.same) = (0, 0);
        self.told += 1;
        let again = self.told > 1;
        self.waits = Some(if again && web { Wait::Research } else { Wait::Cause });
        let same = self.seen_it >= 2;
        let what = if same { format!("{} changes, and it still ends in the same error: `{line}`", self.seen_it) } else {
            format!("{n} changes, and each time something fails (now: `{line}`)") };
        let look_up = if web { "; ```search``` its exact words with the program's name and version, and ```fetch``` what answers it (its docs, its issues, \
            people who had it)" } else { "; its manual (`man`, `--help`) and its source" };
        Say::Cause(format!("[{what}. Stop trying things: find the cause. {}Read what the error says and where it comes from: the code or the setting it \
            names, the log around it, which version is there{look_up}. Take back the changes that didn't help. Then, in one reply: a line \
            `Cause: <what is wrong> (<what shows it>)` and the one change it calls for, with its check. A change without that isn't run]",
            if again { "What you took for it wasn't it. " } else { "" }))
    }
}

/// Changes of a reply that wait, and what it hears for each.
#[derive(Clone, Debug)]
pub struct Hold {
    /// New files too, not only changes to what is there.
    pub files: bool,
    pub why: String,
}

/// Did this only look?
fn looks(act: &str) -> bool {
    let (tag, rest) = act.split_once(' ').unwrap_or((act, ""));
    match tag {
        "read" | "grep" | "glob" | "map" | "def" | "refs" | "find" | "look" | "check" | "screen" | "recall" | "search" | "fetch" | "browse" | "team" | "review"
            | "devices" | "skill" | "mail" | "calendar" | "hear" | "try" => true,
        "bash" | "sh" | "pc" => chuck_daemon::read_only_problem(rest, true).is_empty(),
        "bg" => rest.starts_with("log"),
        _ => false,
    }
}

/// The last thing that failed in these results: the line that says it, and
/// the same without what differs from one time to the next.
fn trouble_in(results: &[String]) -> Option<(String, String)> {
    static EXIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(?:RAN|TEST|ON) .*→ exit (\d+)").expect("valid regex"));
    if let Some(line) = results.iter().rev().find_map(|r| crate::trial::went_wrong(r)) {
        return Some((line.clone(), keyed(&line)));
    }
    let r = results.iter().rev().find(|r| EXIT.captures(r).is_some_and(|c| &c[1] != "0"))?;
    let c = EXIT.captures(r)?;
    let body = &r[c.get(0)?.end()..];
    let lines: Vec<&str> = body.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "(no output)" && !l.starts_with("· files changed")).collect();
    // (Python's own error is the last line of its traceback)
    let line = if body.contains("Traceback (most recent call last)") { lines.last() } else {
        lines.iter().find(|l| WRONG.is_match(l) && !l.starts_with("[")).or(lines.last())
    }.map_or_else(|| r.lines().next().unwrap_or("").to_string(), |l| l.to_string());
    let line = chuck_core::evidence::clip(&line.replace('`', "'"), 200);
    let key = keyed(&line);
    Some((line, key))
}

/// The same without what differs from one time to the next.
fn keyed(line: &str) -> String {
    static VARIES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"0x[0-9a-fA-F]+|(?:/[\w.@+-]+){2,}/?|\d+").expect("valid regex"));
    VARIES.replace_all(&line.to_lowercase(), "#").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(g: &mut Guesses, acts: &[&str], results: &[&str], changed: bool) -> Say {
        turn_of(g, acts, results, changed, true)
    }

    fn turn_of(g: &mut Guesses, acts: &[&str], results: &[&str], changed: bool, trouble: bool) -> Say {
        let acts: Vec<String> = acts.iter().map(|s| s.to_string()).collect();
        let results: Vec<String> = results.iter().map(|s| s.to_string()).collect();
        g.turn(&Turn { changed, verified: false, acts: &acts, results: &results }, false, trouble, true)
    }

    /// A game is changed and played again, and it crashes the same way each time: that isn't put right by trying.
    #[test]
    fn the_same_crash_after_each_change_calls_for_its_cause() {
        let crash = "WHAT EACH THING DID\nIT SAID\n   2.60 s  !! ERROR: null in hero.gd:41\nIT ENDED: it crashed (SIGSEGV), after 2.9 s";
        let mut g = Guesses::about("my game crashes, fix it", false);
        assert_eq!(turn(&mut g, &["edit hero.gd", "try again"], &["[changed hero.gd]", crash], true), Say::Nothing);
        assert!(matches!(turn(&mut g, &["edit hero.gd", "try again"], &["[changed hero.gd]", crash], true), Say::Cause(w) if w.contains("null in hero.gd")));
    }

    #[test]
    fn what_is_broken_and_what_only_sounds_like_it() {
        for yes in ["my wifi doesn't work", "fix the sound", "steam won't start, help", "i get an error when i open blender", "the printer is not printing, it says error 12",
                    "firefox keeps crashing", "why does my laptop freeze", "no sound after the update", "Cuphead crashes at start", "it can't connect to the server", "whats wrong with my pc"] {
            assert!(broken(yes), "{yes}");
        }
        for no in ["install steam, i don't have it", "make a page that doesn't use javascript", "sort my photos", "whats the news today", "write a letter to my landlord",
                   "what isn't in my downloads folder", "remind me friday"] {
            assert!(!broken(no), "{no}");
        }
    }

    #[test]
    fn running_it_again_to_see_is_not_a_change() {
        let ran = |c: &str| altered(&[], &[format!("RAN `{c}` → exit 1\nboom")]);
        for c in ["steam --reset 2>/dev/null", "python3 app.py --verbose 2>&1 | tail -20", "journalctl -b | grep -i err", "wine game.exe >/dev/null 2>&1; echo $?", "git status"] {
            assert!(!ran(c), "{c}");
        }
        for c in ["sudo modprobe snd_hda_intel", "rm -r ~/.cache/x", "echo 1 > ~/.config/a", "systemctl --user restart pipewire", "pip install foo", "flatpak install org.x", "sed -i s/a/b/ f",
                  "gsettings set org.gnome a b", "cd x && npm install"] {
            assert!(ran(c), "{c}");
        }
        assert!(altered(&["edit a.py".into()], &[]) && !altered(&["read a.py".into()], &[]));
    }

    #[test]
    fn two_misses_with_one_error_ask_for_the_cause() {
        let mut g = Guesses::default();
        let err = "RAN `npm start` → exit 1\nstarting on port 3000\nError: Cannot find module 'left-pad' at /home/a/x.js:12";
        let err2 = "RAN `npm start` → exit 1\nstarting on port 3001\nError: Cannot find module 'left-pad' at /home/a/x.js:15";
        assert_eq!(turn(&mut g, &["edit a.js"], &[err], true), Say::Nothing);
        assert!(g.hold("```edit a.js```").is_none());
        let Say::Cause(told) = turn(&mut g, &["edit a.js"], &[err2], true) else { panic!("not told") };
        assert!(told.contains("same error: `Error: Cannot find module 'left-pad'") && told.contains("```search```"), "{told}");
        // the next change waits, unless it says why
        assert!(g.hold("Let me try this.\n```write b.js\nx\n```").is_some_and(|h| h.files));
        assert!(g.hold("**Cause:** package.json names left-pad under devDependencies (npm ls shows it).\n```edit package.json\n```").is_none());
        // that wasn't it either: now it has to look it up, whatever it says
        assert_eq!(turn(&mut g, &["edit package.json"], &[err], true), Say::Nothing);
        let Say::Cause(told) = turn(&mut g, &["edit package.json"], &[err], true) else { panic!("not told") };
        assert!(told.contains("wasn't it"), "{told}");
        assert!(g.hold("Cause: it is surely the lockfile this time.\n```write x```").is_some());
        turn(&mut g, &["read package-lock.json"], &["..."], false);
        assert!(g.hold("Cause: it is surely the lockfile this time.\n```write x```").is_some(), "a file isn't the web");
        turn(&mut g, &["search cannot find module left-pad npm 10"], &["SEARCH …"], false);
        assert!(g.hold("```write x```").is_none(), "it knows something new");
    }

    #[test]
    fn a_guard_never_stops_a_job_for_good() {
        let mut g = Guesses::default();
        let err = "RAN `make` → exit 2\nmake: *** No rule to make target 'x'.  Stop.";
        turn(&mut g, &["edit a"], &[err], true);
        turn(&mut g, &["edit a"], &[err], true);
        assert!(g.hold("```edit a```").is_some());
        // its changes were held: the reply after that is free
        g.turn(&Turn { changed: false, verified: false, acts: &["edit a".into()], results: &[] }, true, true, true);
        assert!(g.hold("```edit a```").is_none());
        // and one error that outlives everything ends in a fresh start
        let mut over = false;
        for _ in 0..12 {
            over |= matches!(turn(&mut g, &["edit a"], &[err], true), Say::Over(_));
        }
        assert!(over);
    }

    #[test]
    fn getting_somewhere_is_not_guessing() {
        let mut g = Guesses::default();
        // error after error, each another one, then it passes
        for (i, e) in ["expected `;`", "cannot find value `x`", "mismatched types"].iter().enumerate() {
            assert_eq!(turn_of(&mut g, &["edit main.rs"], &[&format!("RAN `cargo test` → exit 101\nerror: {e}\n --> src/main.rs:{i}:4")], true, false), Say::Nothing, "{e}");
        }
        let ok = g.turn(&Turn { changed: true, verified: true, acts: &["edit main.rs".into()], results: &["RAN `cargo test` → exit 0\nok".into()] }, false, true, true);
        assert_eq!(ok, Say::Nothing);
        assert_eq!((g.misses, g.seen_it), (0, 0));
        // looking and failing (a file that isn't there, a grep that finds nothing) changes nothing
        for _ in 0..6 {
            assert_eq!(turn(&mut g, &["pc ls /nope"], &["RAN `ls /nope` → exit 2\nls: cannot access '/nope': No such file or directory"], false), Say::Nothing);
        }
    }

    #[test]
    fn the_first_change_waits_for_a_look_only_when_something_is_broken() {
        let mut g = Guesses::about("my sound doesn't work, fix it", true);
        assert!(g.hold("```pc\nsudo systemctl restart pipewire\n```").is_some_and(|h| !h.files));
        assert!(g.hold("Cause: pipewire isn't running (you say it stopped after the update).\n```pc\nsystemctl --user restart pipewire\n```").is_none());
        let mut g = Guesses::about("my sound doesn't work, fix it", true);
        turn(&mut g, &["pc systemctl --user status pipewire"], &["RAN `x` → exit 3\ninactive"], false);
        assert!(g.hold("```pc\nsystemctl --user start pipewire\n```").is_none());
        assert!(Guesses::about("install vlc", true).hold("```pc\nsudo apt install vlc\n```").is_none());
        assert!(Guesses::about("fix the failing tests", false).hold("```edit a```").is_none());
    }

    #[test]
    fn the_line_that_says_it() {
        let t = |s: &str| trouble_in(&[s.to_string()]).map(|t| t.0);
        assert_eq!(t("RAN `python3 a.py` → exit 1\nTraceback (most recent call last):\n  File \"a.py\", line 3\n    int('x')\nValueError: invalid literal for int()").unwrap(), "ValueError: invalid literal for int()");
        assert_eq!(t("RAN `sudo apt install foo` → exit 100\nReading package lists...\nE: Unable to locate package foo").unwrap(), "E: Unable to locate package foo");
        assert_eq!(t("RAN `x` → exit 0\nerror: none"), None);
        assert!(t("TEST `test -s a` → exit 1\n(no output)").unwrap().contains("test -s a"));
    }
}
