//! `chuck skills`: which there are, one's text, and letting in, removing and
//! switching off.

use crate::look;
use crate::tty::fail;
use chuck_runtime::skills::{self, get, From, Shelf, Skill};
use std::io::IsTerminal;

const HOW: &str = "chuck skills [NAME | GROUP | add SOURCE [NAME…] | remove NAME | on NAME | off NAME | auto on | auto off | find WORDS]";

fn here() -> Shelf {
    Shelf::open(std::env::current_dir().ok().as_deref())
}

fn one<'a>(s: &'a Shelf, name: Option<&String>) -> &'a Skill {
    let name = name.map(|n| n.trim_start_matches('/')).unwrap_or_else(|| fail(HOW));
    s.get(name).unwrap_or_else(|| {
        let near: Vec<&str> = s.find(&name.replace('-', " ")).iter().take(3).map(|k| k.name.as_str()).collect();
        fail(&format!("there is no skill called {name}{}", if near.is_empty() { ": `chuck skills` lists them".to_string() } else { format!("; like it: {}", near.join(", ")) }))
    })
}

/// Is the one that fits a job used by itself? (the switch in Settings › Skills)
fn auto() -> bool {
    chuck_store::Settings::load().map.get("skills_auto").and_then(|v| v.as_bool()) != Some(false)
}

/// The skills under a heading each, by where they come from. `short`: of those that are built in only the names, so that
/// all of them fit a screen.
fn list(all: &[&Skill], short: bool) {
    let (st, wide) = (look::style(), look::wide());
    let at = all.iter().map(|k| k.name.len()).max().unwrap_or(0).min(26) + 4;
    let mut kinds = vec![(From::Project, "", "This project's"), (From::Yours, "", "Yours"), (From::Others, "", "From your other AI tools")];
    kinds.extend(skills::GROUPS.iter().map(|g| (From::Chuck, g.0, g.1)));
    for (from, group, title) in kinds {
        let of: Vec<&&Skill> = all.iter().filter(|k| k.from == from && (group.is_empty() || k.group == group)).collect();
        if of.is_empty() {
            continue;
        }
        if short && from == From::Chuck {
            println!("{}{}", st.bold(title), st.dim(&format!("  {}: chuck skills {group}", of.len())));
            let names: Vec<String> = of.iter().map(|k| if k.off { format!("{} (off)", k.name) } else { k.name.clone() }).collect();
            println!("{}\n", look::row(" ", &names.join(", "), 2, wide));
            continue;
        }
        println!("{}", st.bold(title));
        for k in of {
            let name = if k.off { st.dim(&k.name) } else { k.name.clone() };
            println!("{}", look::row(&format!("  {name}"), &format!("{}{}", if k.off { "(off) " } else { "" }, k.purpose()), at, wide));
        }
        println!();
    }
}

pub fn cmd(args: &[String]) -> i32 {
    let st = look::style();
    let rest = args.get(1..).unwrap_or(&[]);
    match args.first().map(String::as_str) {
        None | Some("list" | "--list" | "-l") => {
            let s = here();
            list(&s.skills.iter().collect::<Vec<_>>(), std::io::stdout().is_terminal());
            for b in &s.broken {
                look::say(&format!("Can't be used: {}: {}", look::tilde(&b.file), b.why));
            }
            let by_itself = if auto() { "Chuck reads the one that fits by itself (chuck skills auto off: only when the AI thinks of it)." }
                else { "The one that fits isn't read by itself (chuck skills auto on: it is)." };
            println!("{}", st.dim(&crate::md::fold(&format!("{by_itself} You start one with /NAME in a chat, or: chuck \"/debugging the login test fails\"\nchuck skills NAME shows one; chuck skills add owner/project lets some in from GitHub"), look::wide())));
            0
        }
        Some("find" | "search") => {
            let s = here();
            let found = s.find(&rest.join(" "));
            if found.is_empty() {
                fail(&format!("no skill here is about {}", rest.join(" ")));
            }
            list(&found.into_iter().take(12).collect::<Vec<_>>(), false);
            0
        }
        Some("show") => show(&here(), rest.first()),
        Some("on" | "off") => {
            let s = here();
            let k = one(&s, rest.first());
            let on = args[0] == "on";
            skills::switch(&k.name, on).unwrap_or_else(|e| fail(&e));
            look::say(&format!("{} is {}.", k.name, if on { "on: Chuck reads it when a job needs it" } else { "off: Chuck doesn't know of it" }));
            0
        }
        Some("auto") => {
            let on = match rest.first().map(String::as_str) {
                None => auto(),
                Some(w @ ("on" | "off")) => {
                    let mut s = chuck_store::Settings::load();
                    s.set("skills_auto", (w == "on").into());
                    s.save().unwrap_or_else(|e| fail(&format!("it couldn't be kept: {e}")));
                    w == "on"
                }
                Some(_) => fail("chuck skills auto on, or: chuck skills auto off"),
            };
            look::say(if on { "On: the skill that fits a job is read by itself." } else { "Off: the AI only knows that there are some, and reads one when it thinks of it. You start one with /NAME." });
            0
        }
        Some("remove" | "rm" | "delete" | "uninstall") => {
            let s = here();
            let k = one(&s, rest.first());
            get::remove(k).unwrap_or_else(|e| fail(&e));
            look::say(&format!("{} is gone. It is kept for a month: `chuck kept` brings it back.", k.name));
            if let Some(b) = Shelf::open(None).get(&k.name) {
                look::say(&format!("Another one of that name counts now: {}, {}.", b.name, b.from.says()));
            }
            0
        }
        Some("add" | "install" | "i") => add(rest),
        Some("update" | "upgrade") => update(rest),
        Some(w) if w.starts_with('-') => fail(HOW),
        Some(w) => {
            let s = here();
            if s.get(w.trim_start_matches('/')).is_none() && skills::GROUPS.iter().any(|g| g.0 == w) {
                list(&s.skills.iter().filter(|k| k.from == From::Chuck && k.group == w).collect::<Vec<_>>(), false);
                return 0;
            }
            show(&s, args.first())
        }
    }
}

fn show(s: &Shelf, name: Option<&String>) -> i32 {
    let st = look::style();
    let k = one(s, name);
    let text = k.text().unwrap_or_else(|| fail(&format!("{} can't be read", k.name)));
    let (_, body) = skills::front::split(&text);
    println!("{}  {}", st.bold(&k.name), st.dim(&format!("{}{}{}", k.from.says(), if k.by.is_empty() { String::new() } else { format!(", by {}", k.by) }, if k.license.is_empty() { String::new() } else { format!(", {}", k.license) })));
    look::say(&k.about);
    println!("\n{}", crate::md::whole(body.trim(), look::wide()));
    let files = k.files();
    if !files.is_empty() {
        println!("\n{}", st.dim(&crate::md::fold(&format!("With it: {}", files.join(", ")), look::wide())));
    }
    if let Some(f) = &k.file {
        println!("{}", st.dim(&look::tilde(f)));
        if let Some(o) = k.home().and_then(get::origin) {
            println!("{}", st.dim(&format!("from {o}")));
        }
    }
    0
}

/// What was found there, with what is to be known of it.
fn told(f: &get::Found, have: Option<&Skill>, long: bool) {
    let (st, wide) = (look::style(), look::wide());
    println!("{}{}", st.bold(&f.name), st.dim(&format!("  {}{}{}", if f.license.is_empty() { "no licence named".to_string() } else { f.license.clone() },
        if f.files.len() > 1 { format!(", {} files", f.files.len()) } else { String::new() }, have.map(|k| format!(", you have one: {}", k.from.says())).unwrap_or_default())));
    let about: String = if long || f.about.chars().count() < 200 { f.about.clone() } else { f.about.chars().take(190).collect::<String>() + "…" };
    println!("{}", look::row("", &about, 2, wide));
    for r in f.risks.iter().filter(|r| long || r.grave) {
        println!("{}", look::row(&format!("  {}", if r.grave { "✗" } else { "!" }), &r.what, 4, wide));
    }
}

fn add(args: &[String]) -> i32 {
    let (mut yes, mut only_look, mut all) = (false, false, false);
    let mut words = vec![];
    for a in args {
        match a.as_str() {
            "--yes" | "-y" => yes = true,
            "--look" | "--list" | "-l" => only_look = true,
            "--all" | "*" => all = true,
            _ => words.push(a.clone()),
        }
    }
    // (`add owner/project one two`, or a whole `npx skills add …` line)
    let from_line = words.iter().any(|w| w.starts_with("--skill") || w == "npx" || w.contains(' '));
    let (place, names) = if from_line { (words.join(" "), vec![]) } else { (words.first().cloned().unwrap_or_default(), words.get(1..).unwrap_or(&[]).to_vec()) };
    let src = get::source(&place).unwrap_or_else(|e| fail(&e));
    eprintln!("{}", look::style().dim(&format!("Looking at {place} …")));
    let mut found = get::look(&src).unwrap_or_else(|e| fail(&e));
    if let Some(n) = names.iter().find(|n| !found.iter().any(|f| f.name == n.trim_start_matches('/'))) {
        fail(&format!("there is no skill called {n} there. There are: {}", found.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ")));
    }
    if !names.is_empty() {
        found.retain(|f| names.iter().any(|n| n.trim_start_matches('/') == f.name));
    }
    let shelf = Shelf::open(None);
    let long = found.len() <= 3;
    for f in &found {
        told(f, shelf.get(&f.name), long);
    }
    println!();
    if only_look {
        look::say(&format!("{} there. Nothing was let in: `chuck skills add {place} NAME` does that.", counted(found.len())));
        return 0;
    }
    let ask = std::io::stdin().is_terminal();
    if found.len() > 1 && names.is_empty() && !all {
        if !ask {
            fail(&format!("{} there: say which (chuck skills add {place} NAME…), or --all", counted(found.len())));
        }
        let said = crate::tty::line("Which ones? Names, or all: ").unwrap_or_default();
        let ns: Vec<String> = said.split([' ', ',']).map(|n| n.trim().trim_start_matches('/').to_string()).filter(|n| !n.is_empty()).collect();
        if ns.is_empty() {
            look::say("Nothing was let in.");
            return 1;
        }
        if ns != ["all"] {
            if let Some(n) = ns.iter().find(|n| !found.iter().any(|f| f.name == **n)) {
                fail(&format!("there is no {n} there"));
            }
            found.retain(|f| ns.contains(&f.name));
        }
        if !long {
            for f in found.iter().filter(|f| !f.risks.is_empty()) {
                told(f, None, true);
            }
        }
    }
    let grave = found.iter().any(|f| f.risks.iter().any(|r| r.grave));
    if grave && !ask {
        fail("something in it is not as it should be (marked ✗): only a person can let that in, in a terminal, after reading it");
    }
    if !yes || grave {
        if !ask {
            fail("say --yes to let it in: Chuck will follow what it says in every job it fits");
        }
        let said = crate::tty::line(if grave { "Something in it is not as it should be (✗). Let it in all the same? Type yes: " } else { "Chuck will follow what it says in jobs it fits. Let it in? [y/N] " }).unwrap_or_default().to_lowercase();
        if !(said == "yes" || !grave && matches!(said.as_str(), "y" | "j" | "d")) {
            look::say("Nothing was let in.");
            return 1;
        }
    }
    let mut bad = 0;
    for f in &found {
        match get::put(&skills::dir(), f) {
            Ok(p) => look::say(&format!("{} is there: {}. /{} starts it in a chat.", f.name, look::tilde(&p), f.name)),
            Err(e) => {
                bad = 1;
                look::say(&e);
            }
        }
    }
    bad
}

fn counted(n: usize) -> String {
    if n == 1 { "One skill is".into() } else { format!("{n} skills are") }
}

/// Those that were let in from somewhere, looked at there again.
fn update(names: &[String]) -> i32 {
    let s = Shelf::open(None);
    let mut any = false;
    let mut bad = 0;
    for k in s.skills.iter().filter(|k| k.from == From::Yours && (names.is_empty() || names.contains(&k.name))) {
        let Some(home) = k.home() else { continue };
        let Some(from) = get::origin(home) else { continue };
        any = true;
        let place = match from.strip_prefix("github.com/") { Some(p) => p.rsplit_once('@').map_or(p, |x| x.0).to_string(), None => from.clone() };
        let new = get::source(&place).and_then(|s| get::look(&s)).and_then(|v| v.into_iter().find(|f| f.name == k.name).ok_or_else(|| "it is no longer there".into()));
        match new {
            Err(e) => {
                bad = 1;
                look::say(&format!("{}: {e}", k.name));
            }
            Ok(f) if f.files.iter().all(|(p, b)| std::fs::read(home.join(p)).is_ok_and(|h| h == *b)) => look::say(&format!("{} is as new as it gets.", k.name)),
            Ok(f) => {
                told(&f, None, true);
                let grave = f.risks.iter().any(|r| r.grave);
                let said = crate::tty::line(&format!("{} has changed. Take the new one? {}", k.name, if grave { "Type yes: " } else { "[y/N] " })).unwrap_or_default().to_lowercase();
                if said == "yes" || !grave && said == "y" {
                    match get::put(&skills::dir(), &f) {
                        Ok(_) => look::say(&format!("{} is new.", k.name)),
                        Err(e) => {
                            bad = 1;
                            look::say(&e);
                        }
                    }
                }
            }
        }
    }
    if !any {
        look::say("None of your skills came from somewhere else.");
    }
    bad
}
