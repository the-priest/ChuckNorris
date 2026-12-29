//! The real window, opened again and again: with a new conversation every
//! time, the earlier ones in the list and an empty one gone; what was asked
//! to be remembered in one is known in the next; a restarted Chuck is in the
//! conversation it was in, and `/continue` goes on in the one that was
//! paused. Needs a display (`xvfb-run`); without one it says so and passes.

use chuck_model::Scripted;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One window: what is done in it (after so many ms), and when it closes.
type Opened = (&'static str, &'static [(u64, &'static str)], u64);

const WINDOWS: &[Opened] = &[
    ("ask", &[(200, "say job one: remember my printer"), (400, "idle")], 900),
    ("look", &[(200, "say what printer do I have?"), (400, "idle")], 900),
    ("nothing", &[(300, "say /cost")], 900),
    ("back", &[(300, "say thanks for that"), (500, "idle")], 1000),
    ("stop", &[(200, "say job three: a long one"), (1500, "stop"), (1600, "idle")], 2200),
    ("go on", &[(300, "say /continue"), (500, "idle")], 1000),
];

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    if let Ok(which) = std::env::var("CHUCK_TEST_WINDOW") {
        return window(&which);
    }
    let home = std::env::temp_dir().join(format!("chuck-opens-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let (proj, chats) = (home.join("code/demo"), home.join(".local/share/chucknorris/fleet-chats"));
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&chats).unwrap();
    // what an older Chuck kept of a conversation in which nothing was said, and one with something in it
    std::fs::write(chats.join("0000000000000000.20260101-000000.json"), r#"{"folder":"","history":[],"entries":[]}"#).unwrap();
    std::fs::write(chats.join("0000000000000001.json"), format!(r#"{{"folder":"{}","history":[],"entries":[{{"k":"user","text":"an old one"}}]}}"#, proj.display())).unwrap();
    let kept = |with: &str| -> Vec<(PathBuf, String)> {
        std::fs::read_dir(&chats).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json"))
            .map(|p| { let t = std::fs::read_to_string(&p).unwrap(); (p, serde_json::from_str::<Value>(&t).unwrap()["entries"].to_string()) })
            .filter(|(_, t)| t.contains(with)).collect()
    };
    let open = |which: &str, back: Option<&Path>| {
        let mut c = std::process::Command::new(std::env::current_exe().unwrap());
        c.env("CHUCK_TEST_WINDOW", which).env("CHUCK_TEST_FOLDER", &proj).env("HOME", &home).env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_DATA_HOME", home.join(".local/share")).env("XDG_CACHE_HOME", home.join(".cache")).env("XDG_RUNTIME_DIR", &home);
        if let Some(f) = back {
            c.env("CHUCK_BACK", f);
        }
        assert!(c.status().unwrap().success(), "the window: {which}");
    };
    open("ask", None);
    let one = kept("job one");
    assert!(one.len() == 1 && one[0].1.contains("One is done") && !one[0].1.contains("an old one"), "{one:?}");
    assert_eq!(kept("").len(), 2, "the empty one is gone, the old one stays: {:?}", kept(""));

    open("look", None);
    let two = kept("what printer");
    assert!(two.len() == 1 && two[0].1.contains("a Brother it is") && !two[0].1.contains("job one"), "{two:?}");
    assert_eq!((kept("").len(), kept("job one")), (3, one.clone()), "the first is as it was");

    open("nothing", None);
    assert_eq!(kept("").len(), 3, "nothing was asked: nothing is kept");

    open("back", Some(&two[0].0));
    let again = kept("thanks for that");
    assert!(again.len() == 1 && again[0].0 == two[0].0 && again[0].1.contains("what printer") && kept("").len() == 3, "{again:?}");

    open("stop", None);
    let three = kept("job three");
    let paused = || std::fs::read_dir(home.join(".local/share/chucknorris/resume")).map_or(0, |d| d.count());
    assert!(three.len() == 1 && !three[0].1.contains("Three is done") && paused() == 1, "{three:?}, {} paused", paused());
    open("go on", None);
    let on = kept("Three is done");
    assert!(on.len() == 1 && on[0].0 == three[0].0 && kept("").len() == 4 && paused() == 0, "{on:?}, {} paused", paused());

    let _ = std::fs::remove_dir_all(home);
    println!("opened {} times: ok", WINDOWS.len());
}

fn window(which: &str) {
    let (_, then, ms) = WINDOWS.iter().find(|w| w.0 == which).unwrap();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let model = Scripted::new().respond(|r| {
        let all = r.messages.iter().filter(|m| m["role"] != "system").map(|m| m["content"].to_string()).collect::<String>();
        let turns = r.messages.iter().filter(|m| m["role"] == "assistant").count();
        if all.contains("job three") {
            // (it is stopped while this runs, and does something else when it goes on)
            return if turns == 0 { "```bash\nsleep 20\n```".into() } else { "Three is done.".into() };
        }
        if all.contains("job one") {
            return if turns == 0 { "```remember\nThe user's printer is a Brother HL-2350.\n```".into() } else { "One is done.".into() };
        }
        // (what it knows stands in the instructions)
        if r.messages.iter().any(|m| m["content"].to_string().contains("Brother HL-2350")) { "So a Brother it is.".into() } else { "I don't know.".into() }
    });
    let code = chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: std::env::var_os("CHUCK_TEST_FOLDER").map(PathBuf::from),
                                                 shot: Some((home.join("end.png"), *ms)), width: 1100, height: 760,
                                                 then: then.iter().map(|(ms, s)| (*ms, s.to_string())).collect(), ..Default::default() });
    if let Some(keep) = std::env::var_os("CHUCK_OPENS_SHOT") {
        let _ = std::fs::copy(home.join("end.png"), PathBuf::from(keep).join(format!("{which}.png")));
    }
    assert_eq!(code, 0);
}
