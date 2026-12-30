//! What can be done on a page: one line, one thing, done the way a hand
//! would (the mouse goes there, keys are pressed), and said back in a line.

use super::page::{Frame, Page, CLOSED};
use super::*;

/// Something named that isn't there yet may be on its way: a menu opening, a list loading.
const PATIENCE: Duration = Duration::from_millis(3500);

fn key_of(name: &str) -> Result<(String, String, u32), String> {
    let k = match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => ("Enter", "Enter", 13),
        "tab" => ("Tab", "Tab", 9),
        "escape" | "esc" => ("Escape", "Escape", 27),
        "space" => (" ", "Space", 32),
        "backspace" => ("Backspace", "Backspace", 8),
        "delete" | "del" => ("Delete", "Delete", 46),
        "insert" | "ins" => ("Insert", "Insert", 45),
        "arrowleft" | "left" => ("ArrowLeft", "ArrowLeft", 37),
        "arrowup" | "up" => ("ArrowUp", "ArrowUp", 38),
        "arrowright" | "right" => ("ArrowRight", "ArrowRight", 39),
        "arrowdown" | "down" => ("ArrowDown", "ArrowDown", 40),
        "home" => ("Home", "Home", 36),
        "end" => ("End", "End", 35),
        "pageup" => ("PageUp", "PageUp", 33),
        "pagedown" => ("PageDown", "PageDown", 34),
        f if f.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| (1..=12).contains(&n)) => {
            return Ok((f.to_uppercase(), f.to_uppercase(), 111 + f[1..].parse::<u32>().unwrap_or(1)));
        }
        _ => {
            let mut cs = name.chars();
            let (Some(ch), None) = (cs.next(), cs.next()) else {
                return Err(format!("unknown key `{name}` (Enter, Tab, Escape, Space, Backspace, Delete, arrows, \
                    Home, End, PageUp, PageDown, F1 to F12, or one character; with Ctrl+, Shift+ or Alt+ in front)"));
            };
            let code = if ch.is_ascii_alphabetic() { format!("Key{}", ch.to_ascii_uppercase()) } else if ch.is_ascii_digit() {
                format!("Digit{ch}") } else { String::new() };
            return Ok((ch.to_string(), code, ch.to_ascii_uppercase() as u32));
        }
    };
    Ok((k.0.to_string(), k.1.to_string(), k.2))
}

/// "Ctrl+Shift+k" -> (which are held, the key)
fn combination(name: &str) -> Result<(u32, &str), String> {
    let (mut held, mut rest) = (0, name);
    while let Some((m, k)) = rest.split_once('+').filter(|(m, k)| !m.is_empty() && !k.is_empty()) {
        held |= match m.to_ascii_lowercase().as_str() {
            "alt" | "option" => 1,
            "ctrl" | "control" | "strg" => 2,
            // (what a page made for a Mac calls Cmd is Ctrl here)
            "cmd" | "command" | "meta" | "super" => 2,
            "shift" => 8,
            _ => return Err(format!("unknown key `{m}` in `{name}`")),
        };
        rest = k;
    }
    Ok((held, rest))
}

/// Words for a page that takes them straight from the keyboard, with no field for them: one key after the other.
fn by_keys(page: &mut Page, f: Option<&Frame>, text: &str) -> Result<(), String> {
    for c in text.chars() {
        match c {
            '\n' => press(page, f, "Enter")?,
            ' ' => press(page, f, "Space")?,
            c => press(page, f, &c.to_string())?,
        }
        page.pump(Duration::from_millis(12))?;
    }
    Ok(())
}

/// A code, with a box for each letter. The page moves the cursor on by itself, some of them later than the next letter comes,
/// and then only the first is in: what isn't, is put in its own box. One that is all there or all gone (it was sent, or
/// refused) is left alone: a code is only to be tried once.
fn by_boxes(page: &mut Page, f: Option<&Frame>, text: &str) -> Result<(), String> {
    let code: Vec<char> = text.chars().filter(|c| c.is_alphanumeric()).collect();
    let n = code.len();
    let whole = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).eq(code.iter().flat_map(|c| c.to_lowercase()));
    by_keys(page, f, text)?;
    let mut has = String::new();
    for again in 0..3 {
        // (what is still on its way there is waited for)
        for _ in 0..4 {
            // (no such boxes, or gone with the page that had them)
            let Ok(Value::String(s)) = page.js(f, &format!("boxes({n})")) else { return Ok(()) };
            has = s;
            if has.is_empty() || whole(&has) { return Ok(()) }
            page.pump(Duration::from_millis(60))?;
        }
        if again == 2 { break }
        for (i, c) in code.iter().enumerate() {
            page.js(f, &format!("box({n}, {i})"))?;
            press(page, f, &c.to_string())?;
            page.pump(Duration::from_millis(12))?;
        }
    }
    Err(format!("only {} of the {n} letters are in its boxes, or not as they were given: fill them one by one", has.chars().count()))
}

/// `f`: the frame that has the cursor, where it is one of another site: it has a keyboard of its own.
pub(super) fn press(page: &mut Page, f: Option<&Frame>, name: &str) -> Result<(), String> {
    hold(page, f, name, Duration::ZERO)
}

/// A key that stays down for a while (what is steered moves for as long as one holds it). Not repeated meanwhile, as a page that
/// steers doesn't count that.
fn hold(page: &mut Page, f: Option<&Frame>, name: &str, long: Duration) -> Result<(), String> {
    let (held, one) = combination(name)?;
    let (mut key, code, vk) = key_of(one)?;
    if held & 8 != 0 && key.len() == 1 {
        key = key.to_uppercase();
    }
    let base = json!({"key": key, "code": code, "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk, "modifiers": held});
    let text = if held & 3 != 0 { String::new() } else if key.chars().count() == 1 { key.clone() } else if key == "Enter" { "\r".into() } else { String::new() };
    let mut down = base.clone();
    if text.is_empty() {
        down["type"] = json!("rawKeyDown");
    } else {
        down["type"] = json!("keyDown");
        down["text"] = json!(text);
    }
    // what a keyboard's owner takes for granted and the page itself doesn't do
    let does = match (held, one.to_ascii_lowercase().as_str()) {
        (2, "a") => "selectAll", (2, "c") => "copy", (2, "x") => "cut", (2, "v") => "paste", (2, "z") => "undo", (2, "b") => "toggleBold", (2, "i") => "toggleItalic", (2, "u") => "toggleUnderline", (10, "z") | (2, "y") => "redo", _ => "",
    };
    if !does.is_empty() {
        down["commands"] = json!([does]);
    }
    page.call_in(f, "Input.dispatchKeyEvent", down)?;
    // (let go again in any case, whatever becomes of the page meanwhile)
    let waited = if long.is_zero() { Ok(()) } else { page.pump(long) };
    let mut up = base;
    up["type"] = json!("keyUp");
    match page.call_in(f, "Input.dispatchKeyEvent", up) {
        // (Enter may have closed what it was pressed in)
        Err(e) if e == CLOSED => Ok(()),
        r => r.map(|_| ()),
    }.and(waited)
}

/// "900ms", "1.5s": for how long something is held.
fn how_long(t: &str) -> Option<Duration> {
    let (n, unit) = t.strip_suffix("ms").map(|n| (n, 0.001)).or_else(|| t.strip_suffix('s').map(|n| (n, 1.0)))?;
    n.parse::<f64>().ok().filter(|n| *n >= 0.0).map(|n| Duration::from_secs_f64((n * unit).min(20.0)))
}

/// "5 some text", "#id some text", "Email address = some text" -> (which, the text)
fn which(arg: &str) -> Result<(&str, &str), String> {
    arg.split_once(" = ").filter(|(w, _)| !w.starts_with(|c: char| c.is_ascii_digit()) || w.trim().parse::<u32>().is_ok())
        .or_else(|| arg.split_once(char::is_whitespace)).map(|(w, t)| (w.trim(), t.trim())).filter(|(w, _)| !w.is_empty())
        .ok_or_else(|| "say which field and what goes in it: `fill 5 some text`".to_string())
}

/// "Blue to the box", "3 -> 7" -> (what, where)
fn ends(arg: &str) -> Result<(&str, &str), String> {
    [" -> ", " → ", " => ", " onto ", " into ", " to "].iter().find_map(|s| arg.split_once(s)).map(|(a, b)| (a.trim(), b.trim()))
        .filter(|(a, b)| !a.is_empty() && !b.is_empty()).ok_or_else(|| "say what to drag and where: `drag 3 to 7`".to_string())
}

/// "120,45"
fn point(t: &str) -> Option<(f64, f64)> {
    static XY: OnceLock<regex::Regex> = OnceLock::new();
    let c = XY.get_or_init(|| regex::Regex::new(r"^\s*(\d+)\s*[, ]\s*(\d+)\s*$").unwrap()).captures(t)?;
    Some((c[1].parse().ok()?, c[2].parse().ok()?))
}

fn mouse(page: &mut Page, kind: &str, at: (f64, f64), button: &str, clicks: u32) -> Result<(), String> {
    let held = if kind == "mouseReleased" || button == "none" { 0 } else if button == "right" { 2 } else { 1 };
    page.call("Input.dispatchMouseEvent", json!({"type": kind, "x": at.0, "y": at.1, "button": button, "buttons": held, "clickCount": clicks, "modifiers": page.held}), SHORT).map(|_| ())
}

/// A click at a place and not on something with a name: where?
pub(super) fn into_the_picture(line: &str) -> Option<(f64, f64)> {
    let (verb, at) = line.trim().split_once(char::is_whitespace)?;
    ["click", "doubleclick", "double-click", "dblclick", "rightclick", "right-click"].iter().any(|v| verb.eq_ignore_ascii_case(v)).then(|| point(at)).flatten()
}

/// Is this what a page says on the button that buys, books or pays, or that leads there without saying so ("Continue")?
fn seals(label: &str) -> bool {
    use std::sync::LazyLock;
    static YES: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)^\W*(?:yes,?\s+|i\s+)?(?:continue|proceed|go\s+on|buy|pay|book|order|purchase|check\s*out|to\s+(?:the\s+)?(?:checkout|payment)|confirm|submit|reserve|place|complete|finish|finali[sz]e|subscribe|agree|sign\s*up|rent|hire|donate|bid|weiter|(?:jetzt\s+|kostenpflichtig\s+)?(?:buchen|bestellen|kaufen|bezahlen|zahlen|reservieren)|bestätigen|kupi|plati|naruči|rezerviraj|potvrdi|nastavi|comprar|pagar|reservar|confirmar|continuar|acheter|payer|réserver|commander|confirmer|continuer)\b").unwrap());
    static NO: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)cookie|reading|shopping|browsing|without|\border\s+(?:by|history|status|details)|\bplaces?\s+to|\bfinish(?:es)?\s*:").unwrap());
    label.chars().count() < 80 && YES.is_match(label) && !NO.is_match(label)
}

/// Where nothing is to be bought, the button that may do it isn't pressed: a page that books with "Continue" can't be asked first.
fn held_back(page: &mut Page, target: &str, o: &Options) -> Result<(), String> {
    let Some(words) = &o.no_deal else { return Ok(()) };
    let ask = match point(target) { Some((x, y)) => format!("called('', {x}, {y})"), None => format!("called({}, 0, 0)", lit(target)) };
    let label = page.js(None, &ask).ok().and_then(|v| v.as_str().map(String::from)).filter(|l| !l.is_empty()).unwrap_or_else(|| target.to_string());
    if !seals(&label) { return Ok(()) }
    Err(format!("not pressed: the user said \u{201c}{words}\u{201d}, and \"{label}\" may be what books, buys or pays, also when it doesn't say so. What they want to know is to be had without it: \
        read the page as it is. If it can't, tell them how far it goes, and leave that button to them"))
}

/// The mouse goes there and clicks. What there is to say about it comes back.
fn click(page: &mut Page, target: &str, button: &str, clicks: u32) -> Result<String, String> {
    if let Some(at) = point(target) {
        return clicks_at(page, at, button, clicks).map(|_| String::new());
    }
    let (at, f) = match page.on(target, &format!("place({}, true, true)", lit(target)), PATIENCE) {
        Err(e) if e.starts_with("nothing here") => {
            if let Ok(v) = page.js(None, &format!("link({})", lit(target))) {
                return Ok(format!("\"{}\", in a menu that is closed now", v.as_str().unwrap_or("")));
            }
            // (further down in a list that draws only what one looks at: `Archive in Zvonimir: The boiler`)
            let row = target.split_once(" in ").map_or(target, |x| x.1);
            if page.js(None, "endless()") != Ok(json!(true)) || hunt(page, row).is_err() { return Err(e) }
            page.on(target, &format!("place({}, true, true)", lit(target)), PATIENCE)?
        }
        r => r?,
    };
    // something lies over it: the question about cookies is turned down, and then the way is free. Else it is pressed all the same
    let (mut at, mut asked) = (at, None);
    if at[2] == json!(false) {
        asked = cookies(page)?;
        if asked.is_some() {
            page.pump(Duration::from_millis(500))?;
            if let Ok(v) = page.js(f.as_ref(), &format!("place({}, true, true)", lit(target))) { at = v }
        }
    }
    let first = asked.map(|a| format!("\"{a}\" to the question about cookies first")).unwrap_or_default();
    let mut tries = 0;
    loop {
        if at[2] == json!(false) && button == "left" {
            page.js(f.as_ref(), &format!("press({})", lit(target)))?;
            let said = unsent(page, f.as_ref(), target);
            return Ok(if said.is_empty() { format!("pressed, though {}", at[3].as_str().filter(|s| !s.is_empty()).unwrap_or("something lies over it")) } else { said });
        }
        let p = page.point(f.as_ref(), &at)?;
        clicks_at(page, p, button, clicks)?;
        // (it was another row's button by the time the mouse came, or had run away: the page got nothing of that click)
        if page.js(f.as_ref(), &format!("hit({})", button == "left")) != Ok(json!("again")) { break }
        tries += 1;
        if tries > 4 {
            // it never stands still: pressed itself, if it is still the one
            page.js(f.as_ref(), &format!("press({})", lit(target)))?;
            break;
        }
        at = page.on(target, &format!("place({}, true, true)", lit(target)), PATIENCE)?.0;
    }
    let said = if button == "left" { unsent(page, f.as_ref(), target) } else { String::new() };
    Ok(if said.is_empty() { first } else { said })
}

/// Where the cursor is: the frame of another site it is in, and what of: 0 nothing that takes text, 1 a field, 2 a box for a letter.
pub(super) fn cursor(page: &mut Page) -> (Option<Frame>, i64) {
    let main = page.js(None, "cursor()").ok().and_then(|v| v.as_i64()).unwrap_or(0);
    if main == 3 {
        for f in page.frames() {
            match page.js(Some(&f), "cursor()").ok().and_then(|v| v.as_i64()) {
                Some(n) if n > 0 && page.js(Some(&f), "focused()") == Ok(json!(true)) => return (Some(f), if n == 3 { 1 } else { n }),
                _ => {}
            }
        }
        return (None, 1);
    }
    (None, main)
}

/// A list that draws only what is looked at: down through it until these words are there.
fn hunt(page: &mut Page, words: &str) -> Result<(), String> {
    match page.js_within(None, &format!("hunt({}, 45000)", lit(words)), Duration::from_secs(50))? {
        Value::Bool(true) => Ok(()),
        _ => Err(format!("nothing here shows `{}`, all the way to the end. Is there a search field, or a next page?", words.trim_start_matches("text="))),
    }
}

/// The question about cookies, answered with what turns down all that can be turned down. -> the button
pub(super) fn cookies(page: &mut Page) -> Result<Option<String>, String> {
    let mut all = vec![None];
    all.extend(page.frames().into_iter().map(Some));
    for f in all {
        match page.js(f.as_ref(), "consent()") {
            Ok(Value::String(s)) if !s.is_empty() => return Ok(Some(s)),
            Err(e) if e == "stopped" => return Err(e),
            _ => {}
        }
    }
    Ok(None)
}

/// (a page that has gone somewhere since got the click)
fn unsent(page: &mut Page, f: Option<&Frame>, target: &str) -> String {
    match page.js(f, &format!("missed({})", lit(target))) {
        Ok(Value::String(s)) if !s.is_empty() => format!("but the form isn't sent, the page wants: {s}"),
        _ => String::new(),
    }
}

fn clicks_at(page: &mut Page, at: (f64, f64), button: &str, clicks: u32) -> Result<(), String> {
    mouse(page, "mouseMoved", at, "none", 0)?;
    for n in 1..=clicks {
        mouse(page, "mousePressed", at, button, n)?;
        match mouse(page, "mouseReleased", at, button, n) {
            Err(e) if e == CLOSED => return Ok(()), // (the click closed the tab)
            r => r?,
        }
    }
    Ok(())
}

/// Picked up, carried in steps and put down, as a page sees it done by hand:
/// both by those that follow the mouse and by those that use the browser's own dragging.
fn drag(page: &mut Page, what: &str, to: &str) -> Result<(), String> {
    let (from, dest, late) = if let (Some(a), Some(b)) = (point(what), point(to)) { (a, b, None) } else {
        let (v, f) = match (point(what), point(to)) {
            (None, None) => page.on(what, &format!("both({}, {})", lit(what), lit(to)), PATIENCE)?,
            (None, Some(b)) => { let (v, f) = page.on(what, &format!("place({}, true)", lit(what)), PATIENCE)?; (json!([v, [b.0, b.1], 1e9, 1e9]), f) }
            (Some(a), _) => { let (v, f) = page.on(to, &format!("place({})", lit(to)), PATIENCE)?; (json!([[a.0, a.1], v, 1e9, 1e9]), f) }
        };
        let (a, b) = (page.point(f.as_ref(), &v[0])?, page.point(f.as_ref(), &v[1])?);
        // too far apart to be seen at once: where it goes is scrolled to on the way
        let far = v[1][1].as_f64().is_some_and(|y| y < 0.0 || y > v[3].as_f64().unwrap_or(1e9)) || v[0][1].as_f64().is_some_and(|y| y < 0.0 || y > v[3].as_f64().unwrap_or(1e9));
        if far {
            let at = page.js(f.as_ref(), &format!("place({})", lit(what)))?;
            (page.point(f.as_ref(), &at)?, b, Some(f))
        } else { (a, b, None) }
    };
    page.call("Input.setInterceptDrags", json!({"enabled": true}), SHORT)?;
    let since = page.events.len();
    let done = carry(page, from, dest, late, to, since);
    let _ = page.call("Input.setInterceptDrags", json!({"enabled": false}), SHORT);
    done
}

fn carry(page: &mut Page, from: (f64, f64), mut dest: (f64, f64), late: Option<Option<Frame>>, to: &str, since: usize) -> Result<(), String> {
    mouse(page, "mouseMoved", from, "none", 0)?;
    mouse(page, "mousePressed", from, "left", 1)?;
    page.pump(Duration::from_millis(60))?;
    // (a few pixels first: that's when it counts as carried)
    for d in [4.0, 9.0] {
        mouse(page, "mouseMoved", (from.0 + d, from.1 + d / 2.0), "left", 1)?;
    }
    page.pump(Duration::from_millis(120))?;
    if let Some(f) = late {
        let v = page.js(f.as_ref(), &format!("place({})", lit(to)))?;
        dest = page.point(f.as_ref(), &v)?;
    }
    let native = |p: &Page| p.events[since.min(p.events.len())..].iter().find(|e| p.is(e, "Input.dragIntercepted")).map(|e| e["params"]["data"].clone());
    let mut held = native(page);
    for i in 1..=12 {
        let at = (from.0 + (dest.0 - from.0) * i as f64 / 12.0, from.1 + (dest.1 - from.1) * i as f64 / 12.0);
        match &held {
            None => {
                mouse(page, "mouseMoved", at, "left", 1)?;
                page.pump(Duration::from_millis(15))?;
                held = native(page);
            }
            Some(d) => { page.call("Input.dispatchDragEvent", json!({"type": if i == 1 { "dragEnter" } else { "dragOver" }, "x": at.0, "y": at.1, "data": d}), SHORT)?; }
        }
    }
    page.pump(Duration::from_millis(60))?;
    if let Some(d) = &held {
        for t in ["dragOver", "drop"] {
            page.call("Input.dispatchDragEvent", json!({"type": t, "x": dest.0, "y": dest.1, "data": d}), SHORT)?;
            page.pump(Duration::from_millis(60))?;
        }
    }
    mouse(page, "mouseReleased", dest, "left", 1)
}

/// The handle of a slider taken to a value, and nudged until it is just there.
fn slide(page: &mut Page, f: Option<&Frame>, how: &Value, to: f64) -> Result<(), String> {
    let from = page.point(f, &how["slide"][0])?;
    let mut at = page.point(f, &how["slide"][1])?;
    let (each, upright) = (how["each"].as_f64().unwrap_or(1.0), how["upright"] == json!(true));
    mouse(page, "mouseMoved", from, "none", 0)?;
    mouse(page, "mousePressed", from, "left", 1)?;
    for i in 1..=6 {
        mouse(page, "mouseMoved", (from.0 + (at.0 - from.0) * f64::from(i) / 6.0, from.1 + (at.1 - from.1) * f64::from(i) / 6.0), "left", 1)?;
        page.pump(Duration::from_millis(15))?;
    }
    let mut now = f64::NAN;
    for _ in 0..12 {
        page.pump(Duration::from_millis(40))?;
        now = page.js(f, "slid()")?.as_f64().unwrap_or(f64::NAN);
        if (now - to).abs() < 1e-6 || now.is_nan() { break }
        let by = (to - now) * each;
        // (less than a point is still a step)
        let by = if by.abs() < 1.0 { by.signum() } else { by };
        if upright { at.1 += by } else { at.0 += by }
        mouse(page, "mouseMoved", at, "left", 1)?;
    }
    mouse(page, "mouseReleased", at, "left", 1)?;
    page.pump(Duration::from_millis(60))?;
    let end = page.js(f, "slid()")?.as_f64().unwrap_or(now);
    if (end - to).abs() < 1e-6 { Ok(()) } else { Err(format!("it goes to {end}, not to {to}")) }
}

/// yes/no, as a person writes it for a tick box
fn yes(t: &str) -> Option<bool> {
    match t.trim().to_lowercase().as_str() {
        "yes" | "on" | "true" | "1" | "x" | "checked" | "tick" | "ja" | "da" | "oui" | "sí" | "si" => Some(true),
        "no" | "off" | "false" | "0" | "" | "unchecked" | "nein" | "ne" | "non" => Some(false),
        _ => None,
    }
}

fn tick(page: &mut Page, target: &str, want: bool) -> Result<String, String> {
    let (v, f) = page.on(target, &format!("tick({}, {want})", lit(target)), PATIENCE)?;
    if v.is_null() {
        return Ok(format!("it was {} already", if want { "on" } else { "off" }));
    }
    if v[2] == json!(false) {
        page.js(f.as_ref(), &format!("press({})", lit(target)))?;
    } else {
        let p = page.point(f.as_ref(), &v)?;
        clicks_at(page, p, "left", 1)?;
        if page.js(f.as_ref(), "hit()") == Ok(json!("again")) { page.js(f.as_ref(), &format!("press({})", lit(target)))?; }
        let _ = page.js(f.as_ref(), &format!("missed({})", lit(target)));
    }
    page.pump(Duration::from_millis(60))?;
    match page.js(f.as_ref(), &format!("tick({}, {want})", lit(target))) {
        Ok(Value::Null) | Err(_) => Ok(String::new()),
        Ok(_) => Err(format!("it was clicked, and it is still {}", if want { "off" } else { "on" })),
    }
}

fn note(s: String) -> String {
    if s.is_empty() { "ok".into() } else if s.starts_with("but ") { format!("FAILED: clicked, {s}") } else { format!("ok ({s})") }
}

impl Session {
    /// One action line.
    pub(super) fn act(&mut self, raw: &str, o: &Options, wrote: &mut Vec<PathBuf>, asked: Asked) -> Result<String, String> {
        // "ctrl+click Ema": several of a list, or a link into another tab
        if let (Some((held, one)), true) = (raw.split_once(char::is_whitespace).unwrap_or((raw, "")).0.rsplit_once('+'), super::unheld(raw) != raw) {
            let (keys, _) = combination(&format!("{held}+{one}"))?;
            self.page.held = keys;
            let r = self.act(super::unheld(raw), o, wrote, asked);
            self.page.held = 0;
            return r;
        }
        let page = &mut self.page;
        let (verb, arg) = raw.split_once(char::is_whitespace).map(|(v, a)| (v, a.trim())).unwrap_or((raw, ""));
        let num = |d: f64| -> Result<f64, String> {
            if arg.is_empty() { Ok(d) } else { arg.parse::<f64>().map_err(|_| format!("`{arg}` isn't a number")) }
        };
        match verb.to_ascii_lowercase().as_str() {
            "look" => Ok("ok".into()),
            "click" => held_back(page, arg, o).and_then(|()| click(page, arg, "left", 1)).map(note),
            "doubleclick" | "double-click" | "dblclick" => held_back(page, arg, o).and_then(|()| click(page, arg, "left", 2)).map(note),
            "rightclick" | "right-click" => click(page, arg, "right", 1).map(note),
            "check" | "tick" => tick(page, arg, true).map(note),
            "uncheck" | "untick" => tick(page, arg, false).map(note),
            "drag" => ends(arg).and_then(|(a, b)| drag(page, a, b)).map(ok),
            "fill" => {
                let (w, text) = which(arg)?;
                let mut text = text.to_string();
                let mut key = false;
                if let Some(name) = text.strip_prefix('$').filter(|n| is_name(n)) {
                    // (a key goes to the page that has the field, which may be a frame of another site)
                    let (_, f) = page.on(w, &format!("spot({})", lit(w)), PATIENCE)?;
                    let at = match &f { Some(f) => f.url.clone(), None => page.evaluate("location.href")?.as_str().unwrap_or("").to_string() };
                    if let Some(k) = asked(Want::Key(name, &at))? {
                        (text, key) = (k, true);
                    }
                }
                let (how, f) = page.on(w, &format!("ready({}, {}, {key})", lit(w), lit(&text)), PATIENCE)?;
                if how == json!("tick") {
                    return match yes(&text) {
                        Some(on) => tick(page, w, on).map(note),
                        None => Err(format!("`{w}` is a tick box: `check {w}` or `uncheck {w}`")),
                    };
                }
                if how == json!(0) {
                    return Ok("ok".into());
                }
                if let Some(to) = how["to"].as_f64() {
                    return slide(page, f.as_ref(), &how, to).map(|()| format!("ok, it is at {to}"));
                }
                if let Some(keys) = how["keys"].as_str() {
                    by_keys(page, f.as_ref(), keys)?;
                    let now = page.js(f.as_ref(), "parts()").ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                    let digits = |t: &str| t.chars().filter(char::is_ascii_digit).collect::<Vec<_>>();
                    let (mut a, mut b) = (digits(&now), digits(keys));
                    a.sort_unstable();
                    b.sort_unstable();
                    return if a == b { Ok(format!("ok, it is {now}")) } else { Err(format!("it takes its parts one by one and has now \"{now}\": give a date as 2026-12-31")) };
                }
                if how == json!(3) {
                    // (a box for each letter: it goes on to the next by itself)
                    return by_boxes(page, f.as_ref(), &text).map(ok);
                }
                if how == json!(2) && !key {
                    text = text.replace("\\n", "\n");
                }
                if text.is_empty() {
                    press(page, f.as_ref(), "Backspace")?;
                } else {
                    // (the last letter as a key: what suggests while you type waits for one)
                    let last = text.chars().last().filter(|c| c.is_ascii_alphanumeric() && !key && f.is_none());
                    match last {
                        Some(c) => {
                            if text.len() > 1 { page.insert(None, &text[..text.len() - 1])?; }
                            press(page, None, &c.to_string())?;
                        }
                        None => page.insert(f.as_ref(), &text)?,
                    }
                }
                if key {
                    return Ok("ok".into());
                }
                let bare = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
                let held = |page: &mut Page| page.js(f.as_ref(), &format!("holds({})", lit(&text)));
                let mut now = held(page);
                // (one that forbids pasting takes nothing that comes in at once: then it is typed, as a person would)
                if matches!(&now, Ok(Value::String(s)) if !s.is_empty() && bare(s) != bare(&text)) && text.len() < 200 && !text.contains('\n')
                    || matches!(&now, Ok(Value::String(s)) if s.is_empty()) && page.js(f.as_ref(), "empty()").is_ok_and(|v| v == json!(true)) {
                    page.on(w, &format!("ready({}, {}, false)", lit(w), lit(&text)), PATIENCE)?;
                    press(page, f.as_ref(), "Backspace")?;
                    by_keys(page, f.as_ref(), &text)?;
                    now = held(page);
                }
                // (one that takes digits only, or so many letters, may have kept something else)
                Ok(match now {
                    Ok(Value::String(s)) if !s.is_empty() => format!("ok, and the field made it \"{}\"", html::cut(&s, 100)),
                    _ => "ok".into(),
                })
            }
            "select" | "choose" => {
                let (w, option) = which(arg)?;
                match page.on(w, &format!("select({}, {})", lit(w), lit(option)), PATIENCE) {
                    // one the page made itself: opened, and the words in it clicked
                    Err(e) if e.contains("isn't a drop-down list") => {
                        click(page, w, "left", 1)?;
                        page.pump(Duration::from_millis(250))?;
                        // (a long one shows what was typed so far: asked for by its words)
                        let words = format!("text={option}");
                        if page.js(None, &format!("there({})", lit(&words))) != Ok(json!(true)) && page.js(None, "cursor()") != Ok(json!(0)) {
                            page.insert(None, option)?;
                            page.pump(Duration::from_millis(400))?;
                        }
                        if page.js(None, &format!("there({})", lit(&words))) != Ok(json!(true)) { hunt(page, &words)?; }
                        click(page, &words, "left", 1).map(|_| format!("opened it and clicked \"{option}\""))
                    }
                    r => r.map(|(v, _)| format!("chose \"{}\"", v.as_str().unwrap_or(""))),
                }
            }
            "hover" => {
                let at = match point(arg) {
                    Some(p) => p,
                    None => { let (v, f) = page.on(arg, &format!("place({})", lit(arg)), PATIENCE)?; page.point(f.as_ref(), &v)? }
                };
                mouse(page, "mouseMoved", at, "none", 0)?;
                page.pump(Duration::from_millis(150)).map(ok)
            }
            "upload" => {
                let (mut w, given) = which(arg)?;
                let at = page.evaluate("location.href")?;
                let at = at.as_str().unwrap_or("");
                let files = match given_files(given, at, asked) {
                    // (what takes it may have several words: "upload Drop it here report.txt")
                    Err(e) if !arg.contains(" = ") => {
                        let (long, last) = arg.rsplit_once(char::is_whitespace).filter(|(l, _)| l.trim() != w).ok_or(e.clone())?;
                        w = long.trim();
                        given_files(last, at, asked).map_err(|_| e)?
                    }
                    r => r?,
                };
                let names: Vec<String> = files.iter().map(|p| p.display().to_string()).collect();
                upload(page, w, &names)
            }
            "pdf" => {
                let p = PathBuf::from(asked(Want::Write(if arg.is_empty() { "page.pdf" } else { arg }))?.ok_or("nowhere to write it")?);
                let r = page.call("Page.printToPDF", json!({"printBackground": true, "preferCSSPageSize": true}), Duration::from_secs(60))?;
                let b = base64::engine::general_purpose::STANDARD.decode(r.get("data").and_then(Value::as_str).unwrap_or("")).map_err(|e| e.to_string())?;
                std::fs::write(&p, &b).map_err(|e| format!("{}: {e}", p.display()))?;
                wrote.push(p.clone());
                Ok(format!("wrote {} ({} KB)", p.display(), b.len().div_ceil(1024)))
            }
            "dialog" => {
                page.answer = match arg.split_whitespace().next().unwrap_or("ok").to_ascii_lowercase().as_str() {
                    "cancel" | "no" | "dismiss" => (false, String::new()),
                    "ok" | "yes" | "accept" => (true, String::new()),
                    _ => (true, arg.to_string()),
                };
                Ok("the next question of the page is answered so".into())
            }
            // this site as if never visited: its cookies and what it stored, gone
            "fresh" => {
                let origin = page.evaluate("location.origin")?;
                page.evaluate("try { sessionStorage.clear(); localStorage.clear() } catch (_) {}")?;
                page.call("Storage.clearDataForOrigin", json!({"origin": origin, "storageTypes": "all"}), SHORT)?;
                page.call("Page.reload", json!({}), SHORT).map(ok)
            }
            "back" => {
                if page.evaluate("history.length")?.as_u64() == Some(1) && page.came_from_a_tab() {
                    page.close_tab()?;
                    return Ok("ok (this tab is closed: back on the one it was opened from)".into());
                }
                page.evaluate("history.back()").map(ok)
            }
            "forward" => page.evaluate("history.forward()").map(ok),
            "reload" => page.call("Page.reload", json!({}), SHORT).map(ok),
            "tab" => match arg.parse::<usize>() {
                Ok(n) => page.go_to_tab(n).map(ok),
                Err(_) => page.new_tab(&to_url(arg, o.base.as_deref(), &o.files)?).map(ok),
            },
            "close" => page.close_tab().map(ok),
            "type" => {
                // (a game or a drawing takes its letters straight from the keyboard)
                let (f, how) = cursor(page);
                match how {
                    0 => by_keys(page, None, arg).map(|()| "ok (no field has the cursor: pressed key by key)".into()),
                    2 => by_keys(page, f.as_ref(), arg).map(ok),
                    _ => page.insert(f.as_ref(), arg).map(ok),
                }
            }
            "press" | "key" => {
                let (f, _) = cursor(page);
                let (f, mut last) = (f.as_ref(), "");
                let mut keys = arg.split_whitespace().peekable();
                while let Some(k) = keys.next() {
                    // `Right 900ms`: held down for so long
                    if let Some(long) = keys.peek().and_then(|t| how_long(t)) {
                        keys.next();
                        hold(page, f, k, long)?;
                        continue;
                    }
                    // `Down x3`; `press crane`: those keys
                    if let Some(n) = k.strip_prefix(['x', '×']).and_then(|n| n.parse::<u32>().ok()).filter(|_| !last.is_empty()) {
                        for _ in 1..n.min(100) { press(page, f, last)?; }
                        continue;
                    }
                    last = k;
                    match press(page, f, k) {
                        Err(e) if e.starts_with("unknown key") && k.chars().count() > 1 && k.chars().all(char::is_alphanumeric) => by_keys(page, f, k)?,
                        r => r?,
                    }
                }
                Ok("ok".into())
            }
            // these words and no others, for a key or a button that works on what is marked
            "mark" | "highlight" => {
                let (v, _) = page.on(arg, &format!("mark_words({})", lit(arg)), PATIENCE)?;
                Ok(format!("marked: \"{}\"", html::cut(v.as_str().unwrap_or(""), 300)))
            }
            "read" => {
                let call = format!("read({})", if arg.is_empty() { "null".into() } else { lit(arg) });
                let (v, _) = page.on(arg, &call, PATIENCE)?;
                let t = v.as_str().unwrap_or("").to_string();
                let c = html::cut(&t, if o.elements > 0 { 20_000 } else { 2000 });
                Ok(format!("{c}{}", if c.len() < t.len() { format!("\n… {} more characters: name a smaller part, or take what you need with `eval`", t.len() - c.len()) } else { String::new() }))
            }
            "wait" => match arg.parse::<f64>() {
                Err(_) if !arg.is_empty() => {
                    // for something to be there, or (`wait gone Loading`) not any more
                    let (gone, t) = arg.strip_prefix("gone ").map_or((false, arg), |t| (true, t.trim()));
                    let end = Instant::now() + Duration::from_secs(20);
                    loop {
                        // (a page on its way to the next one can't answer: asked again)
                        let call = format!("there({})", lit(t));
                        let mut is = page.js(None, &call);
                        if is == Ok(Value::Bool(false)) {
                            for f in page.frames() {
                                if page.js(Some(&f), &call) == Ok(Value::Bool(true)) {
                                    is = Ok(Value::Bool(true));
                                    break;
                                }
                            }
                        }
                        match is {
                            Ok(Value::Bool(there)) if there != gone => return Ok(if gone { "it's gone" } else { "it's there" }.into()),
                            Err(e) if e == "stopped" => return Err(e),
                            _ if Instant::now() >= end => return Err(format!("`{t}` {} after 20 s", if gone { "is still on the page" } else { "isn't on the page" })),
                            _ => page.pump(Duration::from_millis(250))?,
                        }
                    }
                }
                n => page.pump(Duration::from_secs_f64((n.unwrap_or(500.0) / 1000.0).clamp(0.0, 30.0))).map(ok),
            },
            "unblock" => {
                let end = Instant::now() + Duration::from_secs_f64((num(10000.0)? / 1000.0).clamp(0.0, 20.0));
                while Instant::now() < end && challenged(page.evaluate(CHALLENGE_PROBE)?.as_str().unwrap_or("")) {
                    page.pump(Duration::from_millis(500))?;
                }
                Ok("ok".into())
            }
            // the wheel over one place: a map, a list or a picture that takes it for itself
            "scroll" if arg.split_once(" at ").is_some_and(|(n, _)| n.trim().parse::<f64>().is_ok()) => {
                let (n, w) = arg.split_once(" at ").unwrap_or_default();
                let at = match point(w) {
                    Some(p) => p,
                    None => { let (v, f) = page.on(w.trim(), &format!("place({})", lit(w.trim())), PATIENCE)?; page.point(f.as_ref(), &v)? }
                };
                page.call("Input.dispatchMouseEvent", json!({"type": "mouseWheel", "x": at.0, "y": at.1, "deltaX": 0, "deltaY": n.trim().parse::<f64>().unwrap_or(0.0), "modifiers": page.held}), SHORT)?;
                page.pump(Duration::from_millis(150)).map(ok)
            }
            "scroll" => match arg.to_ascii_lowercase().as_str() {
                "bottom" | "end" => page.evaluate("window.scrollTo(0, document.documentElement.scrollHeight)").map(ok),
                "top" => page.evaluate("window.scrollTo(0, 0)").map(ok),
                _ if !arg.is_empty() && num(0.0).is_err() => match page.on(arg, &format!("show({})", lit(arg)), Duration::from_millis(400)) {
                    // (a list that is only drawn as far as one looks: gone through until it is there)
                    Err(e) if e.starts_with("nothing here") => { hunt(page, arg)?; page.on(arg, &format!("show({})", lit(arg)), PATIENCE).map(ok) }
                    r => r.map(ok),
                },
                _ => page.evaluate(&format!("window.scrollBy(0, {})", num(600.0)? as i64)).map(ok),
            },
            "eval" | "js" if o.no_deal.is_some() && (arg.contains(".click(") || arg.contains(".submit(") || arg.contains("dispatchEvent")) =>
                Err(format!("not run: the user said \u{201c}{}\u{201d}, and a script that presses something can't be told from one that buys. Use `click`", o.no_deal.as_deref().unwrap_or(""))),
            "eval" | "js" => page.evaluate(arg).map(|v| match v {
                Value::Null => "→ undefined".into(),
                v => format!("→ {}", html::cut(&v.to_string(), if o.elements > 0 { 12_000 } else { 1500 })),
            }),
            "goto" | "open" => {
                let u = to_url(arg, o.base.as_deref(), &o.files)?;
                page.navigate(&u).map(ok)
            }
            "size" => {
                let size = window_size(arg).ok_or("size wants WIDTHxHEIGHT")?;
                page.size = size;
                page.call("Emulation.setDeviceMetricsOverride", metrics(size.0, size.1, 1.0), SHORT).map(ok)
            }
            other => Err(format!("unknown action `{other}` (click, fill, check, uncheck, select, type, press, drag, hover, wait, scroll, back, reload, tab, close, fresh, read, \
                upload, pdf, dialog, eval, goto, size, look)")),
        }
    }
}

/// One file, or several with spaces or commas between them.
fn given_files(given: &str, at: &str, asked: Asked) -> Result<Vec<PathBuf>, String> {
    let mut one = |f: &str| -> Result<PathBuf, String> {
        let p = PathBuf::from(asked(Want::Give(f.trim_matches(['"', '\'']), at))?.ok_or("no such file")?);
        if p.is_file() { Ok(p) } else { Err(format!("no such file: {}", p.display())) }
    };
    match one(given) {
        Err(e) if given.contains([' ', ',']) => {
            let parts: Vec<&str> = given.split([',', ' ']).map(str::trim).filter(|p| !p.is_empty()).collect();
            parts.into_iter().map(&mut one).collect::<Result<Vec<_>, _>>().map_err(|_| e)
        }
        r => r.map(|p| vec![p]),
    }
}

/// Files for the page: into the field for them; else what opens at a click on
/// "Choose a file"; else dropped there.
fn upload(page: &mut Page, target: &str, files: &[String]) -> Result<String, String> {
    let r = match page.on(target, &format!("spot({})", lit(target)), PATIENCE) {
        Ok((_, f)) => page.run(f.as_ref(), &page::script(&format!("file({})", lit(target))), false).map(|r| (r, f)),
        Err(e) => return Err(e),
    };
    if let Ok((r, f)) = r {
        let id = r.pointer("/result/objectId").and_then(Value::as_str).ok_or_else(|| format!("`{target}` doesn't take files"))?.to_string();
        return page.call_in(f.as_ref(), "DOM.setFileInputFiles", json!({"files": files, "objectId": id})).map(ok);
    }
    page.call("Page.setInterceptFileChooserDialog", json!({"enabled": true}), SHORT)?;
    let since = page.events.len();
    let clicked = click(page, target, "left", 1);
    let end = Instant::now() + Duration::from_millis(1500);
    let mut into = None;
    while into.is_none() && Instant::now() < end {
        page.pump(Duration::from_millis(50))?;
        into = page.events[since.min(page.events.len())..].iter().find(|e| page.is(e, "Page.fileChooserOpened")).map(|e| e["params"]["backendNodeId"].clone());
    }
    let _ = page.call("Page.setInterceptFileChooserDialog", json!({"enabled": false}), SHORT);
    clicked?;
    if let Some(node) = into {
        return page.call("DOM.setFileInputFiles", json!({"files": files, "backendNodeId": node}), SHORT).map(ok);
    }
    let (at, f) = page.on(target, &format!("place({})", lit(target)), Duration::ZERO)?;
    let (x, y) = page.point(f.as_ref(), &at)?;
    for t in ["dragEnter", "dragOver", "drop"] {
        page.call("Input.dispatchDragEvent", json!({"type": t, "x": x, "y": y, "data": {"items": [], "files": files, "dragOperationsMask": 1}}), SHORT)?;
        page.pump(Duration::from_millis(60))?;
    }
    Ok("ok (it doesn't open a file dialog: dropped there. See whether the page took it)".into())
}

fn ok<T>(_: T) -> String {
    "ok".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(key_of("Enter").unwrap().2, 13);
        assert_eq!(key_of("a").unwrap(), ("a".into(), "KeyA".into(), 'A' as u32));
        assert_eq!(key_of("7").unwrap().1, "Digit7");
        assert_eq!(key_of("F5").unwrap(), ("F5".into(), "F5".into(), 116));
        assert!(key_of("Hyper").is_err());
        assert_eq!(combination("Ctrl+Shift+k").unwrap(), (10, "k"));
        assert_eq!(combination("+").unwrap(), (0, "+"));
        assert_eq!(combination("Ctrl++").unwrap(), (2, "+"));
        assert!(combination("Foo+k").is_err());
    }

    #[test]
    fn what_goes_where() {
        assert_eq!(which("5 some text").unwrap(), ("5", "some text"));
        assert_eq!(which("Email address = a@b.c").unwrap(), ("Email address", "a@b.c"));
        assert_eq!(ends("Blue to the box").unwrap(), ("Blue", "the box"));
        assert_eq!(ends("3 -> 7").unwrap(), ("3", "7"));
        assert!(ends("3").is_err());
        assert_eq!((yes("Yes"), yes("off"), yes("maybe")), (Some(true), Some(false), None));
        assert_eq!((point("12, 40"), point("12")), (Some((12.0, 40.0)), None));
    }
}
