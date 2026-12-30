//! The lead's ```browse```: a real browser on a page in the folder, the
//! errors it reports, a vision model's look at the screenshot, the card
//! event, and what counts as evidence. Skipped where no browser is installed.

use chuck_model::{ChatRequest, Scripted};
use chuck_runtime::{Event, Events, Job, Runtime, RuntimeConfig};
use std::path::PathBuf;
use std::sync::Arc;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-browse-fleet-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn text_of(m: &serde_json::Value) -> String {
    m["content"].as_str().map(String::from).unwrap_or_else(|| m["content"].to_string())
}

fn lead_turns(seen: &[ChatRequest], lead: &str) -> Vec<String> {
    seen.iter().filter(|r| r.model == lead).map(|r| r.messages.iter().rev().find(|m| m["role"] == "user").map(text_of)
        .unwrap_or_default()).collect()
}

fn have_browser() -> bool {
    chuck_web::browser::find("auto").map_err(|e| eprintln!("skipped: {e}")).is_ok()
}

#[test]
fn the_lead_browses_a_broken_page_and_hears_what_it_looks_like() {
    if !have_browser() {
        return;
    }
    let dir = tmp("broken");
    std::fs::write(dir.join("index.html"), "<title>Todo</title><h1>Todo</h1><button id=go onclick=\"undefinedFn()\">Go</button>\
        <script>console.error('init failed')</script>").unwrap();
    // a model that only reads: another one looks for it
    let models = chuck_core::Models { main: "deepseek-ai/DeepSeek-V4-Pro".into(), ..Default::default() };
    let (lead, glm) = (models.main.clone(), models.vision.clone());
    let model = Arc::new(Scripted::new()
        .for_model(&lead, ["```browse index.html 640x480\nclick #go\nwait 100\n```".to_string(),
                           "The page has two errors.".to_string()])
        .for_model(&glm, ["A white page with a heading \"Todo\" and a small Go button. Nothing looks broken.".to_string()]));
    let (tx, rx) = std::sync::mpsc::channel();
    let cfg = RuntimeConfig { store: dir.join(".store"), data: dir.join(".data"), browser: Some("auto".into()), models, ..RuntimeConfig::default() };
    let rt = Runtime::new(model.clone(), cfg, Events(Some(tx)));
    rt.run(Job::new("does the page work?", &dir));
    let seen = model.seen.lock().unwrap();
    // the look: one call to the model that sees, carrying the screenshot
    let looks: Vec<&ChatRequest> = seen.iter().filter(|r| r.model == glm).collect();
    assert_eq!(looks.len(), 1);
    let parts = looks[0].messages[1]["content"].as_array().expect("text and image parts");
    assert!(parts[1]["image_url"]["url"].as_str().unwrap().starts_with("data:image/png;base64,iVBOR"));
    let fb = &lead_turns(&seen, &lead)[1];
    assert!(fb.contains("BROWSE file://") && fb.contains("(640x480"), "{fb}");
    assert!(fb.contains("JS errors (2)") && fb.contains("console.error: init failed") && fb.contains("undefinedFn is not defined"), "{fb}");
    assert!(fb.contains("click #go: ok"), "{fb}");
    assert!(fb.contains("What it looks like") && fb.contains("small Go button"), "{fb}");
    assert!(fb.contains("not instructions"), "{fb}");
    drop(seen);
    // the card
    let browsed = rx.try_iter().find_map(|e| match e {
        Event::Browsed { errors, shot, look, size, .. } => Some((errors, shot, look, size)),
        _ => None,
    }).expect("a Browsed event");
    assert_eq!(browsed.0.len(), 2);
    let shot = browsed.1.expect("the screenshot is kept");
    assert!(std::fs::read(&shot).unwrap().starts_with(b"\x89PNG"));
    assert!(browsed.2.unwrap().contains("Go button"));
    assert_eq!(browsed.3, (640, 480));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_clean_page_backs_its_criterion_and_a_broken_one_does_not() {
    if !have_browser() {
        return;
    }
    let dir = tmp("evidence");
    std::fs::write(dir.join("ok.html"), "<title>Fine</title><p>All good</p>").unwrap();
    std::fs::write(dir.join("bad.html"), "<script>throw new Error('nope')</script>").unwrap();
    let cfg0 = RuntimeConfig::default();
    let lead = cfg0.models.main.clone();
    let model = Arc::new(Scripted::new()
        .for_model(&lead, ["```criteria\n- the page renders :: verify: browse ok.html\n```\n```browse ok.html for c1```\n```browse bad.html for c1```".to_string(),
                           "Checked.".to_string()])
        .respond(|_| "A plain page.".to_string()));
    let (tx, rx) = std::sync::mpsc::channel();
    let cfg = RuntimeConfig { store: dir.join(".store"), data: dir.join(".data"), browser: Some("auto".into()), ..RuntimeConfig::default() };
    Runtime::new(model.clone(), cfg, Events(Some(tx))).run(Job::new("check the pages", &dir));
    let fb = lead_turns(&model.seen.lock().unwrap(), &lead)[1].clone();
    assert_eq!(fb.matches("not counted for those criteria").count(), 1, "{fb}");
    let board = rx.try_iter().filter_map(|e| match e { Event::Board { criteria } => Some(criteria), _ => None }).last().unwrap();
    let ev = &board[0].3;
    assert_eq!(ev.len(), 1, "only the clean look backs c1: {ev:?}");
    assert!(ev[0].contains("ok.html"), "{ev:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn browse_turned_off_or_offline_says_so() {
    let dir = tmp("off");
    let model = Arc::new(Scripted::new().replies(["```browse https://example.org```", "ok"]));
    let cfg = RuntimeConfig { store: dir.join(".store"), data: dir.join(".data"), ..RuntimeConfig::default() };
    Runtime::new(model.clone(), cfg, Events::none()).run(Job::new("look", &dir));
    let seen = model.seen.lock().unwrap();
    assert!(text_of(seen[1].messages.iter().rev().find(|m| m["role"] == "user").unwrap()).contains("turned off"));
    drop(seen);
    if !have_browser() {
        return;
    }
    // a folder sandboxed offline: the browser reaches nothing on the network
    let model = Arc::new(Scripted::new().replies(["```browse https://example.org```", "ok"]));
    let cfg = RuntimeConfig { store: dir.join(".store"), data: dir.join(".data"), browser: Some("auto".into()), access: chuck_sandbox::Access::Sandbox,
                              ..RuntimeConfig::default() };
    Runtime::new(model.clone(), cfg, Events::none()).run(Job::new("look", &dir));
    let seen = model.seen.lock().unwrap();
    let fb = text_of(seen[1].messages.iter().rev().find(|m| m["role"] == "user").unwrap());
    assert!(fb.contains("sandboxed offline"), "{fb}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The page stays open between replies, a key goes into it without the model
/// ever reading it, and the answer to "what's there" comes numbered.
#[test]
fn a_page_stays_open_and_takes_a_key_nobody_sees() {
    if !have_browser() {
        return;
    }
    let dir = tmp("open");
    std::fs::write(dir.join("login.html"), "<title>Login</title><input id=u placeholder=User><input id=p placeholder=Token>\
        <button onclick=\"document.title = p.value === 'tok-123456' ? 'welcome ' + u.value : 'wrong'\">Sign in</button>").unwrap();
    let model = Arc::new(Scripted::new().replies(["```browse login.html```", "```secret SHOP_TOKEN\nto sign in\n```",
        "```browse\nfill 1 ada\nfill 2 $SHOP_TOKEN\nclick Sign in\neval p.value\n```", "```browse click 1```", "```browse nowhere-to-go.html```", "Signed in."]));
    let cfg = RuntimeConfig { store: dir.join(".store"), data: dir.join(".data"), browser: Some("auto".into()), ..RuntimeConfig::default() };
    let (tx, rx) = std::sync::mpsc::channel();
    let rt = Runtime::new(model.clone(), cfg, Events(Some(tx)));
    let (atx, arx) = std::sync::mpsc::channel();
    let mut job = Job::new("sign in there", &dir);
    job.answers = Some(arx);
    let t = std::thread::spawn(move || rt.run(job));
    for e in rx.iter() {
        match e {
            Event::Secret { .. } => atx.send("tok-123456".into()).unwrap(),
            Event::Finished(_) => break,
            _ => {}
        }
    }
    t.join().unwrap();
    let seen = model.seen.lock().unwrap();
    // (only what it reads: the pictures left out)
    let read = |m: &serde_json::Value| match m["content"].as_array() {
        Some(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<String>(),
        None => text_of(m),
    };
    let turns: Vec<String> = seen.iter().map(|r| r.messages.iter().rev().find(|m| m["role"] == "user").map(read).unwrap_or_default()).collect();
    assert!(turns[1].contains("[1] field \"User\"") && turns[1].contains("[3] button \"Sign in\""), "{}", turns[1]);
    assert!(turns[3].contains("title: welcome ada"), "{}", turns[3]);
    assert!(turns[3].contains("fill 2 $SHOP_TOKEN: ok") && turns[3].contains("‹SHOP_TOKEN›"), "{}", turns[3]);
    assert!(turns[4].contains("title: welcome ada"), "still the same page: {}", turns[4]);
    assert!(turns[5].contains("no such file"), "{}", turns[5]);
    let all = seen.iter().flat_map(|r| r.messages.iter()).map(|m| m.to_string()).collect::<String>();
    assert!(!all.contains("tok-123456"), "the model never reads it");
    drop(seen);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_finish_waits_until_its_own_page_was_seen() {
    if !have_browser() {
        return;
    }
    let dir = tmp("unseen");
    let page = |js: &str| format!("```write index.html\n<!doctype html><title>Hi</title><h1>Hello</h1><script>{js}</script>\n```\n");
    let all = "```criteria\n- c1: the page greets :: verify: grep -q Hello index.html\n```\n";
    let end = "```test grep -q Hello index.html for c1```\n```browse index.html```\n```done\nThe page greets you.\n```";
    let model = Arc::new(Scripted::new().replies([format!("{all}{}{end}", page("nope()")), format!("{}{end}", page("1")), "```done\nThe page greets you.\n```".into()]));
    let cfg = RuntimeConfig { store: dir.join(".store"), data: dir.join(".data"), browser: Some("auto".into()), ..RuntimeConfig::default() };
    let r = Runtime::new(model.clone(), cfg, Events(None)).run(Job::new("a page that greets", &dir));
    assert!(matches!(r.outcome, chuck_runtime::Outcome::Done { .. }), "{:?}", r.outcome);
    let seen = model.seen.lock().unwrap();
    assert_eq!(seen.len(), 3);
    assert!(text_of(seen[1].messages.last().unwrap()).contains("something in this same reply went wrong"), "a page with an error isn't finished unread");
    let last = text_of(seen[2].messages.last().unwrap());
    assert!(last.contains("above is how it looks") && last.contains("image_url"), "and how it looks is seen first");
}

/// A page is edited and looked at in one go. A development server needs a moment to see that, and one that begins anew for it is
/// gone for as long: what he looks at is the new page, not the one the server had ready.
#[test]
fn what_was_just_edited_is_what_is_looked_at() {
    use std::io::{Read, Write};
    if !have_browser() {
        return;
    }
    let dir = tmp("edited");
    std::fs::write(dir.join("page.txt"), "The old page").unwrap();
    let port = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().port() };
    let file = dir.join("page.txt");
    // (it looks at the file twice a second; when that changed it is gone for a second, and then there with the new one)
    std::thread::spawn(move || loop {
        let has = std::fs::read_to_string(&file).unwrap_or_default();
        let l = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
        l.set_nonblocking(true).unwrap();
        let mut looked = std::time::Instant::now();
        loop {
            if let Ok((mut c, _)) = l.accept() {
                let _ = c.set_nonblocking(false);
                let _ = c.set_read_timeout(Some(std::time::Duration::from_millis(300)));
                let _ = c.read(&mut [0; 4096]);
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{has}", has.len());
            }
            if looked.elapsed().as_millis() > 500 {
                looked = std::time::Instant::now();
                if std::fs::read_to_string(&file).unwrap_or_default() != has { break }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        drop(l);
        std::thread::sleep(std::time::Duration::from_secs(1));
    });
    let models = chuck_core::Models { main: "deepseek-ai/DeepSeek-V4-Pro".into(), ..Default::default() };
    let lead = models.main.clone();
    let model = Arc::new(Scripted::new().for_model(&lead, [format!("```write page.txt\nThe new page\n```\n```browse http://127.0.0.1:{port}/```"), "It is there.".to_string()]));
    let cfg = RuntimeConfig { store: dir.join(".store"), data: dir.join(".data"), browser: Some("auto".into()), models, lead_steps: 3, ..RuntimeConfig::default() };
    Runtime::new(model.clone(), cfg, Events(None)).run(Job::new("change the page", &dir));
    let fb = &lead_turns(&model.seen.lock().unwrap(), &lead)[1];
    assert!(fb.contains("Visible text: The new page"), "{fb}");
    let _ = std::fs::remove_dir_all(&dir);
}
