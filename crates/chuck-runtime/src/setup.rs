//! From the user's settings to a ready job: the model's client, reasoning,
//! budgets, the folder's access, the ledgers — the same for `chuck run` and
//! the window, so the two can never disagree.

use chuck_win::names::Real;
use crate::account::{account, account_of, get, put, Account};
use crate::backup::{Ready, Second};
use crate::RuntimeConfig;
use chuck_core::{Models, Quota};
use chuck_model::{fmt_usd, ChatModel, Effort, ModelError, Reasoning, Tuning};
use chuck_sandbox::Access;
use chuck_store::{Ledger, Settings, Spend};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// The client the session's jobs share, and the account's model list: one
/// connection (kept alive between jobs, so no new handshake each time) and one
/// model-list call an hour, not one of each per job.
struct Warm {
    account: Account,
    tuning: Tuning,
    client: Arc<dyn ChatModel>,
    live: Option<(std::time::Instant, Vec<String>)>,
}

static WARM: std::sync::Mutex<Option<Warm>> = std::sync::Mutex::new(None);

/// How long the account's model list is trusted.
const LIVE_FOR: Duration = Duration::from_secs(3600);

/// The shared client for these settings (made again when the service, its
/// key or how it's spoken to changed).
pub fn shared_client(s: &Settings) -> Result<(Account, Arc<dyn ChatModel>), String> {
    let (account, tuning) = {
        let a = account(s)?;
        let t = a.tuning(s);
        (a, t)
    };
    let mut w = WARM.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(warm) = w.as_ref().filter(|w| w.account == account && w.tuning == tuning) {
        return Ok((account, warm.client.clone()));
    }
    let client = account.connect(s);
    *w = Some(Warm { account: account.clone(), tuning, client: client.clone(), live: None });
    Ok((account, client))
}

/// Its server is up, and still busy with loading its model (503, for a big one a minute and more).
fn loading(e: &ModelError) -> bool {
    matches!(e, ModelError::Http { status: 503, .. })
}

/// Asked again while it loads, for so many times: a program just started is no broken one.
fn once_loaded<T>(times: u32, pause: Duration, ask: impl Fn() -> Result<T, ModelError>) -> Result<T, ModelError> {
    for _ in 0..times {
        match ask() {
            Err(e) if loading(&e) => std::thread::sleep(pause),
            r => return r,
        }
    }
    ask()
}

/// The account's models (asked at most once an hour; a server on this
/// computer every time: its list changes with every download).
fn live_models(account: &Account, client: &Arc<dyn ChatModel>) -> Result<Vec<String>, ModelError> {
    let ask = || client.list_models();
    if account.local() && !cfg!(test) {
        return once_loaded(20, Duration::from_millis(500), ask);
    }
    {
        let w = WARM.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, live)) = w.as_ref().filter(|w| w.account == *account).and_then(|w| w.live.as_ref()) {
            if at.elapsed() < LIVE_FOR {
                return Ok(live.clone());
            }
        }
    }
    // the list is kept on disk too (an hour), so `chuck run` — one job per process — skips the call as well
    let file = crate::default_store().with_file_name("models.json");
    // (for this service and this key: another account may have other models; the key itself isn't written)
    let tag = format!("{}\n", account.tag());
    let on_disk = std::fs::metadata(&file).ok().and_then(|m| m.modified().ok())
        .filter(|t| t.elapsed().is_ok_and(|age| age < LIVE_FOR))
        .and_then(|_| std::fs::read_to_string(&file).ok())
        .and_then(|t| t.strip_prefix(&tag).map(|rest| rest.lines().map(String::from).collect::<Vec<_>>()))
        .filter(|l| !l.is_empty());
    let live = match on_disk {
        Some(l) => l,
        None => {
            let l = ask().inspect_err(|e| {
                // (one that doesn't answer isn't asked before every job)
                let ago = std::time::Instant::now().checked_sub(LIVE_FOR - Duration::from_secs(300));
                let mut w = WARM.lock().unwrap_or_else(|e| e.into_inner());
                if let (ModelError::Timeout, Some(ago), Some(warm)) = (e, ago, w.as_mut().filter(|w| w.account == *account)) {
                    warm.live = Some((ago, Vec::new()));
                }
            })?;
            if let Some(d) = file.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(&file, format!("{tag}{}", l.join("\n")));
            l
        }
    };
    let mut w = WARM.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(warm) = w.as_mut().filter(|w| w.account == *account) {
        warm.live = Some((std::time::Instant::now(), live.clone()));
    }
    Ok(live)
}

/// Get the client and the model list ready in the background (the window,
/// at start): the first job then starts at once.
pub fn warm_up(s: &Settings) {
    let s = s.clone();
    let _ = std::thread::Builder::new().name("chuck-warm".into()).spawn(move || {
        if let Ok((account, client)) = shared_client(&s) {
            let _ = live_models(&account, &client);
        }
    });
}

/// What Chuck may do in a folder: what was chosen for it (`folder_access`:
/// path → mode), else for every folder (`access`), else full access.
pub fn access_of(s: &Settings, folder: &Path) -> Access {
    let everywhere = s.str("access").map_or(Access::DEFAULT, Access::parse);
    let Some(map) = s.map.get("folder_access").and_then(|v| v.as_object()) else { return everywhere };
    map.iter().find(|(k, _)| same_folder(k, folder)).and_then(|(_, v)| v.as_str()).map_or(everywhere, Access::parse)
}

fn same_folder(key: &str, folder: &Path) -> bool {
    let p = Path::new(key);
    p == folder || p.real().is_ok_and(|c| c == folder)
}

/// Choose it, for one folder or (None) for every folder without a choice of
/// its own. The settings still have to be saved.
pub fn set_access(s: &mut Settings, folder: Option<&Path>, access: Access) {
    let Some(folder) = folder else {
        s.set("access", access.key().into());
        return;
    };
    let mut map = s.map.get("folder_access").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    map.retain(|k, _| !same_folder(k, folder));
    if access != s.str("access").map_or(Access::DEFAULT, Access::parse) {
        map.insert(folder.display().to_string(), access.key().into());
    }
    s.set("folder_access", serde_json::Value::Object(map));
}

/// When Chuck thinks before it acts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thinking {
    /// When it pays: to plan real work, and when something went wrong.
    Smart,
    Off,
    /// Always, this deep: at the start of every job and after something fails; from High on before every step.
    Always(Effort),
}

/// Every choice there is: what it's called, and what it means.
pub const LEVELS: [(Thinking, &str, &str); 6] = [
    (Thinking::Smart, "Auto", "Thinks real work through, and again after a mistake. Quick things stay quick"),
    (Thinking::Off, "Off", "Straight to work, the fastest. Only a mistake makes it stop and think"),
    (Thinking::Always(Effort::Low), "Low", "A short thought before each job, and after a setback"),
    (Thinking::Always(Effort::Medium), "Medium", "Thinks each job through before it begins, and after a setback"),
    (Thinking::Always(Effort::High), "High", "Thinks before every step. Slower, and better at hard work"),
    (Thinking::Always(Effort::Max), "Max", "As deep as the AI can go, before every step. For the hardest work there is"),
];

impl Thinking {
    pub fn name(self) -> &'static str {
        LEVELS.iter().find(|l| l.0 == self).map_or("Auto", |l| l.1)
    }

    /// What it means, in a sentence.
    pub fn what(self) -> &'static str {
        LEVELS.iter().find(|l| l.0 == self).map_or("", |l| l.2)
    }

    /// As people say it: "mid", "MAX", "when it helps", "none".
    pub fn parse(s: &str) -> Option<Thinking> {
        let w = s.trim().to_lowercase();
        Some(match w.as_str() {
            "auto" | "automatic" | "smart" | "default" | "when it helps" => Thinking::Smart,
            "off" | "none" | "no" | "never" | "0" | "zero" => Thinking::Off,
            w => Thinking::Always(Effort::parse(w)?),
        })
    }
}

pub fn thinking(s: &Settings) -> Thinking {
    match s.map.get("reasoning_budget").and_then(|v| v.as_f64()) {
        None => Thinking::Smart,
        Some(v) if v < 1.0 => Thinking::Off,
        Some(v) => Thinking::Always(Effort::of(v.min(32768.0) as u32)),
    }
}

/// How hard and when a job thinks, as the settings have it.
pub fn think_as(s: &Settings, cfg: &mut RuntimeConfig) {
    let deep = match thinking(s) { Thinking::Always(e) => Some(e), _ => None };
    // (how deep. How long that takes is up to it: see `musing`)
    cfg.reasoning = Reasoning { budget: deep.map_or(0, Effort::tokens) };
    cfg.think_each_step = deep >= Some(Effort::High);
    cfg.think_to_plan = thinking(s) == Thinking::Smart;
    // no thinking keeps Chuck quick; when something went wrong, a moment's thought is what gets it unstuck
    cfg.think_when_stuck = if s.map.get("think_when_stuck").and_then(|v| v.as_bool()) == Some(false) { 0 } else { 6144 };
}

/// The characters there are, as a person calls them and what they mean: (is it the conservative one, its name, what it is).
pub const CHARACTERS: &[(bool, &str, &str)] = &[
    (false, "Off", "As he always was: about the work, and with no views of his own"),
    (true, "Conservative", "Right-wing through and through: God, family, country, and no apologies for it. Facts and the work stay as they are"),
];

/// "conservative", "on", "off": which of them is meant.
pub fn character_of(word: &str) -> Option<bool> {
    match word.trim().to_lowercase().as_str() {
        "conservative" | "right" | "right-wing" | "on" => Some(true),
        "off" | "none" | "neutral" | "normal" | "default" => Some(false),
        _ => None,
    }
}

/// Is his conservative character switched on? (Off unless the user wants it.)
pub fn conservative(s: &Settings) -> bool {
    s.map.get("conservative").and_then(|v| v.as_bool()) == Some(true)
}

pub fn set_thinking(s: &mut Settings, t: Thinking) {
    match t {
        Thinking::Smart => { s.map.remove("reasoning_budget"); }
        Thinking::Off => s.set("reasoning_budget", 0.into()),
        Thinking::Always(e) => s.set("reasoning_budget", e.tokens().into()),
    }
}

/// Once each: calls as text (faster, and what works best with DeepSeek);
/// then thinking where it pays, for those a faster Chuck had it turned off
/// for. What is chosen in Settings afterwards sticks.
pub fn migrate() {
    let mut s = Settings::load();
    if s.problem.is_some() {
        return; // (it couldn't be read: the user is told so, and it isn't written over)
    }
    let (fast, smart) = (s.map.contains_key("fast_v2"), s.map.contains_key("smart_v3"));
    if fast && smart {
        return;
    }
    if !fast {
        s.set("native_tools", false.into());
        s.set("fast_v2", true.into());
        set_thinking(&mut s, Thinking::Smart);
    }
    if !smart {
        if thinking(&s) == Thinking::Off {
            set_thinking(&mut s, Thinking::Smart);
        }
        s.set("smart_v3", true.into());
    }
    let _ = s.save();
}

/// The models as chosen for the service in use ("" for one left to Chuck:
/// see `settle`).
pub fn models(s: &Settings) -> Models {
    let Some(p) = crate::account::chosen(s) else { return Models::default() };
    Models { main: get(s, p.id, "model").unwrap_or_default(), vision: get(s, p.id, "vision").unwrap_or_default() }
}

/// The models a job will use: the chosen ones checked against what the
/// account has, the service's own where nothing was chosen. Returns what
/// the user should hear about.
pub fn settle(m: &mut Models, account: &Account, live: &[String]) -> Result<Vec<String>, String> {
    let p = account.provider;
    // (a free one stays a free one: when it is gone, or was never chosen, the best of the others that cost nothing)
    let was = m.main.clone();
    if account.free && was.is_empty() || chuck_model::is_free(&was) {
        let mut notes = Vec::new();
        if was.is_empty() || was != chuck_model::ANY_FREE && !live.is_empty() && !live.contains(&was) {
            m.main = chuck_core::models::best_free(live).unwrap_or_else(|| chuck_model::ANY_FREE.into());
            if !was.is_empty() {
                notes.push(format!("{was} isn't given away any more; using {}, which is free too", m.main));
            }
        }
        if m.vision.is_empty() {
            m.vision = if chuck_model::sees_images(&m.main) { m.main.clone() } else { chuck_model::ANY_FREE.into() };
        }
        return Ok(notes);
    }
    if m.main.is_empty() && p.main.first().is_some_and(|m| m.to_lowercase().contains("deepseek")) {
        // left to Chuck: the best DeepSeek V4.1 this account has today, not the one this was written with
        m.main = chuck_core::models::best_deepseek(live).unwrap_or_default();
    }
    let mut notes: Vec<String> = m.resolve_with(live, p.main, p.vision).into_iter().filter(|(from, _)| !from.is_empty())
        .map(|(from, to)| format!("{from} isn't on your account; using {to}")).collect();
    if m.main.is_empty() {
        // a server of your own with none of the usual names: the best it has
        m.main = chuck_core::models::best_known(live).or_else(|| p.main.first().map(|m| m.to_string()))
            .ok_or_else(|| format!("{} has no model Chuck can use: choose one with `chuck models <name>`", p.name))?;
    }
    if m.vision.is_empty() && chuck_model::sees_images(&m.main) {
        m.vision = m.main.clone();
    }
    if account.local() && !live.is_empty() && !live.contains(&m.main) {
        let on = if p.id == "custom" { "your service" } else { p.name };
        let more = if live.len() > 6 { format!(" and {} more", live.len() - 6) } else { String::new() };
        notes.push(format!("{} isn't on {on} (it has: {}{more})", m.main, live[..live.len().min(6)].join(", ")));
    }
    Ok(notes)
}

/// Everything a job needs, from the settings.
pub struct Setup {
    pub model: Arc<dyn ChatModel>,
    pub cfg: RuntimeConfig,
    /// This job's cap, already clipped to what the day/month limits leave.
    pub usd: f64,
    /// Things worth telling the user before the job starts.
    pub notes: Vec<String>,
}

/// The web as the settings have it: the user's own SearXNG first, their
/// proxy (else the environment's), their fetch timeout.
pub fn web(s: &Settings) -> chuck_web::Web {
    let proxy = s.str("proxy").map(str::trim).filter(|p| !p.is_empty())
        .map_or(chuck_web::Proxy::Env, |p| chuck_web::Proxy::Url(p.to_string()));
    chuck_web::Web::new(chuck_web::Config {
        searx_own: s.str("searx_url").map(|u| u.trim().trim_end_matches('/').to_string()).filter(|u| !u.is_empty()),
        proxy,
        timeout: std::time::Duration::from_secs_f64(s.num("fetch_timeout", 8.0, 3.0, 30.0)),
        browser: (s.map.get("stealth_fetch").and_then(|v| v.as_bool()) != Some(false)).then(|| browser_pref(s)),
        ..chuck_web::Config::default()
    })
}

/// Which browser drives ```browse``` and reads the pages a plain fetch can't
/// (Settings › Web; the Python app's `browser` setting): "auto",
/// "camoufox", "brave", "chromium", "chrome", or a path.
pub fn browser_pref(s: &Settings) -> String {
    s.str("browser").map(str::trim).filter(|b| !b.is_empty()).unwrap_or("auto").to_string()
}

/// Language servers, with the user's choices (settings `lsp_servers`:
/// {"python": "pylsp"} or {"rust": ["rust-analyzer"]}) over the ones found.
pub fn lsp(s: &Settings) -> chuck_code::Manager {
    let m = chuck_code::Manager::new();
    if let Some(map) = s.map.get("lsp_servers").and_then(|v| v.as_object()) {
        for (lang, v) in map {
            let argv: Vec<String> = match v {
                serde_json::Value::String(cmd) => cmd.split_whitespace().map(String::from).collect(),
                serde_json::Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                _ => continue,
            };
            if !argv.is_empty() {
                m.set_server(lang, argv);
            }
        }
    }
    m
}

/// How long a conversation with `main` may be, in letters. (`silent`: it isn't asked itself.)
fn holds(s: &Settings, account: &Account, client: &Arc<dyn ChatModel>, main: &str, silent: bool) -> usize {
    let usual = if main.to_lowercase().contains("deepseek-v4") && !account.local() {
        // a million tokens, and what is sent again costs next to nothing: it remembers the whole job
        1_200_000
    } else {
        RuntimeConfig::default().context_chars
    };
    let said = if silent || s.map.contains_key("local_context") || !chuck_model::is_near(&account.base) { None } else { client.window(main) };
    match said {
        // (it says itself how much it holds)
        Some(n) => (n as usize / 2 * 3).min(1_200_000),
        // half its context for what it reads, the rest for what it writes (about three characters to a token)
        None if account.local() => usual.min(crate::account::local_context(s) as usize / 2 * 3),
        None => usual,
    }
}

/// The user's second AI, as the settings name it: `second_service`, and `second_model` ("" for the best there);
/// `second_goes_on` and `second_advises` say what it is for (both, unless turned off). Err: chosen, and why it can't be.
pub fn second(s: &Settings) -> Result<Option<Second>, String> {
    let Some(p) = s.str("second_service").and_then(chuck_model::provider) else { return Ok(None) };
    let on = |k: &str| s.map.get(k).and_then(|v| v.as_bool()) != Some(false);
    let first = account(s)?;
    let its = account_of(s, p)?;
    let mut one = s.clone();
    one.set("provider", p.id.into());
    if let Some(m) = s.str("second_model").map(str::trim).filter(|m| !m.is_empty()) {
        put(&mut one, p.id, "model", m);
    }
    if first.tag() == its.tag() && models(&one) == models(s) {
        return Err(format!("the second AI is the same as the first: choose another service, or another model of {}", p.name));
    }
    let (base, name) = (its.base.clone(), its.name().to_string());
    let open = Box::new(move || {
        let client = its.connect(&one);
        let mut m = models(&one);
        let (live, silent) = match live_models(&its, &client) {
            Ok(l) => (l, false),
            Err(e) if its.local() || matches!(e, ModelError::Unauthorized) => return Err(its.explain(&e)),
            Err(_) => (Vec::new(), true),
        };
        settle(&mut m, &its, &live)?;
        let chars = holds(&one, &its, &client, &m.main, silent);
        Ok(Ready { model: client, models: m, chars })
    });
    let mut two = Second::new(first.name(), &name, &base, open);
    (two.goes_on, two.advises) = (on("second_goes_on"), on("second_advises"));
    Ok(Some(two))
}

/// Build a job's setup for `folder`. `max_usd`: a cap for this job (else
/// the setting). Err: it can't start (no key, over a limit…).
pub fn from_settings(s: &Settings, folder: &Path, max_usd: Option<f64>) -> Result<Setup, String> {
    let mut notes = Vec::new();
    if let Some(p) = &s.problem {
        notes.push(p.clone());
    }
    let (account, mut model) = shared_client(s)?;
    let two = second(s).unwrap_or_else(|e| {
        notes.push(format!("no second AI this time: {e}"));
        None
    });
    let mut cfg = RuntimeConfig { models: models(s), second: two.map(Arc::new), ..RuntimeConfig::default() };
    // (it can begin with the second, when the first is away already)
    let covered = cfg.second.as_ref().is_some_and(|x| x.goes_on);
    let (mut silent, mut stood_in) = (false, None);
    let live = match live_models(&account, &model) {
        Ok(l) if l.is_empty() && account.provider.id == "ollama" && !covered =>
            return Err("Ollama is running but has no model yet: run `ollama pull qwen3` (or any other), then try again".into()),
        Ok(l) => l,
        // busy with something else, or slow: it does without the list
        Err(ModelError::Timeout) => {
            silent = true;
            Vec::new()
        }
        // still loading its model: the job begins, and waits for it as for any AI that is away for a moment
        Err(e) if account.local() && loading(&e) && !cfg.models.main.is_empty() => {
            notes.push(format!("{} is still loading its model: I go on as soon as it's there", account.name()));
            silent = true;
            Vec::new()
        }
        // nothing on this computer answers: said now, not after hours of waiting for it
        Err(e) if (account.local() || matches!(e, ModelError::Unauthorized)) && !covered => return Err(account.explain(&e)),
        Err(_) => {
            silent = true;
            Vec::new()
        }
    };
    match settle(&mut cfg.models, &account, &live) {
        Ok(n) => notes.extend(n),
        // (nobody knows what models it has: the second does this job from its beginning)
        Err(e) => match cfg.second.take().filter(|x| x.goes_on && live.is_empty()).map(|x| x.ready().map(|r| (r, x))) {
            Some(Ok((r, x))) => {
                notes.push(format!("{} isn't answering: {} at {} does this job", x.first, r.models.main, x.name));
                (model, cfg.models, stood_in) = (r.model.clone(), r.models.clone(), Some(r.chars));
            }
            Some(Err(_)) if silent && account.local() => return Err(account.explain(&ModelError::Timeout)),
            _ => return Err(e),
        }
    }
    if let Some(v) = account.from_env.filter(|_| s.str("provider").is_none()) {
        notes.push(format!("using {} with the key in {v} (`chuck setup` to choose another)", account.provider.name));
    }
    cfg.context_chars = stood_in.unwrap_or_else(|| holds(s, &account, &model, &cfg.models.main, silent));
    // the tools as functions the API parses (off: every call written as a fenced block)
    cfg.native_tools = s.map.get("native_tools").and_then(|v| v.as_bool()).unwrap_or(false);
    cfg.debug = s.map.get("debug").and_then(|v| v.as_bool()).unwrap_or(false);
    // what gets in the agents' way is written down (always: it costs nothing), for it to be fixed
    chuck_store::snags::set_path(Some(chuck_store::snags::default_path()));
    think_as(s, &mut cfg);
    cfg.check_facts = s.map.get("check_facts").and_then(|v| v.as_bool()) != Some(false);
    cfg.prove = true;
    cfg.find_cause = s.map.get("find_cause").and_then(|v| v.as_bool()) != Some(false);
    cfg.conservative = conservative(s);
    cfg.read_orders = true;
    cfg.look_after = Some(std::time::Duration::from_secs(120));
    cfg.skills_auto = s.map.get("skills_auto").and_then(|v| v.as_bool()) != Some(false);
    cfg.persist = s.map.get("keep_going").and_then(|v| v.as_bool()).unwrap_or(true);
    let mut usd = max_usd.unwrap_or_else(|| s.num("fleet_job_usd", 2.0, 0.01, 1000.0));
    // the window's evidence chain and day/month spend: one history, one budget
    let spend = Arc::new(Spend::at(&Spend::default_path()));
    cfg.day_limit = s.num("budget_day_usd", 0.0, 0.0, 100_000.0);
    cfg.month_limit = s.num("budget_month_usd", 0.0, 0.0, 1_000_000.0);
    cfg.live_limits = true;
    if let Some(o) = spend.over(cfg.day_limit, cfg.month_limit) {
        return Err(format!("the {} spending limit ({}) is reached ({} spent). Raise it in Settings to go on",
                           if o.scope == "day" { "daily" } else { "monthly" }, fmt_usd(o.limit), fmt_usd(o.spent)));
    }
    if let Some(left) = spend.left(cfg.day_limit, cfg.month_limit) {
        usd = usd.min(left);
    }
    cfg.spend = Some(spend);
    cfg.audit = Some(Arc::new(Ledger::at(&Ledger::default_path())));
    if s.map.get("checkpoints").and_then(|v| v.as_bool()) != Some(false) {
        cfg.checkpoints = Some(chuck_store::checkpoint::default_store());
    }
    cfg.job_quota = Quota { usd: Some(usd), ..cfg.job_quota };
    cfg.cmd_timeout = std::time::Duration::from_secs_f64(s.num("command_timeout", 1800.0, 30.0, 86_400.0));
    cfg.web = Some(Arc::new(web(s)));
    cfg.browser = Some(browser_pref(s));
    cfg.image_model = s.str("image_model").map(str::trim).filter(|m| !m.is_empty()).map(String::from);
    cfg.resume_dir = Some(crate::resume::default_dir());
    cfg.memory = Some(Arc::new(chuck_store::memory::Memory::at(&chuck_store::memory::Memory::default_path())));
    cfg.sources = s.num("research_sources", 6.0, 1.0, 10.0) as usize;
    cfg.access = access_of(s, folder);
    let none = (!cfg.access.full()).then(|| chuck_sandbox::jail_here().err()).flatten();
    if let Some((none, true)) = none.map(|n| (n, cfg.access == Access::Guarded)) {
        notes.push(format!("{}, so commands can't be kept inside this folder: they still ask before naming anything \
            outside it, but one could reach further without saying so. {}", none.why(), none.fix()));
    } else if let Some(none) = none {
        notes.push(format!("this folder is {}, and for that commands need a sandbox, but {}. {}; until then they are \
            refused", cfg.access.label(), none.why(), none.fix()));
    }
    Ok(Setup { model, cfg, usd, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every level by its own name and as people say it, kept in the settings and found there again.
    #[test]
    fn a_server_that_still_loads_its_model_is_waited_for() {
        let n = std::cell::Cell::new(0);
        let busy = || ModelError::Http { status: 503, message: "Loading model".into() };
        let ask = |after: u32| { n.set(0); let n = &n; move || { n.set(n.get() + 1); if n.get() > after { Ok(n.get()) } else { Err(busy()) } } };
        assert_eq!(once_loaded(5, Duration::ZERO, ask(3)).unwrap(), 4);
        assert!(once_loaded(5, Duration::ZERO, ask(99)).is_err_and(|e| loading(&e)));
        assert_eq!(n.get(), 6);
        // (anything else is said at once)
        let t = std::cell::Cell::new(0);
        assert!(once_loaded(5, Duration::ZERO, || { t.set(t.get() + 1); Err::<(), _>(ModelError::Unauthorized) }).is_err());
        assert_eq!(t.get(), 1);
    }

    #[test]
    fn how_hard_it_thinks_is_said_and_kept() {
        let mut s = Settings::default();
        assert_eq!(thinking(&s), Thinking::Smart);
        for (level, name, what) in LEVELS {
            assert!(!what.is_empty() && !what.ends_with('.'));
            assert_eq!(Thinking::parse(name), Some(level), "{name}");
            assert_eq!(Thinking::parse(&format!(" {} ", name.to_uppercase())), Some(level));
            set_thinking(&mut s, level);
            assert_eq!((thinking(&s), level.name(), level.what()), (level, name, what));
        }
        for (said, is) in [("mid", "Medium"), ("maximum", "Max"), ("none", "Off"), ("automatic", "Auto")] {
            assert_eq!(Thinking::parse(said).map(Thinking::name), Some(is), "{said}");
        }
        assert!(["", "7", "loud", "high high"].iter().all(|w| Thinking::parse(w).is_none()));
        // (a number somebody wrote there before there were levels)
        s.set("reasoning_budget", 12_000.into());
        assert!(matches!(thinking(&s), Thinking::Always(_)));
    }

    #[test]
    fn the_accounts_model_list_is_asked_for_once_an_hour_not_once_a_job() {
        use std::io::{BufRead, BufReader, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", l.local_addr().unwrap());
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let a2 = asked.clone();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let mut r = BufReader::new(c.try_clone().unwrap());
                let mut line = String::new();
                let _ = r.read_line(&mut line);
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                a2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let b = r#"{"data":[{"id":"deepseek-ai/DeepSeek-V4.1-Flash-1017"}]}"#;
                let mut c = c;
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
            }
        });
        let cache = std::env::temp_dir().join(format!("chuck-models-cache-{}", std::process::id()));
        std::env::set_var("XDG_CACHE_HOME", &cache);
        // two processes' worth: neither shares the other's client, so only the file can save the second call
        let acct = |key: &str| Account { provider: chuck_model::provider("siliconflow").unwrap(), base: base.clone(),
                                         key: key.into(), from_env: None, free: false };
        let ask = |a: &Account| live_models(a, &a.connect(&Settings::default())).unwrap();
        for _ in 0..2 {
            assert_eq!(ask(&acct("sk-a")), vec!["deepseek-ai/DeepSeek-V4.1-Flash-1017".to_string()]);
        }
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
        // another key is another account: asked again
        ask(&acct("sk-b"));
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 2);
        std::env::remove_var("XDG_CACHE_HOME");
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn a_job_gets_the_services_own_models() {
        let acct = |id: &str, base: &str| Account { provider: chuck_model::provider(id).unwrap(), base: base.into(),
                                                    key: "k".into(), from_env: None, free: false };
        let live = |l: &[&str]| l.iter().map(|m| m.to_string()).collect::<Vec<_>>();
        let none = || Models { main: String::new(), vision: String::new() };
        // Claude sees: the same model looks at the screenshots
        let mut m = none();
        settle(&mut m, &acct("anthropic", "https://api.anthropic.com"), &live(&["claude-haiku-5-5", "claude-opus-5-6"])).unwrap();
        assert_eq!((m.main.as_str(), m.vision.as_str()), ("claude-opus-5-6", "claude-opus-5-6"));
        // the list couldn't be read: the first choice, not nothing
        let mut m = none();
        settle(&mut m, &acct("groq", "https://api.groq.com/openai/v1"), &[]).unwrap();
        assert_eq!(m.main, "openai/gpt-oss-120b");
        // new at OpenRouter: a free one, whatever else there is, and its eyes cost nothing either
        let or = |free: bool| Account { free, ..acct("openrouter", "https://openrouter.ai/api/v1") };
        let there = live(&["deepseek/deepseek-v4.1-flash", "google/gemini-4-hydrogen", "z-ai/glm-5.3:free", "openrouter/free"]);
        for (chosen, list, main, says) in [("", &there[..], "z-ai/glm-5.3:free", 0), ("", &[], "openrouter/free", 0), ("x/gone:free", &there[..], "z-ai/glm-5.3:free", 1),
                                           ("x/gone:free", &there[..2], "openrouter/free", 1), ("openrouter/free", &there[..2], "openrouter/free", 0)] {
            let mut m = Models { main: chosen.into(), vision: String::new() };
            let notes = settle(&mut m, &or(true), list).unwrap();
            assert_eq!((m.main.as_str(), m.vision.as_str(), notes.len()), (main, "openrouter/free", says), "{chosen} {notes:?}");
        }
        // who was there before, or chose one that costs something, keeps that
        for (chosen, free) in [("", false), ("deepseek/deepseek-v4.1-flash", true)] {
            let mut m = Models { main: chosen.into(), vision: String::new() };
            settle(&mut m, &or(free), &there).unwrap();
            assert_eq!((m.main.as_str(), m.vision.as_str()), ("deepseek/deepseek-v4.1-flash", "google/gemini-4-hydrogen"));
        }
        // DeepSeek V4.1: the newest build there is, unless the user chose one
        let sf = || acct("siliconflow", "https://api.siliconflow.com/v1");
        let flash = |b: &str| format!("deepseek-ai/DeepSeek-V4.1-Flash{b}");
        let there = live(&[&flash(""), &flash("-1017"), &flash("-1214"), "zai-org/GLM-5.3-Flash"]);
        let mut m = none();
        assert!(settle(&mut m, &sf(), &there).unwrap().is_empty());
        assert_eq!((m.main.as_str(), m.vision.as_str()), (flash("-1214").as_str(), "zai-org/GLM-5.3-Flash"));
        let mut m = Models { main: flash("-1017"), vision: String::new() };
        settle(&mut m, &sf(), &there).unwrap();
        assert_eq!(m.main, flash("-1017"));
        let mut m = none();
        settle(&mut m, &sf(), &[]).unwrap();
        assert_eq!(m.main, chuck_core::models::MAIN_MODEL);
        // whatever a server of one's own has
        let mut m = none();
        settle(&mut m, &acct("ollama", "http://127.0.0.1:11434"), &live(&["nomic-embed-text:v1", "phi4:14b"])).unwrap();
        assert_eq!((m.main.as_str(), m.vision.as_str()), ("phi4:14b", ""));
        // a model chosen that isn't there: said
        let mut m = Models { main: "mistral:7b".into(), vision: String::new() };
        let notes = settle(&mut m, &acct("ollama", "http://127.0.0.1:11434"), &live(&["phi4:14b"])).unwrap();
        assert!(notes.join(" ").contains("mistral:7b isn't on"), "{notes:?}");
    }

    #[test]
    fn a_folders_access_is_its_own_else_everyones() {
        let mut s = Settings::default();
        let (a, b) = (Path::new("/nowhere/a"), Path::new("/nowhere/b"));
        assert_eq!(access_of(&s, a), Access::Full, "nothing chosen: full access");
        set_access(&mut s, None, Access::Full);
        set_access(&mut s, Some(a), Access::ReadOnly);
        assert_eq!((access_of(&s, a), access_of(&s, b)), (Access::ReadOnly, Access::Full));
        set_access(&mut s, Some(a), Access::Full);
        assert!(s.map["folder_access"].as_object().unwrap().is_empty(), "what everyone has isn't kept twice");
    }

    #[test]
    fn no_key_no_job_and_what_to_do_about_it() {
        let mut s = Settings::default();
        s.set("provider", "openai".into());
        assert!(shared_client(&s).err().unwrap().contains("chuck setup"));
    }
}
