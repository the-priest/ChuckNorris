//! A second AI, put in by hand in Settings › AI, and then needed: the first one's account is empty in the middle of a
//! question, and the answer comes all the same. Two services on this computer play the two. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use gtk::{gdk, glib};
use hands::{all, complaints, on_screen, press, root, words};
use std::cell::Cell;
use std::io::{BufRead, BufReader, Read, Write};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// An AI service with these models. `says`: what it answers (None: that the account is empty). -> its address, how often it was asked.
fn service(models: &'static [&'static str], says: Option<&'static str>) -> (String, Arc<AtomicUsize>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, asked) = (format!("http://{}/v1", l.local_addr().unwrap()), Arc::new(AtomicUsize::new(0)));
    let a2 = asked.clone();
    std::thread::spawn(move || for mut c in l.incoming().flatten() {
        let a = a2.clone();
        std::thread::spawn(move || {
            let mut r = BufReader::new(c.try_clone().unwrap());
            let (mut first, mut long) = (String::new(), 0);
            let _ = r.read_line(&mut first);
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
                if let Some(n) = h.to_lowercase().strip_prefix("content-length:") {
                    long = n.trim().parse().unwrap_or(0);
                }
            }
            let _ = r.read_exact(&mut vec![0; long]);
            let (code, kind, body) = if first.starts_with("GET") {
                ("200 OK", "application/json", serde_json::json!({"data": models.iter().map(|m| serde_json::json!({"id": m})).collect::<Vec<_>>()}).to_string())
            } else {
                a.fetch_add(1, Ordering::SeqCst);
                match says {
                    None => ("402 Payment Required", "application/json", r#"{"error": {"message": "insufficient balance"}}"#.to_string()),
                    Some(t) => ("200 OK", "text/event-stream", format!("data: {}\n\ndata: {}\n\ndata: [DONE]\n\n", serde_json::json!({"choices": [{"delta": {"content": t}, "finish_reason": null}]}),
                                                                       serde_json::json!({"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 10, "completion_tokens": 5}}))),
                }
            };
            let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
    });
    (at, asked)
}

/// What stands in the group "A second AI" and can be seen.
fn group() -> Vec<gtk::Widget> {
    let Some((_, on)) = on_screen() else { return vec![] };
    let Some(g) = on.iter().filter_map(|w| w.downcast_ref::<adw::PreferencesGroup>()).find(|g| g.title() == "A second AI") else { return vec![] };
    let mut o = vec![];
    all(g.upcast_ref(), &mut o);
    o
}

fn row<T: IsA<adw::PreferencesRow> + IsA<gtk::Widget>>(title: &str) -> Option<T> {
    group().into_iter().filter_map(|w| w.downcast::<T>().ok()).find(|r| r.is_visible() && r.title().starts_with(title))
}

fn state() -> String {
    row::<adw::ActionRow>("Connection").and_then(|r| r.subtitle()).unwrap_or_default().to_string()
}

/// The same of the first AI.
fn first_state() -> String {
    on_screen().map(|s| s.1).unwrap_or_default().into_iter().filter_map(|w| w.downcast::<adw::ActionRow>().ok()).find(|r| r.title() == "Connection").and_then(|r| r.subtitle()).unwrap_or_default().to_string()
}

/// Choose the entry that begins so.
fn choose(title: &str, entry: &str) -> bool {
    let Some(r) = row::<adw::ComboRow>(title) else { return false };
    let Some(m) = r.model().and_downcast::<gtk::StringList>() else { return false };
    let at = (0..m.n_items()).find(|i| m.string(*i).is_some_and(|t| t.starts_with(entry)));
    if let Some(i) = at {
        r.set_selected(i);
    }
    at.is_some()
}

fn connect() -> bool {
    let b = group().into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| b.is_sensitive() && b.label().is_some_and(|l| l == "Connect"));
    b.map(|b| b.emit_clicked()).is_some()
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let (one, asked_one) = service(&["first-ai"], None);
    let (two, asked_two) = service(&["helper-9", "helper-9-small"], Some("Forty-two, says the helper."));
    let home = std::env::temp_dir().join(format!("chuck-standin-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"),
                   serde_json::json!({"tts": false, "fast_v2": true, "smart_v3": true, "provider": "custom", "providers": {"custom": {"base": one, "key": "sk-x"}}}).to_string()).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    std::env::remove_var("OPENAI_API_KEY");
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut since, d2, n2, a1, a2) = (0, Instant::now(), done.clone(), now.clone(), asked_one.clone(), asked_two.clone());
    let kept = |k: &str| chuck_store::Settings::load().map.get(k).cloned().unwrap_or_default();
    glib::timeout_add_local(Duration::from_millis(60), move || {
        let Some(win) = root() else { return glib::ControlFlow::Continue };
        *n2.lock().unwrap() = format!("step {step}");
        if since.elapsed() > Duration::from_secs(40) {
            eprintln!("step {step} never came: {:?}\n{}\nasked {} and {}", state(), words(win.upcast_ref()), a1.load(Ordering::SeqCst), a2.load(Ordering::SeqCst));
            std::process::exit(1);
        }
        let go = match step {
            // there is none, and nothing else to fill in
            // (opened before the first AI has answered, its row catches up by itself)
            0 => first_state() == "Connected · 1 model" && row::<adw::ComboRow>("Service").is_some_and(|r| r.selected() == 0) && row::<adw::ComboRow>("Model").is_none() && row::<adw::SwitchRow>("Takes over").is_none() && choose("Service", "OpenAI"),
            // one that wants a key says where to get it
            1 => state().starts_with("No key yet") && row::<adw::PasswordEntryRow>("API key").is_some() && choose("Service", "Another service"),
            // the first one again, with the model it has: that is none
            2 => state() == "The second AI is the same as the first: choose another service, or another model of Another service" && choose("Service", "LM Studio"),
            3 => row::<adw::EntryRow>("Address").is_some_and(|r| {
                r.set_text(&two);
                true
            }) && connect(),
            4 => state() == "Connected · 2 models" && row::<adw::ComboRow>("Model").is_some_and(|r| r.subtitle().is_some_and(|t| t.starts_with("helper-9"))) && choose("Model", "helper-9-small"),
            5 => row::<adw::SwitchRow>("Gives advice").is_some_and(|r| {
                r.set_active(false);
                true
            }) && { win.close(); true },
            6 => win.downcast_ref::<adw::ApplicationWindow>().is_some_and(|w| w.visible_dialog().is_none()) && kept("second_service") == "lmstudio" && kept("second_model") == "helper-9-small"
                && kept("second_advises") == false && kept("second_goes_on").is_null() && kept("provider") == "custom" && {
                    assert_eq!((a1.load(Ordering::SeqCst), a2.load(Ordering::SeqCst)), (0, 0), "nothing was asked yet");
                    let input = on_screen().unwrap().1.into_iter().find_map(|w| w.downcast::<gtk::TextView>().ok());
                    input.is_some_and(|i| {
                        i.buffer().set_text("What is six times seven?");
                        press(i.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
                        true
                    })
                },
            // the first is out of money; the answer is there, and it says who gave it and why
            7 => {
                let t: String = on_screen().unwrap().1.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| format!("{}\n", l.text())).collect();
                t.contains("Forty-two, says the helper.") && t.contains("is out of credit: helper-9-small at LM Studio goes on")
            }
            // Settings, opened again, says what was chosen
            8 => { press(win.upcast_ref(), gdk::Key::comma, gdk::ModifierType::CONTROL_MASK); true }
            9 => state() == "Connected · 2 models" && row::<adw::SwitchRow>("Gives advice").is_some_and(|r| !r.is_active()) && row::<adw::SwitchRow>("Takes over").is_some_and(|r| r.is_active())
                && row::<adw::ComboRow>("Model").and_then(|r| r.selected_item()).and_downcast::<gtk::StringObject>().is_some_and(|s| s.string() == "helper-9-small") && choose("Service", "None"),
            10 => row::<adw::ComboRow>("Model").is_none() && { win.close(); true },
            11 => kept("second_service").is_null() && kept("second_model").is_null(),
            _ => {
                d2.set(true);
                win.close();
                return glib::ControlFlow::Break;
            }
        };
        if go {
            (step, since) = (step + 1, Instant::now());
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { folder: Some(home.clone()), settings: Some("ai".into()), width: 1200, height: 860, ..Default::default() });
    assert!(done.get(), "it stopped half-way");
    let w = wrong.lock().unwrap();
    assert!(w.is_empty(), "the toolkit complained:\n{}", w.join("\n"));
    let _ = std::fs::remove_dir_all(home);
    println!("a second AI by hand: ok");
}
