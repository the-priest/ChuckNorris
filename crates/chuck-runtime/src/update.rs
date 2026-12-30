//! Is this the newest Chuck? The installer records the commit it built
//! (~/.local/share/chucknorris/rust-commit); the newest tested build's is
//! asked of GitHub every few hours (Settings can turn that off). "Update
//! now" runs the branch's installer without touching system packages or
//! the voice models, which puts the ready-made build in; a restart opens the new one.

#[cfg(not(target_os = "macos"))]
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const REPO: &str = "the-priest/ChuckNorris";
#[cfg(not(target_os = "macos"))]
pub const BRANCH: &str = "main";
/// Chuck on Mac is a branch, and a release, of its own.
#[cfg(target_os = "macos")]
pub const BRANCH: &str = "chuck-on-mac";
#[cfg(not(target_os = "macos"))]
const BUILDS: &str = "builds";
#[cfg(target_os = "macos")]
const BUILDS: &str = "mac";
const CHECK_EVERY: f64 = 4.0 * 3600.0;

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn data_dir() -> PathBuf {
    chuck_store::ledger::data_dir()
}

/// The commit this Chuck was built from (None: built by hand, not installed). On a Mac it is in the program itself.
#[cfg(target_os = "macos")]
pub fn installed() -> Option<String> {
    option_env!("CHUCK_COMMIT").map(String::from).filter(|s| is_sha(s))
}

/// The commit this Chuck was built from (None: built by hand, not installed).
#[cfg(not(target_os = "macos"))]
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

impl Build {
    /// Has it a higher number than this one? (Every change to Chuck gets one: the same number is the same Chuck, and
    /// a lower one is an older. One that doesn't say its number may be anything.)
    /// On a Mac one of the same number counts, too, when it is of another commit: several of its builds can share the number of
    /// the Linux they are made from.
    fn ahead(&self, than: &str) -> bool {
        let n = |v: &str| v.split('.').map(|p| p.parse::<u32>().ok()).collect::<Option<Vec<_>>>().filter(|v| v.len() == 3);
        n(&self.version).zip(n(than)).is_none_or(|(a, b)| a > b || cfg!(target_os = "macos") && a == b)
    }
}

/// The newest one that is tested and ready made: what the installer puts in.
fn ready() -> Option<Build> {
    // (as a new version comes out this file is gone for a few seconds)
    for wait in [0, 4, 8] {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        let (status, t) = get(&format!("https://github.com/{REPO}/releases/download/{BUILDS}/latest"), "*/*").ok()?;
        if status != 404 {
            return Build::told(&t).filter(|_| status == 200);
        }
    }
    None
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

/// "2026-12-23T16:03:47Z" in seconds since 1970.
fn utc(s: &str) -> Option<f64> {
    let n: Vec<i64> = s.strip_suffix('Z')?.split(['-', 'T', ':']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [y, m, d, h, mi, s] = n[..] else { return None };
    if !(1970..3000).contains(&y) || !(1..13).contains(&m) || !(1..32).contains(&d) {
        return None;
    }
    // (a year that begins in March has its leap day at the end)
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468;
    Some((days * 86_400 + h * 3600 + mi * 60 + s) as f64)
}

/// One newer than the newest that is ready, being built and tested now.
#[derive(Clone, Debug, PartialEq)]
pub struct Coming {
    pub build: Build,
    /// Until it is ready, about.
    pub minutes: u32,
}

impl Coming {
    pub fn said(&self) -> String {
        format!("{} is being tested right now and should be ready in about {}", self.build.name(), crate::mail::many(self.minutes as usize, "minute"))
    }

    /// What GitHub says of the newest push, and how long it has been at it.
    fn told(runs: &str, now: f64) -> Option<Coming> {
        let v: serde_json::Value = serde_json::from_str(runs).ok()?;
        let r = &v["workflow_runs"][0];
        let sha = r["head_sha"].as_str().filter(|s| is_sha(s))?;
        r["status"].as_str().filter(|s| *s != "completed")?;
        let began = ["run_started_at", "created_at"].iter().find_map(|k| utc(r[*k].as_str()?)).unwrap_or(now);
        // (building and testing it takes a quarter of an hour)
        let minutes = (15.0 - (now - began) / 60.0).clamp(2.0, 15.0).ceil() as u32;
        Some(Coming { build: Build { sha: sha.into(), version: String::new() }, minutes })
    }
}

pub fn coming() -> Option<Coming> {
    let runs = get(&format!("https://api.github.com/repos/{REPO}/actions/runs?branch={BRANCH}&event=push&per_page=1"), "application/vnd.github+json");
    let mut c = Coming::told(&runs.ok().filter(|r| r.0 == 200)?.1, chuck_daemon::now())?;
    // (its number, as its own files say it)
    if let Ok((200, t)) = get(&format!("https://raw.githubusercontent.com/{REPO}/{}/Cargo.toml", c.build.sha), "*/*") {
        c.build.version = t.lines().find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"')).unwrap_or("").into();
    }
    Some(c)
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
    let _ = mark_checked(&latest, None);
    Ok(match installed() {
        Some(i) if latest.sha.starts_with(&i) || i.starts_with(&latest.sha) || !latest.ahead(env!("CARGO_PKG_VERSION")) => Found::UpToDate(i),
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

/// The quiet check: only a build that is ready counts, and no answer is no
/// news. One that is on its way is looked for again when it should be there.
pub fn look() {
    if let Some(b) = ready() {
        let next = if newer(installed(), b.clone()).is_none() { coming() } else { None };
        let _ = mark_checked(&b, next.as_ref());
    }
}

/// The one that was said to be on its way: look for it when it should be there.
pub fn expect(c: &Coming) {
    let _ = mark_checked(&last().1, Some(c));
}

/// The newer build the last check found, if it isn't in yet.
pub fn waiting() -> Option<Build> {
    newer(installed(), last().1)
}

fn newer(installed: Option<String>, latest: Build) -> Option<Build> {
    let i = installed?;
    (is_sha(&latest.sha) && !latest.sha.starts_with(&i) && !i.starts_with(&latest.sha) && latest.ahead(env!("CARGO_PKG_VERSION"))).then_some(latest)
}

fn mark_checked(latest: &Build, next: Option<&Coming>) -> std::io::Result<()> {
    let p = state_path();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    // (as if it had been looked at so long ago that it is time again then)
    let checked = chuck_daemon::now() - next.map_or(0.0, |c| CHECK_EVERY - 60.0 * f64::from(c.minutes));
    std::fs::write(p, serde_json::json!({"checked": checked, "latest": latest.sha, "version": latest.version}).to_string())
}

/// The checksum `sums` has for the file `name`.
#[cfg(any(target_os = "macos", test))]
fn sum_of(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| { let (sum, n) = l.split_once("  ")?; (n.trim_start_matches("./") == name && sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit())).then(|| sum.to_ascii_lowercase()) })
}

/// Does the new one start? -> what it says it is
#[cfg(target_os = "macos")]
fn tried(p: &std::path::Path) -> Result<String, String> {
    let says = Command::new(p).arg("version").stdin(Stdio::null()).output().map_err(|e| format!("the new one doesn't start: {e}"))?;
    let says = String::from_utf8_lossy(&says.stdout).trim().to_string();
    if says.starts_with("chuck ") { Ok(says) } else { Err("the new one doesn't start on this Mac: nothing was changed".into()) }
}

/// The newest Chuck on Mac, in this one's place: downloaded, held against its checksum, tried, and only then moved over it.
#[cfg(target_os = "macos")]
pub fn run(line: &mut dyn FnMut(&str)) -> Result<(), String> {
    use sha2::Digest;
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    let own = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| e.to_string())?;
    // (in Chuck.app it is the whole app that is exchanged: its libraries belong to it)
    let app = own.ancestors().find(|p| p.extension().is_some_and(|e| e == "app") && own.starts_with(p.join("Contents/MacOS"))).map(std::path::Path::to_path_buf);
    let folder = app.as_deref().unwrap_or(&own).parent().ok_or("this program is nowhere")?;
    let name = format!("chuck-{}on-mac-{}.tar.gz", if app.is_some() { "app-" } else { "" }, if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" });
    let at = |f: &str| format!("https://github.com/{REPO}/releases/download/{BUILDS}/{f}");
    let (status, sums) = get(&at("SHA256SUMS"), "*/*")?;
    let sum = sum_of(&sums, &name).filter(|_| status == 200).ok_or_else(|| format!("there is no {name} to be had right now (HTTP {status})"))?;
    // (next to the one it replaces: it is moved there in one step, and where it can't be, nothing is downloaded)
    let new = folder.join(format!(".chuck-new-{}", std::process::id()));
    let gone = || { let _ = if new.is_dir() { std::fs::remove_dir_all(&new) } else { std::fs::remove_file(&new) }; };
    std::fs::write(&new, "").map_err(|e| format!("{} can't be written to ({e}): put the new one there with the line at https://github.com/{REPO}/blob/{BRANCH}/docs/MAC.md", folder.display()))?;
    line(&format!("getting {name}"));
    let mut put = || -> Result<(), String> {
        let a = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(600))).http_status_as_error(false).max_redirects(0)
            .tls_config(ureq::tls::TlsConfig::builder().root_certs(chuck_model::roots()).build()).build().new_agent();
        let mut r = chuck_model::follow(&at(&name), |u| a.get(u).header("User-Agent", "chuck").call()).map_err(|e| e.to_string())?;
        if r.status().as_u16() != 200 {
            return Err(format!("GitHub answered HTTP {}", r.status().as_u16()));
        }
        let mut packed = Vec::new();
        r.body_mut().as_reader().take(400 << 20).read_to_end(&mut packed).map_err(|e| format!("the download broke off: {e}"))?;
        let is: String = sha2::Sha256::digest(&packed).iter().map(|b| format!("{b:02x}")).collect();
        if is != sum {
            return Err("what came isn't what was published (its checksum is another one): nothing was changed".into());
        }
        line("its checksum is right");
        if let Some(app) = &app {
            let _ = std::fs::remove_file(&new);
            std::fs::create_dir(&new).map_err(|e| e.to_string())?;
            let mut tar = Command::new("/usr/bin/tar").args(["-xzf", "-", "-C"]).arg(&new).stdin(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
            let fed = tar.stdin.take().map(|mut i| std::io::Write::write_all(&mut i, &packed));
            let come = new.join("Chuck.app");
            if !tar.wait().is_ok_and(|s| s.success()) || !matches!(fed, Some(Ok(()))) || !come.join("Contents/MacOS/chuck").is_file() {
                return Err("it couldn't be unpacked: nothing was changed".into());
            }
            let says = tried(&come.join("Contents/MacOS/chuck"))?;
            // (the old one is there until the new one stands in its place)
            let old = new.join("old.app");
            std::fs::rename(app, &old).map_err(|e| e.to_string())?;
            if let Err(e) = std::fs::rename(&come, app) {
                let _ = std::fs::rename(&old, app);
                return Err(format!("it couldn't be put in its place ({e}): nothing was changed"));
            }
            line(&format!("{says} is in {}", app.display()));
            return Ok(());
        }
        // (one file, called chuck, and nothing else of it is looked at)
        let mut tar = Command::new("/usr/bin/tar").args(["-xzOf", "-", "chuck"]).stdin(Stdio::piped()).stdout(std::fs::File::create(&new).map_err(|e| e.to_string())?).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        let fed = tar.stdin.take().map(|mut i| std::io::Write::write_all(&mut i, &packed));
        if !tar.wait().is_ok_and(|s| s.success()) || !matches!(fed, Some(Ok(()))) {
            return Err("it couldn't be unpacked: nothing was changed".into());
        }
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        let says = tried(&new)?;
        std::fs::rename(&new, &own).map_err(|e| e.to_string())?;
        line(&format!("{says} is in {}", own.display()));
        Ok(())
    };
    let r = put();
    gone();
    r
}

/// Download the branch's installer and run it (no system packages, no voice
/// download): it builds and installs the new binary. Each line of its
/// output goes to `line`. Ok when it installed the new Chuck.
#[cfg(not(target_os = "macos"))]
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
    // (not every Linux has bash, and the script is for any shell)
    let mut cmd = Command::new("sh");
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

#[cfg_attr(target_os = "macos", allow(dead_code))]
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
    use super::{utc, Build, Coming};

    #[test]
    fn colours_are_dropped_from_the_installer_output() {
        assert_eq!(super::strip_ansi("\u{1b}[38;5;42m✓ chuck installed\u{1b}[0m"), "✓ chuck installed");
    }

    #[test]
    fn the_sum_of_one_file() {
        let (a, b) = ("a".repeat(64), "B".repeat(64));
        let sums = format!("{a}  ./chuck-on-mac-arm64.tar.gz\n{b}  chuck-on-mac-x86_64.tar.gz\nshort  bad.tar.gz\n");
        assert_eq!(super::sum_of(&sums, "chuck-on-mac-arm64.tar.gz"), Some(a));
        assert_eq!(super::sum_of(&sums, "chuck-on-mac-x86_64.tar.gz"), Some("b".repeat(64)));
        assert_eq!((super::sum_of(&sums, "bad.tar.gz"), super::sum_of(&sums, "mac-arm64.tar.gz"), super::sum_of("Not Found", "x")), (None, None, None));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn a_newer_build_is_one_that_is_not_in() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let build = |sha: &str| Build { sha: sha.into(), version: "99.1.0".into() };
        assert_eq!(super::newer(Some(a.clone()), build(&b)), Some(build(&b)));
        assert_eq!(super::newer(Some(a.clone()), build(&a)), None);
        assert_eq!(super::newer(Some(a[..12].into()), build(&a)), None);
        // an older one, or this very one from another commit, is no update
        let numbered = |v: &str| Build { sha: b.clone(), version: v.into() };
        assert_eq!((super::newer(Some(a.clone()), numbered("19.0.0")), super::newer(Some(a.clone()), numbered(env!("CARGO_PKG_VERSION")))), (None, None));
        assert!(super::newer(Some(a.clone()), numbered("")).is_some());
        for (one, other, ahead) in [("19.10.0", "19.9.9", true), ("19.9.10", "19.9.9", true), ("19.9.9", "19.10.0", false), ("20.0.0", "19.99.99", true), ("19.6.0", "19.6.0", false), ("next", "19.6.0", true)] {
            assert_eq!(numbered(one).ahead(other), ahead, "{one} {other}");
        }
        // built by hand, or never looked
        assert_eq!((super::newer(None, build(&b)), super::newer(Some(b), Build::default())), (None, None));
    }

    #[test]
    fn one_on_its_way_says_when() {
        let runs = |status: &str| format!(r#"{{"workflow_runs":[{{"head_sha":"{}","status":"{status}","run_started_at":"2026-12-23T16:03:47Z"}}]}}"#, "e".repeat(40));
        let at = utc("2026-12-23T16:03:47Z").unwrap();
        assert_eq!(at, 1_798_041_827.0);
        let left = |after: f64| Coming::told(&runs("in_progress"), at + after * 60.0).unwrap();
        assert_eq!((left(0.0).minutes, left(5.5).minutes, left(40.0).minutes, left(-9.0).minutes), (15, 10, 2, 15));
        assert_eq!(left(5.0).said(), "A new Chuck is being tested right now and should be ready in about 10 minutes");
        assert!(Coming::told(&runs("completed"), at).is_none() && Coming::told("<html>", at).is_none() && Coming::told(r#"{"workflow_runs":[]}"#, at).is_none());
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
