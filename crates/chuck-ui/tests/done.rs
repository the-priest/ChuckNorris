//! The end of a job, as it is seen and heard: while it works the goals are ticked off one after the other; "Done" then reads
//! like any other answer, without a frame around it; and the voice has made ready its first words before the last check is
//! over, as it does with an answer. With a stand-in for the voice. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use hands::{complaints, on_screen, root};
use std::cell::{Cell, RefCell};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FIRST: &str = "```criteria\n- it greets :: verify: python3 app.py greet | grep -q Hello\n- it counts :: verify: python3 app.py count | grep -q 3\n```\n\
    ```write app.py\nimport sys\nif sys.argv[1] == 'greet':\n    print('Hello')\n```";
/// (the second goal's check takes two seconds: time enough for a voice)
const LAST: &str = "```write app.py\nimport sys, time\nif sys.argv[1] == 'greet':\n    print('Hello')\nelse:\n    time.sleep(2)\n    print(1 + 2)\n```\n\
    ```done\n**Your greeter is ready.** Start it with one word, and it says hello to you in the morning.\n\nIt can count as well, and it is quick at that. I tried both of them after the last change, and they do what you asked for.\n```";

fn exe(p: &Path, body: &str) {
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-done-{}", std::process::id()));
    let (data, proj, bin) = (home.join(".local/share/chucknorris"), home.join("code/greeter"), home.join("bin"));
    for d in [data.join("voice/bin"), data.join("voices/kokoro"), proj.clone(), bin.clone(), home.join(".config/chucknorris")] {
        std::fs::create_dir_all(d).unwrap();
    }
    for f in ["kokoro/kokoro-v1.0.onnx", "kokoro/voices-v1.0.bin"] {
        std::fs::write(data.join("voices").join(f), "x").unwrap();
    }
    exe(&data.join("voice/bin/python"), &format!("#!/bin/sh\nexec python3 {}/../chuck-voice/tests/fake_voice.py \"$@\"\n", env!("CARGO_MANIFEST_DIR")));
    exe(&bin.join("paplay"), "#!/bin/sh\ncat > /dev/null\n");
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": true, "side_panel": true, "access": "full", "kokoro_voice": "veteran"}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
    std::fs::create_dir_all(chuck_voice::veteran::dir()).unwrap();
    for (f, long) in chuck_voice::veteran::files() {
        std::fs::File::create(f).unwrap().set_len(long).unwrap();
    }
    let begun = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let (t0, h2) = (Instant::now(), home.clone());
    let heard = move || std::fs::read_to_string(h2.join("veteran.log")).unwrap_or_default().replace('\n', " ");
    // what stood beside "Goals", each time it was another; and what was ready to be said when "Done" came
    let (goals, end) = (Rc::new(RefCell::new(Vec::<String>::new())), Rc::new(RefCell::new(None::<(String, bool, bool)>)));
    let when: Rc<RefCell<Vec<String>>> = Rc::default();
    let (w4, h4) = (when.clone(), home.clone());
    let (g2, e2, h3, over) = (goals.clone(), end.clone(), heard.clone(), Rc::new(Cell::new(None::<Instant>)));
    glib::timeout_add_local(Duration::from_millis(40), move || {
        assert!(t0.elapsed() < Duration::from_secs(60), "it never came to an end: {:?}, {:?}", g2.borrow(), h3());
        let Some((_, on)) = on_screen().filter(|_| root().is_some()) else { return glib::ControlFlow::Continue };
        let labels: Vec<gtk::Label> = on.iter().filter(|w| w.is_mapped()).filter_map(|w| w.clone().downcast().ok()).collect();
        // (what came when: a slow computer shows by it what it waits for)
        for (what, now) in [("starts", !std::fs::read_to_string(h4.join("veteran.starts")).unwrap_or_default().is_empty()), ("says something", !h3().trim().is_empty()),
                            ("the last answer is written", labels.iter().any(|l| l.text().contains("greeter is ready"))), ("done", labels.iter().any(|l| l.text() == "Done"))] {
            if now && !w4.borrow().iter().any(|w| w.starts_with(what)) { w4.borrow_mut().push(format!("{what} after {:.1} s", t0.elapsed().as_secs_f64())) }
        }
        for l in labels.iter().filter(|l| l.has_css_class("sec-summary") && l.text().contains("reached")) {
            let mut g = g2.borrow_mut();
            if g.last().is_none_or(|x| x != l.text().as_str()) {
                g.push(l.text().to_string());
            }
        }
        if e2.borrow().is_none() {
            if let Some(l) = labels.iter().find(|l| l.text() == "Done" && l.has_css_class("card-kind")) {
                let up = || std::iter::successors(l.parent(), |p| p.parent());
                *e2.borrow_mut() = Some((h3(), up().any(|p| p.has_css_class("card")), up().any(|p| p.has_css_class("finished"))));
                over.set(Some(Instant::now()));
            }
        }
        if over.get().is_some_and(|t| t.elapsed() > Duration::from_secs(1)) && h3().contains("what you asked for") {
            if let Some(w) = root() { w.close() }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().replies([FIRST.to_string(), LAST.replace("time.sleep(2)", if cfg!(target_os = "macos") { "open(__import__('os').environ['HOME'] + '/checked', 'a').write(f'{time.time():.1f} '); time.sleep(7)" } else { "time.sleep(2)" })]));
    chuck_ui::run(chuck_ui::Options { model: Some(model.clone()), folder: Some(proj), send: Some("make me a greeter".into()), open: Some(vec!["gate".into()]), width: 1280, height: 860, ..Default::default() });
    let (ready, framed, plain) = end.borrow().clone().expect("Done is said");
    assert!(ready.contains("Your greeter is ready."), "when it was done, the voice had only: {ready:?}, and later {:?}; {:?}", std::fs::read_to_string(home.join("veteran.log")), (when.borrow(), std::fs::read_to_string(home.join("checked")), std::fs::read_to_string(home.join("veteran.when")), begun));
    assert!(plain && !framed, "it reads like an answer");
    let goals = goals.borrow();
    let at = |t: &str| goals.iter().position(|g| g == t).unwrap_or_else(|| panic!("never {t:?}: {goals:?}"));
    assert!(at("0 of 2 reached") < at("1 of 2 reached") && at("1 of 2 reached") < at("All reached"), "{goals:?}");
    assert_eq!(goals.last().unwrap(), "All reached");
    let said = heard();
    assert_eq!(said.matches("Your greeter is ready.").count(), 1, "made once, said once: {said}");
    assert!(!said.contains("diff"), "{said}");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("goals {goals:?}, and Done was ready to be read: ok");
}
