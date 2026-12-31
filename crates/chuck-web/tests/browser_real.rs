//! The browser for real: the user's Chromium, a page served here, the
//! errors a broken page makes, actions, a bot wall that clears itself, a
//! page that is empty until its scripts run, and what the page may reach.
//! Skipped (with a note) where no Chromium-family browser is installed.

use chuck_web::browser::{self, Files, Net, Options};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::Duration;

fn serve() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                if r.read_line(&mut line).is_err() {
                    return;
                }
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).is_err() || h.trim().is_empty() {
                        break;
                    }
                }
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (status, ctype, body) = match path.as_str() {
                    "/" => ("200 OK", "text/html", r#"<!doctype html><title>Broken app</title>
                        <body><h1>Counter</h1><button id="b" onclick="document.getElementById('n').textContent=+document.getElementById('n').textContent+1">add</button>
                        <span id="n">0</span><input id="i">
                        <script src="/missing.js"></script>
                        <script>console.error("boom", 42); console.warn("careful"); console.log("hello log");
                        document.getElementById('i').addEventListener('keydown', e => { if (e.key === 'Enter') document.title = 'entered ' + e.target.value; });
                        setTimeout(() => { null.x }, 10);</script></body>"#.to_string()),
                    "/shop" => ("200 OK", "text/html", r#"<!doctype html><title>Shop</title><style>.card { cursor: pointer }</style>
                        <main><div class="card" id="c"><b>Acacia</b> 500 g</div><p id="late"></p><p style="display:none">Hidden words</p>
                        <button id="buy">Buy</button><dialog id="d"><h2>Thank <i>you</i>!</h2><p>Order <b>#1001</b> is in.</p></dialog><my-box></my-box></main>
                        <div style="height:3000px"></div><h3 id="end">Reviews</h3>
                        <script>const $ = i => document.getElementById(i);
                        $('c').addEventListener('click', () => { document.title = 'card'; });
                        $('late').addEventListener('click', () => { document.title = 'late'; });
                        $('buy').addEventListener('click', () => setTimeout(() => { $('d').showModal(); $('late').textContent = 'Paid by card'; }, 700));
                        document.querySelector('my-box').attachShadow({ mode: 'open' }).innerHTML = '<p>From the shadow</p>';</script>"#.to_string()),
                    "/spa" => ("200 OK", "text/html", r##"<!doctype html><title>App</title><div id="root"></div>
                        <script>document.getElementById('root').innerHTML = '<main><p>Rendered by script: the answer is forty-two. <a href="/how?a=1#x">How the answer was found</a> <a href="#top">up</a></p></main>';</script><meta property="article:published_time" content="2026-12-01T08:00:00Z">"##.to_string()),
                    "/wall" => ("200 OK", "text/html", r#"<!doctype html><title>Just a moment...</title><body>Checking your browser before accessing.
                        <script>setTimeout(() => { document.title = 'Real page'; document.body.innerHTML = '<article>The wall cleared: forty-two.</article>'; }, 1500);</script></body>"#.to_string()),
                    _ => ("404 Not Found", "text/plain", "nope".to_string()),
                };
                let mut s = s;
                let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

/// One browser test at a time: they count browser processes.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn exe() -> Option<std::path::PathBuf> {
    match browser::find("auto") {
        Ok(p) => Some(p),
        Err(e) => {
            eprintln!("skipped: {e}");
            None
        }
    }
}

#[test]
fn a_broken_page_reports_its_errors_and_acts() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(exe) = exe() else { return };
    let port = serve();
    let mut o = Options::new(browser::Engine::Chromium(exe));
    o.size = (900, 600);
    let actions: Vec<String> = ["click #b", "click #b", "click #i", "type hi", "press Enter", "eval document.getElementById('n').textContent",
        "click #nothing-here", "dance"].iter().map(|s| s.to_string()).collect();
    let r = browser::browse(&format!("localhost:{port}/"), &actions, &o).unwrap();
    let rep = browser::report(&r, 1500);
    eprintln!("{rep}");
    assert!(r.errors.iter().any(|e| e.contains("console.error: boom 42")), "{rep}");
    assert!(r.errors.iter().any(|e| e.starts_with("Uncaught TypeError")), "{rep}");
    assert!(r.failed.iter().any(|f| f.contains("/missing.js") && f.contains("404")), "{rep}");
    assert!(r.warnings.iter().any(|w| w.contains("careful")), "{rep}");
    assert!(r.logs.iter().any(|l| l == "hello log"), "{rep}");
    assert!(r.steps[5].ends_with("→ \"2\""), "{rep}");
    assert!(r.steps[6].contains("FAILED: nothing here matches"), "{rep}");
    assert!(r.steps[7].contains("NOT DONE, because `click #nothing-here` before it failed"), "{rep}");
    assert_eq!(r.title, "entered hi", "{rep}");
    let png = r.shot.as_ref().expect("a screenshot");
    assert!(png.starts_with(b"\x89PNG"));
    // the width is in the PNG header
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 900);
    assert!(rep.contains("BROWSE http://localhost") && rep.contains("(900x600"), "{rep}");
}

#[test]
fn words_on_the_page_are_waited_for_and_what_looks_clickable_is() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(exe) = exe() else { return };
    let port = serve();
    let mut o = Options::new(browser::Engine::Chromium(exe));
    o.size = (900, 600);
    o.elements = 20;
    let go = |acts: &[&str]| {
        let t0 = std::time::Instant::now();
        let r = browser::browse(&format!("localhost:{port}/shop"), &acts.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &o).unwrap();
        (browser::report(&r, 1500), r, t0.elapsed().as_secs())
    };
    // words that are no button's, in a dialog, over two elements, with a # in them, in a component's own part
    let (rep, r, took) = go(&["wait From the shadow", "click Buy", "wait Thank you", "wait #1001", "wait #d", "wait \"is in.\""]);
    assert!(r.steps.iter().all(|s| !s.contains("FAILED")) && took < 15, "{rep}");
    // a card with no more than a hand over it, and plain words when nothing clickable has them
    let (rep, r, _) = go(&["click Acacia"]);
    assert!(rep.contains("clickable \"Acacia 500 g\"") && r.title == "card", "{rep}");
    let (rep, r, _) = go(&["eval document.getElementById('late').textContent = 'Paid by card'", "click Paid by", "scroll Reviews", "eval window.scrollY > 1000", "scroll Nowhere", "click Hidden words"]);
    assert!(r.title == "late" && r.steps[3].ends_with("→ true") && r.steps[4].contains("nothing here shows") && r.steps[5].contains("nothing here matches"), "{rep}");
}

#[test]
fn script_pages_and_bot_walls_are_read() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(exe) = exe() else { return };
    let port = serve();
    let o = Options::new(browser::Engine::Chromium(exe));
    let got = browser::read_page(&format!("http://127.0.0.1:{port}/spa"), &o).unwrap();
    assert!(!got.blocked && got.report.text.contains("forty-two"), "{}", got.report.text);
    assert!(got.when.as_deref().is_some_and(|w| w.starts_with("written 2026-12-01")), "{:?}", got.when);
    assert_eq!(got.links, [("How the answer was found".to_string(), format!("http://127.0.0.1:{port}/how?a=1"))]);
    let t = std::time::Instant::now();
    let got = browser::read_page(&format!("http://127.0.0.1:{port}/wall"), &o).unwrap();
    let r = got.report;
    assert!(!got.blocked && r.text == "The wall cleared: forty-two." && r.title == "Real page", "{r:?}");
    assert!(t.elapsed() < Duration::from_secs(15));
}

#[test]
fn what_the_page_may_reach() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(exe) = exe() else { return };
    let port = serve();
    // research: never a local address, not even the first one
    let mut o = Options::new(browser::Engine::Chromium(exe.clone()));
    o.net = Net::Public(chuck_web::Proxy::Env);
    let e = browser::browse(&format!("http://127.0.0.1:{port}/"), &[], &o).unwrap_err();
    assert!(e.contains("may not be reached"), "{e}");
    // an offline folder: its own page loads, nothing on the network does
    let d = std::env::temp_dir().join(format!("chuck-browse-off-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("index.html"), format!(r#"<title>Offline</title><img src="http://127.0.0.1:{port}/px.png">
        <script>fetch("http://127.0.0.1:{port}/x").catch(e => console.log("fetch refused"))</script>"#)).unwrap();
    let mut o = Options::new(browser::Engine::Chromium(exe.clone()));
    o.net = Net::Offline;
    o.base = Some(d.clone());
    o.files = Files { root: Some(d.clone()), hidden: vec![] };
    let r = browser::browse(".", &["wait 300".into()], &o).unwrap();
    assert_eq!(r.title, "Offline");
    assert!(r.refused.iter().any(|u| u.contains("/px.png")) && r.refused.iter().any(|u| u.ends_with("/x")), "{r:?}");
    assert!(r.logs.iter().any(|l| l == "fetch refused"), "{r:?}");
    // and a restricted folder's page can't open a file outside it
    let (one, two) = if cfg!(windows) { ("C:\\Windows\\win.ini", "C:/Windows/system.ini") } else { ("/etc/hostname", "/etc/passwd") };
    let e = browser::browse(one, &[], &o).unwrap_err();
    assert!(e.contains("outside this folder"), "{e}");
    let r = browser::browse(".", &[format!("goto {two}")], &o).unwrap();
    assert!(r.steps[0].contains("FAILED") && r.steps[0].contains("outside"), "{:?}", r.steps);
    let _ = std::fs::remove_dir_all(&d);
}

/// A page read on the public web, with a frame of another site, a worker and
/// sockets that all try for something on this computer: nothing gets there.
#[test]
fn nothing_inside_a_public_page_reaches_this_computer() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(exe) = exe() else { return };
    let here = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = here.local_addr().unwrap().port();
    let hits = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let h2 = hits.clone();
    std::thread::spawn(move || for s in here.incoming().flatten() {
        let mut line = String::new();
        let _ = BufReader::new(s).read_line(&mut line);
        h2.lock().unwrap().push(line.trim().to_string());
    });
    // the "web": a proxy that answers for two sites itself
    let web = TcpListener::bind("127.0.0.1:0").unwrap();
    let proxy = format!("http://127.0.0.1:{}", web.local_addr().unwrap().port());
    std::thread::spawn(move || for mut s in web.incoming().flatten() {
        let mut line = String::new();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let _ = r.read_line(&mut line);
        while { let mut h = String::new(); r.read_line(&mut h).is_ok() && !h.trim().is_empty() } {}
        let who = if line.contains("chuck-one.example") { "page" } else { "frame" };
        let (kind, body) = if line.contains("/w.js") {
            ("text/javascript", format!("fetch('http://127.0.0.1:{port}/{who}-worker', {{mode: 'no-cors'}}); new WebSocket('ws://127.0.0.1:{port}/{who}-worker-ws')"))
        } else {
            ("text/html", format!("<title>{who}</title><p>The {who} is here.</p>{}<script>fetch('http://127.0.0.1:{port}/{who}', {{mode: 'no-cors'}}); new Image().src = 'http://127.0.0.1:{port}/{who}.png'; \
                new WebSocket('ws://127.0.0.1:{port}/{who}-ws'); new Worker('/w.js'); if ('{who}' === 'frame') parent.postMessage('hello', '*'); \
                onmessage = e => {{ document.title += ' ' + e.data }}</script>", if who == "page" { "<iframe src='http://chuck-two.example/' width=300 height=99></iframe>" } else { "" }))
        };
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    });
    let mut o = Options::new(browser::Engine::Chromium(exe));
    o.net = Net::Public(chuck_web::Proxy::Url(proxy.clone()));
    o.proxy = Some(chuck_web::Proxy::Url(proxy));
    let r = browser::browse("http://chuck-one.example/", &["wait 2500".into()], &o).unwrap();
    assert_eq!(r.title, "page hello", "{r:?}");
    let got = hits.lock().unwrap().clone();
    assert!(got.is_empty(), "reached: {got:?}\nrefused: {:?}", r.refused);
}

#[test]
fn nothing_is_left_running() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(exe) = exe() else { return };
    let mut o = Options::new(browser::Engine::Chromium(exe));
    o.screenshot = false;
    let before = chrome_count();
    for _ in 0..3 {
        browser::browse("about:blank", &[], &o).unwrap();
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(chrome_count() <= before, "browsers left behind");
    // a stop flag ends a long wait at once
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    o.stop = Some(stop.clone());
    let s2 = stop.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        s2.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let t = std::time::Instant::now();
    let e = browser::browse("about:blank", &["wait 10000".into()], &o).unwrap_err();
    assert_eq!(e, "stopped");
    assert!(t.elapsed() < Duration::from_secs(5));
    std::thread::sleep(Duration::from_millis(300));
    assert!(chrome_count() <= before, "browsers left behind after a stop");
}

/// (one page, for the test below)
#[test]
#[ignore]
fn one_page() {
    let Some(exe) = exe() else { return };
    browser::browse("about:blank", &[], &Options::new(browser::Engine::Chromium(exe))).unwrap();
}

#[test]
fn the_folder_for_what_is_put_aside_may_have_a_long_name() {
    // the browser puts a socket into it, whose whole name may be 107 letters long: it didn't start
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    for n in [1, 30, 60, 180] {
        let deep = std::env::temp_dir().join(format!("chuck-long-{}", std::process::id())).join("d".repeat(n));
        std::fs::create_dir_all(&deep).unwrap();
        let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "one_page", "--ignored"]).env("TMPDIR", &deep).output().unwrap();
        assert!(o.status.success(), "{n} letters: {}", String::from_utf8_lossy(&o.stdout));
        assert_eq!(std::fs::read_dir(&deep).unwrap().count(), 0, "something was left there");
        std::fs::remove_dir_all(deep.parent().unwrap()).unwrap();
    }
}

/// The browsers this test program started (others may be running theirs).
fn chrome_count() -> usize {
    let ours = format!("{}/", chuck_tools::scratch::place().unwrap().display());
    #[cfg(windows)]
    return chuck_win::running::all().iter().filter(|p| chuck_win::running::cmdline(p.pid).is_some_and(|c| c.contains(ours.trim_end_matches('/')))).count();
    #[cfg(unix)]
    std::fs::read_dir("/proc").unwrap().flatten().filter(|e| {
        std::fs::read_to_string(e.path().join("cmdline")).is_ok_and(|c| c.contains(&ours))
    }).count()
}
