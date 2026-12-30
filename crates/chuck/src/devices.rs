//! `chuck check`, `devices`, `connect`, `on`, `fix`, `kit`: the machines
//! Chuck has its hands on.

use crate::look::{rows, say, style, wide};
use crate::term::Style;
use crate::tty::fail;
use chuck_device::health::{Level, Report};
use chuck_device::{as_name, found, health, kit, reach, valid_name, Device, Registry, Trust, HOW};
use std::io::IsTerminal;
use std::path::Path;

pub fn find(name: Option<&str>) -> Device {
    let reg = Registry::load();
    let n = name.unwrap_or(chuck_device::THIS);
    reg.find(n).unwrap_or_else(|| {
        let have: Vec<String> = reg.all().into_iter().map(|d| d.name).collect();
        fail(&format!("no device called {n} (there is: {}). `chuck connect` says how to add one", have.join(", ")))
    })
}

/// `chuck devices [remove NAME | trust NAME same|look|ask|full]`
pub fn devices_cmd(args: &[String]) -> i32 {
    let kept = |r: std::io::Result<bool>| r.unwrap_or_else(|e| fail(&format!("it couldn't be kept: {e}")));
    let word = |i: usize| args.get(i).map(String::as_str);
    match (word(0), word(1), word(2)) {
        (None, ..) => {}
        (Some("remove" | "rm" | "disconnect"), Some(n), _) => {
            if !kept(Registry::change(|r| r.remove(n))) {
                fail(&format!("no saved device called {n}"));
            }
            println!("{n} is forgotten (nothing on it was changed).");
        }
        (Some("trust"), Some(n), Some(t)) => {
            let t = Trust::parse(t).unwrap_or_else(|| fail("trust is same, look, ask or full"));
            let mut d = find(Some(n));
            if d.name == chuck_device::THIS {
                fail("for this computer: chuck access ask | full | look");
            }
            d.trust = t;
            let line = d.line();
            kept(Registry::change(|r| { r.put(d); true }));
            println!("{line}");
            return 0;
        }
        _ => fail("chuck devices [remove NAME | trust NAME same|look|ask|full]"),
    }
    let st = style();
    let all: Vec<(String, String)> = Registry::load().all().iter().map(|d| {
        let l = d.line();
        let (name, about) = l.split_once(" — ").unwrap_or((&l, ""));
        (st.bold(name), about.to_string())
    }).collect();
    println!("{}", rows(&all, wide()));
    for (serial, why) in found::phones().1 {
        say(&format!("{} A phone on USB ({serial}) can't be used yet: {why}", st.warn("!")));
    }
    say(&format!("\n{}", st.dim("chuck check NAME · chuck on NAME \"what to do\" · chuck connect user@address")));
    0
}

/// `chuck connect [user@address] [--name NAME] [--trust same|look|ask|full]`
pub fn connect_cmd(args: &[String]) -> i32 {
    let (mut target, mut name, mut trust) = (None, None, Trust::Same);
    let mut i = 0;
    while i < args.len() {
        let next = |what: &str| args.get(i + 1).cloned().unwrap_or_else(|| fail(what));
        match args[i].as_str() {
            "--name" | "-n" => {
                name = Some(next("--name needs a name"));
                i += 1;
            }
            "--trust" => {
                trust = Trust::parse(&next("--trust needs same, look, ask or full")).unwrap_or_else(|| fail("--trust is same, look, ask or full"));
                i += 1;
            }
            w if w.starts_with('-') => fail(&format!("unknown option {w} (chuck connect --help says which there are)")),
            w => target = Some(w.to_string()),
        }
        i += 1;
    }
    let Some(target) = target else {
        let (phones, waiting) = found::phones();
        for d in &phones {
            say(&format!("{} {} (plugged in: ready, nothing to connect)", style().good("✓"), d.line()));
        }
        for (serial, why) in waiting {
            say(&format!("{} A phone on USB ({serial}): {why}", style().warn("!")));
        }
        say(HOW);
        return 0;
    };
    let host = target.rsplit('@').next().unwrap_or(&target).split(':').next().unwrap_or("");
    let name = name.map(|n| n.to_lowercase()).unwrap_or_else(|| {
        if host.chars().all(|c| c.is_ascii_digit() || c == '.') { format!("pc-{}", host.rsplit('.').next().unwrap_or("")) } else { as_name(host) }
    });
    if !valid_name(&name) {
        fail("a device's name is lowercase letters, digits, - and _ (--name laptop)");
    }
    eprintln!("Reaching {target}…");
    let mut d = reach::meet(&name, &target).unwrap_or_else(|e| fail(&e));
    d.trust = trust;
    let line = d.line();
    Registry::change(|r| r.put(d)).unwrap_or_else(|e| fail(&format!("it answers, but it couldn't be kept: {e}")));
    say(&format!("{} {line}", style().good("✓")));
    println!("Next:  chuck check {name}");
    0
}

/// (it stands there while it looks, and is gone when there is something to read)
fn looking(d: &Device, quiet: bool) {
    if !quiet && std::io::stderr().is_terminal() {
        eprint!("Looking at {}. It changes nothing…", d.called());
    }
}

fn looked() {
    if std::io::stderr().is_terminal() {
        eprint!("\r\x1b[K");
    }
}

fn show(r: &Report, st: &Style) {
    println!("{}", crate::term::health(r, st));
}

/// `chuck check [NAME | --read FILE | --json]`: what's wrong and what's
/// fine. No model, no cost. 1: something is broken.
pub fn check_cmd(args: &[String]) -> i32 {
    let json = args.iter().any(|a| a == "--json");
    let rest: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let r = match rest[..] {
        [f, file] if f == "--read" => kit::read(Path::new(file)).unwrap_or_else(|e| fail(&e)),
        [f] if f == "--read" => fail("chuck check --read FILE: which report? The checker on the stick writes one beside itself"),
        [] | [_] => {
            let d = find(rest.first().map(|s| s.as_str()));
            looking(&d, json);
            let r = health::check(&d, None);
            looked();
            r.unwrap_or_else(|e| fail(&e))
        }
        _ => fail("chuck check [NAME | --read FILE] [--json]"),
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
    } else {
        show(&r, &style());
        if !r.task().is_empty() && rest.first().is_none_or(|a| *a != "--read") {
            println!("\n{}", style().dim(&format!("chuck fix{} has Chuck put it right",
                                                  rest.first().map(|n| format!(" {n}")).unwrap_or_default())));
        }
    }
    i32::from(r.count(Level::Bad) > 0)
}

/// What `chuck fix [NAME] ["what"]` asks for. None: nothing to fix.
pub fn fix_task(args: &[String]) -> Option<String> {
    let reg = Registry::load();
    let (dev, what) = match args.first() {
        Some(a) if !a.contains(' ') && reg.find(a).is_some() => (find(Some(a)), args[1..].join(" ")),
        _ => (Device::this(), args.join(" ")),
    };
    if !what.trim().is_empty() {
        return Some(dev.ask(&format!("Find out what is wrong and fix it: {}", what.trim())));
    }
    looking(&dev, false);
    let r = health::check(&dev, None);
    looked();
    let r = r.unwrap_or_else(|e| fail(&e));
    show(&r, &style());
    r.request(&dev)
}

/// `chuck kit DIR`: the checker on a USB stick.
pub fn kit_cmd(dir: Option<&str>) -> i32 {
    let dir = dir.unwrap_or_else(|| fail("chuck kit DIR: which folder (a USB stick) should the checker go in?"));
    let files = kit::write(Path::new(dir)).unwrap_or_else(|e| fail(&format!("{dir}: {e}")));
    println!("In {}:", files[0].parent().unwrap_or(Path::new(dir)).display());
    for f in &files {
        println!("  {}", f.file_name().unwrap_or_default().to_string_lossy());
    }
    say("Take it to the other PC: check.bat (Windows) or `sh check.sh` (Linux, Mac). It looks, changes nothing, and writes \
         result-NAME.txt next to itself. Back here:  chuck check --read result-NAME.txt");
    0
}
