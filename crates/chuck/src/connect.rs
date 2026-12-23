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
            for (i, p) in PROVIDERS.iter().enumerate() {
                let have = if get(&s, p.id, "key").is_some() { "  (key saved)" } else if p.id == "ollama" && account::ollama_here() {
                    "  (running here now)" } else { "" };
                eprintln!("  {:>2}  {:<30} {}{have}", i + 1, p.name, p.about);
            }
            eprintln!("\nFor DeepSeek V4.1, take 1 (SiliconFlow). You can also just paste a key.");
            loop {
                let Some(w) = line("number, name or key > ") else { return false };
                if w.is_empty() {
                    continue;
                }
                if let Some(p) = by_key(&w) {
                    put(&mut s, p.id, "key", &w);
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
                eprintln!("no key given: nothing was changed");
                return false;
            }
            put(&mut s, p.id, "key", &k);
        }
        eprintln!("asking {}…", p.name);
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
        fail("no key given: nothing was changed");
    }
    let p = named.or_else(|| by_key(k)).or_else(|| s.str("provider").and_then(provider)).unwrap_or(&PROVIDERS[0]);
    put(&mut s, p.id, "key", k);
    s.set("provider", p.id.into());
    save(&s);
    eprintln!("saved for {} in {} (only you can read it)", p.name, s.path.display());
    match try_it(&s, p) {
        Ok(m) => eprintln!("{m}"),
        Err(e) => eprintln!("! {e}"),
    }
}

/// `chuck models [name | auto]`: what there is, and which one is used.
pub fn models_cmd(arg: Option<&str>) {
    let mut s = Settings::load();
    let a = account::account(&s).unwrap_or_else(|e| fail(&e));
    let live = a.check(&s).unwrap_or_else(|e| fail(&e));
    let chat = chuck_core::models::for_chat(&live);
    if let Some(w) = arg {
        let to = if w == "auto" { String::new() } else {
            let w = w.to_lowercase();
            let mut hit: Vec<&String> = chat.iter().filter(|m| m.to_lowercase() == w).collect();
            if hit.is_empty() {
                hit = chat.iter().filter(|m| m.to_lowercase().contains(&w)).collect();
            }
            match hit[..] {
                [] => fail(&format!("no model called {w} on your {} account: `chuck models` lists them", a.provider.name)),
                [m] => m.clone(),
                _ => fail(&format!("which one? {}", hit.iter().take(12).map(|m| m.as_str()).collect::<Vec<_>>().join(", "))),
            }
        };
        put(&mut s, a.provider.id, "model", &to);
        save(&s);
    }
    let mut m = setup::models(&s);
    let auto = m.main.is_empty();
    let notes = setup::settle(&mut m, &a, &live).unwrap_or_else(|e| fail(&e));
    println!("{} — {}", a.provider.name, a.base);
    println!("does the work        {}{}{}", m.main, if auto { "  (chosen by Chuck)" } else { "  (your choice; `chuck models auto` lets Chuck choose)" },
             match chuck_model::price_for(&m.main) { Some((i, _, o)) if i + o > 0.0 => format!("  ${i:.2} in / ${o:.2} out per million tokens"), _ => String::new() });
    println!("looks at pictures    {}", if chuck_model::sees_images(&m.main) { "itself" } else if m.vision.is_empty() { "nothing here can" } else { &m.vision });
    for n in notes {
        println!("  ! {n}");
    }
    if arg.is_none() {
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
    println!("everywhere: {}", s.str("access").map_or(Access::DEFAULT, Access::parse).label());
    if let Some(map) = s.map.get("folder_access").and_then(|v| v.as_object()) {
        for (k, v) in map {
            println!("{k}: {}", Access::parse(v.as_str().unwrap_or("")).label());
        }
    }
    println!("mail and calendar: {}", if s.map.get(mail).and_then(|v| v.as_bool()) == Some(true) { "every job may read them (chuck access mail off)" } else { "asks in each job (chuck access mail on: never)" });
    println!("\n  full         works without asking; asks only before what nothing can bring back, or reading your saved logins\n  \
        no-limits    asks nothing, ever: a mistake can wipe a disk\n  \
        ask          looks freely, asks before it changes the computer (inside a project it works freely)\n  look         looks, changes nothing\n  \
        sandbox-net  changes only the project's folder\n  sandbox      the same, with no network");
}
