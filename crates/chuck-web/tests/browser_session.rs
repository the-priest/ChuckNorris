//! A browser that stays open: a form filled by number and by words, a
//! drop-down, a date, a file given, a download, the page's own questions, a
//! link to a new tab, a button under a cookie banner, a page as a PDF, and a
//! sign-in that is still there next time. Skipped where no Chromium-family
//! browser is installed.

use chuck_web::browser::{self, Options, Report, Session, Want};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

const FORM: &str = r#"<!doctype html><title>Order</title><h1>Order</h1>
<form action="/thanks" target="_blank">
<label>Full name <input name="who"></label>
<input type="email" placeholder="Email address" value="old@x.y">
<select id="size"><option>Small</option><option value="m">Medium</option><option>Large</option></select>
<input type="date" id="day"><input type="password" id="pw" placeholder="Password">
<label><input type="checkbox" id="terms"> I agree to the terms</label>
<input type="file" id="cv" style="display:none">
<button type="submit">Place order</button></form>
<button id="under" onclick="document.title='pressed under'">Under the banner</button>
<button onclick="document.title = confirm('Really delete it?') ? 'deleted' : 'kept'">Delete</button>
<a href="/data.csv" download>Get the data</a>
<div style="display:none"><button>Never shown</button></div>
<div id="host"></div><iframe srcdoc="<button onclick=&quot;parent.document.title='inside'&quot;>In the frame</button>" width=300 height=60></iframe>
<div id="banner" style="position:fixed;inset:0;background:#0003;z-index:9"></div>
<script>
document.getElementById('host').attachShadow({mode:'open'}).innerHTML = '<button onclick="document.title=\'shadow\'">In the shadow</button>';
for (const n of ['input','change']) document.addEventListener(n, e => { (window.log ||= []).push(n + ':' + (e.target.name || e.target.id)); });
</script>"#;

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
                let mut cookie = String::new();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).is_err() || h.trim().is_empty() {
                        break;
                    }
                    if h.to_ascii_lowercase().starts_with("cookie:") {
                        cookie = h.trim().to_string();
                    }
                }
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (extra, body) = match path.split('?').next().unwrap_or("") {
                    "/" => ("", FORM.to_string()),
                    "/thanks" => ("", format!("<title>Thanks</title><p>Got: {path}</p>")),
                    "/data.csv" => ("Content-Disposition: attachment; filename=data.csv\r\n", "a,b\n1,2\n".into()),
                    "/login" => ("Set-Cookie: who=ada; Max-Age=86400; Path=/\r\n", "<title>In</title><p>Signed in.</p>".into()),
                    _ => ("", format!("<title>Me</title><p>{}</p>", if cookie.contains("who=ada") { "Hello Ada" } else { "Please sign in" })),
                };
                let mut s = s;
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-session-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn options(dir: &Path) -> Option<Options> {
    let exe = browser::find("auto").map_err(|e| eprintln!("skipped: {e}")).ok()?;
    let mut o = Options::new(browser::Engine::Chromium(exe));
    o.elements = 50;
    o.base = Some(dir.to_path_buf());
    o.screenshot = false;
    Some(o)
}

fn lines(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

/// The number the page's list gives what these words name.
fn number(r: &Report, words: &str) -> String {
    let l = r.elements.iter().find(|l| l.contains(words)).unwrap_or_else(|| panic!("no {words} in {:#?}", r.elements));
    l[1..l.find(']').unwrap()].to_string()
}

#[test]
fn a_form_is_filled_sent_and_answered() {
    let dir = tmp("form");
    let Some(mut o) = options(&dir) else { return };
    o.downloads = Some(dir.join("down"));
    std::fs::write(dir.join("cv.txt"), "hello").unwrap();
    let url = format!("http://127.0.0.1:{}/", serve());
    let mut s = Session::start(&o).unwrap();
    let mut wants = Vec::new();
    let base = dir.clone();
    let mut asked = |w: Want| {
        Ok(match w {
            Want::Give(f, _) | Want::Write(f) => { wants.push(f.to_string()); Some(base.join(f).display().to_string()) }
            Want::Key("SHOP_PASSWORD", at) => { assert!(at.starts_with("http://127.0.0.1")); Some("hunter22".into()) }
            Want::Key(..) => None,
        })
    };
    let r = s.turn(Some(&url), &[], &o, &mut asked).unwrap();
    assert!(r.elements.iter().any(|l| l.contains(r#"email "Email address" = "old@x.y""#)), "{:#?}", r.elements);
    assert!(r.elements.iter().any(|l| l.contains(r#"= "Small" of Small | Medium | Large"#)), "{:#?}", r.elements);
    assert!(r.elements.iter().any(|l| l.contains("In the shadow")) && r.elements.iter().any(|l| l.contains("In the frame")), "{:#?}", r.elements);
    assert!(!r.elements.iter().any(|l| l.contains("Never shown")), "{:#?}", r.elements);
    let n = |w: &str| number(&r, w);
    // the same page, a turn later: by number, by words, by selector
    let acts = [format!("fill {} Ada Lovelace", n("Full name")), format!("fill {} ada@example.org", n("Email address")), format!("select {} medium", n("Small")),
                "fill #day 2026-12-24".into(), "fill #pw $SHOP_PASSWORD".into(), "click #terms".into(), "upload #cv cv.txt".into(), "eval [who.value, document.querySelector('[type=email]').value, size.value, day.value, pw.value, terms.checked, cv.files[0].name].join('|')"
                    .replace("who.value", "document.querySelector('[name=who]').value").replace("size.value", "document.getElementById('size').value"),
                "eval [...new Set(log)].join(' ')".into(), "fill #day tomorrow".into(), "click Place order".into()];
    let r = s.turn(None, acts.as_ref(), &o, &mut asked).unwrap();
    let said = r.steps.join("\n");
    assert!(said.contains("Ada Lovelace|ada@example.org|m|2026-12-24|hunter22|true|cv.txt"), "{said}");
    // (a form with a date that wasn't taken isn't sent with it)
    assert!(said.contains("isn't a value for a date field") && said.contains("click Place order: NOT DONE, because `fill #day tomorrow` before it failed") && !said.contains("NOTHING"), "{said}");
    let no = s.turn(None, &lines(&["select #size Huge"]), &o, &mut asked).unwrap().steps.join("\n");
    assert!(no.contains("no option `Huge`; there are: Small | Medium | Large"), "{no}");
    assert!(said.contains("change:size") && said.contains("change:day") && said.contains("input:who"), "{said}");
    assert!(r.elements.iter().any(|l| l.contains("(filled)")) && !r.elements.iter().any(|l| l.contains("hunter22")), "{:#?}", r.elements);
    // under a banner, in a shadow root, in a frame, and a question of the page's
    let r = s.turn(None, &lines(&["click Under the banner", "eval document.title", "click In the shadow", "eval document.title", "click In the frame",
                                  "eval document.title", "dialog cancel", "click Delete", "eval document.title", "dialog ok", "click Delete", "eval document.title",
                                  "click Get the data", "pdf out.pdf", "click 99"]), &o, &mut asked).unwrap();
    let said = r.steps.join("\n");
    for t in ["pressed under", "shadow", "inside", "kept", "deleted", "there is no [99]", "confirm \"Really delete it?\" → Cancel", "→ OK"] {
        assert!(said.contains(t), "{t}: {said}");
    }
    assert_eq!(r.downloaded, [dir.join("down/data.csv")], "{said}");
    assert_eq!(std::fs::read_to_string(&r.downloaded[0]).unwrap(), "a,b\n1,2\n");
    assert!(std::fs::read(dir.join("out.pdf")).unwrap().starts_with(b"%PDF"));
    // the form opens a new tab: that's where it goes on, and what was filled in is still there on the way back
    let r = s.turn(None, &lines(&["click Place order", "wait Got"]), &o, &mut asked).unwrap();
    assert!(r.final_url.contains("/thanks?who=Ada+Lovelace") && r.tabs.len() == 2 && r.steps[0].contains("opened tab 2"), "{} {:?}", r.final_url, r.steps);
    let r = s.turn(None, &lines(&["back"]), &o, &mut asked).unwrap();
    assert_eq!(r.final_url, url);
    drop(s);
    assert_eq!(wants, ["cv.txt", "out.pdf"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_sign_in_is_still_there_next_time() {
    let dir = tmp("keep");
    let Some(mut o) = options(&dir) else { return };
    let base = format!("http://127.0.0.1:{}", serve());
    let me = format!("{base}/me");
    let mut no = |_: Want| Ok(None);
    o.keep = Some(dir.join("profile"));
    let mut s = Session::start(&o).unwrap();
    assert!(s.turn(Some(&me), &[], &o, &mut no).unwrap().text.contains("Please sign in"));
    s.turn(Some(&format!("{base}/login")), &[], &o, &mut no).unwrap();
    // a second one meanwhile works too, signed in nowhere
    let mut other = Session::start(&o).unwrap();
    let r = other.turn(Some(&me), &[], &o, &mut no).unwrap();
    assert!(r.text.contains("Please sign in") && !r.kept);
    drop(other);
    drop(s);
    let mut s = Session::start(&o).unwrap();
    let r = s.turn(Some(&me), &[], &o, &mut no).unwrap();
    assert!(r.text.contains("Hello Ada") && r.kept, "{}", r.text);
    let r = s.turn(None, &lines(&["fresh"]), &o, &mut no).unwrap();
    assert!(r.text.contains("Please sign in"), "{} {:?}", r.text, r.steps);
    drop(s);
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    #[cfg(unix)]
    assert_eq!(std::fs::metadata(dir.join("profile")).unwrap().permissions().mode() & 0o777, 0o700, "only the user reads it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_a_page_here_and_what_is_something_to_do() {
    for u in ["http://localhost:3000/x", "file:///a/b.html", "127.0.0.1:8080", "http://[::1]:80/", "http://app.localhost/"] {
        assert!(browser::local(u), "{u}");
    }
    for u in ["https://example.org/localhost", "http://localhost.evil.com", "https://user@evil.com/127.0.0.1"] {
        assert!(!browser::local(u), "{u}");
    }
    for l in ["click 3", "fill 2 hello", "back", "scroll bottom", "wait 200"] {
        assert!(browser::is_action(l), "{l}");
    }
    for l in ["index.html 800x600", "https://example.org", "click", "backlog.html"] {
        assert!(!browser::is_action(l), "{l}");
    }
}
