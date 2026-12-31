//! Being root for a command: the agent always writes `sudo <command>`. Where the computer has no sudo, or this user
//! may not use it, the same words go through `doas`, or through `su` with root's own password.

use crate::exec::{AskSecret, Exec};
use chuck_tools::{bash, RunOpts};
use std::path::PathBuf;
use std::time::Duration;

/// How the job becomes root, once it has.
#[derive(Clone)]
pub(crate) enum Root {
    /// Already root, or sudo asks for nothing.
    Free,
    /// The user's password for sudo, in memory for this job only.
    Password(String),
    /// Our own stand-in for sudo, by way of this ("direct", "doas", "su"), and the password that one asks for.
    Instead(&'static str, Option<String>),
}

/// A command as it is started: the script, what goes to its input, and the password `doas` or `su` ask for.
#[derive(Default)]
pub(crate) struct Script {
    pub text: String,
    pub stdin: Option<String>,
    pub root: bool,
    pub password: Option<String>,
}

impl From<String> for Script {
    fn from(text: String) -> Script {
        Script { text, ..Script::default() }
    }
}

/// The folder with the stand-in. (Only a command that asks for root finds it.)
fn stand_in() -> Option<PathBuf> {
    #[cfg(windows)]
    use chuck_win::fs::PermissionsExt;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let d = chuck_store::ledger::data_dir().join("root");
    let (p, text) = (d.join("sudo"), include_str!("sudo.sh"));
    let right = || p.metadata().is_ok_and(|m| m.permissions().mode() & 0o777 == 0o755) && std::fs::read_to_string(&p).is_ok_and(|t| t == text);
    if !right() {
        std::fs::create_dir_all(&d).ok()?;
        let new = d.join(format!(".sudo.{}", std::process::id()));
        std::fs::write(&new, text).ok()?;
        std::fs::set_permissions(&new, PermissionsExt::from_mode(0o755)).ok()?;
        std::fs::rename(&new, &p).ok()?;
    }
    Some(d)
}

fn by(how: &str, cmd: &str) -> Option<String> {
    let d = stand_in()?.to_string_lossy().replace('\'', r"'\''");
    Some(format!("export CHUCK_ROOT={how} CHUCK_TURN='{d}/turn.'$$ PATH='{d}':\"$PATH\"\n{cmd}"))
}

/// Is this program here, and does it run as root whoever starts it? (Without that it asks and then can't: BusyBox's `su` on
/// a bare Alpine.)
fn able(p: &str) -> bool {
    #[cfg(windows)]
    return p.is_empty();
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    #[cfg(unix)]
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|d| d.join(p)).find(|f| f.is_file())
        .and_then(|f| f.metadata().ok()).is_some_and(|m| m.permissions().mode() & 0o4000 != 0 || p == "sudo")
}

const NOBODY: &str = "nobody is here to type it — do what can be done without root, and tell the user the exact command to run themselves]";

impl Exec<'_> {
    /// Root for a command that calls sudo. The password is asked once per job, checked, and never
    /// written down, logged, or put where another program can read it.
    pub(crate) fn as_root(&self, cmd: &str) -> Result<Script, String> {
        let known = self.grants.lock().unwrap().how.clone();
        let how = match known {
            Some(h) => h,
            None => {
                let h = self.become_root()?;
                self.grants.lock().unwrap().how = Some(h.clone());
                h
            }
        };
        Ok(match how {
            Root::Free => Script { text: cmd.into(), root: true, ..Script::default() },
            Root::Instead(how, password) => Script { text: by(how, cmd).ok_or("[not run: the disk is full, or Chuck's own folder can't be written to]")?, stdin: None, root: true, password },
            // sudo remembers the yes for this terminal: the commands themselves get an empty input
            Root::Password(p) => Script {
                text: format!("sudo -S -v 2>/dev/null || {{ echo 'sudo did not accept the password'; exit 1; }}\nexec </dev/null\n{cmd}"),
                stdin: Some(format!("{p}\n")), root: true, password: Some(p),
            },
        })
    }

    fn quietly(&self, cmd: &str, stdin: Option<String>, password: Option<String>) -> chuck_tools::RunResult {
        let mut o = RunOpts::new(self.root);
        o.timeout = Duration::from_secs(20);
        o.stop = Some(self.stop.clone());
        (o.stdin, o.root, o.password) = (stdin, password.is_some(), password);
        bash(cmd, o)
    }

    fn become_root(&self) -> Result<Root, String> {
        // (Windows asks the user itself, in a window that no program can answer)
        if cfg!(windows) {
            return Err("[not run: Windows has no `sudo`. What needs an administrator is started like this, and Windows asks the user: `powershell -Command \"Start-Process <program> -ArgumentList '<arguments>' -Verb RunAs -Wait\"`]".into());
        }
        let has = |p: &str| able(p);
        // SAFETY: reads this process's user id
        #[cfg(unix)]
        if unsafe { libc::geteuid() } == 0 {
            return Ok(if has("sudo") { Root::Free } else { Root::Instead("direct", None) });
        }
        // (the user isn't among those who may)
        let mut barred = false;
        if has("sudo") {
            if self.quietly("sudo -n true", None, None).ok() {
                return Ok(Root::Free);
            }
            let Some(ask) = &self.secret else { return Err(format!("[not run: it needs the user's password for sudo and {NOBODY}")) };
            let r = self.password(ask, "Your password, to run this as administrator (it goes to sudo, never to the AI):", "sudo", |p| {
                let r = self.quietly("LC_ALL=C sudo -S -k true", Some(format!("{p}\n")), None);
                barred = r.output.contains("not in the sudoers") || r.output.contains("not allowed") || r.output.contains("may not run") || r.output.contains("afraid I can't do that");
                if r.ok() { Some(true) } else { barred.then_some(false) }
            })?;
            if let Some(p) = r {
                return Ok(Root::Password(p));
            }
        }
        let true_by = |how: &str| by(how, "sudo true").ok_or_else(|| "[not run: the disk is full, or Chuck's own folder can't be written to]".to_string());
        if has("doas") {
            if self.quietly("doas -n true", None, None).ok() {
                return Ok(Root::Instead("doas", None));
            }
            let Some(ask) = &self.secret else { return Err(format!("[not run: it needs the user's password for doas and {NOBODY}")) };
            let try_it = true_by("doas")?;
            let mut refused = false;
            let r = self.password(ask, "Your password, to run this as administrator (it goes to doas, never to the AI):", "doas", |p| {
                let r = self.quietly(&try_it, None, Some(p.into()));
                refused = r.output.contains("not permitted") || r.output.contains("not enabled");
                if r.ok() { Some(true) } else { refused.then_some(false) }
            })?;
            if let Some(p) = r {
                return Ok(Root::Instead("doas", Some(p)));
            }
            barred = true;
        }
        if !has("su") {
            return Err(if barred { "[not run: this user isn't allowed to become root on this computer]".into() }
                       else { "[not run: this computer has no sudo or doas, and no su that works for this user, so nothing can run as root from here — tell the user what to run as root themselves]".to_string() });
        }
        let Some(ask) = &self.secret else { return Err(format!("[not run: it needs root's own password and {NOBODY}")) };
        let try_it = true_by("su")?;
        let why = if barred { "This user may not act as administrator here. The password of root, the computer's administrator" }
                  else { "There is no sudo on this computer. The password of root, its administrator" };
        match self.password(ask, &format!("{why} (it goes to su, never to the AI):"), "su", |p| self.quietly(&try_it, None, Some(p.into())).ok().then_some(true))? {
            Some(p) => Ok(Root::Instead("su", Some(p))),
            None => Err("[not run: this user isn't allowed to become root on this computer]".into()),
        }
    }

    /// Asks for it up to three times. `right`: Some(true) it is, Some(false) no password would do, None it's a wrong one.
    /// -> the password, or None if none would do
    fn password(&self, ask: &AskSecret, said: &str, whose: &str, mut right: impl FnMut(&str) -> Option<bool>) -> Result<Option<String>, String> {
        let mut said = said.to_string();
        for _ in 0..3 {
            let Some(p) = ask(&said).filter(|p| !p.is_empty()) else {
                return Err(format!("[not run: it needs a password for {whose} and the user didn't give it — do what can be done without \
                    root, or explain what it's for]"));
            };
            match right(&p) {
                Some(true) => return Ok(Some(p)),
                Some(false) => return Ok(None),
                None => said = "That password wasn't accepted. Again:".into(),
            }
        }
        Err(format!("[not run: {whose} didn't accept the password three times]"))
    }
}
