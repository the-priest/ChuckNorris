//! What real pages put in the way of whoever fills them in: tick boxes the
//! page draws itself, menus that open late or only under the mouse, a payment
//! form of another site in a frame, links to new tabs, a sign-in window that
//! closes itself, things to drag, a file button without a field, a form that
//! isn't sent and doesn't say why. Skipped without a Chromium-family browser.

use chuck_web::browser::{self, Options, Report, Session, Want};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

const CLUB: &str = r##"<!doctype html><title>Club</title>
<style>.hid { position: absolute; opacity: 0; width: 0; height: 0 } .fake { display: inline-block; width: 18px; height: 18px; border: 2px solid }
.menu ul { display: none } .menu:hover ul { display: block } .dd { width: 200px; border: 1px solid; cursor: pointer } #opts { display: none } #opts.open { display: block }
.box { display: inline-block; width: 120px; height: 50px; border: 2px dashed } .chip { display: inline-block; padding: 8px; background: #8cf }</style>
<span class=menu>More<ul><li><a href="/rules">House rules</a></ul></span> <a href="/help" target=_blank>Help in a new tab</a>
<button id=pop onclick="window.open('/signin', 'in', 'width=300,height=200')">Sign in with a friend</button>
<form id=f action="/sent"><table><tr><td>Full name<td><input name=who required></table>
<label><input type=checkbox class=hid name=news><span class=fake></span> Send me news</label>
<div class=dd id=dd><span id=ddv>Choose</span></div><div id=opts></div>
<textarea name=about aria-label="About you"></textarea> <input name=age aria-label=Age maxlength=3>
<button id=send>Send it</button></form><button id=later disabled>Later</button>
<details><summary>Details</summary>Inside</details>
<span class=chip id=blue draggable=true>Blue</span> <span class=box id=box>here</span>
<div id=track style="position:relative;width:300px;height:30px;background:#eee"><div id=knob class=chip style="position:absolute;left:0">knob</div></div>
<button id=pick>Choose a picture</button> <p id=twice>Twice</p><p id=ctx>Menu here</p>
<iframe src="http://OTHER/pay" width=420 height=110></iframe><iframe src="http://SAME/note" width=420 height=60></iframe>
<iframe src="http://ads.doubleclick.net.localhost:1/x" width=300 height=60></iframe>
<script>const $ = i => document.getElementById(i); window.log = [];
$('dd').onclick = () => setTimeout(() => { $('opts').innerHTML = ['Junior', 'Adult', 'Senior'].map(x => `<div>${x}</div>`).join(''); $('opts').classList.add('open') }, 400);
$('opts').addEventListener('mousedown', e => { $('ddv').textContent = e.target.textContent; $('opts').classList.remove('open') });
$('blue').ondragstart = e => e.dataTransfer.setData('text', 'blue'); $('box').ondragover = e => e.preventDefault();
$('box').ondrop = e => { e.preventDefault(); $('box').textContent = 'got ' + e.dataTransfer.getData('text') };
let held = null; $('knob').onpointerdown = e => { held = e.clientX }; onpointermove = e => { if (held !== null) $('knob').style.left = Math.max(0, e.clientX - held) + 'px' }; onpointerup = () => { held = null };
$('pick').onclick = () => { const i = document.createElement('input'); i.type = 'file'; i.multiple = true; i.onchange = () => { $('pick').textContent = [...i.files].map(f => f.name).join('+') }; i.click() };
$('twice').ondblclick = () => log.push('double'); $('ctx').oncontextmenu = e => { e.preventDefault(); log.push('right') };
document.forms[0].about.addEventListener('input', () => setTimeout(() => { $('later').disabled = false }, 900)); $('later').onclick = () => log.push('later');
document.addEventListener('keydown', e => { if (e.ctrlKey && e.key === 'k') log.push('ctrl-k') });
$('f').age.oninput = e => { e.target.value = e.target.value.replace(/\D/g, '') };</script>"##;

/// As sites are today: a question about cookies over everything, a game that takes its letters from the keyboard, buttons that
/// are drawn anew all the time, suggestions while you type, a window over the page, a button that does nothing.
const TODAY: &str = r##"<!doctype html><title>Today</title><style>#ck { position: fixed; inset: 0; background: #fffd; z-index: 9 } #m { position: fixed; inset: 20% 20%; background: #ddf; display: none }</style>
<div id=ck class=consent-banner><p>We and our 812 partners store cookies.</p><button onclick="ck.remove(); document.cookie='c=all'">Accept all</button><button onclick="ck.remove(); document.title='Refused'">Reject all</button></div>
<h1>Guess the word</h1><div id=board></div><div id=list></div><label>City <input id=city></label><ul id=sug></ul>
<button id=buy onclick="m.style.display='block'">Buy it</button><button>Broken</button>
<div id=m role=dialog aria-modal=true><h2>Are you sure?</h2><button onclick="m.style.display='none'; document.getElementById('board').textContent='bought'">Yes, buy</button></div>
<main><p>First part.</p><section id=long></section></main>
<script>const $ = i => document.getElementById(i); let w = '', n = 0;
addEventListener('keydown', e => { if (e.target.tagName === 'INPUT') return; if (/^[a-z]$/i.test(e.key) && w.length < 5) w += e.key.toLowerCase(); if (e.key === 'Backspace') w = w.slice(0, -1);
  if (e.key === 'Enter' && w.length === 5) { $('board').textContent = 'Row ' + ++n + ': ' + w.toUpperCase(); w = '' } });
const draw = () => { $('list').innerHTML = ['Tea', 'Coffee', 'Water'].map(x => `<button onclick="document.title='${x}'">${x}</button>`).join('') }; draw(); setInterval(draw, 120);
$('city').addEventListener('keyup', e => setTimeout(() => { $('sug').innerHTML = e.target.value.length > 2 ? '<li onclick="city.value=this.textContent">Zagreb, Croatia</li>' : '' }, 60));
$('long').innerHTML = Array.from({ length: 900 }, (_, i) => `<p>Line ${i} of a long page.</p>`).join('');</script>"##;

const PAY: &str = "<!doctype html><title>Pay</title><label>IBAN <input name=iban></label> <button onclick=\"document.body.innerHTML = '<b>Saved ' + document.querySelector('input').value + '</b>'\">Save IBAN</button>";

fn serve() -> u16 {
    let l = TcpListener::bind("0.0.0.0:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                if r.read_line(&mut line).is_err() {
                    return;
                }
                let mut same = String::new();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).is_err() || h.trim().is_empty() {
                        break;
                    }
                    if let Some(host) = h.strip_prefix("Host: ") {
                        same = host.trim().to_string();
                    }
                }
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                let body = match path.split('?').next().unwrap_or("") {
                    // (the same site at another name is a stranger to the page's scripts too)
                    "/" => CLUB.replace("OTHER", &format!("127.0.0.1:{port}")).replace("SAME", &same.replacen("club.", "notes.club.", 1)),
                    "/pay" => PAY.into(),
                    "/today" => TODAY.into(),
                    // its button is drawn anew a hundred times a second, and one that does its work at the press and is another one then
                    // a list that moves on by a line when it is told to, and beside it something that never stands still
                    "/moves" => "<title>-</title><style>body{margin:0}canvas{display:block}</style><canvas id=c width=800 height=300></canvas><script>const x = document.getElementById('c').getContext('2d'); let l = ['Marta Weiss: the photos', 'Ana Kos: about Friday', 'Otto: see you there', 'Bank: your statement'], t = 0; const draw = () => { x.fillStyle = '#fff'; x.fillRect(0, 0, 800, 300); x.fillStyle = '#111'; x.font = '18px sans-serif'; l.forEach((n, i) => x.fillText(n, 20, 41 + i * 40)); t++; for (let i = 0; i < 40; i++) x.fillRect(310 + (i * 37 + t * 23) % 190, 60 + (i * 11 + t * 7) % 30, 9, 9); requestAnimationFrame(draw); }; draw(); window.later = () => setTimeout(() => { l.unshift('Zora Lind: a new mail for you'); l = [l[1], l[0], ...l.slice(2)]; }, 400); document.getElementById('c').onclick = e => { document.title = 'got ' + (e.offsetX > 300 ? 'game' : l[Math.floor((e.offsetY - 15) / 40)].split(':')[0]); };</script>".into(),
                    "/anew" => "<title>0</title><div id=l></div><div id=o><button>Open</button></div><p id=s></p><script>let n = 0, m = 0; const draw = () => { document.getElementById('l').innerHTML = '<button onclick=\"document.title = ++n\">Count</button>'; }; draw(); setInterval(draw, 9); const o = document.getElementById('o'); o.onmousedown = () => { m++; o.innerHTML = '<button>Open</button>'; document.getElementById('s').textContent = 'opened ' + m; };</script>".into(),
                    // it grows between the press and the letting go (three times); one whose press does something, and moves it
                    "/slides" => "<title>0 0</title><div id=l></div><button id=a>Imprint</button><br><button id=b>Order</button><div style=\"position:relative;height:90px\"><button id=c style=\"position:absolute\">Catch me</button></div><div style=\"position:relative;height:90px\"><button id=e style=\"position:absolute\">Shy</button></div><script>let n = 0, m = 0, k = 0; const l = document.getElementById('l'), t = () => { document.title = n + ' ' + m }, grow = () => { l.append(Object.assign(document.createElement('p'), { textContent: 'More' })) }; \
                        a.addEventListener('mousedown', () => { if (k++ < 3) { setTimeout(grow); for (const t = performance.now(); performance.now() - t < 20;); } }); a.onclick = () => { n++; t() }; b.onmousedown = () => { m++; t(); grow() }; \
                        let x = 0, far = 0, q = 0; const run = () => { x = (x + 1) % 4; c.style.left = far + x + 'px'; requestAnimationFrame(run) }; run(); const wait = () => { for (const t = performance.now(); performance.now() - t < 20;); }; \
                        c.addEventListener('mousedown', () => { if (q++ < 3) { setTimeout(() => { far += 150; c.style.left = far + 'px' }); wait() } }); let shy = 0; e.addEventListener('mousemove', () => { if (shy++ < 3) e.style.left = shy * 150 + 'px' }); e.onclick = () => { document.title = 'met ' + (window.met = (window.met || 0) + 1) }; \
                        c.onclick = () => { document.title = 'caught ' + (window.got = (window.got || 0) + 1) };</script>".into(),
                    // a box for each digit: the cursor goes on only after a while; and one that is refused, and cleared
                    "/code" => "<title>-</title><div id=slow></div><div id=no></div><div id=own></div><script>let tries = 0; let sent = ''; for (const [at, late] of [['slow', 90], ['no', 0], ['own', +location.search.slice(1) || 1]]) { const all = [1, 2, 3, 4, 5, 6].map(n => { const i = document.createElement('input'); i.maxLength = 1; i.setAttribute('aria-label', at + ' ' + n); document.getElementById(at).append(i); return i }); \
                        all.forEach((i, n) => { i.oninput = () => { if (i.value && all[n + 1]) late ? setTimeout(() => all[n + 1].focus(), late) : all[n + 1].focus(); const c = all.map(x => x.value).join(''); if (at === 'own' && c.length === 6) document.title = sent += 'sent ' + c + ';'; if (at === 'no' && c.length === 6) { document.title = 'tries ' + ++tries; all.forEach(x => { x.value = '' }) } } }) }</script>".into(),
                    "/note" => "<title>Note</title><p>Open from nine to twelve.</p><button onclick=\"this.textContent = 'Noted'\">Note it</button>".into(),
                    "/rules" => "<title>Rules</title><p>Guests pay five.</p>".into(),
                    "/help" => "<title>Help</title><p>Call us.</p>".into(),
                    "/signin" => "<title>Sign in</title><button onclick=\"opener.document.title = 'Signed in'; window.close()\">Yes, it's me</button>".into(),
                    _ => format!("<title>Sent</title><p>Got: {path}</p>"),
                };
                let mut s = s;
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

fn open(dir: &Path) -> Option<(Session, Options, String)> {
    let exe = browser::find("auto").map_err(|e| eprintln!("skipped: {e}")).ok()?;
    let mut o = Options::new(browser::Engine::Chromium(exe));
    (o.elements, o.screenshot, o.base) = (60, false, Some(dir.to_path_buf()));
    Some((Session::start(&o).unwrap(), o, format!("http://club.localhost:{}/", serve())))
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-hands-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn go(s: &mut Session, o: &Options, url: Option<&str>, acts: &[&str]) -> (Report, String) {
    let base = o.base.clone().unwrap();
    let r = s.turn(url, &acts.iter().map(|a| a.to_string()).collect::<Vec<_>>(), o, &mut |w| Ok(match w {
        Want::Give(f, _) | Want::Write(f) => Some(base.join(f).display().to_string()),
        Want::Key("BANK_IBAN", at) => { assert!(at.starts_with("http://127.0.0.1:"), "the frame's address: {at}"); Some("DE00secret".into()) }
        Want::Key(..) => None,
    })).unwrap();
    let all = browser::report(&r, 3000);
    (r, all)
}

/// The page pushes a button away under the mouse: it is clicked all the same, once. What does its work at the press isn't
/// pressed twice for that.
#[test]
fn what_slides_away_under_the_mouse_is_clicked_once() {
    let d = folder("slides");
    let Some((mut s, o, url)) = open(&d) else { return };
    let (r, all) = go(&mut s, &o, Some(&format!("{url}slides")), &["click Imprint", "eval document.title", "click Order", "eval document.title", "click Catch me", "eval document.title", "click Shy", "eval document.title"]);
    assert!(r.steps[1].contains("1 0"), "{all}");
    assert!(r.steps[3].contains("1 1"), "{all}");
    // (one that never stands still: that it moves is no answer to the press)
    assert!(r.steps[5].contains("caught 1"), "{all}");
    // (and one that is gone when the mouse comes, so that the press goes to what it stands in)
    assert!(r.steps[7].contains("met 1"), "{all}");
    let _ = std::fs::remove_dir_all(&d);
}

/// A code with a box for each digit is in there whole, also when the cursor goes on slowly; one that was refused isn't tried again.
#[test]
fn a_code_is_in_its_boxes_whole_and_is_tried_once() {
    let d = folder("code");
    let Some((mut s, o, url)) = open(&d) else { return };
    let (r, all) = go(&mut s, &o, Some(&format!("{url}code")), &["fill slow 1 = 482913", "eval [...document.querySelectorAll('#slow input')].map(i => i.value).join('')", "fill no 1 = 482913", "eval document.title"]);
    assert!(r.steps[0].contains(": ok") && r.steps[1].contains("482913"), "{all}");
    assert!(r.steps[3].contains("tries 1"), "{all}");
    // however late the cursor goes on, and with a page that sends the code as soon as it is whole: it gets the right one, once
    for late in [5, 15, 40, 120, 300, 700] {
        let (r, all) = go(&mut s, &o, Some(&format!("{url}code?{late}")), &["fill own 1 = 482913", "eval document.title"]);
        assert!(r.steps[1].contains("sent 482913;\""), "{late} ms: {all}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// What each thing did is told, and what sites do today stands in nobody's way.
#[test]
fn a_page_of_today_is_worked_like_a_person_would() {
    let d = folder("today");
    let Some((mut s, o, url)) = open(&d) else { return };
    // (as a site out there, not one on this computer: those are left as they are)
    let (r, all) = go(&mut s, &o, Some(&format!("{url}today")), &["click Coffee", "eval document.title + document.cookie"]);
    assert!(r.steps[0].contains("\"Reject all\" to the question about cookies first"), "{all}");
    assert!(r.steps[1].contains("Coffee") && !r.steps[1].contains("c=all"), "{all}");
    // a game with no field: `type` and `press` reach it, and what came of it is said
    // (four letters where five belong: Enter does nothing there, and pressing it again won't either)
    let (r, all) = go(&mut s, &o, None, &["type cran", "press Enter", "press Backspace", "press Backspace", "press Backspace", "press Backspace"]);
    assert!(r.steps[1].contains("it wasn't taken") && r.steps[1].contains("letter by letter") && !r.steps[2].contains("letter by letter"), "{all}");
    let (r, all) = go(&mut s, &o, None, &["type crane", "press Enter", "press slate Enter", "click Broken", "click Buy it"]);
    assert!(r.steps[0].contains("pressed key by key") && r.steps[1].contains("now there: \"Row 1: CRANE\"") && r.steps[2].contains("Row 2: SLATE"), "{all}");
    assert!(r.steps[3].contains("NOTHING on the page changed") || r.steps[3].contains("no words on the page changed"), "{all}");
    assert!(r.steps[4].contains("opened a window: \"Are you sure?\""), "{all}");
    let (window, behind) = (all.find("A WINDOW OF THE PAGE IS OPEN: \"Are you sure?\"").unwrap(), all.find("behind it, out of reach until it is closed").unwrap());
    assert!(all[window..behind].contains("[1] button \"Yes, buy\""), "{all}");
    // a number still means the same button after the page has drawn it anew a dozen times
    let (_, all) = go(&mut s, &o, None, &["click 1"]);
    let tea = all.lines().find(|l| l.contains("\"Tea\"")).and_then(|l| l.split(['[', ']']).nth(1)).unwrap().to_string();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let (r, all) = go(&mut s, &o, None, &["wait 500", &format!("click {tea}"), "eval document.title", "fill City = Zag", "click Zagreb", "eval city.value", "click Coffee machine", "read #long"]);
    assert!(r.steps[1].contains(": ok") && r.steps[2].contains("Tea"), "{all}");
    assert!(r.steps[3].contains("now there: \"Zagreb, Croatia\"") && r.steps[5].contains("Zagreb, Croatia"), "{all}");
    assert!(r.steps[6].contains("nothing here matches") && r.steps[6].contains("there is \"Coffee\""), "{all}");
    assert!(r.steps[7].contains("Line 3 of") && r.steps[7].contains("more characters"), "{}", r.steps[7].len());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_page_full_of_its_own_ideas_is_filled_in() {
    let d = folder("fill");
    let Some((mut s, o, url)) = open(&d) else { return };
    let (_, all) = go(&mut s, &o, Some(&url), &[]);
    for t in [r#"field "Full name" (required)"#, r#"checkbox "Send me news""#, r#"clickable "Choose""#, "In menus that are closed now", r#""House rules" → /rules"#,
              "(in a frame of 127.0.0.1", r#"field "IBAN""#, "(in a frame of notes.club.localhost", r#"button "Note it""#, "Open from nine to twelve.", r#"button "Later" (disabled)"#] {
        assert!(all.contains(t), "{t}\n{all}");
    }
    assert!(!all.contains("doubleclick.net.localhost:1:)"), "{all}");
    // sent too early: it says what the page wants
    let (r, all) = go(&mut s, &o, None, &["click Send it", "click Later"]);
    assert!(r.steps[0].contains("FAILED") && r.steps[0].contains(r#"the form isn't sent, the page wants: "Full name": "#) && r.steps[1].contains("NOT DONE"), "{all}");
    let (r, all) = go(&mut s, &o, None, &["check Send me news", "check Send me news", "click #dd", "click Adult", "fill Age a12b", "fill About you = one\\ntwo",
        "click Later", "eval [f.news.checked, ddv.textContent, f.about.value, f.age.value, log.join(' ')].join('|')"]);
    assert!(r.steps[1].contains("it was on already") && r.steps[3].contains(": ok"), "{all}");
    assert!(r.steps[4].contains("the field made it \"12\""), "{all}");
    assert!(r.steps[7].contains(r"true|Adult|one\ntwo|12|later"), "{all}");
    let (r, all) = go(&mut s, &o, None, &["select #dd Senior", "eval ddv.textContent", "uncheck Send me news", "fill Send me news = yes", "eval f.news.checked", "click Details", "eval document.querySelector('details').open",
        "doubleclick Twice", "right-click Menu here", "press Ctrl+k", "eval log.join(' ')", "fill Full name = Ada", "press Ctrl+a Delete", "type Eva", "eval f.who.value"]);
    assert!(r.steps[1].contains("Senior") && r.steps[4].contains("true") && r.steps[6].contains("true") && r.steps[10].contains("later double right ctrl-k") && r.steps[14].contains("\"Eva\""), "{all}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn frames_of_other_sites_and_new_tabs_are_worked_in() {
    let d = folder("frames");
    let Some((mut s, o, url)) = open(&d) else { return };
    let (r, _) = go(&mut s, &o, Some(&url), &[]);
    let n = r.elements.iter().find(|l| l.contains("Save IBAN")).unwrap();
    let n = &n[1..n.find(']').unwrap()];
    let (r, all) = go(&mut s, &o, None, &["fill Full name = Ada", "fill IBAN = DE02 1203", &format!("click {n}"), "wait Saved DE02 1203", "click Note it", "wait Noted"]);
    assert!(r.steps.iter().all(|s| !s.contains("FAILED")), "{all}");
    assert!(all.contains("Saved DE02 1203") && all.contains("Noted"), "{all}");
    // a new tab is a new tab: what was filled in stays
    let (r, all) = go(&mut s, &o, None, &["click Help in a new tab"]);
    assert!(r.title == "Help" && r.steps[0].contains("opened tab 2") && r.tabs.len() == 2 && r.tabs[1].contains("you are here"), "{all}");
    let (r, all) = go(&mut s, &o, None, &["close", "eval f.who.value", "click Sign in with a friend", "click Yes, it's me", "eval document.title", "tab /nope", "tab 7", "click House rules"]);
    assert!(r.steps[1].contains("\"Ada\"") && r.steps[2].contains("opened tab 2") && r.steps[3].contains("that closed the tab: back on tab 1") && r.steps[4].contains("Signed in"), "{all}");
    assert!(r.steps[5].contains("no such file") && r.steps[6].contains("there is no tab 7: one is open"), "{all}");
    assert!(r.title == "Rules" && r.steps[7].contains("in a menu that is closed now"), "{all}");
    // a key goes to the frame that has the field, asked for by that frame's address
    let (r, all) = go(&mut s, &o, Some(&url), &["fill IBAN = $BANK_IBAN", "click Save IBAN", "wait Saved DE00secret"]);
    assert!(r.steps.iter().all(|s| !s.contains("FAILED")), "{all}");
    let (r, all) = go(&mut s, &o, None, &[&format!("tab {url}rules"), "tab 1", "wait gone Nothing like it"]);
    assert!(r.title == "Club" && r.tabs.len() == 2 && r.steps[2].ends_with("it's gone"), "{all}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn things_are_dragged_and_files_given() {
    let d = folder("drag");
    let Some((mut s, o, url)) = open(&d) else { return };
    for f in ["a.png", "b c.png"] {
        std::fs::write(d.join(f), "x").unwrap();
    }
    let (r, all) = go(&mut s, &o, Some(&url), &["drag Blue to #box", "eval box.textContent", "drag knob to #track", "eval parseInt(knob.style.left) > 60", "upload Choose a picture = a.png", "eval pick.textContent",
        "upload #pick b c.png", "eval pick.textContent", "upload #pick a.png, a.png", "eval pick.textContent", "upload #pick nope.png"]);
    assert!(r.steps[1].contains("got blue") && r.steps[3].contains("true"), "{all}");
    assert!(r.steps[5].contains("\"a.png\"") && r.steps[7].contains("\"b c.png\"") && r.steps[9].contains("\"a.png+a.png\"") && r.steps[10].contains("no such file"), "{all}");
    let (r, all) = go(&mut s, &o, None, &["drag 1"]);
    assert!(r.steps[0].contains("say what to drag and where"), "{all}");
    let _ = std::fs::remove_dir_all(&d);
}

/// Between the picture he saw and his click a list moved on by a line: the click doesn't go to another line. In a game, where all of
/// it moves all the time, it goes where he says.
#[test]
fn a_click_into_a_picture_goes_to_what_was_seen_there_or_nowhere() {
    let d = folder("moves");
    let Some((mut s, mut o, url)) = open(&d) else { return };
    o.screenshot = true;
    go(&mut s, &o, Some(&format!("{url}moves")), &["wait 50"]);
    let (_, all) = go(&mut s, &o, None, &["click 100,75", "eval document.title"]);
    assert!(all.contains("got Ana Kos"), "nothing has moved: {all}");
    go(&mut s, &o, None, &["eval later()", "look"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let (_, all) = go(&mut s, &o, None, &["click 100,75", "press Delete", "eval document.title"]);
    assert!(all.contains("something else has come to that place") && all.contains("press Delete: NOT DONE") && all.contains("got Ana Kos"), "{all}");
    let (_, all) = go(&mut s, &o, None, &["click 100,75", "eval document.title"]);
    assert!(all.contains("got Zora Lind"), "seen anew, it goes there: {all}");
    let (_, all) = go(&mut s, &o, None, &["click 400,75", "eval document.title"]);
    assert!(all.contains("got game"), "what is always in motion: {all}");
    let _ = std::fs::remove_dir_all(&d);
}

/// Who only wants to know the price gets it, and no button that may book is pressed: not by its name, its number or its place,
/// and not by a script.
#[test]
fn nothing_is_booked_where_they_said_so() {
    let d = folder("deal");
    let Some((mut s, mut o, _)) = open(&d) else { return };
    std::fs::write(d.join("fly.html"), "<!doctype html><title>Fly</title><p>From 61.00</p><label><input type=checkbox onchange=\"document.querySelector('b').textContent='89.30'\"> Suitcase</label> <b>64.50</b>\
        <button onclick=\"document.title='details'\">Show details</button><button style='position:absolute;left:40px;top:200px;width:120px;height:40px' onclick=\"document.title='booked'\">Continue</button>").unwrap();
    let page = format!("file://{}", d.join("fly.html").display());
    o.no_deal = Some("Don't book anything".into());
    let (_, all) = go(&mut s, &o, Some(&page), &["check Suitcase", "click Show details", "eval document.title + ' ' + document.querySelector('b').textContent"]);
    assert!(all.contains("details 89.30"), "looking is free: {all}");
    for c in ["click Continue", "click 100,220", "doubleclick Continue", "eval document.querySelectorAll('button')[1].click()"] {
        let (_, all) = go(&mut s, &o, None, &[c, "wait 50", "eval document.title"]);
        assert!(all.contains("Don't book anything") && !all.contains("booked"), "{c}: {all}");
    }
    o.no_deal = None;
    let (_, all) = go(&mut s, &o, None, &["click Continue", "wait 50", "eval document.title"]);
    assert!(all.contains("booked"), "{all}");
    let _ = std::fs::remove_dir_all(&d);
}

/// A button that is drawn anew between the press and the letting go gets no click from the browser. It is pressed again, and
/// counted once; and what did its work at the press isn't pressed twice.
#[test]
fn a_click_that_got_lost_is_made_up_for_and_none_is_made_twice() {
    let d = folder("anew");
    let Some((mut s, o, url)) = open(&d) else { return };
    go(&mut s, &o, Some(&format!("{url}anew")), &["wait 50"]);
    for i in 1..=5 {
        let (r, all) = go(&mut s, &o, None, &["click Count", "wait 40", "eval document.title"]);
        assert!(r.steps[2].contains(&format!("\"{i}\"")) || r.steps[2].ends_with(&format!("→ {i}")), "click {i}: {all}");
    }
    for i in 1..=4 {
        let (_, all) = go(&mut s, &o, None, &["click Open", "wait 40"]);
        assert!(all.contains(&format!("opened {i}")) && !all.contains(&format!("opened {}", i + 1)), "{all}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// The classic of games in the browser: a loop that waits for what only the next picture would bring. Seen as what it is, with
/// the line, in seconds; and the page can be opened again when it is put right.
#[test]
fn a_page_that_froze_is_told_as_that() {
    let dir = folder("froze");
    let game = |body: &str| {
        std::fs::write(dir.join("index.html"), "<!doctype html><title>Jumper</title><canvas id=c width=300 height=200></canvas><script src=game.js></script>").unwrap();
        std::fs::write(dir.join("game.js"), format!("let y = 0, n = 0;\nfunction fall() {{\n  {body}\n}}\nfunction step() {{\n  n++;\n  if (n > 20) fall();\n  requestAnimationFrame(step);\n}}\nstep();\n")).unwrap();
    };
    game("while (y >= 0) { y = 1; }");
    let Some((mut s, o, _)) = open(&dir) else { return };
    let url = format!("file://{}", dir.join("index.html").display());
    let t = std::time::Instant::now();
    let (r, all) = go(&mut s, &o, Some(&url), &["wait 800", "press Right"]);
    assert!(t.elapsed() < std::time::Duration::from_secs(40), "{:?}", t.elapsed());
    assert!(r.errors.iter().any(|e| e.contains("frozen") && e.contains("fall (game.js:3), called by step (game.js:7)")), "{all}");
    assert!(r.errors.len() == 1, "told once: {all}");
    // again and again: given up, and not waited for each time anew
    std::fs::write(dir.join("game.js"), "debugger;\nsetInterval(() => { for (;;) {} }, 200);\n").unwrap();
    let t = std::time::Instant::now();
    let (r, all) = go(&mut s, &o, Some(&url), &["wait 500", "press Right", "press Left", "look"]);
    assert!(r.errors.iter().any(|e| e.contains("still frozen") && e.contains("game.js:2")) && t.elapsed() < std::time::Duration::from_secs(60), "{:?} {all}", t.elapsed());
    // put right, it is opened like any other; and one that only takes a while isn't frozen
    game("y = 1; const t = performance.now(); if (n == 25) while (performance.now() - t < 3000);");
    let (r, all) = go(&mut s, &o, Some(&url), &["wait 700", "press Right"]);
    assert!(r.errors.is_empty() && r.title == "Jumper" && all.contains("press Right: ok"), "{all}");
}

/// Chuck's browser lets a file load files, and the user's doesn't: a game that is made of modules works here and is an empty
/// page after a double click. That is told; what works in both isn't.
#[test]
fn what_works_only_here_is_told() {
    let dir = folder("double");
    std::fs::write(dir.join("ball.js"), "export const x = 5;").unwrap();
    std::fs::write(dir.join("main.js"), "import { x } from './ball.js'; document.title = 'up ' + x;").unwrap();
    std::fs::write(dir.join("levels.json"), "[1, 2]").unwrap();
    std::fs::write(dir.join("game.html"), "<!doctype html><canvas></canvas><script type=module src=main.js></script>").unwrap();
    std::fs::write(dir.join("data.html"), "<!doctype html><script>fetch('levels.json').then(r => r.json()).then(l => { document.title = 'levels ' + l.length })</script>").unwrap();
    std::fs::write(dir.join("plain.html"), "<!doctype html><title>plain</title><script>let a = 1;</script><script type=module>document.title = 'inline';</script>").unwrap();
    let Some((mut s, o, _)) = open(&dir) else { return };
    for (page, title, says) in [("game.html", "up 5", "main.js"), ("data.html", "levels 2", "levels.json"), ("plain.html", "inline", "")] {
        let (r, all) = go(&mut s, &o, Some(&format!("file://{}", dir.join(page).display())), &["wait 300"]);
        assert_eq!(r.title, title, "{all}");
        assert!(r.errors.is_empty() && if says.is_empty() { r.warnings.is_empty() } else { all.contains("NOT when the user double-clicks") && r.warnings[0].contains(says) }, "{all}");
    }
}

/// A game that comes to five pictures a second looks well in each of them.
#[test]
fn a_game_that_stutters_is_told_as_that() {
    let dir = folder("stutters");
    let Some((mut s, o, _)) = open(&dir) else { return };
    for (works, says) in [(150, true), (1, false)] {
        std::fs::write(dir.join("g.html"), format!("<!doctype html><title>G</title><canvas id=c width=400 height=300></canvas><script>const x = c.getContext('2d'); let n = 0;
            function step() {{ const t = performance.now(); while (performance.now() - t < {works}); x.fillRect(n++ % 400, 9, 9, 9); requestAnimationFrame(step) }} step()</script>")).unwrap();
        let (r, all) = go(&mut s, &o, Some(&format!("file://{}", dir.join("g.html").display())), &["wait 300"]);
        assert!(r.errors.is_empty() && r.warnings.iter().any(|w| w.contains("IT STUTTERS")) == says, "{works}: {all}");
    }
}

/// What a development server says over the page (Vite's red box, in a part of its own) is read like an error.
#[test]
fn the_red_box_of_a_development_server_is_read() {
    let dir = folder("overlay");
    std::fs::write(dir.join("i.html"), "<!doctype html><title>V</title><p>0</p><script>customElements.define('vite-error-overlay', class extends HTMLElement { constructor() { super();
        this.attachShadow({ mode: 'open' }).innerHTML = '<div><pre class=message><span class=plugin>[plugin:vite:import-analysis] </span><span class=message-body>Failed to resolve import \"threee\" from \"src/main.js\".</span></pre><pre class=file>src/main.js:1:25</pre></div>' } });
        document.body.append(document.createElement('vite-error-overlay'))</script>").unwrap();
    let Some((mut s, o, _)) = open(&dir) else { return };
    let (r, all) = go(&mut s, &o, Some(&format!("file://{}", dir.join("i.html").display())), &[]);
    assert!(r.errors.len() == 1 && r.errors[0].contains("Failed to resolve import \"threee\" from \"src/main.js\"") && r.errors[0].contains("main.js:1:25"), "{all}");
}
