//! /doctor and `chuck doctor`: every part Chuck depends on, checked for
//! real (the API answers, the sandbox runs, a search comes back), each with
//! what to do when it doesn't.

use crate::setup;
use chuck_store::Settings;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Ok,
    Warn,
    Fail,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub name: &'static str,
    pub state: State,
    pub detail: String,
}

/// Whose health this is, on its card.
pub const ITSELF: &str = "Chuck";

/// The checks as the health of a device is told: what's wrong first, the rest after it.
pub fn health(checks: &[Check]) -> chuck_device::health::Report {
    use chuck_device::health::{Finding, Level};
    let level = |s: &State| match s { State::Ok => Level::Good, State::Warn => Level::Warn, State::Fail => Level::Bad };
    let mut findings: Vec<Finding> = checks.iter().filter(|k| k.name != ITSELF)
        .map(|k| Finding { level: level(&k.state), title: k.name.into(), detail: k.detail.clone(), fix: String::new() }).collect();
    findings.sort_by_key(|f| f.level);
    chuck_device::health::Report { device: ITSELF.into(), what: format!("Version {}", env!("CARGO_PKG_VERSION")),
                                   when: chuck_store::ledger::local_stamp("%Y-%m-%d %H:%M"), findings }
}

fn c(name: &'static str, state: State, detail: impl Into<String>) -> Check {
    Check { name, state, detail: detail.into() }
}

fn free_gb(p: &Path) -> Option<f64> {
    let s = std::ffi::CString::new(p.display().to_string()).ok()?;
    let mut v: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(s.as_ptr(), &mut v) } == 0).then(|| v.f_bavail as f64 * v.f_frsize as f64 / 1e9)
}

/// Every check, in order. Takes a few seconds (it talks to the network);
/// run it off the main thread.
pub fn run(folder: Option<&Path>, mcp: Option<&chuck_mcp::Manager>) -> Vec<Check> {
    let s = Settings::load();
    let mut out = Vec::new();
    out.push(c("Chuck", State::Ok, match crate::update::installed() {
        Some(h) => format!("{} · built from {} ({})", env!("CARGO_PKG_VERSION"), &h[..10.min(h.len())], crate::update::BRANCH),
        None => format!("{} · built from source", env!("CARGO_PKG_VERSION")),
    }));
    match crate::update::check() {
        Ok(crate::update::Found::UpToDate(_)) => out.push(c("Updates", State::Ok, "this is the newest version")),
        Ok(crate::update::Found::Newer { latest, .. }) => out.push(c("Updates", State::Warn,
            format!("a newer Chuck is out ({}): /update installs it", &latest[..10.min(latest.len())]))),
        Ok(crate::update::Found::Unknown { .. }) => out.push(c("Updates", State::Ok, "built from source: update with git pull")),
        Err(e) => out.push(c("Updates", State::Warn, format!("couldn't ask GitHub: {e}"))),
    }
    // the model API, for real
    let probe = folder.map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
    match crate::account::account(&s) {
        Err(e) => out.push(c("The AI", State::Fail, e)),
        Ok(a) => match a.check(&s) {
            Err(e) => out.push(c("The AI", State::Fail, e)),
            Ok(live) => {
                out.push(c("The AI", State::Ok, format!("{} answers · {} models{}", a.provider.name, live.len(),
                           a.from_env.map(|v| format!(" · the key is from {v}")).unwrap_or_default())));
                let mut m = setup::models(&s);
                match setup::settle(&mut m, &a, &live) {
                    Ok(notes) if notes.is_empty() => out.push(c("Models", State::Ok, format!("{}{}", m.main,
                        if m.vision.is_empty() { ", no eyes: it can't look at pictures".into() } else if chuck_model::sees_images(&m.main) {
                            ", which sees pictures too".to_string() } else { format!(", eyes {}", m.vision) }))),
                    Ok(notes) => out.push(c("Models", State::Warn, notes.join("; "))),
                    Err(e) => out.push(c("Models", State::Fail, e)),
                }
            }
        },
    }
    let spend = chuck_store::Spend::at(&chuck_store::Spend::default_path());
    let now = chuck_sandbox::now_secs();
    let (dl, ml) = (s.num("budget_day_usd", 0.0, 0.0, 1e5), s.num("budget_month_usd", 0.0, 0.0, 1e6));
    let lim = |v: f64| if v > 0.0 { format!("your limit: {}", chuck_model::fmt_usd(v)) } else { "no limit".into() };
    out.push(c("Spending", if spend.over(dl, ml).is_some() { State::Fail } else { State::Ok },
               format!("today {} ({}) · this month {} ({})", chuck_model::fmt_usd(spend.today(now)), lim(dl),
                       chuck_model::fmt_usd(spend.month(now)), lim(ml))));
    // the sandbox, for real
    match chuck_sandbox::bwrap() {
        None => out.push(c("Sandbox", State::Warn, "bubblewrap isn't installed: a project's commands can't be kept \
            inside its folder (pacman -Syu bubblewrap / apt install bubblewrap)")),
        Some(b) => {
            let ok = std::process::Command::new(&b).args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "true"])
                .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|st| st.success());
            out.push(if ok { c("Sandbox", State::Ok, "bubblewrap works") } else {
                c("Sandbox", State::Fail, "bubblewrap is installed but can't start a sandbox here (user namespaces off?)")
            });
        }
    }
    if let Some(f) = folder {
        out.push(c("This folder", State::Ok, format!("{} · {}", f.display(), setup::access_of(&s, f).label())));
    }
    // research, for real
    let web = setup::web(&s);
    match web.search("linux kernel", 3) {
        Ok(h) => out.push(c("Web search", State::Ok, format!("{} results", h.len()))),
        Err(e) => out.push(c("Web search", State::Warn, format!("{}. Set your own SearXNG in Settings › Web", e.to_string().trim_end_matches('.')))),
    }
    let pref = setup::browser_pref(&s);
    use chuck_web::browser::{pick, Purpose};
    match pick(&pref, Purpose::Check) {
        Ok(e) => out.push(c("Browser", State::Ok, format!("{}: checks the pages Chuck builds", e.describe()))),
        Err(e) => out.push(c("Browser", State::Warn, format!("{e}: Chuck can't check web pages"))),
    }
    match pick(&pref, Purpose::Read) {
        Ok(e) => out.push(c("Blocked pages", if matches!(e, chuck_web::browser::Engine::Camoufox(_)) { State::Ok } else {
                State::Warn }, format!("read with {}{}", e.describe(), if matches!(e, chuck_web::browser::Engine::Camoufox(_)) {
                String::new() } else {
                    // why not Camoufox, exactly (not installed, or its browser not downloaded)
                    format!(". Camoufox gets past more bot checks. {}",
                            chuck_web::camoufox::find(None).err().unwrap_or_else(|| chuck_web::camoufox::INSTALL.into()))
                }))),
        Err(e) => out.push(c("Blocked pages", State::Warn, format!("{e}: pages that need JavaScript or turn bots away \
            can't be read"))),
    }
    // voice
    let vp = chuck_voice::Prefs::from(&s);
    let voice = chuck_voice::Voice::new();
    // (what isn't there says how it comes to be there)
    let told = |ok: bool, how: String| (if ok { State::Ok } else { State::Warn }, if ok { how } else { format!("{how}. {}", chuck_voice::listen::HOW) });
    let (is, how) = told(matches!(voice.engine_for(&vp), Some("kokoro" | "piper")), voice.status(&vp));
    out.push(c("Voice", is, how));
    let ear = chuck_voice::Ear::from(&s);
    let (is, how) = told(ear.ready(), ear.status(s.str("mic_command").unwrap_or("")));
    out.push(c("Voice input", is, how));
    // MCP and language servers
    if let Some(m) = mcp {
        let st = m.status();
        if st.is_empty() {
            out.push(c("MCP servers", State::Ok, "none set up"));
        }
        for x in st {
            out.push(Check { name: "MCP server", state: if x.state == "running" { State::Ok } else if x.state == "failed" {
                State::Fail } else { State::Warn }, detail: format!("{}: {} {}", x.name, x.state, x.detail) });
        }
    }
    let langs: Vec<String> = chuck_code::lsp::LANGS.iter().map(|(l, _, _)| match chuck_code::lsp::server_for(l, &probe) {
        Some(argv) => format!("{l}: {}", Path::new(&argv[0]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        None => format!("{l}: none (install {})", chuck_code::lsp::install_hint(l)),
    }).collect();
    out.push(c("Language servers", State::Ok, langs.join(" · ")));
    let reg = chuck_daemon::Registry::load(&chuck_daemon::Registry::default_path());
    out.push(c("Reminders and jobs", State::Ok, format!("{} set up, {} on; they run {}", reg.items.len(),
                                             reg.items.iter().filter(|d| d.enabled()).count(),
                                             if chuck_daemon::always::is_on() { "from every login on" } else { "while Chuck is open (`chuck watch on`: always)" })));
    let mem = chuck_store::memory::Memory::at(&chuck_store::memory::Memory::default_path());
    out.push(c("Memory", State::Ok, format!("{} facts", mem.all().len())));
    let data = chuck_store::ledger::data_dir();
    let _ = std::fs::create_dir_all(&data);
    match free_gb(&data) {
        Some(g) if g < 1.0 => out.push(c("Disk", State::Fail, format!("{g:.1} GB free where Chuck keeps its data"))),
        Some(g) if g < 5.0 => out.push(c("Disk", State::Warn, format!("{g:.1} GB free"))),
        Some(g) => out.push(c("Disk", State::Ok, format!("{g:.0} GB free"))),
        None => {}
    }
    let errs = chuck_store::crashlog::recent(3, 7);
    out.push(if errs.is_empty() { c("Errors", State::Ok, "none in the last 7 days") } else {
        c("Errors", State::Warn, format!("{} in the last 7 days, latest {} {}: {}. The log is {}", errs.len(), errs[0].0,
            errs[0].1, errs[0].2.chars().take(160).collect::<String>(), chuck_store::crashlog::log_path().display()))
    });
    let ledger = chuck_store::Ledger::at(&chuck_store::Ledger::default_path());
    let v = ledger.verify();
    out.push(if v.ok { c("Evidence ledger", State::Ok, format!("{} commands recorded; the chain checks out", v.count)) } else {
        c("Evidence ledger", State::Fail, format!("the chain is broken: {}", v.message))
    });
    out
}
