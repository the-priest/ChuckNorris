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
    chuck_device::health::Report { device: ITSELF.into(), what: format!("Version {}", checks.iter().find(|k| k.name == ITSELF).map_or(env!("CARGO_PKG_VERSION"), |k| &k.detail)),
                                   when: chuck_store::ledger::local_stamp("%Y-%m-%d %H:%M"), findings }
}

fn c(name: &'static str, state: State, detail: impl Into<String>) -> Check {
    Check { name, state, detail: detail.into() }
}

fn many(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Every check, in order. Takes a few seconds (it talks to the network);
/// run it off the main thread.
pub fn run(folder: Option<&Path>, mcp: Option<&chuck_mcp::Manager>) -> Vec<Check> {
    let s = Settings::load();
    let mut out = Vec::new();
    // (what asks the network asks at once: together they take as long as the slowest)
    let account = crate::account::account(&s);
    let web = setup::web(&s);
    let probe = folder.map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
    let (newest, models, found, servers) = std::thread::scope(|t| {
        // (each of these is started once and asked for its version)
        let servers: Vec<_> = chuck_code::lsp::LANGS.iter().map(|(l, _, _)| { let probe = &probe; (*l, t.spawn(move || chuck_code::lsp::server_for(l, probe))) }).collect();
        let newest = t.spawn(crate::update::check);
        let models = t.spawn(|| account.as_ref().map_err(Clone::clone).and_then(|a| a.check(&s)));
        let found = web.search("linux kernel", 3);
        (newest.join(), models.join(), found, servers.into_iter().map(|(l, s)| (l, s.join().ok().flatten())).collect::<Vec<_>>())
    });
    let (newest, models) = (newest.unwrap_or_else(|_| Err("the check failed".into())), models.unwrap_or_else(|_| Err("the check failed".into())));
    out.push(c("Chuck", State::Ok, match crate::update::installed() {
        Some(h) => format!("{} · built from {} ({})", env!("CARGO_PKG_VERSION"), &h[..10.min(h.len())], crate::update::BRANCH),
        None => format!("{} · built from source", env!("CARGO_PKG_VERSION")),
    }));
    match newest {
        Ok(crate::update::Found::UpToDate(_)) => out.push(c("Updates", State::Ok, "this is the newest version")),
        Ok(crate::update::Found::Newer { latest, .. }) => out.push(c("Updates", State::Warn,
            format!("{} is out: /update installs it", latest.name()))),
        Ok(crate::update::Found::Unknown { .. }) => out.push(c("Updates", State::Ok, "built from source: update with git pull")),
        Err(e) => out.push(c("Updates", State::Warn, format!("couldn't ask GitHub: {e}"))),
    }
    // the model API, for real
    match account {
        Err(e) => out.push(c("The AI", State::Fail, e)),
        Ok(a) => match models {
            Err(e) => out.push(c("The AI", State::Fail, e)),
            Ok(live) => {
                out.push(c("The AI", State::Ok, format!("{} answers · {}{}", a.provider.name, many(live.len(), "model"),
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
        None => out.push(c("Sandbox", State::Warn, format!("bubblewrap is missing, so a project's commands can't be kept inside its folder: {}",
            chuck_tools::packages::how("bubblewrap")))),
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
    match found {
        Ok(_) => out.push(c("Web search", State::Ok, "works")),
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
    // the screen, where there is one
    use chuck_device::screen;
    if screen::has_display() {
        let missing: Vec<String> = [screen::eyes().err(), screen::hands().err(),
            (!screen::reads()).then(|| "to find a button by its name, install tesseract".to_string())].into_iter().flatten().collect();
        out.push(if missing.is_empty() { c("Screen", State::Ok, "Chuck can see it, find what stands on it, and use the mouse and keyboard") } else {
            c("Screen", State::Warn, format!("Chuck can't use other programs' windows yet: {}", missing.join(". And ")))
        });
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
            out.push(c("MCP servers", State::Ok, "none set up (chuck mcp adds some)"));
        }
        for x in st {
            use chuck_mcp::State as S;
            let state = match x.state { S::Running | S::Off => State::Ok, S::Failed => State::Fail, _ => State::Warn };
            let how = if x.state == S::SignIn { format!("{}: chuck mcp login {}", x.detail, x.name) } else { x.detail };
            out.push(Check { name: "MCP server", state, detail: format!("{}: {}{}", x.name, x.state.word(), if how.is_empty() { how } else { format!(", {how}") }) });
        }
    }
    let (mut there, mut not) = (Vec::new(), Vec::new());
    for (l, server) in servers {
        match server {
            Some(argv) => there.push(format!("{l} ({})", Path::new(&argv[0]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())),
            None => not.push(format!("{l}: {}", chuck_code::lsp::install_hint(l))),
        }
    }
    let there = if there.is_empty() { "none".to_string() } else { there.join(", ") };
    out.push(c("Language servers", State::Ok, if not.is_empty() { there } else { format!("{there}. More, if you write in one of these: {}", not.join("; ")) }));
    let reg = chuck_daemon::Registry::load(&chuck_daemon::Registry::default_path());
    let (all, off) = (reg.items.len(), reg.items.iter().filter(|d| !d.enabled()).count());
    out.push(c("Reminders and jobs", State::Ok, format!("{}{}; they run {}", if all == 0 { "none set up".into() } else { format!("{all} set up") },
                                             if off > 0 { format!(", {off} paused") } else { String::new() }, if chuck_daemon::always::is_on() { "from every login on" } else { "while Chuck is open (`chuck watch on`: always)" })));
    let mem = chuck_store::memory::Memory::at(&chuck_store::memory::Memory::default_path());
    out.push(c("Memory", State::Ok, match mem.all().len() { 0 => "nothing kept yet".to_string(), n => many(n, "fact") }));
    let data = chuck_store::ledger::data_dir();
    let _ = std::fs::create_dir_all(&data);
    match chuck_tools::path::room(&data).map(|b| b as f64 / 1e9) {
        Some(g) if g < 1.0 => out.push(c("Disk", State::Fail, format!("{g:.1} GB free where Chuck keeps its data"))),
        Some(g) if g < 5.0 => out.push(c("Disk", State::Warn, format!("{g:.1} GB free"))),
        Some(g) => out.push(c("Disk", State::Ok, format!("{g:.0} GB free"))),
        None => {}
    }
    let errs = chuck_store::crashlog::recent(3, 7);
    out.push(if errs.is_empty() { c("Errors", State::Ok, "none in the last 7 days") } else {
        c("Errors", State::Warn, format!("{} in the last 7 days, the last one {} {}: {}. The log is {}", errs.len(), errs[0].0,
            errs[0].1, errs[0].2.chars().take(160).collect::<String>(), chuck_store::crashlog::log_path().display()))
    });
    let ledger = chuck_store::Ledger::at(&chuck_store::Ledger::default_path());
    let v = ledger.verify();
    out.push(if v.ok { c("Record of commands", State::Ok, match v.count { 0 => "nothing in it yet".to_string(), n => format!("{}, and it is whole", many(n, "command")) }) } else {
        c("Record of commands", State::Fail, format!("it was changed, or part of it is lost: {}", v.message))
    });
    out
}
