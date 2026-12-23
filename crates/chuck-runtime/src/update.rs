//! Is this the newest Chuck? The installer records the commit it built
//! (~/.local/share/chucknorris/rust-commit); the newest tested build's is
//! asked of GitHub every few hours (Settings can turn that off). "Update
//! now" runs the branch's installer without touching system packages or
//! the voice models, which puts the ready-made build in; a restart opens the new one.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const REPO: &str = "the-priest/ChuckNorris";
pub const BRANCH: &str = "main";
const CHECK_EVERY: f64 = 4.0 * 3600.0;

fn data_dir() -> PathBuf {
    chuck_store::ledger::data_dir()
}

/// The commit this Chuck was built from (None: built by hand, not installed).
pub fn installed() -> Option<String> {
    std::fs::read_to_string(data_dir().join("rust-commit")).ok().map(|s| s.trim().to_string())
        .filter(|s| s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit()))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).max_redirects(0)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(chuck_model::roots()).build())
        .build().new_agent()
}

fn get(url: &str, accept: &str) -> Result<(u16, String), String> {
    let a = agent();
    let mut r = chuck_model::follow(url, |u| a.get(u).header("Accept", accept).header("User-Agent", "chuck").call()).map_err(|e| e.to_string())?;
    Ok((r.status().as_u16(), r.body_mut().read_to_string().map_err(|e| e.to_string())?))
}

fn is_sha(s: &str) -> bool {
    s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// A Chuck there is: the commit it was built from, and its version ("": not said).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Build {
    pub sha: String,
    pub version: String,
}

impl Build {
    /// What `latest`, beside the ready-made builds, says.
    fn told(t: &str) -> Option<Build> {
        let sha = t.lines().next()?.strip_prefix("commit ")?.trim();
        let version = t.lines().find_map(|l| l.strip_prefix("version ")).map(str::trim).filter(|v| v.len() < 20 && v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)));
        is_sha(sha).then(|| Build { sha: sha.into(), version: version.unwrap_or("").into() })
    }

    /// "Chuck 19.0.4"; without a number that says something new, "A new Chuck".
    pub fn name(&self) -> String {
        if self.version.is_empty() || self.version == env!("CARGO_PKG_VERSION") { "A new Chuck".into() } else { format!("Chuck {}", self.version) }
    }
}

/// The newest one that is tested and ready made: what the installer puts in.
fn ready() -> Option<Build> {
    let (status, t) = get(&format!("https://github.com/{REPO}/releases/download/builds/latest"), "*/*").ok()?;
    Build::told(&t).filter(|_| status == 200)
}

/// That one, else the branch's newest.
pub fn latest() -> Result<Build, String> {
    if let Some(b) = ready() {
        return Ok(b);
    }
    let (status, body) = get(&format!("https://api.github.com/repos/{REPO}/commits/{BRANCH}"), "application/vnd.github.sha")?;
    let sha = body.trim().to_string();
    if status != 200 || !is_sha(&sha) {
        return Err(format!("GitHub answered HTTP {status}"));
    }
    Ok(Build { sha, ..Build::default() })
}

/// Is one newer than the newest that is ready being built and tested now?
pub fn coming() -> bool {
    let runs = get(&format!("https://api.github.com/repos/{REPO}/actions/runs?branch={BRANCH}&event=push&per_page=1"), "application/vnd.github+json");
    let Ok((200, t)) = runs else { return false };
    serde_json::from_str::<serde_json::Value>(&t).is_ok_and(|v| v["workflow_runs"][0]["status"].as_str().is_some_and(|s| s != "completed"))
}

/// What an update check found.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    UpToDate(String),
    Newer { installed: String, latest: Build },
    /// This binary wasn't installed by the installer: there's nothing to compare.
    Unknown { latest: Build },
}

pub fn check() -> Result<Found, String> {
    let latest = latest()?;
    let _ = mark_checked(&latest);
    Ok(match installed() {
        Some(i) if latest.sha.starts_with(&i) || i.starts_with(&latest.sha) => Found::UpToDate(i),
        Some(i) => Found::Newer { installed: i, latest },
        None => Found::Unknown { latest },
    })
}

fn state_path() -> PathBuf {
    chuck_store::settings::config_dir().join("rust-update.json")
}

/// What the last check left: when it was, and the newest build there was.
fn last() -> (f64, Build) {
    let v = std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    (v["checked"].as_f64().unwrap_or(0.0), Build { sha: s("latest"), version: s("version") })
}

/// Hours since the last check (and checking is on).
pub fn due() -> bool {
    let on = chuck_store::Settings::load().map.get("check_updates").and_then(|v| v.as_bool()) != Some(false);
    // (a clock put back doesn't stop it for good)
    let ago = chuck_daemon::now() - last().0;
    on && !(0.0..CHECK_EVERY).contains(&ago)
}

/// The quiet check: only a build that is ready counts, and no answer is no news.
pub fn look() {
    if let Some(b) = ready() {
        let _ = mark_checked(&b);
    }
}

/// The newer build the last check found, if it isn't in yet.
pub fn waiting() -> Option<Build> {
    newer(installed(), last().1)
}

fn newer(installed: Option<String>, latest: Build) -> Option<Build> {
    let i = installed?;
    (is_sha(&latest.sha) && !latest.sha.starts_with(&i) && !i.starts_with(&latest.sha)).then_some(latest)
}

fn mark_checked(latest: &Build) -> std::io::Result<()> {
    let p = state_path();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, serde_json::json!({"checked": chuck_daemon::now(), "latest": latest.sha, "version": latest.version}).to_string())
}

/// Download the branch's installer and run it (no system packages, no voice
/// download): it builds and installs the new binary. Each line of its
/// output goes to `line`. Ok when it installed the new Chuck.
pub fn run(line: &mut dyn FnMut(&str)) -> Result<(), String> {
    // (where nobody else on this computer can put a script of their own first)
    let script = chuck_office::scratch::name("sh")?;
    let (status, text) = get(&format!("https://raw.githubusercontent.com/{REPO}/{BRANCH}/install.sh"), "*/*")?;
    if status != 200 {
        return Err(format!("couldn't download the installer (HTTP {status})"));
    }
    if !text.starts_with("#!") || !text.contains("CHUCK_DEPS") {
        return Err("the downloaded installer doesn't look right; nothing was run".into());
    }
    std::fs::write(&script, text).map_err(|e| e.to_string())?;
    let mut cmd = Command::new("bash");
    chuck_tools::tag(&mut cmd);
    let mut child = cmd.arg(&script)
        .env("CHUCK_DEPS", "0").env("CHUCK_VOICE", "0").env("CHUCK_CAMOUFOX", "0").env("CHUCK_BRANCH", BRANCH).env("NO_COLOR", "1")
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let err = child.stderr.take();
    let errs = std::thread::spawn(move || err.map(|e| BufReader::new(e).lines().map_while(Result::ok).collect::<Vec<_>>()));
    if let Some(out) = child.stdout.take() {
        for l in BufReader::new(out).lines().map_while(Result::ok) {
            let clean = strip_ansi(&l);
            if !clean.trim().is_empty() {
                line(&clean);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&script);
    let tail = errs.join().ok().flatten().unwrap_or_default();
    if !status.success() {
        return Err(format!("the installer stopped (exit {}): {}", status.code().unwrap_or(-1),
                           tail.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" / ")));
    }
    Ok(())
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if c != '\r' {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::Build;

    #[test]
    fn colours_are_dropped_from_the_installer_output() {
        assert_eq!(super::strip_ansi("\u{1b}[38;5;42m✓ chuck installed\u{1b}[0m"), "✓ chuck installed");
    }

    #[test]
    fn a_newer_build_is_one_that_is_not_in() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let build = |sha: &str| Build { sha: sha.into(), version: "99.1.0".into() };
        assert_eq!(super::newer(Some(a.clone()), build(&b)), Some(build(&b)));
        assert_eq!(super::newer(Some(a.clone()), build(&a)), None);
        assert_eq!(super::newer(Some(a[..12].into()), build(&a)), None);
        // built by hand, or never looked
        assert_eq!((super::newer(None, build(&b)), super::newer(Some(b), Build::default())), (None, None));
    }

    #[test]
    fn a_build_says_its_version() {
        let sha = "c".repeat(40);
        let b = Build::told(&format!("commit {sha}\nversion 99.0.4\n{}  chuck-window-x86_64-cccc.tar.gz\n", "d".repeat(64))).unwrap();
        assert_eq!((b.sha.as_str(), b.name().as_str()), (sha.as_str(), "Chuck 99.0.4"));
        // one from before they said it, one with this version's number, and something that is no list of builds
        assert_eq!(Build::told(&format!("commit {sha}\n")).unwrap().name(), "A new Chuck");
        assert_eq!(Build { sha: sha.clone(), version: env!("CARGO_PKG_VERSION").into() }.name(), "A new Chuck");
        assert_eq!(Build::told(&format!("commit {sha}\nversion <b>9</b>\n")).unwrap().version, "");
        assert_eq!(Build::told("Not Found"), None);
    }
}
