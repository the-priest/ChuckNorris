//! The window where next to nothing is as it should be: no home folder, one that nobody can write to, settings that are
//! rubbish, a handful of file handles, no programs, no place for temporary files, the folder it works in gone, a
//! language written from right to left. It opens, a job in it ends with its answer on the screen, Settings and all
//! its pages open, and it closes again. Each place is a program of its own. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use hands::{complaints, on_screen, words, Dice};
use serde_json::{json, Value};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const KEYS: &[&str] = &["accent", "access", "browser", "budget_day_usd", "budget_month_usd", "chats_sidebar", "check_facts", "check_updates", "checkpoints", "command_timeout",
    "daemon_minutes", "daemon_steps", "debug", "effort", "fetch_timeout", "find_cause", "fleet_auto_continue", "fleet_job_usd", "fleet_last_folder", "fleet_panel_open", "folder_access",
    "image_model", "keep_going", "local_context", "look", "lsp_servers", "max_think_seconds", "mic_command", "mic_max", "mic_wait", "models", "native_tools", "provider", "providers", "proxy", "reasoning_budget",
    "research_sources", "searx_url", "side_panel", "skills_auto", "skills_off", "stall_seconds", "stealth_fetch", "text_size", "think_when_stuck", "tts", "voice", "voice_autosend",
    "voice_language", "voice_max_chars", "voice_pitch", "voice_speed", "window_width", "window_height"];

/// Anything but what belongs there.
fn rubbish(d: &mut Dice) -> Value {
    let any = [json!(null), json!(true), json!(false), json!(0), json!(-1), json!(1e308), json!(-1e308), json!(4294967296u64), json!(0.0001), json!(""), json!("\u{0}"), json!("💥".repeat(300)), json!("../../../etc/passwd"),
        json!("<b>&"), json!([]), json!([[], {}, null]), json!({}), json!({"": {"": []}}), json!({"siliconflow": 5, "custom": {"base": 7, "key": [], "model": {}}}), json!("dark"), json!("custom"), json!([1, "2", {"3": 4}])];
    d.of(&any).clone()
}

fn settings(n: u64) -> Vec<u8> {
    let mut d = Dice(n * 7919 + 13);
    match n {
        0 => b"\xff\xfe\x00\x01 not a word of JSON".to_vec(),
        1 => vec![],
        2 => b"[]".to_vec(),
        3 => "[".repeat(200_000).into_bytes(),
        4 => format!("{{\"look\": \"{}", "x".repeat(3_000_000)).into_bytes(), // (torn in the middle)
        _ => {
            let mut m = serde_json::Map::new();
            for k in KEYS {
                if d.chance(75) {
                    m.insert(k.to_string(), rubbish(&mut d));
                }
            }
            Value::Object(m).to_string().into_bytes()
        }
    }
}

struct Place {
    name: String,
    /// Variables: with a value, or away.
    env: Vec<(&'static str, Option<String>)>,
    settings: Option<Vec<u8>>,
    files: Option<u64>,
}

fn place(name: &str, env: &[(&'static str, Option<&str>)]) -> Place {
    Place { name: name.into(), env: env.iter().map(|(k, v)| (*k, v.map(str::to_string))).collect(), settings: None, files: None }
}

fn go(p: Place, at: &Path) -> Result<(), String> {
    let dir = at.join(p.name.replace(' ', "-"));
    let home = dir.join("home");
    std::fs::create_dir_all(home.join("work")).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), p.settings.as_deref().unwrap_or(br#"{"tts": false}"#)).unwrap();
    std::fs::write(dir.join("a-file"), "a file, not a folder").unwrap();
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.env("CHUCK_PLACE", &p.name).env("CHUCK_PLACE_DIR", &dir).env("HOME", &home).env("XDG_RUNTIME_DIR", &dir).env_remove("XDG_CONFIG_HOME").env_remove("XDG_DATA_HOME").env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_STATE_HOME").current_dir(&dir).process_group(0);
    for (k, v) in &p.env {
        match v {
            Some(v) => c.env(k, v.replace("{dir}", &dir.display().to_string())),
            None => c.env_remove(k),
        };
    }
    if let Some(n) = p.files {
        // SAFETY: between fork and exec, and `setrlimit` may be called there
        unsafe {
            c.pre_exec(move || {
                let few = libc::rlimit { rlim_cur: n, rlim_max: n };
                (libc::setrlimit(libc::RLIMIT_NOFILE, &few) == 0).then_some(()).ok_or_else(std::io::Error::last_os_error)
            });
        }
    }
    let said = std::fs::File::create(dir.join("said")).unwrap();
    let mut child = c.stdin(Stdio::null()).stdout(said.try_clone().unwrap()).stderr(said).spawn().map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_secs(80);
    let how = loop {
        match child.try_wait().unwrap() {
            Some(s) => break Some(s),
            None if Instant::now() > end => {
                // SAFETY: a group this test started
                unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
                let _ = child.wait();
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    let said = String::from_utf8_lossy(&std::fs::read(dir.join("said")).unwrap_or_default()).into_owned();
    if how.is_some_and(|s| s.success()) && said.contains("all of it was there") {
        let _ = std::fs::remove_dir_all(&dir);
        return Ok(());
    }
    let tail: Vec<&str> = said.lines().filter(|l| !l.contains("EGL") && !l.contains("a11y")).collect();
    Err(format!("── {}: {}\n{}", p.name, how.map_or("it hung".into(), |s| s.to_string()), tail[..tail.len().min(14)].join("\n").chars().take(2500).collect::<String>()))
}

/// In one of them.
fn window(name: &str) {
    let dir = PathBuf::from(std::env::var_os("CHUCK_PLACE_DIR").unwrap());
    let work = dir.join("home/work");
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    if name == "right to left" {
        glib::idle_add_local_once(|| gtk::Widget::set_default_direction(gtk::TextDirection::Rtl));
    }
    if name == "the folder goes" {
        let w = work.clone();
        glib::timeout_add_local(Duration::from_millis(5), move || {
            if !on_screen().is_some_and(|(_, on)| on.iter().any(|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().contains("echo $((")))) {
                return glib::ControlFlow::Continue;
            }
            let _ = std::fs::remove_dir_all(&w);
            glib::ControlFlow::Break
        });
    }
    let done = Arc::new(AtomicBool::new(false));
    let (d2, n2) = (done.clone(), now.clone());
    let (mut step, mut waited, mut told, unreadable) = (0, 0, false, matches!(name, "settings 0" | "settings 2" | "settings 3" | "settings 4"));
    const PAGES: &[&str] = &["AI", "Jobs", "Skills", "Devices", "Web", "Voice", "Tools", "Look", "About"];
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
        waited += 1;
        *n2.lock().unwrap() = format!("step {step}");
        let said: Vec<String> = on.iter().filter(|w| w.is::<gtk::Label>()).filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().to_string()).collect();
        assert!(waited < 400, "step {step} never came. On the screen: {:#?}", said);
        let has = |t: &str| said.iter().any(|s| s.contains(t));
        let press = |t: &str| on.iter().filter_map(|w| w.downcast_ref::<gtk::Button>()).find(|b| words(b.upcast_ref()).contains(t)).map(|b| b.emit_clicked()).is_some();
        let go = match step {
            // (settings that couldn't be read: it says so, and what was in them is kept)
            0 if has("Your settings couldn't be read") => { press("OK"); told = true; false }
            // the job's answer
            0 => has("The sum is 42") && (told || !unreadable) && !on.iter().any(|w| w.has_css_class("stopbtn")) && {
                assert!(!has("Not finished yet"), "{said:#?}");
                assert!(unreadable || !told, "it could read them");
                true
            },
            1 => press("Settings"),
            n @ 2..=10 => {
                let page = PAGES[n - 2];
                let row = on.iter().filter_map(|w| w.downcast_ref::<gtk::ListBoxRow>()).find(|r| r.ancestor(gtk::ListBox::static_type()).is_some_and(|l| l.has_css_class("set-pages")) && words(r.upcast_ref()).contains(page));
                row.is_some_and(|r| {
                    if !r.is_selected() {
                        r.parent().and_downcast::<gtk::ListBox>().unwrap().select_row(Some(r));
                        return false;
                    }
                    on.iter().any(|w| w.is::<adw::PreferencesPage>() && w.downcast_ref::<adw::PreferencesPage>().unwrap().title() == page)
                })
            }
            11 => {
                win.close(); // (closes Settings)
                true
            }
            12 => !on.iter().any(|w| w.has_css_class("set-pages")) && {
                d2.store(true, Ordering::SeqCst);
                true
            },
            13 => {
                win.close();
                true
            }
            // (where nothing can be kept, it asks before it loses a conversation)
            _ => press("Close and lose it"),
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let model = Scripted::new().respond(|r| if r.messages.iter().any(|m| m["role"] == "assistant") { "The sum is 42.".into() } else { "```bash\necho $((6*7)); sleep 0.8\n```".into() });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(work), send: Some("what is six times seven?".into()),
                                      shot: Some((dir.join("end.png"), 100_000)), width: 1100, height: 760, ..Default::default() });
    assert!(done.load(Ordering::SeqCst), "it was not gone through to the end");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
    println!("all of it was there");
}

fn main() {
    if let Ok(p) = std::env::var("CHUCK_PLACE") {
        return window(&p);
    }
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let at = std::env::temp_dir().join(format!("chuck-places-{}", std::process::id()));
    std::fs::create_dir_all(&at).unwrap();
    let mut places = vec![
        place("as it should be", &[]),
        place("no home", &[("HOME", None)]),
        place("an empty home", &[("HOME", Some(""))]),
        place("a home that isn't there", &[("HOME", Some("/none/of/this"))]),
        place("a home nobody can write to", &[("HOME", Some("/proc"))]),
        place("a home that is a file", &[("HOME", Some("{dir}/a-file"))]),
        place("a home from here", &[("HOME", Some("home"))]),
        place("nowhere to keep things", &[("XDG_CONFIG_HOME", Some("/proc/none")), ("XDG_DATA_HOME", Some("/proc/none")), ("XDG_CACHE_HOME", Some("/proc/none")), ("XDG_STATE_HOME", Some("/proc/none"))]),
        place("no temporary place", &[("TMPDIR", Some("/proc/none")), ("XDG_RUNTIME_DIR", None)]),
        place("no programs", &[("PATH", Some("/none"))]),
        place("no language", &[("LANG", Some("xx_YY.nothing")), ("LC_ALL", Some("\u{1}")), ("LANGUAGE", Some("::")), ("TZ", Some(":/none"))]),
        place("right to left", &[]),
        place("the folder goes", &[]),
    ];
    places.push(Place { files: Some(96), ..place("few files", &[]) });
    let (from, n) = (std::env::var("CHUCK_PLACE_FROM").ok().and_then(|n| n.parse().ok()).unwrap_or(0), std::env::var("CHUCK_PLACE_SETTINGS").ok().and_then(|n| n.parse().ok()).unwrap_or(14));
    places.extend((from..from + n).map(|n| Place { settings: Some(settings(n)), ..place(&format!("settings {n}"), &[]) }));
    if let Ok(only) = std::env::var("CHUCK_PLACE_ONLY") {
        places.retain(|p| p.name.contains(&only));
    }
    let all = places.len();
    let (left, bad) = (Mutex::new(places), Mutex::new(Vec::new()));
    std::thread::scope(|s| for _ in 0..3 {
        s.spawn(|| loop {
            let Some(p) = left.lock().unwrap().pop() else { return };
            if let Err(e) = go(p, &at) {
                bad.lock().unwrap().push(e);
            }
        });
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{} of {all}:\n{}", bad.len(), bad.join("\n\n"));
    let _ = std::fs::remove_dir_all(&at);
    println!("{all} hard places: it stands in each");
}
