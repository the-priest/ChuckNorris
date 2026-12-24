//! `chuck mcp`: the servers that give Chuck more tools, on this computer and on the web. Which there are and how they do,
//! putting one in (and signing in to it), taking it out, switching it off.

use crate::look;
use crate::tty::{self, fail};
use chuck_mcp::{Hands, Manager, Spec, State};
use std::io::IsTerminal;
use std::sync::{Arc, Mutex};

const HOW: &str = "chuck mcp [NAME | services | add [NAME] ADDRESS | add [NAME] COMMAND… | import [NAME…] | login NAME | logout NAME | remove NAME | on NAME | off NAME | trust NAME | ask NAME]";

fn all() -> Arc<Manager> {
    Arc::new(Manager::new(chuck_mcp::config_path()))
}

fn there(m: &Manager, name: Option<&String>) -> (String, Spec, bool) {
    let name = name.unwrap_or_else(|| fail(HOW));
    let mut all = chuck_mcp::all(m.path()).unwrap_or_else(|e| fail(&e));
    let (spec, on) = all.remove(name).unwrap_or_else(|| {
        let names: Vec<String> = all.into_keys().collect();
        fail(&format!("there is no server {name}{}", if names.is_empty() { ": none is set up yet (chuck mcp add…)".into() } else { format!(": there are {}", names.join(", ")) }))
    });
    (name.clone(), spec, on)
}

fn done(r: Result<(), String>, said: &str) -> i32 {
    match r {
        Ok(()) => look::say(said),
        Err(e) => fail(&e),
    }
    0
}

/// Those that other programs here know and Chuck doesn't.
fn others(m: &Manager) -> Vec<chuck_mcp::Known> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    chuck_mcp::elsewhere(m.path(), &home, std::env::current_dir().ok().as_deref())
}

fn list(m: &Manager) -> i32 {
    let st = look::style();
    if m.configured() && std::io::stderr().is_terminal() {
        eprintln!("{}", st.dim("Asking each of them…"));
    }
    m.start_all();
    let all = m.status();
    let mut bad = 0;
    let rows: Vec<(String, String)> = all.iter().map(|s| {
        let (mark, how) = match s.state {
            State::Running => (st.good("✓"), s.detail.clone()),
            State::Off => (st.dim("·"), format!("off (chuck mcp on {})", s.name)),
            State::SignIn => (st.warn("!"), format!("{}: chuck mcp login {}", s.detail, s.name)),
            _ => {
                bad = 1;
                (st.bad("✗"), s.detail.clone())
            }
        };
        (format!("{mark} {}", s.name), format!("{how}  {}", st.dim(&s.what)))
    }).collect();
    if rows.is_empty() {
        look::say("No tool servers are set up. They give Chuck more tools: your calendar, issues, databases and so on.");
        println!("\n  chuck mcp add notion                        (chuck mcp services lists those many people have)\n  chuck mcp add https://mcp.linear.app/mcp    (any other, by its address)\n  chuck mcp add npx -y @playwright/mcp        (one that is a program, by its command)\n");
    } else {
        println!("{}", look::rows(&rows, look::wide()));
    }
    let more = others(m);
    if !more.is_empty() {
        let names: Vec<String> = more.iter().take(12).map(|k| format!("{} ({})", k.name, k.from)).collect();
        look::say(&st.dim(&format!("Other programs here know more of them: {}. chuck mcp import NAME takes one over.", names.join(", "))));
    }
    bad
}

/// Start it, sign in where it's asked for, and say how it went.
fn try_it(m: &Manager, name: &str) -> i32 {
    match m.start_one(name) {
        Ok(s) => said(name, &s),
        Err(chuck_mcp::Fail::SignIn(_)) if std::io::stdin().is_terminal() => login(m, name),
        Err(chuck_mcp::Fail::SignIn(_)) => {
            look::say(&format!("{name} is in. You have to sign in to it once: chuck mcp login {name}"));
            0
        }
        Err(e) => {
            look::say(&format!("{name} is in, but it doesn't work: {e}. (chuck mcp remove {name} takes it out again.)"));
            1
        }
    }
}

fn said(name: &str, s: &chuck_mcp::Server) -> i32 {
    let tools = s.tools();
    let names: Vec<&str> = tools.iter().take(8).map(|t| t.name.as_str()).collect();
    look::say(&format!("{} {name}: {}{}", look::style().good("✓"), match tools.len() { 0 => "it is there, and has no tools".into(), 1 => "one tool: ".into(), n => format!("{n} tools: ") },
                       names.join(", ") + if tools.len() > 8 { "…" } else { "" }));
    0
}

fn login(m: &Manager, name: &str) -> i32 {
    let typed: Arc<Mutex<Option<String>>> = Arc::default();
    if std::io::stdin().is_terminal() {
        let t = typed.clone();
        std::thread::spawn(move || {
            for l in std::io::stdin().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
                *t.lock().unwrap() = Some(l);
            }
        });
    }
    let show = |url: &str| {
        let opened = chuck_runtime::apps::browse(url);
        look::say(&format!("{} to sign in to {name}:", if opened { "Your browser opens" } else { "Open this address in a browser" }));
        println!("\n{url}\n");
        look::say(&look::style().dim("Is the browser on another computer? Sign in there; it ends at a page that can't be shown. Paste the address of that page here. (Ctrl-C: not now.)"));
    };
    match m.sign_in(name, &Hands { show: &show, typed: &|| typed.lock().unwrap().take(), stop: &|| false }) {
        Ok(s) => said(name, &s),
        Err(e) => fail(&format!("{name}: {e}")),
    }
}

/// What `add` was given: (its name, what it is, a key is asked for).
fn read(args: &[String]) -> Result<(Option<String>, Spec, bool), String> {
    let (mut words, mut heads, mut env, mut trust, mut key, mut parted) = (Vec::new(), Vec::new(), Vec::new(), false, false, false);
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        // (what the program gets begins with its first word)
        let program = words.iter().any(|w: &String| !is_name(w) && !far(w)) || words.len() > 1;
        let mut value = |o: &str| it.next().cloned().ok_or_else(|| format!("{o} needs something after it"));
        match a.as_str() {
            _ if program => words.push(a.clone()),
            "--" => {
                parted = words.len() == 1;
                words.extend(it.by_ref().cloned());
            }
            "--header" | "-H" => heads.push(value(a)?),
            "--env" | "-e" => env.push(value(a)?),
            // (as other programs have it)
            "--transport" | "-t" | "--scope" | "-s" => drop(value(a)?),
            "--trust" => trust = true,
            "--key" => key = true,
            o if o.starts_with('-') && words.is_empty() => return Err(format!("there is no option {o}")),
            _ => words.push(a.clone()),
        }
    }
    let first = words.first().ok_or("give its address or its command")?;
    // (one word that is a name and something behind it: the name; one that is a program here isn't)
    let named = words.len() > 1 && is_name(first) && (parted || far(&words[1]) || chuck_mcp::which(first).is_none());
    let name = named.then(|| words.remove(0));
    let mut spec = if far(&words[0]) {
        // (options may stand behind the address too)
        let mut rest = words.split_off(1).into_iter();
        while let Some(o) = rest.next() {
            match (o.as_str(), rest.next()) {
                ("--header" | "-H", Some(v)) => heads.push(v),
                ("--trust", v) => (trust, rest) = (true, v.into_iter().chain(rest).collect::<Vec<_>>().into_iter()),
                ("--key", v) => (key, rest) = (true, v.into_iter().chain(rest).collect::<Vec<_>>().into_iter()),
                _ => return Err(format!("after the address come only --header, --key and --trust, not {o}")),
            }
        }
        chuck_mcp::typed(&words[0])?
    } else if words.len() == 1 {
        chuck_mcp::typed(&words[0])?
    } else {
        Spec { command: words.remove(0), args: words, ..Spec::default() }
    };
    for h in heads {
        let (k, v) = h.split_once(':').ok_or_else(|| format!("a header is \"Name: value\", not {h:?}"))?;
        spec.headers.insert(k.trim().into(), v.trim().into());
    }
    for e in env {
        let (k, v) = e.split_once('=').ok_or_else(|| format!("give a variable as NAME=value, not {e:?}"))?;
        spec.env.insert(k.trim().into(), v.into());
    }
    if spec.url.is_empty() && (key || !spec.headers.is_empty()) {
        return Err("a program gets its key in a variable: --env NAME=value".into());
    }
    spec.trust = trust;
    Ok((name, spec, key))
}

fn far(w: &str) -> bool {
    w.starts_with("https://") || w.starts_with("http://")
}

fn is_name(w: &str) -> bool {
    chuck_mcp::name_ok(w) && !w.contains(['.', ':'])
}

fn add(m: &Manager, args: &[String]) -> i32 {
    let (name, mut spec, key) = read(args).unwrap_or_else(|e| fail(&format!("{e}\nchuck mcp add [NAME] ADDRESS [--key] [--header \"Name: value\"], or: chuck mcp add [NAME] [--env NAME=value] COMMAND…")));
    let name = name.unwrap_or_else(|| chuck_mcp::name_of(&spec));
    if chuck_mcp::all(m.path()).is_ok_and(|c| c.contains_key(&name)) && !yes(&format!("There is a server {name} already. Put this one in its place? [y/N] ")) {
        fail(&format!("nothing was changed: give it another name (chuck mcp add NAME {})", spec.what()));
    }
    if key {
        let k = tty::secret("Paste its key (it won't show): ").unwrap_or_default();
        if k.trim().is_empty() {
            fail("No key given: nothing was changed.");
        }
        spec.headers.insert("Authorization".into(), if k.trim().contains(' ') { k.trim().into() } else { format!("Bearer {}", k.trim()) });
    }
    chuck_mcp::put(m.path(), &name, &spec).unwrap_or_else(|e| fail(&e));
    try_it(m, &name)
}

fn yes(ask: &str) -> bool {
    std::io::stdin().is_terminal() && tty::line(ask).is_some_and(|l| matches!(l.trim().to_lowercase().as_str(), "y" | "yes" | "j" | "da"))
}

fn import(m: &Manager, names: &[String]) -> i32 {
    let found = others(m);
    if found.is_empty() {
        look::say("No other program here has a server that Chuck doesn't have.");
        return 0;
    }
    if names.is_empty() {
        let rows: Vec<(String, String)> = found.iter().map(|k| (k.name.clone(), format!("{}  {}", k.spec.what(), look::style().dim(&format!("({})", k.from))))).collect();
        println!("{}", look::rows(&rows, look::wide()));
        look::say("chuck mcp import NAME takes one over, chuck mcp import all every one. (One that is a program runs on this computer: take over what you know.)");
        return 0;
    }
    let mut bad = 0;
    for n in names.iter().filter(|n| *n != "all" && !found.iter().any(|k| k.name == **n)) {
        bad = 1;
        look::say(&format!("no program here knows a server {n}"));
    }
    for k in found.iter().filter(|k| names.iter().any(|n| *n == k.name || n == "all")) {
        match chuck_mcp::put(m.path(), &k.name, &Spec { trust: false, ..k.spec.clone() }) {
            Ok(()) => bad |= try_it(m, &k.name),
            Err(e) => fail(&e),
        }
    }
    bad
}

fn show(m: &Manager, name: &String) -> i32 {
    let (name, spec, on) = there(m, Some(name));
    let st = look::style();
    println!("{}  {}", st.bold(&name), st.dim(&spec.what()));
    if !on {
        look::say(&format!("It is off: chuck mcp on {name}"));
        return 0;
    }
    match m.start_one(&name) {
        Ok(s) => {
            let rows: Vec<(String, String)> = s.tools().iter().map(|t| {
                (format!("  {}", t.name), format!("{}  {}", t.short(), st.dim(&format!("({})", t.does()))))
            }).collect();
            println!("{}", look::rows(&rows, look::wide()));
            0
        }
        Err(chuck_mcp::Fail::SignIn(_)) => fail(&format!("you have to sign in first: chuck mcp login {name}")),
        Err(e) => fail(&e.to_string()),
    }
}

pub fn cmd(args: &[String]) -> i32 {
    let m = all();
    let rest = args.get(1..).unwrap_or(&[]);
    let r = match args.first().map(String::as_str) {
        None | Some("list" | "ls" | "status") => list(&m),
        Some("add") => add(&m, rest),
        Some("import") => import(&m, rest),
        Some("services" | "known") => {
            let st = look::style();
            println!("{}", look::rows(&chuck_mcp::SERVICES.iter().map(|k| (k.name.to_string(), format!("{}  {}", k.what, st.dim(if k.open { "(no sign-in)" } else { "" })))).collect::<Vec<_>>(), look::wide()));
            look::say("chuck mcp add NAME puts one in; most ask you to sign in with your browser then. Any other can be added by its address.");
            0
        }
        Some("login" | "signin" | "auth") => {
            let (name, spec, on) = there(&m, rest.first());
            if !on {
                fail(&format!("{name} is off: chuck mcp on {name}"));
            }
            if spec.url.is_empty() {
                fail(&format!("{name} is a program on this computer: there is nothing to sign in to"));
            }
            login(&m, &name)
        }
        Some("logout") => {
            let (name, ..) = there(&m, rest.first());
            look::say(&if m.sign_out(&name) { format!("Signed out of {name}.") } else { format!("You weren't signed in to {name}.") });
            0
        }
        Some("remove" | "rm" | "delete") => {
            let (name, ..) = there(&m, rest.first());
            m.forget(&name);
            done(chuck_mcp::remove(m.path(), &name), &format!("{name} is out."))
        }
        Some(w @ ("on" | "off")) => {
            let (name, ..) = there(&m, rest.first());
            chuck_mcp::switch(m.path(), &name, w == "on").unwrap_or_else(|e| fail(&e));
            if w == "on" { try_it(&m, &name) } else { done(Ok(()), &format!("{name} is off, until: chuck mcp on {name}")) }
        }
        Some(w @ ("trust" | "ask")) => {
            let (name, mut spec, _) = there(&m, rest.first());
            spec.trust = w == "trust";
            let said = if spec.trust { format!("What {name} does isn't asked about any more. (chuck mcp ask {name}: it is again)") } else { format!("Chuck asks before {name} changes something.") };
            done(chuck_mcp::trust(m.path(), &name, spec.trust), &said)
        }
        Some(n) if rest.is_empty() && chuck_mcp::all(m.path()).is_ok_and(|c| c.contains_key(n)) => show(&m, &args[0]),
        Some(n) => fail(&format!("I don't know `{n}`: {HOW}")),
    };
    m.stop_all();
    chuck_tools::close();
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_read_as_people_write_it() {
        let r = |l: &str| read(&l.split(' ').map(|w| w.replace('_', " ")).collect::<Vec<_>>());
        let (n, s, key) = r("linear https://mcp.linear.app/mcp").unwrap();
        assert_eq!((n.as_deref(), s.url.as_str(), key), (Some("linear"), "https://mcp.linear.app/mcp", false));
        let (n, s, key) = r("--transport http https://a.example/mcp --key --header X-Team:_7 --trust").unwrap();
        assert_eq!((n, s.headers["X-Team"].as_str(), s.trust, key), (None, "7", true, true));
        let (n, s, _) = r("gh --env TOKEN=a=b -- npx -y @x/server --header no").unwrap();
        assert_eq!((n.as_deref(), s.what().as_str(), s.env["TOKEN"].as_str()), (Some("gh"), "npx -y @x/server --header no", "a=b"));
        let (n, s, _) = r("sh -c true").unwrap();
        assert_eq!((n, s.what().as_str()), (None, "sh -c true"), "a program that is there isn't a name");
        assert_eq!(r("notes sh -c true").unwrap().0.as_deref(), Some("notes"));
        for bad in ["", "--header", "--what https://a.example", "x --key sh -c true", "https://a.example more", "--header nocolon https://a.example"] {
            assert!(r(bad).is_err(), "{bad}");
        }
    }
}
