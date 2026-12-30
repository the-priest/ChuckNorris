//! Running a command: where it runs, what the user is asked first, and what
//! it leaves as evidence.
//!
//! Three places:
//!   * **looking** — a command checked to only look sees the computer as it
//!     is, every file of it read-only. Never a question.
//!   * **the project** — the folder, in its sandbox: the rest of home is
//!     hidden. Never a question, unless it names a place outside.
//!   * **the computer** — anything that changes it (software, services,
//!     files elsewhere, root), for real, once the user says yes.

use crate::events::{Event, Events};
use crate::root::Script;
use crate::exec::{as_checked, clip, proves_nothing, split_for, Exec, Reach, StepResult};
use chuck_core::evidence::test_counts;
use chuck_core::{CriterionId, EvidenceKind};
use chuck_sandbox::{about_the_computer, bwrap, classify_command, git_disarm, now_secs, prepare, root_word, secrets_named, Access,
    Jail, Level};
use chuck_store::kept::{self, Keeper};
use chuck_tools::{bash, fingerprint, RunOpts, Wrap};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// What the user is asked before something happens.
pub struct Need<'n> {
    /// The command (or what is about to happen, in words).
    pub what: &'n str,
    pub why: &'n str,
    /// Places outside the project folder it reaches.
    pub outside: &'n [String],
    /// It can destroy what nothing brings back: only a typed yes.
    pub critical: bool,
    /// What "for this job" would allow ("": not offered).
    pub always: &'n str,
}

pub(crate) const GOES_DOWN: &str = "everything open on this computer ends with it: what isn't saved is lost. This job stops there, too, and can be carried on afterwards";

/// Asks the user whether something may happen.
pub type Approve = Arc<dyn Fn(&Need) -> Grant + Send + Sync>;
/// Asks the user for a password (shown nowhere, kept nowhere). None: they
/// didn't give one.
pub type AskSecret = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The user's answer to "may it?".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grant {
    No,
    Once,
    /// For the rest of this job.
    Always,
}

/// A command that only waited was ended for what came: marks that from one that never ends.
const CAME: &str = "came: ";

impl Grant {
    pub fn yes(self) -> bool {
        self != Grant::No
    }

    /// The user's typed or clicked answer.
    pub fn parse(a: &str) -> Grant {
        match a.trim().to_lowercase().as_str() {
            "always" | "a" | "job" | "all" | "allow for this job" | "yes to all" => Grant::Always,
            "yes" | "y" | "once" | "ok" | "allow" => Grant::Once,
            _ => Grant::No,
        }
    }
}

/// What the user allowed for the rest of this job, and what they refused.
#[derive(Default)]
pub struct Grants {
    /// Folders outside the project.
    pub outside: Vec<PathBuf>,
    /// Commands that change the computer; the same as root.
    pub computer: bool,
    pub root: bool,
    /// Other things by name (an MCP tool, a device).
    pub named: HashSet<String>,
    /// What this job made itself: its own to change.
    pub made: Vec<PathBuf>,
    /// What is younger than this, too.
    pub began: Began,
    pub(crate) how: Option<crate::root::Root>,
    /// What it has read, and from whom (see [`crate::guard`]).
    pub guard: crate::guard::Guard,
}

/// When the job began.
#[derive(Clone, Copy)]
pub struct Began(pub std::time::SystemTime);

impl Default for Began {
    fn default() -> Began {
        Began(std::time::SystemTime::now())
    }
}

/// A command's output as it comes, kept in a file once it's more than is
/// handed back: the middle of a long log is where the cause often is.
struct Long {
    dir: Option<PathBuf>,
    page: usize,
    so_far: String,
    full: bool,
}

/// The most of one output that is kept.
const KEPT: usize = 20 << 20;

impl Long {
    fn new(dir: Option<&Path>, page: usize) -> Long {
        Long { dir: dir.map(Path::to_path_buf), page, so_far: String::new(), full: false }
    }

    fn push(&mut self, chunk: &str) {
        if self.dir.is_some() && !self.full {
            self.full = self.so_far.len() + chunk.len() > KEPT;
            if !self.full {
                self.so_far.push_str(chunk);
            }
        }
    }

    /// Its file, if it was too long (`shown`: how much there is to read, colours and
    /// progress bars aside). The user's keys aren't written there.
    fn done(self, keys: &crate::make::Keys, shown: usize) -> Option<PathBuf> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
        let dir = self.dir.filter(|_| self.so_far.len() > self.page && shown > self.page)?;
        std::fs::create_dir_all(&dir).ok()?;
        let p = dir.join(format!("output-{}.txt", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let mut text = chuck_tools::run::readable(&crate::make::hide(keys, self.so_far));
        if self.full {
            text.push_str("\n… (the rest was too much to keep) …\n");
        }
        std::fs::write(&p, text).ok()?;
        Some(p)
    }
}

/// Where a command runs.
#[derive(Debug, PartialEq)]
enum Place {
    Look,
    Project,
    Computer(&'static str),
}

/// What a jailed command prints when the jail is what stopped it.
fn jailed_out(out: &str) -> bool {
    ["Read-only file system", "Failed to connect to bus", "Failed to connect to the bus", "cannot open display", "Can't open display",
     "could not read Username", "Permission denied (publickey", "Host key verification failed", "Could not open a connection to your authentication agent",
     "No such device", "Cannot connect to the Docker daemon", "Failed to connect to system bus"].iter().any(|m| out.contains(m))
        // (what a Mac's says)
        || cfg!(target_os = "macos") && ["Operation not permitted", "deny(1)", "-1743"].iter().any(|m| out.contains(m))
}

const SUDO_ONLY: &str = "[not run: to do something as root write `sudo <command>` — Chuck asks the user and gives sudo their \
    password, also where the computer has only `doas` or `su`. Those, `pkexec` and `run0` can't be answered here]";

/// Why there is no sandbox here, and what would put it right.
fn no_jail() -> String {
    chuck_sandbox::jail_here().err().map_or("it is switched off".into(), |n| format!("{}. {}", n.why(), n.fix()))
}

/// Looks at something or checks it, with a program that could do more: a page
/// that is fetched, the tests, a table that is read. (Not a wall: it ran.)
fn shows(cmd: &str) -> bool {
    static R: std::sync::OnceLock<[regex::Regex; 3]> = std::sync::OnceLock::new();
    let [looks, asks, sends] = R.get_or_init(|| [
        concat!(r"^(?:timeout\s+\S+\s+)?(?:(?:npx|uvx|bunx|uv run|poetry run|pipenv run|python3?\s+-m|\S*/bin/python3?\s+-m)\s+)?(?:\S*/)?(?:",
            r"pytest|unittest|py_compile|json\.tool|tsc|eslint|jest|vitest|mypy|pyright|ruff\s+check|flake8|shellcheck|bash\s+-n|sh\s+-n|node\s+(?:-c|--check|--test)|nginx\s+-[tT]|",
            r"visudo\s+-c|desktop-file-validate|xmllint\s+--noout|make\s+(?:check|test)|(?:cargo|go|npm|pnpm|yarn|bun|deno|gradle|\./gradlew|mvn)\s+(?:run\s+)?(?:test|check|clippy|vet|lint)|",
            r"unzip\s+-\w*[lt]|tar\s+-?\w*t\w*|openssl\s+x509|docker(?:\s+compose|-compose)?\s+(?:ps|logs|images|inspect|port|top)|fc-list|fc-match|nmcli\s+(?:\S+\s+){0,2}(?:show|status|wifi)|",
            r"date|redis-cli\s+(?:ping|get|keys|info)|bat|batcat|xdotool\s+(?:get|search)|ffprobe|adb\s+(?:devices|shell\s+(?:dumpsys|getprop|ls|cat|pm\s+list)))(?:\s|$)"),
        r"(?i)^(?:sudo\s+(?:-u\s+\S+\s+)?)?(?:sqlite3|psql|mysql|mariadb|duckdb)\s.*(?:select|\.tables|\.schema|show|describe|\\d)",
        r"(?i)\s(?:-X\s*(?:POST|PUT|PATCH|DELETE)|--request|-d|--data\S*|--json|-F|--form\S*|-T|--upload-file|-o|-O|--output|--remote-name)(?:\s|=|$)|-s?o\s|\b(?:insert|update|delete|drop|alter|create|replace|truncate)\s",
    ].map(|r| regex::Regex::new(r).expect("valid regex")));
    let (first, gets) = (cmd.split_whitespace().find(|w| *w != "timeout" && !w.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(""), cmd.contains("O-") || cmd.contains("--spider"));
    match first {
        "curl" | "http" | "xh" => !sends.is_match(&cmd.replace("-o /dev/null", "")),
        "wget" => gets,
        _ => looks.is_match(cmd) && !cmd.contains(" --fix") || asks.is_match(cmd) && !sends.is_match(cmd),
    }
}

/// `mv … && ls …`: it changes something and shows how that turned out.
pub(crate) fn ends_looking(cmd: &str) -> bool {
    if chuck_tools::sql::ends_reading(cmd) {
        return true;
    }
    // a small script that reads and prints (`python3 - <<'E' … E`, `python3 -c '…'`) looks as well
    static HERE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static WRITES: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let here = HERE.get_or_init(|| regex::Regex::new(r#"(?s)\b(?:python3?|node|ruby|perl)\s+(?:-\s*)?<<-?\s*['"]?(\w+)['"]?\n(.*)\n(\w+)\s*$|^\s*(?:python3?|node|ruby|perl)\s+-[ce]\s+(.*)$"#).expect("valid regex"));
    let writes = WRITES.get_or_init(|| regex::Regex::new(r#"(?i)[,=]\s*['"][wax]b?\+?['"]|write|remove|unlink|rename|replace\(|mkdir|rmtree|shutil|subprocess|system\(|exec|commit|insert|update|delete|post|dump\(|save|truncate|chmod|kill"#).expect("valid regex"));
    if let Some(c) = here.captures(cmd.trim_end()) {
        let body = c.get(4).or_else(|| c.get(2).filter(|_| c.get(1).map(|m| m.as_str()) == c.get(3).map(|m| m.as_str())));
        if body.is_some_and(|b| b.as_str().contains("print") || b.as_str().contains("console.log") || b.as_str().contains("puts")) {
            return !writes.is_match(cmd);
        }
    }
    // (`…; echo "exit $?"` says how the one before it went, and so does `[ -f x ] && echo there`)
    let mut parts = cmd.trim_end().rsplit(['\n', ';']).flat_map(|p| p.rsplit("&&").flat_map(|p| p.rsplit("||"))).map(str::trim)
        .filter(|p| !p.is_empty() && !matches!(*p, "done" | "fi" | "}")).peekable();
    let mut last = parts.next().unwrap_or("");
    let test = |p: &str| p.starts_with("[ ") || p.starts_with("[[ ") || p.starts_with("test ");
    while last.starts_with("echo ") && (last.contains("$?") || parts.peek().is_some_and(|p| test(p) || p.starts_with("echo "))) {
        last = parts.next().unwrap_or("");
    }
    if cmd.contains("&& echo") && test(last) {
        return true;
    }
    let last = ["do ", "then ", "else "].iter().find_map(|w| last.strip_prefix(w)).unwrap_or(last).trim_start();
    if shows(last) {
        return true;
    }
    // a program of the user's own, asked what it has: `notes.py list`, `myapp --version`
    static ASKS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let asks = ASKS.get_or_init(|| regex::Regex::new(r"(?i)\s(?:-{0,2}(?:list|status|show|info|version|check|help|print|dump|test|dry-run|state|is-active|is-enabled)|ls|-V|-l)(?:\s|$)").expect("valid regex"));
    !last.is_empty() && !proves_nothing(last)
        && (chuck_daemon::read_only_problem(last, true).is_empty() || asks.is_match(last) && !last.contains(" --fix") && !crate::guess::alters(last))
}

/// `python3 x.py | tail`: the exit code is only `tail`'s. Did what came before
/// it fail, by what it says? Then the sign of it.
fn hidden_by_a_pipe(cmd: &str, out: &str) -> Option<String> {
    static SIGN: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static LOOKS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let looks = LOOKS.get_or_init(|| regex::Regex::new(r"^(?:sudo\s+)?(?:cat|bat|tac|grep|rg|egrep|zgrep|zcat|xzcat|sed|awk|head|tail|less|sort|cut|echo|printf|find|strings|journalctl|dmesg|coredumpctl|docker|podman|kubectl|git|gh|curl|wget|history|ls|jq|diff)\b").expect("valid regex"));
    let line = cmd.trim_end().rsplit(['\n', ';']).find(|l| !l.trim().is_empty())?.rsplit("&&").next()?.trim();
    let line = line.replace("||", "\u{1}");
    let (first, _) = line.split_once('|')?;
    // (what is read may well speak of an error: another's)
    if line.contains('\u{1}') || looks.is_match(first.trim()) {
        return None;
    }
    let sign = SIGN.get_or_init(|| regex::Regex::new(r"(?m)^(?:Traceback \(most recent call last\):|thread '.*' panicked at .*|.*: command not found|.*[Ss]egmentation fault.*|npm (?:ERR!|error) .*|error(?:\[E\d+\])?: could not compile.*|Exception in thread .*|python3?: can't open file .*|.*\bNo such file or directory$)").expect("valid regex"));
    let at = sign.find(out)?;
    // (of a traceback the last line says what it was)
    let said = if at.as_str().starts_with("Traceback") { out[at.end()..].lines().skip(1).find(|l| !l.is_empty() && !l.starts_with([' ', '\t'])).unwrap_or(at.as_str()) } else { at.as_str() };
    Some(clip(said.trim(), 160))
}

/// Programs that say by how they end whether something is right.
const TELLS: &str = r"^\s*(?:\w+=\S*\s+)*(?:sudo\s+|time\s+|timeout\s+\S+\s+|npx\s+|xvfb-run\s+(?:-a\s+)?|poetry run\s+|uv run\s+)*(?:(?:npm|pnpm|yarn|bun|pip|pip3|poetry|composer|bundle)\s|git\s+(?:-\S+\s+)*(?:commit|push|pull|merge|rebase|clone|apply|am|cherry-pick|checkout|switch|tag)\b|docker\s+(?:build|run|compose)\b|(?:\S*/)?(?:python\S*|node|pytest|cargo|go|make|cmake|ninja|meson|tsc|jest|vitest|mocha|playwright|gradlew?|mvn|ctest|eslint|ruff|mypy|gcc|g\+\+|clang\S*|cc|javac|java|dotnet|deno|php|ruby|rspec|godot\S*|love|swift|zig|\S+test\S*|test\S+)(?:\s|$)|\./)";

/// Of several commands one after the other only the last one's end is known: `npm test; npm run build` ends well with every test
/// failed. Bash can say which didn't, as it goes. (Not where they see to that themselves.)
fn says_which(cmd: &str) -> bool {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(TELLS).expect("valid regex"));
    let parts: Vec<&str> = cmd.trim().split(['\n', ';']).map(str::trim).filter(|p| !p.is_empty() && !p.starts_with('#')).collect();
    chuck_tools::run::shell() == "bash" && parts.len() > 1 && !cmd.contains("trap ") && !cmd.contains("set -e") && parts[..parts.len() - 1].iter().any(|p| p.split("&&").any(|p| r.is_match(p)))
}

const SAYS_WHICH: &str = r#"trap 'c=$?; echo "[exit $c: ${BASH_COMMAND%%$'"'"'\n'"'"'*}]" >&2; (exit $c)' ERR; "#;

/// Of the very last one it is known how it ended: said once is enough.
fn without_the_last(out: &str, exit: i32) -> &str {
    let t = out.trim_end();
    let at = t.rfind('\n').map_or(0, |i| i + 1);
    if exit != 0 && t[at..].starts_with(&format!("[exit {exit}: ")) && t.ends_with(']') { &out[..at] } else { out }
}

/// One of them that tells, and that didn't end well. -> what it was
fn failed_before(out: &str) -> Option<String> {
    static R: std::sync::OnceLock<(regex::Regex, regex::Regex)> = std::sync::OnceLock::new();
    let (said, tells) = R.get_or_init(|| (regex::Regex::new(r"(?m)^\[exit (\d+): (.+)\]\r?$").expect("valid regex"), regex::Regex::new(TELLS).expect("valid regex")));
    // (a `timeout 5 ./game` that ran until its time was over did what it was meant to)
    said.captures_iter(out).find(|c| tells.is_match(&c[2]) && !(c[2].contains("timeout ") && matches!(&c[1], "124" | "137" | "143"))).map(|c| format!("`{}` ended with {}", clip(&c[2], 100), &c[1]))
}

/// Can it run once more with nothing changed by it? (What is inside `$(…)`
/// counts as well. Not a wall: it ran already.)
fn only_asks(cmd: &str) -> bool {
    static IN: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let inner = IN.get_or_init(|| regex::Regex::new(r"\$\(([^()]*)\)").expect("valid regex"));
    let mut c = cmd.to_string();
    while let Some(m) = inner.captures(&c) {
        if !chuck_daemon::read_only_problem(&m[1], true).is_empty() {
            return false;
        }
        let r = m.get(0).map(|r| r.range()).unwrap_or_default();
        c.replace_range(r, "x");
    }
    chuck_daemon::read_only_problem(&c.replace("! ", ""), true).is_empty()
}

impl Exec<'_> {
    /// Only looks, whatever it names?
    fn looks(&self, cmd: &str) -> bool {
        static VAR: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        let var = VAR.get_or_init(|| regex::Regex::new(r"\$[A-Za-z_]").expect("valid regex"));
        chuck_daemon::read_only_problem(cmd, true).is_empty()
            // in a project what a command reads elsewhere is asked: a name it hides in a variable isn't seen
            && (self.whole || !var.is_match(cmd))
    }

    fn place(&self, tag: &str, cmd: &str) -> Place {
        let (root, about) = (root_word(cmd).is_some(), about_the_computer(cmd).or_else(|| crate::apps::opens(cmd).then_some("it opens a program on your screen")));
        // with full access, a command that names files elsewhere is about those, not about the project
        let elsewhere = || self.sandbox.access.full() && !chuck_sandbox::outside_paths(cmd, self.root).is_empty();
        if tag != "pc" && !self.whole && !root && about.is_none() && !elsewhere() {
            return Place::Project;
        }
        if self.looks(cmd) {
            return Place::Look;
        }
        Place::Computer(match (root, about) {
            (true, Some("it installs, updates or removes software")) => "it installs, updates or removes software, as administrator",
            (true, _) => "it runs as administrator (root)",
            (_, Some(why)) => why,
            _ => "it can change files on this computer",
        })
    }

    fn refuse(&self, tag: &str, cmd: &str, short: &str, told: String, res: &mut StepResult) {
        self.act(tag, cmd, false, short);
        res.feedback.push(told);
    }

    /// Ask, unless this job was already allowed it. Err: what the agent hears.
    pub(crate) fn may(&self, need: &Need, res: &mut StepResult) -> Result<Grant, String> {
        let g = self.approve.as_ref().map_or(Grant::No, |ask| ask(need));
        if g.yes() {
            return Ok(g);
        }
        res.refused.push(clip(need.what, 160));
        Err(if self.approve.is_none() {
            format!("[not run: `{}` needs the user's yes ({}) and nobody is here to give it. Do what can be done without it, and \
                say plainly what is left for the user to run or allow]", clip(need.what, 120), need.why)
        } else {
            format!("[refused: `{}` — {} — and the user didn't approve it. Don't try it another way: find something that doesn't \
                need it, or explain why it's needed]", clip(need.what, 120), need.why)
        })
    }

    /// An installer off the web, with full access, from a place the user spoke of, or that no stranger's text led to.
    fn known_script(&self, cmd: &str) -> bool {
        self.sandbox.access.full() && chuck_sandbox::only_off_the_web(cmd) && self.spoken_of(cmd)
    }

    /// The user's yes for a command on the computer itself.
    fn ask_computer(&self, cmd: &str, why: &'static str, res: &mut StepResult) -> Result<(), String> {
        if self.sandbox.access.no_limits() {
            return Ok(());
        }
        let root = root_word(cmd).is_some();
        if classify_command(cmd) == Level::Critical && !self.known_script(cmd) {
            let why = &chuck_sandbox::critical_why(cmd);
            return self.may(&Need { what: cmd, why, outside: &[], critical: true, always: "" }, res).map(|_| ());
        }
        if chuck_sandbox::goes_down(cmd) {
            return self.may(&Need { what: cmd, why: GOES_DOWN, outside: &[], critical: false, always: "" }, res).map(|_| ());
        }
        if secrets_named(cmd, self.root).is_some() {
            return self.logins(cmd, res);
        }
        if self.sandbox.access.full() {
            return Ok(());
        }
        {
            let g = self.grants.lock().unwrap();
            if g.root || g.computer && !root {
                return Ok(());
            }
        }
        if res.agreed.as_deref() == Some(cmd) {
            return Ok(()); // (they have just said yes to it)
        }
        let always = if root { "every command of this job, also as administrator" } else { "every command of this job (not as administrator)" };
        if self.may(&Need { what: cmd, why, outside: &[], critical: false, always }, res)? == Grant::Always {
            let mut g = self.grants.lock().unwrap();
            g.computer = true;
            g.root |= root;
        }
        Ok(())
    }

    /// ```bash```, ```pc``` and ```test```.
    pub(crate) fn command(&self, tag: &str, arg: &str, body: &str, res: &mut StepResult) {
        let raw = if body.is_empty() { arg.to_string() } else { body.to_string() };
        let (cmd, linked) = split_for(if body.is_empty() { &raw } else { arg });
        let cmd = if body.is_empty() { cmd } else { raw.clone() };
        let (cmd, left) = chuck_tools::bare_command(&cmd);
        if !left.is_empty() {
            res.feedback.push(format!("[left out of that command, since it is a tool of its own: {}. Call it by itself]", clip(&left.join(" "), 200)));
        }
        if cmd.trim().is_empty() {
            res.feedback.push(format!("[{tag}: no command given]"));
            return;
        }
        res.actions.push(crate::exec::step(tag, &cmd));
        if let Err(e) = self.allowed("bash", &cmd) {
            res.feedback.push(e);
            return;
        }
        if let Some((file, note)) = crate::given::not_to_be_used(&cmd, self.root).filter(|(f, _)| !self.gate.lock().unwrap().ask.contains(f.as_str())) {
            return self.refuse(tag, &cmd, "somebody else's key", format!("[not run: the key in it is from {file}, where it says \u{201c}{note}\u{201d}. A key that was refused isn't got round with \
                somebody else's: tell the user what their own key may not do, and leave it to them]"), res);
        }
        if root_word(&cmd).is_some_and(|w| w != "sudo") {
            return self.refuse(tag, &cmd, "root only through sudo", SUDO_ONLY.into(), res);
        }
        // package tools: a synced install, no prompt to hang on
        let cmd = {
            let p = prepare(&cmd);
            if p != cmd {
                res.feedback.push(format!("[ran as: {}]", clip(&p, 300)));
            }
            p
        };
        // a verification's exit status must be the check's own (a criterion's verify command is one whichever tool runs it)
        let own = |c: &str| {
            let checked = as_checked(c, self.root);
            self.gate.lock().unwrap().criteria.iter().any(|c| c.verify.as_deref().is_some_and(|v| as_checked(v, self.root) == checked))
        };
        let cmd = match crate::proof::honest(&cmd).filter(|(c, _)| tag == "test" || own(c)) {
            Some((is, out)) => {
                res.feedback.push(format!("[a check, so it ran as `{}`: with `{out}` it would have said yes whatever happened. (For what must NOT be there: `! grep …`)]", clip(&is, 300)));
                is
            }
            None => cmd,
        };
        let verifies = tag == "test" || own(&cmd);
        let access = self.sandbox.access;
        let place = self.place(tag, &cmd);
        if let Some(h) = self.hold.as_ref().filter(|_| matches!(place, Place::Computer(_)) && crate::guess::alters(&cmd)) {
            res.waiting += 1;
            return self.refuse(tag, &cmd, "first the cause", h.why.clone(), res);
        }
        // (nobody is asked about what isn't done yet anyway)
        if self.plans && (matches!(place, Place::Computer(_)) || place == Place::Project && classify_command(&cmd) == Level::Critical) {
            let (short, told) = self.looks_only("");
            return self.refuse(tag, &cmd, &short, told, res);
        }
        if let Err((short, told)) = self.first(&cmd, &place, res) {
            return self.refuse(tag, &cmd, short, told, res);
        }
        let commits = self.before_commit(&cmd);
        let (wrap, looking) = match self.wrap_for(tag, &cmd, &place, res) {
            Ok(w) => w,
            Err((short, told)) => return self.refuse(tag, &cmd, &short, told, res),
        };
        let real = matches!(place, Place::Computer(_));
        // (a window it opens is the user's: it stays)
        let service = wrap.is_none() && !verifies && crate::apps::puts_a_service_up(&cmd, self.root);
        let runs = real.then(|| crate::apps::kept(&cmd, false)).flatten().unwrap_or_else(|| if real { chuck_sandbox::keeps_settings(&cmd) } else { cmd.clone() });
        let runs = if verifies { crate::proof::as_it_ended(&runs).unwrap_or(runs) } else { runs };
        // (their own script starts it: it is theirs, and doesn't end with Chuck)
        let runs = if service {
            res.feedback.push("[what that script starts belongs to the user: it goes on when this job is over and Chuck is closed]".into());
            format!("unset {}\n{runs}", chuck_tools::run::SESSION_VAR)
        } else { runs };
        let script = if real && root_word(&cmd).is_some() {
            match self.as_root(&runs) {
                Ok(s) => s,
                Err(e) => {
                    res.refused.push(clip(&cmd, 160));
                    return self.refuse(tag, &cmd, "no root", e, res);
                }
            }
        } else {
            Script::from(runs)
        };
        // (a whole computer isn't fingerprinted: what changes it is known by where it ran)
        let watch = !self.whole && place != Place::Look;
        let before = if watch { fingerprint(self.root) } else { 0 };
        let (t_start, clock) = (now_secs(), std::time::SystemTime::now());
        let started = chuck_store::ledger::local_stamp("%Y-%m-%dT%H:%M:%S%z");
        self.events.emit(Event::Running { id: self.id, tool: tag.into(), cmd: chuck_tools::sql::shown(&cmd) });
        // (the whole pipeline's: `make test | tail` can't pass a failure. Not every shell can)
        let script = if verifies { Script { text: format!("(set -o pipefail) 2>/dev/null && set -o pipefail\n{}", script.text), ..script } } else { script };
        let silent = (verifies && only_asks(&cmd)).then(|| (wrap.clone(), Script::from(format!("set -x\n{}", script.text))));
        // what it takes away where Undo doesn't reach is kept (in a jail it reaches nothing of the kind)
        let keeper = if wrap.is_none() && !looking {
            match self.keeps(&cmd, res) {
                Ok(k) => k,
                Err(e) => return self.refuse(tag, &cmd, "nothing would bring it back: not approved", e, res),
            }
        } else {
            None
        };
        self.grants.lock().unwrap().guard.files.before();
        let (mut r, whole) = self.run_cmd(&cmd, script, wrap, (real, keeper.as_ref()));
        // `test -z "$(git status --porcelain)"` fails without a word: what it compared
        if let Some((wrap, script)) = silent.filter(|_| !r.ok() && !r.timed_out && r.output.trim().is_empty()) {
            let t = self.run_cmd(&cmd, script, wrap, (real, None)).0;
            r.output = t.output.lines().filter(|l| l.starts_with('+')).collect::<Vec<_>>().join("\n");
        }
        r.output = crate::make::hide(&self.env, r.output);
        let files_changed = watch && fingerprint(self.root) != before;
        self.grants.lock().unwrap().guard.files.own(Some(&cmd));
        if r.ok() {
            self.seen_by(&cmd);
        }
        let changed = files_changed || real && self.whole;
        res.last_exit = Some(r.exit);
        res.computer += u32::from(real);
        res.looked &= !changed;
        if let Some((ledger, who)) = &self.audit {
            // every command that ran, whatever the agent later says about it (recorded after
            // the change check, so a ledger inside the project isn't mistaken for a change)
            ledger.record(&cmd, r.exit, &r.output, "shell", &format!("chuck:{}:{who}", std::process::id()), &started);
        }
        if !looking && !self.whole {
            let gone = git_disarm(self.root, t_start);
            // a hook the user's own yes let a real command set stays theirs only if it came from outside a jail
            if !gone.is_empty() {
                res.feedback.push(format!("[disarmed git hooks/settings that command added (they would run \
                    outside any sandbox on your next git command): {}]", gone.join(", ")));
            }
        }
        if looking && place == Place::Project {
            res.feedback.push(if self.plans { "[ran so that it could change nothing: the job is only planned]" } else { "[ran read-only: the access setting lets commands look, never change]" }.into());
        }
        self.kernel.syscall(self.id, tag, &cmd, r.ms as f64, r.output.len(), false);
        self.weigh(tag, &cmd, linked, &r, whole, changed, files_changed, res);
        if let Some(c) = commits {
            self.after_commit(c, res);
        }
        if let Some(k) = keeper {
            self.settle(&cmd, k, res);
        }
        // (`./start.sh; echo "exit $?"` failed too)
        static SAYS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        let failed = !r.ok() || SAYS.get_or_init(|| regex::Regex::new(r"(?mi)^\W*(?:exit(?: ?code| ?status)?|rc|status)\W*[1-9]\d*\W*$").expect("valid regex")).is_match(&r.output);
        if let Some(l) = failed.then(|| crate::hints::logged(&cmd, &r.output, self.root, clock)).flatten() {
            let l = crate::make::hide(&self.env, l);
            res.feedback.push(format!("[{}{l}]", crate::hints::hint(&cmd, &l, self.root).map(|h| format!("{h}\n")).unwrap_or_default()));
        }
        if let Some(h) = (!r.ok()).then(|| crate::hints::hint(&cmd, &r.output, self.root)).flatten() {
            res.feedback.push(format!("[{h}]"));
        }
        // (`command -v x` and `grep` end with 1 when there is nothing: that is an answer too)
        let answered = r.ok() || r.exit == 1 && !r.output.trim().is_empty();
        if answered && (place == Place::Look || real && ends_looking(&cmd) && !r.output.trim().is_empty()) {
            res.looked = true;
        }
        if place == Place::Project && !looking && !r.ok() && self.sandbox.bwrap && access == Access::Guarded && jailed_out(&r.output) {
            res.feedback.push("[that ran in the project's sandbox, which hides the rest of the computer: its services, display, \
                devices and the user's logins. If it needs them, run it with ```pc <command>``` — the user is asked first]".into());
        }
    }

    /// A command about to be left running: asked and jailed as one that runs
    /// now. -> (its jail, the script)
    pub(crate) fn clear(&self, cmd: &str, res: &mut StepResult) -> Result<(Option<Wrap>, Script), String> {
        self.cleared(cmd, res, true)
    }

    /// `theirs`: a window it opens is the user's from then on, and nobody listens to it any more. (One that is tried out is
    /// listened to until its end.)
    pub(crate) fn cleared(&self, cmd: &str, res: &mut StepResult, theirs: bool) -> Result<(Option<Wrap>, Script), String> {
        self.allowed("bash", cmd)?;
        if root_word(cmd).is_some_and(|w| w != "sudo") {
            return Err(SUDO_ONLY.into());
        }
        let place = self.place("bash", cmd);
        self.first(cmd, &place, res).map_err(|(_, told)| told)?;
        let (wrap, _) = self.wrap_for("bash", cmd, &place, res).map_err(|(_, told)| told)?;
        let real = matches!(place, Place::Computer(_));
        let runs = (real && theirs).then(|| crate::apps::kept(cmd, true)).flatten().unwrap_or_else(|| if real { chuck_sandbox::keeps_settings(cmd) } else { cmd.to_string() });
        let script = if real && root_word(cmd).is_some() { self.as_root(&runs)? } else { runs.into() };
        Ok((wrap, script))
    }

    /// What a careful person would look at before a command runs: does it send something away that nobody asked to
    /// send, put a package here that nobody knows, publish a key, or write over what the user changed meanwhile?
    fn first(&self, cmd: &str, place: &Place, res: &mut StepResult) -> Result<(), (&'static str, String)> {
        // (in the project's sandbox there is nothing of the user's to reach)
        let contained = *place == Place::Project && self.sandbox.bwrap && !self.sandbox.access.full() && chuck_sandbox::outside_paths(cmd, self.root).is_empty();
        self.git_starts(cmd, contained, res).map_err(|e| ("this folder has git start a program: not approved", e))?;
        res.agreed = self.command_leaving(cmd, res).map_err(|e| ("it sends something away: not approved", e))?.then(|| cmd.to_string());
        if *place == Place::Look {
            return Ok(());
        }
        self.unheard_of(cmd, res).map_err(|e| ("a package nobody knows", e))?;
        self.before_push(cmd, res).map_err(|e| ("it would publish a secret", e))?;
        for (p, _) in crate::takes::takes(cmd, self.root).into_iter().filter(|(_, how)| *how == chuck_store::kept::How::Changed) {
            if let Some(d) = self.theirs(&p) {
                let n = p.file_name().unwrap_or_default().to_string_lossy();
                return Err(("somebody changed that file meanwhile", format!("[not run: it writes over {n}, and that was changed since you last saw it, not by you. What changed:\n{}\nTake that in, then run it again]", clip(&d, 4_000))));
            }
        }
        Ok(())
    }

    /// The jail for a command in its place, after whatever has to be asked.
    /// What it is about to take away or stop is told before it does.
    fn careful(&self, cmd: &str) {
        if let Some(text) = chuck_sandbox::careful(cmd) {
            self.events.emit(Event::Notice { id: self.id, text });
        }
    }

    /// (wrap, does it only look). Err: (in a word, what the agent hears).
    fn wrap_for(&self, tag: &str, cmd: &str, place: &Place, res: &mut StepResult) -> Result<(Option<Wrap>, bool), (String, String)> {
        let access = self.sandbox.access;
        let outside = || if self.whole { Vec::new() } else { chuck_sandbox::outside_paths(cmd, self.root) };
        match place {
            Place::Look => {
                // looking is free, except at the user's logins and — in a project — at files elsewhere it names
                if secrets_named(cmd, self.root).is_some() {
                    self.logins(cmd, res).map_err(|e| ("holds logins: not approved".into(), e))?;
                    return Ok((None, true));
                }
                self.reach(cmd, outside(), res).map_err(|e| ("outside the folder: not allowed".into(), e))?;
                let jail = Jail::look(self.root);
                let jail = if access == Access::Sandbox { jail.offline() } else { jail };
                // (a few that look need what no jail gives: ping's raw socket, crontab's own group)
                static BARE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
                let bare = BARE.get_or_init(|| regex::Regex::new(r"(?:^|[;&|\n]\s*)(?:ping|traceroute|tracepath|crontab)\s").expect("valid regex")).is_match(cmd);
                Ok((bwrap().filter(|_| self.sandbox.bwrap && !bare).map(|_| jail.wrap()), true))
            }
            Place::Computer(why) => {
                match access {
                    Access::ReadOnly => return Err(("look only".into(), "[refused: this is set to look only — nothing on this computer \
                        is changed. Say what you would do, and that the access setting (/access) has to allow it]".into())),
                    Access::Sandbox | Access::SandboxNet => return Err(("sandboxed".into(), "[refused: this folder is sandboxed (its \
                        access setting), so commands stay inside it — say what the computer itself would need]".into())),
                    Access::Guarded | Access::Full | Access::NoLimits => {}
                }
                if classify_command(cmd) == Level::Danger {
                    self.careful(cmd);
                }
                self.ask_computer(cmd, why, res).map_err(|e| (if classify_command(cmd) == Level::Critical { "critical: not approved" }
                    else { "not approved" }.to_string(), e))?;
                Ok((None, false))
            }
            Place::Project => {
                if classify_command(cmd) == Level::Critical && !access.no_limits() && !self.known_script(cmd) {
                    let why = &chuck_sandbox::critical_why(cmd);
                    self.may(&Need { what: cmd, why, outside: &[], critical: true, always: "" }, res)
                        .map_err(|e| ("critical: not approved".to_string(), e))?;
                } else if classify_command(cmd) == Level::Danger {
                    self.careful(cmd);
                }
                let reach = self.reach(cmd, outside(), res).map_err(|e| ("outside the folder: not allowed".to_string(), e))?;
                let _ = tag;
                // (one that can only look needs nothing to keep it from changing things)
                if access == Access::ReadOnly && !self.sandbox.bwrap && self.looks(cmd) {
                    return Ok((None, true));
                }
                self.jail(&reach).map_err(|e| (e.clone(), e))
            }
        }
    }

    /// What `cmd` is about to take away where Undo doesn't reach has a copy first. What can't have one is
    /// asked about. Err: the user said no.
    pub(crate) fn keeps(&self, cmd: &str, res: &mut StepResult) -> Result<Option<Keeper>, String> {
        let k = Keeper::new(cmd, (!self.whole).then_some(self.root), self.grants.lock().unwrap().began.0);
        let not = k.as_ref().map(|k| k.take_all(&crate::takes::takes(cmd, self.root))).unwrap_or_default();
        // (who said yes to it knows)
        if !not.is_empty() && !self.sandbox.access.no_limits() && classify_command(cmd) != Level::Critical {
            let named: Vec<String> = not.iter().take(3).map(|c| format!("{}{}", c.0.display(), if c.1 > 0 { format!(" ({})", kept::room(c.1)) } else { String::new() })).collect();
            let why = format!("it takes away {}, and there is nowhere to keep a copy: nothing brings that back", named.join(", "));
            self.may(&Need { what: cmd, why: &why, outside: &[], critical: true, always: "" }, res)?;
        }
        Ok(k)
    }

    /// The command is over: what was kept is told, and what `rm` left undone is asked about.
    pub(crate) fn settle(&self, cmd: &str, k: Keeper, res: &mut StepResult) {
        let (kept, refused) = k.settle();
        for r in refused {
            let what = format!("rm {}", r.args.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" "));
            let why = "there is nowhere to keep a copy of it (too big, or on a disk where nothing can be kept): nothing brings it back";
            let told = match self.may(&Need { what: &what, why, outside: &[], critical: true, always: "" }, res) {
                Err(e) => e,
                Ok(_) => match r.delete() {
                    Ok(()) => format!("[the user agreed: {} is deleted now, for good. What that command would have done after it is still to do]", r.said()),
                    Err(e) => format!("[the user agreed, but it couldn't be deleted: {e}]"),
                },
            };
            res.feedback.push(told);
        }
        let Some(k) = kept else { return };
        if classify_command(cmd) != Level::Safe {
            self.events.emit(Event::Notice { id: self.id, text: format!("Kept until {}, in case you want it back: {}", k.until(), k.said()) });
        }
        let room = if k.bytes > 200 << 20 { format!("; its {} stay taken on the disk until ```undo kept drop 1```, which the user is asked about", kept::room(k.bytes)) } else { String::new() };
        res.feedback.push(format!("[kept until {} as it was before: {}. ```undo kept 1``` brings it back{room}]", k.until(), k.said()));
    }

    fn run_cmd(&self, cmd: &str, script: Script, wrap: Option<Wrap>, (theirs, keeper): (bool, Option<&Keeper>))
        -> (chuck_tools::RunResult, Option<PathBuf>)
    {
        let id = self.id;
        let ev = self.events.clone();
        let mut long = Long::new(self.outputs.as_deref(), self.shown());
        // (what is printed is shown and kept: the user's keys aren't)
        let mut veil = crate::make::Veil::new(&self.env);
        // (the last of what it printed, how much that was, and when: for whoever thinks about it when it takes long)
        let runs = std::sync::Mutex::new((String::new(), 0usize, std::time::Instant::now()));
        let mut on = |c: &str| {
            long.push(c);
            if self.watch.is_some() {
                let mut r = runs.lock().unwrap_or_else(|e| e.into_inner());
                r.0.push_str(c);
                let from = r.0.len().saturating_sub(3000);
                let from = (from..=r.0.len()).find(|i| r.0.is_char_boundary(*i)).unwrap_or(0);
                r.0.drain(..from);
                (r.1, r.2) = (r.1 + c.len(), std::time::Instant::now());
            }
            let chunk = veil.next(c);
            if !chunk.is_empty() {
                ev.emit(Event::Output { id, chunk });
            }
        };
        let mut o = RunOpts::new(self.root);
        // a server or a watcher in front never ends: it holds the agent a little while, never half an hour
        o.timeout = if chuck_tools::run::serves(cmd) { self.cmd_timeout.min(chuck_tools::run::SERVER_WAIT) } else { self.cmd_timeout };
        o.wrap = wrap;
        let own = Arc::new(std::sync::atomic::AtomicBool::new(false));
        o.stop = Some(if self.watch.is_some() { own.clone() } else { self.stop.clone() });
        o.on_chunk = Some(&mut on);
        let text = if says_which(cmd) && script.stdin.is_none() { format!("{SAYS_WHICH}{}", script.text) } else { script.text };
        (o.stdin, o.root, o.password) = (script.stdin, script.root, script.password);
        o.theirs = theirs;
        o.env = self.env.lock().unwrap().clone();
        o.env.extend(keeper.map(|k| k.env(self.sandbox.access.no_limits())).unwrap_or_default());
        let mut r = match self.watch {
            None => bash(&text, o),
            Some((after, watch)) => {
                let (over, why) = (std::sync::atomic::AtomicBool::new(false), std::sync::Mutex::new(None));
                let ask = self.gate.lock().unwrap().ask.clone();
                let mut r = std::thread::scope(|s| {
                    s.spawn(|| self.stay_or_go(cmd, &ask, after, watch, &runs, (&over, &own), &why));
                    let r = bash(&text, o);
                    over.store(true, std::sync::atomic::Ordering::SeqCst);
                    r
                });
                if let Some((secs, w)) = why.into_inner().unwrap_or_else(|e| e.into_inner()).filter(|_| r.stopped && !self.stop.load(std::sync::atomic::Ordering::Relaxed)) {
                    (r.stopped, r.timed_out) = (false, true);
                    if let Some(came) = w.strip_prefix(CAME) {
                        r.output.push_str(&format!("\n(ended after {secs} s of waiting, because something came meanwhile that it doesn't look for: {came}. Look at that now, and do what is \
                            to be done with it. Then wait again, for the end and for the next that comes)"));
                    } else {
                        r.output.push_str(&format!("\n(stopped after {secs} s, with all it had started: {w}. What it printed until then stands above, or in the file it wrote to. If it does have to run on, start it with ```bg start```)"));
                    }
                }
                r
            }
        };
        let rest = veil.rest();
        if !rest.is_empty() {
            ev.emit(Event::Output { id, chunk: rest });
        }
        if text.starts_with(SAYS_WHICH) { r.output.truncate(without_the_last(&r.output, r.exit).len()) }
        let shown = r.output.len();
        (r, long.done(&self.env, shown))
    }

    /// While a command runs: the user's stop reaches it, and after a while the AI says whether waiting for it still makes sense.
    #[allow(clippy::too_many_arguments)]
    fn stay_or_go(&self, cmd: &str, ask: &str, after: Duration, watch: crate::exec::Watch, runs: &std::sync::Mutex<(String, usize, std::time::Instant)>, (over, own): (&std::sync::atomic::AtomicBool, &std::sync::atomic::AtomicBool), why: &std::sync::Mutex<Option<(u64, String)>>) {
        use std::sync::atomic::Ordering::SeqCst;
        let (began, mut next, mut had) = (std::time::Instant::now(), after, 0);
        let mut door = crate::waits::Door::of(cmd, self.root).filter(|_| !self.whole);
        while !over.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(25));
            if self.stop.load(SeqCst) {
                own.store(true, SeqCst);
                return;
            }
            if let Some(came) = door.as_mut().and_then(crate::waits::Door::news).filter(|_| !over.load(SeqCst)) {
                *why.lock().unwrap_or_else(|e| e.into_inner()) = Some((began.elapsed().as_secs(), format!("{CAME}{came}")));
                own.store(true, SeqCst);
                return;
            }
            if began.elapsed() < next {
                continue;
            }
            let secs = began.elapsed().as_secs();
            let (end, all, silent) = { let r = runs.lock().unwrap_or_else(|e| e.into_inner()); (chuck_tools::readable(&r.0), r.1, r.2.elapsed().as_secs()) };
            let told = format!("WHAT THE USER ASKED FOR: {}\n\nTHE COMMAND, running for {secs} s now:\n{}\n\nIt has printed {all} characters in all, {} of them since you looked last; the last {silent} s ago. The end of it:\n{}",
                chuck_core::evidence::clip(ask, 1500), chuck_core::evidence::clip(cmd, 3000), all - had, if end.trim().is_empty() { "(nothing)".into() } else { chuck_core::evidence::clip_ends(&end, 2500) });
            had = all;
            // (nobody answers: it goes on, and is asked about again)
            let said = watch(&told).unwrap_or_default();
            let said = said.trim().trim_matches(['`', '*']);
            if over.load(SeqCst) {
                return;
            }
            if let Some(w) = said.strip_prefix("STOP") {
                *why.lock().unwrap_or_else(|e| e.into_inner()) = Some((began.elapsed().as_secs(), chuck_core::evidence::clip(w.trim_start_matches([':', ' ', '-', '—']).lines().next().unwrap_or("it doesn't come to an end").trim_end_matches('.'), 300)));
                own.store(true, SeqCst);
                return;
            }
            let min = said.split_whitespace().nth(1).and_then(|n| n.trim_end_matches(|c: char| !c.is_ascii_digit()).parse::<u64>().ok()).unwrap_or(5).clamp(1, 60);
            next = began.elapsed() + Duration::from_secs(min * 60).max(after);
        }
    }

    /// How much of a command's output is handed back (all of it is kept, see [`Long`]).
    fn shown(&self) -> usize {
        (self.page / 2).max(6_000)
    }

    /// The same hands, with nobody watching or asked: for a look on the side.
    fn aside<'b>(&'b self, events: &'b Events, within: Duration) -> Exec<'b> {
        Exec { id: self.id, role: self.role, kernel: self.kernel, root: self.root, gate: self.gate, sandbox: self.sandbox, plans: self.plans, whole: self.whole, approve: None, secret: None,
               audit: self.audit.clone(), stop: self.stop.clone(), events, cmd_timeout: within, web: None, sources: self.sources, eyes: None, mcp: None, lsp: None, memory: None, grants: self.grants,
               env: self.env.clone(), outputs: None, page: self.page, hold: None, watch: None }
    }

    /// Something was changed: which of the goals are reached by now? Their own checks say so, those that take no time and
    /// need nobody's yes, and the user sees them ticked off as the work goes on. One that doesn't pass yet is no failure:
    /// nothing is noted of it, but the AI hears what it said. `slow`: checks that are left for the end.
    pub(crate) fn glance(&self, slow: &mut std::collections::HashSet<String>) -> Option<String> {
        const EACH: Duration = Duration::from_secs(20);
        const ALL: Duration = Duration::from_secs(30);
        let open = self.gate.lock().unwrap().open_checks();
        let (t0, mut reached, mut not_yet) = (std::time::Instant::now(), Vec::new(), Vec::new());
        for (ids, cmd) in open {
            let easy = classify_command(&cmd) == Level::Safe && matches!(self.place("test", &cmd), Place::Project | Place::Look) && chuck_sandbox::outside_paths(&cmd, self.root).is_empty();
            if !easy || slow.contains(&cmd) || t0.elapsed() > ALL || self.stop.load(std::sync::atomic::Ordering::Relaxed) {
                continue;
            }
            let named = ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
            let (tx, rx) = std::sync::mpsc::channel();
            let before = self.gate.lock().unwrap().clone();
            let had: Vec<CriterionId> = ids.iter().copied().filter(|c| before.reached(*c)).collect();
            let (events, began, mut one) = (Events(Some(tx)), std::time::Instant::now(), StepResult::default());
            self.aside(&events, EACH).command("test", &format!("{cmd} for {named}"), "", &mut one);
            drop(events);
            if began.elapsed() > EACH / 2 {
                slow.insert(cmd.clone());
            }
            // (that one still holds needn't be said each time; that it doesn't any more has to be)
            let news = |e: &Event| match e {
                Event::Action { summary, .. } => summary.starts_with(crate::words::REACHED) || summary.starts_with(crate::words::LOST),
                e => matches!(e, Event::Gate { .. } | Event::Board { .. }),
            };
            if one.last_exit == Some(0) && one.verified {
                rx.try_iter().filter(news).for_each(|e| self.events.emit(e));
                reached.push(named);
            } else {
                {
                    let mut g = self.gate.lock().unwrap();
                    *g = before;
                    if !had.is_empty() {
                        g.lost(&had);
                        self.events.goals(self.id, &g);
                        rx.try_iter().filter(|e| matches!(e, Event::Action { .. })).filter(news).for_each(|e| self.events.emit(e));
                    }
                }
                let idle = one.feedback.iter().find(|f| f.contains("never touches what you made")).map(|f| f.trim_matches(['[', ']']).to_string());
                let said = idle.unwrap_or_else(|| one.feedback.iter().flat_map(|f| f.lines()).map(str::trim).rfind(|l| !l.is_empty() && !l.starts_with('[')).unwrap_or("").to_string());
                not_yet.push(format!("{named}{}{}", if had.is_empty() { "" } else { ", which WAS reached before this change" }, if said.is_empty() || said.starts_with("TEST ") || said == "(no output)" { String::new() } else { format!(" (its check ends with: {})", chuck_core::evidence::clip(&said, 160)) }));
            }
        }
        let mut told = Vec::new();
        if !reached.is_empty() {
            told.push(format!("reached by now, their checks pass: {}", reached.join(", ")));
        }
        if !not_yet.is_empty() {
            told.push(format!("not yet: {}", not_yet.join("; ")));
        }
        (!told.is_empty()).then(|| format!("[the goals after that, looked at just now: {}]", told.join(". ")))
    }

    /// What a command that ran counts as: a verification of some criteria,
    /// or a plain command; and what the agent reads back.
    #[allow(clippy::too_many_arguments)]
    fn weigh(&self, tag: &str, cmd: &str, linked: Vec<CriterionId>, r: &chuck_tools::RunResult, whole: Option<PathBuf>, changed: bool,
             files_changed: bool, res: &mut StepResult)
    {
        let mut g = self.gate.lock().unwrap();
        let explicit = !linked.is_empty();
        let checked = as_checked(cmd, self.root);
        let criteria: Vec<CriterionId> = if explicit {
            linked
        } else if tag == "test" {
            g.criteria.iter().map(|c| c.id).collect()
        } else {
            g.criteria.iter().filter(|c| c.verify.as_deref().is_some_and(|v| as_checked(v, self.root) == checked)).map(|c| c.id).collect()
        };
        let out = chuck_core::evidence::clip_ends(&r.output, 6000);
        // a criterion's own verify command is its verification, whichever tool ran it
        let is_check = tag == "test" || (!criteria.is_empty() && !explicit);
        let idle = is_check.then(|| crate::used::checks_nothing(cmd, self.root, &g.ask)).flatten();
        let hollow = is_check && (proves_nothing(cmd) || idle.is_some());
        let kind = if is_check && !hollow {
            let (passed, failed) = test_counts(&r.output);
            EvidenceKind::Test { cmd: checked.clone(), exit: r.exit, passed, failed, output: out.clone() }
        } else {
            EvidenceKind::Command { cmd: checked.clone(), exit: r.exit, output: out.clone() }
        };
        let verified = is_check && !hollow && r.ok();
        // on the whole computer nothing tells whether a command changed something; a criterion's own check is there to look
        let own = is_check && g.criteria.iter().any(|c| c.verify.as_deref().is_some_and(|v| as_checked(v, self.root) == checked));
        let changed = changed && (files_changed || !own);
        let shows = !hollow && (is_check || explicit);
        if changed && shows {
            g.changed_by_a_check();
        }
        // (said in the goal's own words: "a workout can be added" tells more than `node test/add.js`)
        let of: Vec<CriterionId> = if shows { criteria.iter().copied().filter(|c| explicit || g.criteria.iter().any(|k| k.id == *c && k.verify.as_deref().is_some_and(|v| as_checked(v, self.root) == checked))).collect() } else { Vec::new() };
        let (new, again): (Vec<CriterionId>, Vec<CriterionId>) = of.into_iter().partition(|c| !g.reached(*c));
        if explicit && !hollow {
            g.record_linked(self.id, criteria, kind, changed && !shows);
        } else {
            g.record(self.id, if hollow { Vec::new() } else { criteria }, kind, changed && !shows);
        }
        let all = g.criteria.clone();
        let named = |ids: &[CriterionId]| all.iter().filter(|c| ids.contains(&c.id)).map(|c| c.text.clone()).collect::<Vec<_>>().join("; ");
        let goal = match (new.as_slice(), again.as_slice()) {
            ([], []) => None,
            (n, []) if !r.ok() => Some(format!("{}{}", crate::words::NOT_REACHED, named(n))),
            (_, a) if !r.ok() => {
                let said = format!("{}{}", crate::words::LOST, named(a));
                g.lost(a);
                Some(said)
            }
            ([], a) => Some(format!("{}{}", crate::words::HOLDS, named(a))),
            (n, _) => Some(format!("{}{}", crate::words::REACHED, named(n))),
        };
        if shows && !g.criteria.is_empty() {
            self.events.goals(self.id, &g);
        }
        drop(g);
        res.mutated |= changed;
        res.changes += u32::from(changed);
        res.verified |= verified;
        let before = if r.ok() { failed_before(&r.output) } else { None };
        let hidden = before.clone().or_else(|| if r.ok() { hidden_by_a_pipe(cmd, &r.output) } else { None });
        if hidden.is_some() {
            res.last_exit = Some(1);
        }
        let head = format!("exit {}{}{}{}", r.exit, if let Some(b) = &before { format!(" (only of the last command: {b})") } else if hidden.is_some() { " (only of what came last in the pipe: what came before it failed)".into() } else { String::new() }, if r.timed_out { " (timed out)" } else { "" },
                           if files_changed { " · files changed" } else { "" });
        self.act(tag, cmd, r.ok() && hidden.is_none(), &hidden.or(goal).unwrap_or_else(|| head.clone()));
        // (a log too long to be shown: what it is made of says more than a hundred of its lines)
        let kinds = whole.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| chuck_tools::kinds::of(&t));
        res.feedback.push(format!("{} `{}` → {head}\n{}", if tag == "test" { "TEST" } else { "RAN" },
                                  clip(&chuck_tools::sql::shown(cmd), 300), if out.trim().is_empty() { "(no output)".into() } else {
                                      chuck_core::evidence::fit(&r.output, if kinds.is_some() { 3000 } else { self.shown() }) }));
        if let Some(l) = r.letters {
            res.feedback.push(format!("[that came in {l}, not UTF-8: a program that reads it has to be told]"));
        }
        if let Some(p) = whole {
            res.feedback.extend(kinds);
            res.feedback.push(format!("[all of that output: ```read {0}``` (a page at a time) or ```grep <pattern> {0}```]", p.display()));
        }
        if let Some(f) = idle {
            res.feedback.push(format!("[{f} never touches what you made: it would say the same with nothing there, so it proves nothing and doesn't count. Have it use the \
                real thing (load it, call it, run it, open it) and look at what comes out]"));
        } else if hollow {
            res.feedback.push(format!("[`{}` can't fail, so it proves nothing and doesn't count as a test — \
                run the real tests, build, linter or the program itself]", clip(cmd, 80)));
        }
    }

    /// The jail for a project command. (None, …): it runs as it is. Err: it
    /// must not run at all.
    fn jail(&self, reach: &Reach) -> Result<(Option<Wrap>, bool), String> {
        let s = self.sandbox;
        let look = |j: Jail| (Some(j.read_only().wrap()), true);
        match s.access {
            Access::Guarded => {
                let allowed = self.grants.lock().unwrap().outside.clone();
                let mounts: &[PathBuf] = match reach {
                    // the user allowed it, and only somewhere a jail can't cover
                    Reach::Unjailed => return Ok((None, false)),
                    Reach::Mount(m) => m,
                    Reach::Inside => &[],
                };
                if !s.bwrap {
                    return Ok((None, false));
                }
                let j = Jail::new(self.root).keep_background().guarded().allow(&allowed).allow(mounts);
                Ok((Some(j.wrap()), false))
            }
            Access::Full | Access::NoLimits => Ok((None, false)),
            Access::SandboxNet | Access::Sandbox if !s.bwrap => Err(format!("[not run: this folder is sandboxed, but \
                {}. The user can change the folder's access]", no_jail())),
            Access::SandboxNet | Access::Sandbox => {
                let mut j = Jail::new(self.root).keep_background();
                if s.access == Access::Sandbox {
                    j = j.offline();
                }
                Ok((Some(j.wrap()), false))
            }
            Access::ReadOnly if !s.bwrap => Err(format!("[not run: this is set to look only, and commands can only be \
                kept from changing things in a sandbox, but {}]", no_jail())),
            Access::ReadOnly => Ok(look(Jail::new(self.root).keep_background().offline())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_reads_and_prints_looks() {
        assert!(ends_looking("python3 - <<'E'\nimport json\nprint(json.load(open('games.json')))\nE"));
        assert!(ends_looking("python3 -c 'print(open(\"a\").read())'") && ends_looking("cp a b; ls -la b"));
        assert!(!ends_looking("python3 - <<'E'\nopen('a','w').write('x'); print('ok')\nE"));
        assert!(!ends_looking("python3 - <<'E'\nprint(1)\nE\nsystemctl restart nginx") && !ends_looking("cp a b"));
        assert!(ends_looking("mv a b && python3 ~/notes/notes.py list; echo \"exit $?\"") && ends_looking("sudo systemctl restart x; myapp --version"));
        assert!(!ends_looking("python3 ~/notes/notes.py add milk") && !ends_looking("make install; echo $?") && !ends_looking("rm list; rm -r list"));
    }

    #[test]
    fn a_change_that_shows_its_result_was_looked_at() {
        for c in ["mv a b && ls -la", "python3 sort.py --go\ncd ~/Pictures && find . -type f | sort", "sudo systemctl restart nginx; systemctl is-active nginx"] {
            assert!(ends_looking(c), "{c}");
        }
        for c in ["rm -f g.json && curl -s localhost:3777/api/guests", "x; curl -s -o /dev/null -w '%{http_code}' https://x.org", "x && wget -qO- http://localhost:80", "x\npytest -q", "x; python3 -m pytest",
                  "x; npx tsc --noEmit", "x; timeout 5 curl -s localhost:80", "x; [ -f x ] && echo there", "x; test -f x && echo yes || echo no", "for f in *; do head -1 \"$f\"; done", "x; tar tzf a.tgz",
                  "x; sqlite3 a.db 'select * from t'", "x; unzip -l a.zip", "x; make check", "x; docker compose ps", "x; npm run lint", "x; .venv/bin/python -m pytest -x"] {
            assert!(ends_looking(c), "{c}");
        }
        for c in ["mv a b", "mv a b && echo done", "ls && mv a b", "ls; rm x", "curl -X POST localhost/x -d a=b", "curl -so f https://x.org/f", "wget http://x.org/a.zip", "sqlite3 a.db 'delete from t'", "unzip a.zip",
                  "tar xzf a.tgz", "ruff check . --fix", "make", "docker compose up -d", "echo hi", "rm a; echo gone"] {
            assert!(!ends_looking(c), "{c}");
        }
    }

    #[test]
    fn the_last_command_does_not_speak_for_the_others() {
        for c in ["npm test; npm run build", "python3 test.py\necho done", "cd game && cargo test\nls", "./check.sh; echo ok", "timeout 9 pytest -q; ls", "git add -A && git commit -qm x ; git log", "git push; echo pushed", "docker build . ; ls"] { assert!(says_which(c), "{c}"); }
        for c in ["npm test", "npm test && npm run build", "grep x f; ls", "set -e\nnpm test\nnpm run build", "ls\nnpm test", "# npm test\nls", "test -s x; ls", "git status; ls", "git log -3; git diff"] { assert!(!says_which(c), "{c}"); }
        assert!(failed_before("[exit 124: timeout 5 ./game]\n").is_none() && failed_before("[exit 1: timeout 5 ./game]\n").is_some());
        let d = std::env::temp_dir();
        let run = |c: &str| bash(&format!("{SAYS_WHICH}{c}"), RunOpts::new(&d));
        let r = run("node -e 'process.exit(3)' || sh -c 'exit 3'\npython3 -c 'import sys; sys.exit(4)'; echo built");
        if chuck_tools::run::shell() == "bash" && chuck_tools::run::bash("command -v python3", RunOpts::new(&d)).ok() {
            assert!(r.exit == 0 && r.output.contains("built") && failed_before(&r.output).is_some_and(|w| w.starts_with("`python3 -c") && w.ends_with("ended with 4")), "{r:?}");
            // what is seen to by itself, and what only looks, isn't told as a failure
            let r = run("python3 -c 'raise SystemExit(1)' || true; grep nothing /dev/null; if false; then :; fi; echo ok");
            assert!(r.exit == 0 && failed_before(&r.output).is_none(), "{r:?}");
            assert_eq!(run("true; (exit 5)").exit, 5, "the end is the end");
            // a command of many lines is named by its first, and the last one's end isn't told twice
            let r = run("python3 -c '\nimport sys\nsys.exit(4)\n'; echo on; python3 -c 'print(1); raise SystemExit(6)'");
            assert!(r.exit == 6 && r.output.contains("[exit 4: python3 -c ']\n") && r.output.contains("[exit 6: "), "{r:?}");
            let shown = without_the_last(&r.output, r.exit);
            assert!(shown.ends_with("1\n") && shown.contains("[exit 4") && without_the_last("a\n[exit 3: b]\n", 0) == "a\n[exit 3: b]\n" && without_the_last("[exit 3: b]", 3).is_empty(), "{shown}");
        }
    }

    #[test]
    fn a_pipe_does_not_hide_that_it_crashed() {
        let trace = "Traceback (most recent call last):\n  File \"x.py\", line 3, in <module>\n    main()\n    ~~~~^^\nValueError: could not convert\n\nreal 0m2s\n";
        assert_eq!(hidden_by_a_pipe("cp a b; time timeout 9 python3 x.py sales.csv 2>&1 | tail -3", trace).as_deref(), Some("ValueError: could not convert"));
        assert!(hidden_by_a_pipe("nope --x | head", "bash: line 1: nope: command not found\n").is_some());
        for (cmd, out) in [("cat error.log | tail -20", trace), ("python3 x.py", trace), ("python3 x.py || true", trace), ("python3 x.py | tail -3", "all good\n"), ("journalctl -b | grep x", "a: command not found\n")] {
            assert_eq!(hidden_by_a_pipe(cmd, out), None, "{cmd}");
        }
    }

    #[test]
    fn a_check_that_only_asks_can_be_asked_again() {
        for c in ["test -z \"$(git status --porcelain)\" && ! test -e .git/MERGE_HEAD", "[ $(ls | wc -l) = 3 ]", "test \"$(cat $(ls))\" = x"] {
            assert!(only_asks(c), "{c}");
        }
        for c in ["test -z \"$(make)\"", "npm test", "test -e x || touch x", "test $(rm x) = y"] {
            assert!(!only_asks(c), "{c}");
        }
    }

    #[test]
    fn answers() {
        assert_eq!(Grant::parse(" Yes "), Grant::Once);
        assert_eq!(Grant::parse("always"), Grant::Always);
        assert!(!Grant::parse("").yes() && !Grant::parse("nope").yes());
    }
}
