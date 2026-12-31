//! `chuck setup`, `key`, `models`, `access`: whose model answers, and what
//! Chuck may do.

use crate::tty::{fail, is_tty, line, secret};
use chuck_model::provider::by_key;
use chuck_model::{provider, Provider, PROVIDERS};
use chuck_runtime::account::{self, account_of, get, put};
use chuck_runtime::setup;
use chuck_sandbox::Access;
use chuck_store::Settings;
use std::path::Path;

fn save(s: &Settings) {
    if let Err(e) = s.save() {
        fail(&e.to_string());
    }
}

/// The provider someone means: its number in the list, id or name.
fn pick(word: &str) -> Option<&'static Provider> {
    let w = word.trim().to_lowercase();
    if let Some(p) = w.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| PROVIDERS.get(n)) {
        return Some(p);
    }
    let alias = match w.as_str() { "claude" => "anthropic", "gpt" | "chatgpt" => "openai", "google" => "gemini", "grok" => "xai",
                                   "silicon" | "siliconcloud" => "siliconflow", x => x };
    provider(alias).or_else(|| PROVIDERS.iter().find(|p| !w.is_empty() && p.name.to_lowercase().starts_with(&w)))
}

/// Ask the service with what is saved: the key works, and this is the model
/// a job will use. -> what to print.
fn try_it(s: &Settings, p: &'static Provider) -> Result<String, String> {
    let a = account_of(s, p)?;
    let live = a.check(s)?;
    let mut one = s.clone();
    one.set("provider", p.id.into());
    let mut m = setup::models(&one);
    let notes = setup::settle(&mut m, &a, &live)?;
    let mut out = format!("✓ {} answers. Chuck will think with {}", p.name, m.main);
    if !m.vision.is_empty() && m.vision != m.main && !chuck_model::sees_images(&m.main) {
        out.push_str(&format!(" and look at pictures with {}", m.vision));
    }
    if chuck_model::is_free(&m.main) {
        out.push_str(&format!("\n  {}. `chuck models` shows the others", chuck_model::FREE_MEANS));
    }
    for n in notes {
        out.push_str(&format!("\n  ! {n}"));
    }
    Ok(out)
}

/// `chuck setup [service]`: from nothing to a first job. True: connected.
pub fn setup_cmd(arg: Option<&str>) -> bool {
    let mut s = Settings::load();
    let chosen = match arg {
        Some(a) => Some(pick(a).unwrap_or_else(|| fail(&format!("I don't know `{a}`: {}", names())))),
        None if !is_tty() => fail(&format!("say which service: chuck setup <{}>, with the key on standard input", names())),
        None => None,
    };
    let p = match chosen {
        Some(p) => p,
        None => {
            eprintln!("Chuck needs an AI to think with. Which one?\n");
            let st = crate::look::style();
            let mut list = Vec::new();
            for (i, p) in PROVIDERS.iter().enumerate() {
                let have = if get(&s, p.id, "key").is_some() { "  (key saved)" } else if p.id == "ollama" && account::ollama_here() {
                    "  (running here now)" } else { "" };
                list.push((format!("  {}  {}", st.accent(&format!("{:>2}", i + 1)), p.name), format!("{}{}", st.dim(p.about), st.good(have))));
            }
            eprintln!("{}", crate::look::rows(&list, crate::look::wide()));
            eprintln!("\nNot sure? Take 1: its free models need no card. You can also just paste a key.");
            loop {
                let Some(w) = line("number, name or key > ") else { return false };
                if w.is_empty() {
                    continue;
                }
                if let Some(p) = by_key(&w) {
                    account::connecting(&mut s, p, &w);
                    break p;
                }
                if let Some(p) = pick(&w) {
                    break p;
                }
                eprintln!("  that isn't one of them (and the key's start doesn't say whose it is: choose the service first)");
            }
        }
    };
    if p.base.is_empty() && is_tty() {
        let now = get(&s, p.id, "base").unwrap_or_default();
        let b = line(&format!("its address (like https://models.example.com/v1){} > ", if now.is_empty() { String::new() } else { format!(" [{now}]") }))
            .unwrap_or_default();
        if !b.is_empty() {
            put(&mut s, p.id, "base", b.trim_end_matches('/'));
        }
    }
    let had = get(&s, p.id, "key").is_some();
    for attempt in 0..3 {
        let ask = p.needs_key() || p.id == "custom";
        if ask && (attempt > 0 || get(&s, p.id, "key").is_none() || (had && arg.is_some() && !is_tty())) {
            if p.needs_key() {
                eprintln!("Make a key at {} (sign up there first if you haven't)", p.keys);
            }
            let k = secret("paste it here (it won't show) > ").unwrap_or_default();
            if k.trim().is_empty() && p.needs_key() {
                eprintln!("No key given: nothing was changed.");
                return false;
            }
            account::connecting(&mut s, p, &k);
        }
        eprintln!("Asking {}…", p.name);
        match try_it(&s, p) {
            Ok(said) => {
                s.set("provider", p.id.into());
                save(&s);
                eprintln!("{said}\n  (kept in {}, which only you can read)", s.path.display());
                return true;
            }
            Err(e) => {
                eprintln!("✗ {e}");
                if !is_tty() || !ask {
                    return false;
                }
            }
        }
    }
    false
}

fn names() -> String {
    PROVIDERS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")
}

/// `chuck key [service]`: save a key (asked for hidden, or from standard input).
pub fn key_cmd(arg: Option<&str>) {
    let mut s = Settings::load();
    let named = arg.map(|a| pick(a).unwrap_or_else(|| fail(&format!("I don't know `{a}`: {}", names()))));
    let k = secret("Paste the API key (it won't show): ").unwrap_or_default();
    let k = k.trim();
    if k.is_empty() {
        fail("No key given: nothing was changed.");
    }
    let p = named.or_else(|| by_key(k)).or_else(|| s.str("provider").and_then(provider)).unwrap_or(&PROVIDERS[0]);
    account::connecting(&mut s, p, k);
    s.set("provider", p.id.into());
    save(&s);
    eprintln!("Saved for {} in {} (only you can read it).", p.name, crate::look::tilde(&s.path));
    match try_it(&s, p) {
        Ok(m) => eprintln!("{m}"),
        Err(e) => eprintln!("! {e}"),
    }
}

/// `chuck models [name | auto]`: what there is, and which one is used.
/// `chuck effort [LEVEL]`: how hard the AI thinks.
pub fn effort_cmd(arg: Option<&str>) {
    if let Some(w) = arg {
        let t = setup::Thinking::parse(w).unwrap_or_else(|| fail(&format!("there is no effort called {w}: auto, off, low, medium, high or max")));
        let mut s = Settings::load();
        setup::set_thinking(&mut s, t);
        save(&s);
    }
    effort_list(None);
}

/// Every effort there is, and the one it is now.
pub fn effort_list(now: Option<setup::Thinking>) {
    let now = now.unwrap_or_else(|| setup::thinking(&Settings::load()));
    let st = crate::look::style();
    let l: Vec<(String, String)> = setup::LEVELS.iter()
        .map(|(t, name, what)| (if *t == now { st.bold(name) } else { name.to_string() }, format!("{what}{}", if *t == now { st.dim("  (now)") } else { String::new() })))
        .collect();
    println!("{}", crate::look::rows(&l, crate::look::wide()));
}

/// `chuck personality [conservative | off]`: whether he has views of his own.
pub fn personality_cmd(arg: Option<&str>) -> Result<(), String> {
    let mut s = Settings::load();
    if let Some(w) = arg {
        let on = setup::character_of(w).ok_or(format!("there is no personality called {w}: conservative or off"))?;
        s.set("conservative", on.into());
        save(&s);
    }
    let (now, st) = (setup::conservative(&s), crate::look::style());
    let l: Vec<(String, String)> = setup::CHARACTERS.iter()
        .map(|(on, name, what)| (if *on == now { st.bold(name) } else { name.to_string() }, format!("{what}{}", if *on == now { st.dim("  (now)") } else { String::new() }))).collect();
    println!("{}", crate::look::rows(&l, crate::look::wide()));
    Ok(())
}

/// The one of `chat` meant by `w` ("" for auto). Err: which ones it could be (None: there is no such).
fn named_model(chat: &[String], w: &str) -> Result<String, Option<String>> {
    if w == "auto" {
        return Ok(String::new());
    }
    let w = w.to_lowercase();
    let mut hit: Vec<&String> = chat.iter().filter(|m| m.to_lowercase() == w).collect();
    if hit.is_empty() {
        hit = chat.iter().filter(|m| m.to_lowercase().contains(&w)).collect();
    }
    match hit[..] {
        [] => Err(None),
        [m] => Ok(m.clone()),
        _ => Err(Some(format!("which one? {}", hit.iter().take(12).map(|m| m.as_str()).collect::<Vec<_>>().join(", ")))),
    }
}

/// Is this about the second AI? (`chuck second opinion on my letter` is a job.)
pub fn is_second(args: &[String]) -> bool {
    match args {
        [] => true,
        [w] | [w, _] => pick(w).is_some() || ["off", "none", "no", "remove", "for"].contains(&w.as_str()),
        _ => false,
    }
}

/// `chuck second [SERVICE [MODEL] | off | for advice|outages|both]`: another AI, for when the first can't answer or gets stuck.
pub fn second_cmd(args: &[String]) {
    let mut s = Settings::load();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        [] => {}
        ["off" | "none" | "no" | "remove"] => {
            s.map.remove("second_service");
            s.map.remove("second_model");
            save(&s);
        }
        ["for", what] => {
            let (goes, tells) = match what {
                "both" | "all" => (true, true),
                "advice" => (false, true),
                "outages" | "outage" => (true, false),
                _ => fail("chuck second for advice, for outages, or for both"),
            };
            for (k, on) in [("second_goes_on", goes), ("second_advises", tells)] {
                if on { s.map.remove(k); } else { s.set(k, false.into()); }
            }
            save(&s);
        }
        [who] | [who, _] => {
            let p = pick(who).unwrap_or_else(|| fail(&format!("I don't know `{who}`: {}", names())));
            if let Err(e) = account_of(&s, p) {
                if !p.needs_key() {
                    fail(&e);
                }
                eprintln!("Make a key at {} (sign up there first if you haven't)", p.keys);
                let k = secret("paste it here (it won't show) > ").unwrap_or_default();
                if k.trim().is_empty() {
                    fail("No key given: nothing was changed.");
                }
                put(&mut s, p.id, "key", &k);
            }
            let a = account_of(&s, p).unwrap_or_else(|e| fail(&e));
            eprintln!("Asking {}…", p.name);
            let live = a.check(&s).unwrap_or_else(|e| fail(&e));
            let model = words.get(1).map_or(String::new(), |w| named_model(&chuck_core::models::for_chat(&live), w)
                .unwrap_or_else(|e| fail(&e.unwrap_or_else(|| format!("no model called {w} on your {} account", p.name)))));
            s.set("second_service", p.id.into());
            if model.is_empty() { s.map.remove("second_model"); } else { s.set("second_model", model.into()); }
            if let Err(e) = setup::second(&s) {
                fail(&e);
            }
            save(&s);
        }
        _ => fail("chuck second [SERVICE [MODEL] | off | for advice | for outages | for both]"),
    }
    let st = crate::look::style();
    match setup::second(&s) {
        Err(e) => crate::look::say(&format!("{} {e}", st.warn("!"))),
        Ok(None) => crate::look::say("There is no second AI. One can take over while the first can't answer, and give advice when the first gets stuck: chuck second SERVICE [MODEL]"),
        Ok(Some(two)) => {
            let used = match two.ready() {
                Ok(r) => format!("{} at {}{}", r.models.main, two.name, Some(&two.base).filter(|b| !chuck_model::is_near(b)).and_then(|_| chuck_model::price_words(&r.models.main)).map(|p| st.dim(&format!("  {p}"))).unwrap_or_default()),
                Err(e) => format!("{}  {}", two.name, st.warn(&e)),
            };
            let does = match (two.goes_on, two.advises) {
                (true, true) => "takes over while the first can't answer, and gives advice when the first gets stuck",
                (true, false) => "takes over while the first can't answer",
                (false, true) => "gives advice when the first gets stuck",
                _ => "nothing (chuck second for both)",
            };
            println!("{}", crate::look::rows(&[("The second AI".into(), used), ("What it does".into(), does.into())], crate::look::wide()));
        }
    }
}

pub fn models_cmd(arg: Option<&str>) {
    let mut s = Settings::load();
    let a = account::account(&s).unwrap_or_else(|e| fail(&e));
    let live = a.check(&s).unwrap_or_else(|e| fail(&e));
    let chat = chuck_core::models::for_chat(&live);
    if let Some(w) = arg {
        let to = named_model(&chat, w).unwrap_or_else(|e| fail(&e.unwrap_or_else(|| format!("no model called {w} on your {} account: `chuck models` lists them", a.provider.name))));
        put(&mut s, a.provider.id, "model", &to);
        save(&s);
    }
    let mut m = setup::models(&s);
    let auto = m.main.is_empty();
    let notes = setup::settle(&mut m, &a, &live).unwrap_or_else(|e| fail(&e));
    let st = crate::look::style();
    crate::look::say(&format!("{}  {}\n", st.bold(a.provider.name), st.dim(&a.base)));
    let price = a.price(&m.main).map(|p| format!(" · {p}")).unwrap_or_default();
    let sees = if chuck_model::sees_images(&m.main) { "the same one" } else if m.vision.is_empty() { "nothing here can" } else { &m.vision };
    println!("{}", crate::look::rows(&[
        ("Does the work".into(), format!("{}  {}", m.main, st.dim(&format!("{}{price}", if auto { "chosen by Chuck" } else { "your choice (`chuck models auto`: Chuck chooses)" })))),
        ("Looks at pictures".into(), sees.to_string())], crate::look::wide()));
    for n in notes {
        crate::look::say(&format!("{} {n}", st.warn("!")));
    }
    if arg.is_none() && chat.iter().any(|x| **x != m.main) {
        println!("\nAlso on your account (choose with `chuck models <name>`):");
        for x in chat.iter().filter(|x| **x != m.main).take(60) {
            println!("  {x}");
        }
        if chat.len() > 61 {
            println!("  … and {} more", chat.len() - 61);
        }
    }
}

/// `chuck access [full | no-limits | ask | look | sandbox | sandbox-net] [-C DIR]`
pub fn access_cmd(word: Option<&str>, more: Option<&str>, folder: Option<&Path>) {
    let mut s = Settings::load();
    let mail = chuck_runtime::mail::SETTING;
    if word == Some("mail") {
        match more {
            Some("on" | "yes") => s.set(mail, true.into()),
            Some("off" | "no" | "ask") => s.set(mail, false.into()),
            None => {}
            _ => fail("chuck access mail [on | off]"),
        }
        save(&s);
    } else if let Some(w) = word {
        let a = match w {
            "ask" | "guarded" => Access::Guarded,
            "full" => Access::Full,
            "no-limits" | "nolimits" => Access::NoLimits,
            "look" | "readonly" | "read-only" => Access::ReadOnly,
            "sandbox" => Access::Sandbox,
            "sandbox-net" => Access::SandboxNet,
            _ => fail("chuck access [full | no-limits | ask | look | sandbox | sandbox-net] [-C DIR], or chuck access mail [on | off]"),
        };
        setup::set_access(&mut s, folder, a);
        save(&s);
    }
    let st = crate::look::style();
    let mut now = vec![("Everywhere".to_string(), s.str("access").map_or(Access::DEFAULT, Access::parse).label().to_string())];
    if let Some(map) = s.map.get("folder_access").and_then(|v| v.as_object()) {
        now.extend(map.iter().map(|(k, v)| (k.clone(), Access::parse(v.as_str().unwrap_or("")).label().to_string())));
    }
    now.push(("Mail and calendar".into(), (if s.map.get(mail).and_then(|v| v.as_bool()) == Some(true) { "every job may read them (chuck access mail off)" } else { "asks in each job (chuck access mail on: never)" }).into()));
    println!("{}\n\n{}", crate::look::rows(&now, crate::look::wide()), st.dim("chuck access, and one of these:"));
    let ways = [("full", "works without asking; asks only before what nothing can bring back, or reading your saved logins"), ("no-limits", "asks nothing, ever: a mistake can wipe a disk"),
                ("ask", "looks freely, asks before it changes the computer (inside a project it works freely)"), ("look", "looks, changes nothing"),
                ("sandbox-net", "changes only the project's folder"), ("sandbox", "the same, with no network")];
    println!("{}", crate::look::rows(&ways.map(|(w, about)| (format!("  {}", st.accent(w)), about.to_string())), crate::look::wide()));
}
