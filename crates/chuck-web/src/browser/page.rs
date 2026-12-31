//! What is open in the browser, over one connection: its tabs, and inside a
//! page the frames that belong to other sites (a payment form, a cookie
//! question, a sign-in), which only the browser itself can look into. Each
//! has its own session on the connection; whatever opens is attached before
//! it loads anything, so that what it may reach is judged from the start.

use super::{metrics, stopped, Judge, Net, SHORT, Ws, WsErr};
use crate::html;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Tabs open at once: past that, the one longest unused is closed.
const MOST_TABS: usize = 10;
/// Frames of other sites looked into, and the smallest worth it.
const MOST_FRAMES: usize = 12;

pub(crate) struct Tab {
    session: String,
    target: String,
    /// Its main frame.
    frame: String,
    opener: Option<String>,
    used: Instant,
}

/// A frame the page's own scripts can't look into.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    session: String,
    /// Where to run scripts in it (None: the session's own page).
    world: Option<i64>,
    id: String,
    /// The session its <iframe> lives in.
    parent: String,
    pub url: String,
}

const DEAD: &str = "The page is still frozen: put that loop right, then open the page again";

/// A frame in a process of its own.
struct Far {
    session: String,
    target: String,
    parent: String,
}

pub(crate) struct Page {
    ws: Ws,
    next: u64,
    pub events: Vec<Value>,
    pub judge: Judge,
    pub stop: Option<Arc<AtomicBool>>,
    /// Nothing runs past this.
    pub deadline: Instant,
    /// What the page's own questions ("Leave this page?") are answered, and those it asked.
    pub answer: (bool, String),
    /// Keys held while the mouse does something (Ctrl, Shift).
    pub held: u32,
    pub asked: Vec<String>,
    tabs: Vec<Tab>,
    at: usize,
    far: Vec<Far>,
    /// Everything it loads is judged first.
    judged: bool,
    shown: bool,
    agent: Option<Value>,
    pub size: (u32, u32),
    /// A page crashed since the last look.
    crashed: bool,
    /// Scripts that ran without an end and were stopped (told with the errors), and a tab where that didn't help.
    pub stuck: Vec<String>,
    dead: String,
    /// The files of a page that is being worked on, by the numbers the browser has for them.
    scripts: std::collections::HashMap<(String, String), String>,
    /// Such a page is open; and it is held by us, to see where it is.
    worked_on: bool,
    held_still: bool,
    /// The numbers of the last list: up to which number, in which frame.
    numbers: Vec<(usize, Option<Frame>)>,
}

/// Sockets aren't among the requests the browser asks about first, and
/// nothing that is only read needs one: gone, in pages, frames and workers
/// (a page that opens one is told that it closed, and goes on).
pub(crate) const NO_SOCKETS: &str = "(() => { const no = (k, value) => { try { Object.defineProperty(self, k, { value, writable: false, configurable: false }) } catch (_) {} }; \
    no('WebSocket', class WebSocket extends EventTarget { static CONNECTING = 0; static OPEN = 1; static CLOSING = 2; static CLOSED = 3; \
        constructor(url) { super(); this.url = String(url); this.readyState = 3; \
            setTimeout(() => { for (const n of ['error', 'close']) { const e = new Event(n); if (this['on' + n]) this['on' + n](e); this.dispatchEvent(e); } }); } \
        send() {} close() {} }); \
    for (const k of ['WebSocketStream', 'WebTransport', 'RTCPeerConnection', 'webkitRTCPeerConnection']) no(k); })()";

/// What a component keeps to itself for good (`mode: 'closed'`) is on the screen like everything else: open, so that it can be used.
const OPEN_UP: &str = "(() => { const was = Element.prototype.attachShadow; if (!was) return; const now = { attachShadow(o) { return was.call(this, { ...o, mode: 'open' }) } }.attachShadow; \
    try { now.toString = () => 'function attachShadow() { [native code] }'; Element.prototype.attachShadow = now } catch (_) {} })()";

fn text<'a>(v: &'a Value, at: &str) -> &'a str {
    v.pointer(at).and_then(Value::as_str).unwrap_or("")
}

/// A frame that only sells something.
fn advert(url: &str) -> bool {
    ["doubleclick.net", "googlesyndication.com", "adnxs.com", "amazon-adsystem.com", "/ads?", "adservice.", "taboola.com", "outbrain.com", "criteo.",
     "rubiconproject.com", "pubmatic.com", "googletagmanager.com", "/sodar/", "safeframe"].iter().any(|a| url.contains(a))
}

impl Page {
    /// Connected to a freshly started browser, on its first tab.
    pub fn connect(address: &str, judge: Judge, stop: Option<Arc<AtomicBool>>, size: (u32, u32), shown: bool) -> Result<Page, String> {
        let judged = judge.net != Net::Any || judge.files.root.is_some();
        let mut p = Page { ws: Ws::connect(address, Duration::from_secs(30))?, next: 0, events: Vec::new(), judge, stop,
                           deadline: Instant::now() + Duration::from_secs(60), answer: (true, String::new()), held: 0, asked: Vec::new(), tabs: Vec::new(),
                           at: 0, far: Vec::new(), judged, shown, agent: None, size, crashed: false, stuck: Vec::new(), dead: String::new(), scripts: Default::default(), worked_on: false, held_still: false, numbers: Vec::new() };
        // headless Chrome announces itself as "HeadlessChrome" and some sites refuse that outright
        if let Ok(v) = p.call("Browser.getVersion", json!({}), SHORT) {
            if let Some(ua) = v.get("userAgent").and_then(Value::as_str).filter(|u| u.contains("Headless")) {
                p.agent = Some(json!({"userAgent": ua.replace("HeadlessChrome", "Chrome"), "acceptLanguage": "en-US,en;q=0.9"}));
            }
        }
        // (on the user's screen nobody may be listening between two turns: a tab they open mustn't wait for us)
        p.call("Target.setAutoAttach", json!({"autoAttach": true, "waitForDebuggerOnStart": judged || !shown, "flatten": true,
                                              "filter": [{"type": "page"}, {"exclude": true}]}), SHORT)?;
        let end = Instant::now() + Duration::from_secs(10);
        while p.tabs.is_empty() {
            if Instant::now() >= end {
                return Err("no page in the browser".into());
            }
            p.pump(Duration::from_millis(20))?;
        }
        p.at = 0;
        Ok(p)
    }

    // ── the connection ──────────────────────────────────────────────────

    fn next_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Say something and don't wait for the answer.
    fn tell(&mut self, session: &str, method: &str, params: Value) -> Result<(), String> {
        let id = self.next_id();
        let mut m = json!({"id": id, "method": method, "params": params});
        if !session.is_empty() {
            m["sessionId"] = json!(session);
        }
        self.ws.send(&m.to_string())
    }

    /// Handle one message: an answer to `want` comes back; events are kept
    /// (and paused requests decided at once).
    fn handle(&mut self, msg: Value, want: Option<u64>) -> Result<Option<Value>, String> {
        if let Some(id) = msg.get("id").and_then(Value::as_u64) {
            if want != Some(id) {
                return Ok(None);
            }
            if let Some(e) = msg.get("error") {
                return Err(e.get("message").and_then(Value::as_str).unwrap_or("error").to_string());
            }
            return Ok(Some(msg.get("result").cloned().unwrap_or(json!({}))));
        }
        let from = text(&msg, "/sessionId").to_string();
        let p = &msg["params"];
        match msg.get("method").and_then(Value::as_str).unwrap_or("") {
            "Fetch.requestPaused" => {
                let ok = self.judge.allow(text(p, "/request/url"));
                let id = &p["requestId"];
                if ok {
                    self.tell(&from, "Fetch.continueRequest", json!({"requestId": id}))?;
                } else {
                    self.tell(&from, "Fetch.failRequest", json!({"requestId": id, "errorReason": "AccessDenied"}))?;
                }
            }
            // unanswered, a dialog stops the page for good
            "Page.javascriptDialogOpening" => {
                let what = p.get("type").and_then(Value::as_str).unwrap_or("alert");
                // (what it asks may be anything: "Send this to all 4,000?". Nobody has said yes to that yet. Leaving a page is no such thing)
                let (yes, words) = if matches!(what, "alert" | "beforeunload") { (true, String::new()) } else { self.answer.clone() };
                self.asked.push(format!("{what} \"{}\" → {}", html::cut(text(p, "/message"), 200), if yes { "OK" } else { "Cancel. If that is what the user wants: `dialog ok`, and then the same action once more" }));
                self.tell(&from, "Page.handleJavaScriptDialog", json!({"accept": yes, "promptText": words}))?;
            }
            "Target.attachedToTarget" => {
                let p = p.clone();
                self.adopt(&p, &from)?;
            }
            "Target.detachedFromTarget" => {
                let gone = text(p, "/sessionId").to_string();
                self.far.retain(|f| f.session != gone && f.parent != gone);
                self.leave(&gone);
            }
            "Inspector.targetCrashed" => self.crashed = true,
            // (a `debugger;` left in a script stops nobody here)
            "Debugger.paused" if !self.held_still => self.tell(&from, "Debugger.resume", json!({}))?,
            "Debugger.scriptParsed" => {
                if !text(p, "/url").is_empty() {
                    self.scripts.insert((from, text(p, "/scriptId").to_string()), text(p, "/url").to_string());
                }
            }
            m => {
                if m == "Page.frameNavigated" && p.pointer("/frame/parentId").is_none() {
                    let id = text(p, "/frame/id").to_string();
                    if let Some(t) = self.tabs.iter_mut().find(|t| t.session == from) {
                        t.frame = id;
                    }
                }
                if self.tabs.iter().any(|t| t.session == from) {
                    self.events.push(msg);
                }
            }
        }
        Ok(None)
    }

    /// Something opened: told how to behave in here, then let go.
    fn adopt(&mut self, p: &Value, parent: &str) -> Result<(), String> {
        let (session, info) = (text(p, "/sessionId").to_string(), &p["targetInfo"]);
        let (kind, target) = (text(info, "/type"), text(info, "/targetId").to_string());
        if self.judged {
            self.tell(&session, "Fetch.enable", json!({"patterns": [{"urlPattern": "*"}]}))?;
        }
        if self.judge.net != Net::Any {
            if kind == "page" || kind == "iframe" {
                self.tell(&session, "Page.enable", json!({}))?;
                self.tell(&session, "Page.addScriptToEvaluateOnNewDocument", json!({"source": NO_SOCKETS, "runImmediately": true}))?;
            } else {
                self.tell(&session, "Runtime.evaluate", json!({"expression": NO_SOCKETS}))?;
            }
        }
        if kind == "page" || kind == "iframe" {
            self.tell(&session, "Page.enable", json!({}))?;
            self.tell(&session, "Page.addScriptToEvaluateOnNewDocument", json!({"source": OPEN_UP, "runImmediately": true}))?;
        }
        if let Some(a) = self.agent.clone().filter(|_| kind == "page" || kind == "iframe") {
            self.tell(&session, "Network.setUserAgentOverride", a)?;
        }
        self.tell(&session, "Target.setAutoAttach", json!({"autoAttach": true, "waitForDebuggerOnStart": self.judged, "flatten": true}))?;
        if kind == "page" {
            for d in ["Runtime", "Log", "Page", "Network"] {
                self.tell(&session, &format!("{d}.enable"), json!({}))?;
            }
            if !self.shown {
                self.tell(&session, "Emulation.setDeviceMetricsOverride", metrics(self.size.0, self.size.1, 1.0))?;
            }
            let opener = info.get("openerId").and_then(Value::as_str).map(String::from);
            // (a tab the user opened by hand is there too, but it isn't what the page led to)
            let led = self.tabs.is_empty() || opener.is_some();
            self.tabs.push(Tab { session: session.clone(), frame: target.clone(), target, opener, used: Instant::now() });
            if led {
                self.at = self.tabs.len() - 1;
                self.numbers.clear();
            }
        } else if kind == "iframe" {
            self.far.push(Far { session: session.clone(), target, parent: parent.to_string() });
        }
        self.tell(&session, "Runtime.runIfWaitingForDebugger", json!({}))
    }

    /// A tab is closed: back to the one it was opened from.
    fn leave(&mut self, session: &str) {
        let Some(i) = self.tabs.iter().position(|t| t.session == session) else { return };
        let gone = self.tabs.remove(i);
        if i == self.at {
            self.at = self.tabs.iter().position(|t| Some(&t.target) == gone.opener.as_ref()).unwrap_or(self.tabs.len().saturating_sub(1));
            self.numbers.clear();
        } else if i < self.at {
            self.at -= 1;
        }
    }

    fn here(&self) -> String {
        self.tabs.get(self.at).map(|t| t.session.clone()).unwrap_or_default()
    }

    /// A call to the tab that is open (or to the browser itself).
    pub fn call(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let s = if method.starts_with("Browser.") || method.starts_with("Target.") { String::new() } else { self.here() };
        if s.is_empty() && !method.starts_with("Browser.") && !method.starts_with("Target.") {
            return Err("no page is open any more".into());
        }
        self.call_at(&s, method, params, timeout)
    }

    fn live(&self, session: &str) -> bool {
        session.is_empty() || self.tabs.iter().any(|t| t.session == session) || self.far.iter().any(|f| f.session == session)
    }

    fn call_at(&mut self, session: &str, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        if !session.is_empty() && session == self.dead {
            return Err(DEAD.into());
        }
        self.tell(session, method, params)?;
        let id = self.next;
        self.crashed = false;
        let end = (Instant::now() + timeout).min(self.deadline);
        loop {
            if stopped(&self.stop) {
                return Err("stopped".into());
            }
            let slice = (Instant::now() + Duration::from_millis(250)).min(end);
            match self.ws.recv(slice) {
                Ok(text) => {
                    let Ok(msg) = serde_json::from_str::<Value>(&text) else { continue };
                    if let Some(r) = self.handle(msg, Some(id)).map_err(|e| format!("{method}: {e}"))? {
                        return Ok(r);
                    }
                    if !self.live(session) {
                        return Err(CLOSED.into());
                    }
                    if self.crashed {
                        return Err("the page crashed (it may have used up the memory): open it again".into());
                    }
                }
                Err(WsErr::Timeout) if Instant::now() < end => {}
                Err(WsErr::Timeout) => return Err(self.unstick(session).unwrap_or_else(|| format!("{method} timed out"))),
                Err(WsErr::Closed(e)) => return Err(e),
            }
        }
    }

    /// Nothing comes back from this tab. Is it a script that never ends (the classic: a `while` that waits for what only the
    /// next picture would bring)? Then it is stopped, and told where it was. None: the page is there, only that took long.
    fn unstick(&mut self, session: &str) -> Option<String> {
        if session.is_empty() || !self.tabs.iter().any(|t| t.session == session) || stopped(&self.stop) {
            return None;
        }
        self.tell(session, "Runtime.evaluate", json!({"expression": "1"})).ok()?;
        let ping = self.next;
        if self.answered(ping, Duration::from_millis(1500)) {
            return None;
        }
        let from = self.events.len();
        self.held_still = true;
        self.tell(session, "Debugger.pause", json!({})).ok()?;
        let end = Instant::now() + Duration::from_millis(1500);
        let paused = |p: &Page| p.events[from.min(p.events.len())..].iter().find(|e| text(e, "/method") == "Debugger.paused" && text(e, "/sessionId") == session).cloned();
        let mut at = None;
        while at.is_none() && Instant::now() < end {
            self.answered(0, Duration::from_millis(50));
            at = paused(self);
        }
        self.tell(session, "Runtime.terminateExecution", json!({})).ok()?;
        let over = self.next;
        self.tell(session, "Debugger.resume", json!({})).ok()?;
        let free = self.answered(over, Duration::from_secs(3));
        self.held_still = false;
        let place = at.as_ref().and_then(|e| e.pointer("/params/callFrames")).and_then(Value::as_array).map(|fs| fs.iter().filter_map(|f| self.scripts.get(&(session.to_string(), text(f, "/location/scriptId").to_string())).map(|u| (f, u))).take(3).map(|(f, url)| {
            let file = url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
            let line = f.pointer("/location/lineNumber").and_then(Value::as_u64).unwrap_or(0) + 1;
            match text(f, "/functionName") { "" => format!("{file}:{line}"), n => format!("{n} ({file}:{line})") }
        }).collect::<Vec<_>>().join(", called by ")).filter(|p| !p.is_empty()).map(|p| format!(" It was in {p}.")).unwrap_or_default();
        // (stopped, it can begin again at the next tick: twice is enough)
        if !free || !self.stuck.is_empty() {
            self.dead = session.to_string();
        }
        let why = format!("the page was frozen: a script of its never came to an end (an endless loop), so nothing was drawn and no key or click arrived.{place} {}",
                          if self.dead.is_empty() { "That script was stopped" } else { DEAD });
        self.stuck.push(why.clone());
        Some(why)
    }

    /// Was the call with this number answered within `d`? (Whatever it said.)
    fn answered(&mut self, id: u64, d: Duration) -> bool {
        let end = Instant::now() + d;
        while Instant::now() < end {
            match self.ws.recv(end) {
                Ok(t) => {
                    let Ok(msg) = serde_json::from_str::<Value>(&t) else { continue };
                    if !matches!(self.handle(msg, Some(id)), Ok(None)) { return true }
                }
                Err(WsErr::Timeout) => {}
                Err(WsErr::Closed(_)) => return false,
            }
        }
        false
    }

    /// Collect events for a while (the page settling, timers firing).
    pub fn pump(&mut self, d: Duration) -> Result<(), String> {
        let end = (Instant::now() + d).min(self.deadline);
        while Instant::now() < end {
            if stopped(&self.stop) {
                return Err("stopped".into());
            }
            let slice = (Instant::now() + Duration::from_millis(250)).min(end);
            match self.ws.recv(slice) {
                Ok(text) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&text) {
                        self.handle(msg, None)?;
                    }
                }
                Err(WsErr::Timeout) => {}
                Err(WsErr::Closed(e)) => return Err(e),
            }
        }
        Ok(())
    }

    /// Is this event `method`, of the tab that is open?
    pub fn is(&self, e: &Value, method: &str) -> bool {
        e.get("method").and_then(Value::as_str) == Some(method) && self.tabs.get(self.at).is_some_and(|t| text(e, "/sessionId") == t.session)
    }

    /// …and of its main frame?
    pub fn is_top(&self, e: &Value, method: &str) -> bool {
        self.is(e, method) && self.tabs.get(self.at).is_some_and(|t| text(e, "/params/frameId") == t.frame)
    }

    pub fn wait_for(&mut self, method: &str, d: Duration) -> Result<bool, String> {
        let start = self.events.len();
        let end = Instant::now() + d;
        loop {
            if self.events[start.min(self.events.len())..].iter().any(|e| self.is(e, method)) {
                return Ok(true);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() || Instant::now() >= self.deadline {
                return Ok(false);
            }
            self.pump(left.min(Duration::from_millis(200)))?;
        }
    }

    pub fn evaluate(&mut self, expr: &str) -> Result<Value, String> {
        self.evaluate_in(None, expr)
    }

    fn evaluate_in(&mut self, f: Option<&Frame>, expr: &str) -> Result<Value, String> {
        let r = self.run(f, expr, true)?;
        Ok(r.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }

    /// A script, in the page or in a frame of another site: the browser's whole answer.
    pub fn run(&mut self, f: Option<&Frame>, expr: &str, value: bool) -> Result<Value, String> {
        self.run_for(f, expr, value, Duration::from_secs(15))
    }

    /// One of the page's own helpers that may take its time.
    pub fn js_within(&mut self, f: Option<&Frame>, call: &str, most: Duration) -> Result<Value, String> {
        self.run_for(f, &script(call), true, most).map(|r| r.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }

    fn run_for(&mut self, f: Option<&Frame>, expr: &str, value: bool, most: Duration) -> Result<Value, String> {
        let mut p = json!({"expression": expr, "returnByValue": value, "awaitPromise": true, "userGesture": true});
        let s = match f {
            Some(f) => {
                if let Some(w) = f.world {
                    p["contextId"] = json!(w);
                }
                f.session.clone()
            }
            None => self.here(),
        };
        if s.is_empty() {
            return Err("no page is open any more".into());
        }
        let r = self.call_at(&s, "Runtime.evaluate", p, most)?;
        if let Some(d) = r.get("exceptionDetails") {
            let msg = d.pointer("/exception/description").and_then(Value::as_str)
                .or_else(|| d.pointer("/exception/value").and_then(Value::as_str)).or_else(|| d.get("text").and_then(Value::as_str)).unwrap_or("error");
            return Err(msg.lines().next().unwrap_or("error").trim_start_matches("Uncaught ").to_string());
        }
        Ok(r)
    }

    /// For as long as somebody looks (between two turns a page on the user's screen is left alone): should it freeze, the browser can say where.
    pub fn watched(&mut self, on: bool) -> Result<(), String> {
        let here = self.here();
        if here.is_empty() || on && !self.worked_on || here == self.dead {
            return Ok(());
        }
        self.scripts.clear();
        if !on {
            return self.tell(&here, "Debugger.disable", json!({}));
        }
        self.tell(&here, "Debugger.enable", json!({}))?;
        self.tell(&here, "Debugger.setBreakpointsActive", json!({"active": false}))
    }

    pub fn navigate(&mut self, url: &str) -> Result<(), String> {
        self.numbers.clear();
        // (from a page that is frozen for good nothing leads on: a new tab in its place)
        if !self.dead.is_empty() && self.dead == self.here() {
            let old = self.tab_id();
            self.new_tab("about:blank")?;
            self.call("Target.closeTarget", json!({"targetId": old}), SHORT)?;
        }
        self.worked_on = super::local(url);
        self.watched(self.worked_on)?;
        let r = self.call("Page.navigate", json!({"url": url}), Duration::from_secs(30))?;
        if let (Some(f), Some(t)) = (r.get("frameId").and_then(Value::as_str), self.tabs.get_mut(self.at)) {
            t.frame = f.to_string();
        }
        if let Some(e) = r.get("errorText").and_then(Value::as_str) {
            if e == "net::ERR_ACCESS_DENIED" || e == "net::ERR_BLOCKED_BY_CLIENT" {
                return Err(format!("{url} may not be reached from here ({})", self.judge.why()));
            }
            // (an address that is a file: it is on its way)
            if e == "net::ERR_ABORTED" {
                return Ok(());
            }
            return Err(format!("couldn't load {url}: {e}"));
        }
        self.wait_for("Page.loadEventFired", Duration::from_secs(20))?;
        Ok(())
    }

    // ── tabs ────────────────────────────────────────────────────────────

    pub fn tab(&self) -> (usize, usize) {
        (self.at + 1, self.tabs.len())
    }

    /// Which tab is open, whatever its number is now.
    pub fn tab_id(&self) -> String {
        self.tabs.get(self.at).map(|t| t.target.clone()).unwrap_or_default()
    }

    pub fn go_to_tab(&mut self, n: usize) -> Result<(), String> {
        if n == 0 || n > self.tabs.len() {
            return Err(format!("there is no tab {n}: {} open", if self.tabs.len() == 1 { "one is".into() } else { format!("{} are", self.tabs.len()) }));
        }
        self.at = n - 1;
        self.numbers.clear();
        self.front()
    }

    /// The tab that is open, in front: one behind another isn't drawn.
    pub fn front(&mut self) -> Result<(), String> {
        if let Some(t) = self.tabs.get_mut(self.at) {
            t.used = Instant::now();
        }
        if self.tabs.len() > 1 {
            self.call("Page.bringToFront", json!({}), SHORT)?;
        }
        while self.tabs.len() > MOST_TABS {
            let here = self.here();
            let Some(old) = self.tabs.iter().filter(|t| t.session != here).min_by_key(|t| t.used).map(|t| t.target.clone()) else { break };
            let n = self.tabs.len();
            self.call("Target.closeTarget", json!({"targetId": old}), SHORT)?;
            let end = Instant::now() + Duration::from_secs(2);
            while self.tabs.len() == n && Instant::now() < end {
                self.pump(Duration::from_millis(20))?;
            }
            if self.tabs.len() == n {
                break;
            }
        }
        Ok(())
    }

    pub fn new_tab(&mut self, url: &str) -> Result<(), String> {
        let n = self.tabs.len();
        let r = self.call("Target.createTarget", json!({"url": "about:blank"}), SHORT)?;
        let id = text(&r, "/targetId").to_string();
        let end = Instant::now() + Duration::from_secs(5);
        while self.tabs.len() == n && Instant::now() < end {
            self.pump(Duration::from_millis(20))?;
        }
        self.at = self.tabs.iter().position(|t| t.target == id).ok_or("no new tab opened")?;
        self.front()?;
        self.navigate(url)
    }

    /// Close the tab that is open; the one it came from is next.
    pub fn close_tab(&mut self) -> Result<(), String> {
        if self.tabs.len() < 2 {
            return Err("this is the only tab: `goto <url>` leads elsewhere".into());
        }
        let (id, n) = (self.tab_id(), self.tabs.len());
        self.call("Target.closeTarget", json!({"targetId": id}), SHORT)?;
        let end = Instant::now() + Duration::from_secs(5);
        while self.tabs.len() == n && Instant::now() < end {
            self.pump(Duration::from_millis(20))?;
        }
        self.front()
    }

    /// Was the open tab opened by another that is still there?
    pub fn came_from_a_tab(&self) -> bool {
        self.tabs.get(self.at).and_then(|t| t.opener.as_ref()).is_some_and(|o| self.tabs.iter().any(|t| &t.target == o))
    }

    /// "1 Club membership (http://…)", when there is more than one.
    pub fn tab_names(&mut self) -> Vec<String> {
        if self.tabs.len() < 2 {
            return Vec::new();
        }
        let Ok(all) = self.call("Target.getTargets", json!({}), SHORT) else { return Vec::new() };
        let all = all["targetInfos"].as_array().cloned().unwrap_or_default();
        self.tabs.iter().enumerate().map(|(i, t)| {
            let info = all.iter().find(|x| text(x, "/targetId") == t.target).cloned().unwrap_or(Value::Null);
            format!("{} {} ({}){}", i + 1, html::cut(text(&info, "/title"), 60), html::cut(text(&info, "/url"), 100), if i == self.at { " ← you are here" } else { "" })
        }).collect()
    }

    // ── frames of other sites ───────────────────────────────────────────

    /// The frames in this page that its own scripts can't look into, outermost first.
    pub fn frames(&mut self) -> Vec<Frame> {
        let mut out: Vec<Frame> = Vec::new();
        let mut todo = vec![self.here()];
        while let Some(s) = todo.pop() {
            let Ok(tree) = self.call_at(&s, "Page.getFrameTree", json!({}), SHORT) else { continue };
            let mut nodes: Vec<(Value, String)> = tree.pointer("/frameTree/childFrames").and_then(Value::as_array).into_iter().flatten()
                .map(|c| (c.clone(), text(&tree, "/frameTree/frame/securityOrigin").to_string())).collect();
            nodes.reverse();
            while let Some((n, above)) = nodes.pop() {
                let own = text(&n, "/frame/securityOrigin").to_string();
                for c in n["childFrames"].as_array().into_iter().flatten().rev() {
                    nodes.push((c.clone(), own.clone()));
                }
                let (id, url) = (text(&n, "/frame/id").to_string(), text(&n, "/frame/url").to_string());
                if own == above && own.contains("://") && own.len() > 3 || out.len() >= MOST_FRAMES || advert(&url) || !matches!(n.pointer("/frame/adFrameStatus/adFrameType").and_then(Value::as_str), None | Some("none")) {
                    continue;
                }
                let Ok(w) = self.call_at(&s, "Page.createIsolatedWorld", json!({"frameId": id, "worldName": "chuck"}), SHORT) else { continue };
                let f = Frame { session: s.clone(), world: w["executionContextId"].as_i64(), id, parent: s.clone(), url };
                // (a sandboxed one may still be the page's own)
                let own = self.evaluate_in(Some(&f), "(() => { try { return !!parent.document } catch (_) { return false } })()");
                if own == Ok(Value::Bool(false)) && self.corner(&f).is_some() {
                    out.push(f);
                }
            }
            for f in self.far.iter().filter(|f| f.parent == s).map(|f| (f.session.clone(), f.target.clone())).collect::<Vec<_>>() {
                let f = Frame { session: f.0, world: None, id: f.1, parent: s.clone(), url: String::new() };
                let url = self.evaluate_in(Some(&f), "location.href").ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                if out.len() < MOST_FRAMES && !url.is_empty() && !advert(&url) && self.corner(&f).is_some() {
                    todo.push(f.session.clone());
                    out.push(Frame { url, ..f });
                }
            }
        }
        out
    }

    /// Where a frame's own corner is on the page (None: it isn't to be seen).
    fn corner(&mut self, f: &Frame) -> Option<(f64, f64)> {
        let o = self.call_at(&f.parent, "DOM.getFrameOwner", json!({"frameId": f.id}), SHORT).ok()?;
        let b = self.call_at(&f.parent, "DOM.getBoxModel", json!({"backendNodeId": o["backendNodeId"]}), SHORT).ok()?;
        let q = |i: usize| b["model"]["content"][i].as_f64();
        let (x, y) = (q(0)?, q(1)?);
        if q(4)? - x < 20.0 || q(5)? - y < 10.0 {
            return None;
        }
        // a frame in a frame of its own process: from there on up
        if f.parent == self.here() {
            return Some((x, y));
        }
        let above = self.far.iter().find(|a| a.session == f.parent)?;
        let above = Frame { session: above.session.clone(), world: None, id: above.target.clone(), parent: above.parent.clone(), url: String::new() };
        let (u, v) = self.corner(&above)?;
        Some((x + u, y + v))
    }

    /// A call of `page.js` in one frame (None: the page): what it returns, or why it can't.
    pub fn js(&mut self, f: Option<&Frame>, call: &str) -> Result<Value, String> {
        self.evaluate_in(f, &script(call))
    }

    /// The same where `target` is: the page, or a frame in it. What isn't
    /// there yet (a menu on its way, a button still greyed out) is waited for a moment.
    pub fn on(&mut self, target: &str, call: &str, wait: Duration) -> Result<(Value, Option<Frame>), String> {
        if let Some(n) = number(target) {
            // (a number is of the list it was read from)
            let f = self.numbers.iter().find(|(last, _)| n <= *last).and_then(|(_, f)| f.clone());
            return self.retry(wait, |p| match p.js(f.as_ref(), call) {
                Err(e) if f.is_some() && (e.contains("context") || e == CLOSED) => Err(format!("[{n}] is gone: the page changed since you saw it (look again)")),
                r => r.map(|v| (v, f.clone())),
            });
        }
        self.retry(wait, |p| {
            // (the button in a frame called just so, before a heading on the page that has the word in it)
            let frames = p.frames();
            if !frames.is_empty() && !target.is_empty() {
                let rank = |p: &mut Page, f: Option<&Frame>| p.js(f, &format!("rank({})", super::lit(target))).ok().and_then(|v| v.as_i64()).unwrap_or(0);
                let here = rank(p, None);
                if here < 4 {
                    let best = frames.into_iter().map(|f| (rank(p, Some(&f)), f)).fold(None, |b: Option<(i64, Frame)>, x| if b.as_ref().is_none_or(|b| x.0 > b.0) { Some(x) } else { b });
                    if let Some((_, f)) = best.filter(|b| b.0 > here) {
                        return p.js(Some(&f), call).map(|v| (v, Some(f)));
                    }
                }
            }
            let first = match p.js(None, call) {
                Err(e) if e.starts_with("nothing here") => e,
                r => return r.map(|v| (v, None)),
            };
            for f in p.frames() {
                match p.js(Some(&f), call) {
                    Err(e) if e.starts_with("nothing here") || e.contains("context") || e == CLOSED => {}
                    r => return r.map(|v| (v, Some(f))),
                }
            }
            Err(first)
        })
    }

    fn retry<T>(&mut self, wait: Duration, mut f: impl FnMut(&mut Page) -> Result<T, String>) -> Result<T, String> {
        let (begun, mut end) = (Instant::now(), Instant::now() + wait);
        loop {
            match f(self) {
                Err(e) if (e.starts_with("nothing here") || e.contains("greyed out")) && !wait.is_zero() => {
                    if Instant::now() >= end {
                        // (a page that is still loading, and says so, is given its time)
                        if begun.elapsed() >= Duration::from_secs(20) || self.js(None, "busy()") != Ok(json!(true)) {
                            // (what it waited for may have come between the two questions)
                            return f(self);
                        }
                        end = Instant::now() + Duration::from_millis(600);
                    }
                    self.pump(Duration::from_millis(150))?;
                }
                r => return r,
            }
        }
    }

    /// Where on the page a point in this frame is.
    pub fn point(&mut self, f: Option<&Frame>, at: &Value) -> Result<(f64, f64), String> {
        let (x, y) = (at[0].as_f64().unwrap_or(0.0), at[1].as_f64().unwrap_or(0.0));
        let (u, v) = match f {
            Some(f) => self.corner(f).ok_or("the frame it is in isn't shown now")?,
            None => (0.0, 0.0),
        };
        Ok((x + u, y + v))
    }

    /// Text for whatever has the cursor in this frame.
    pub fn insert(&mut self, f: Option<&Frame>, t: &str) -> Result<(), String> {
        let s = f.map_or_else(|| self.here(), |f| f.session.clone());
        self.call_at(&s, "Input.insertText", json!({"text": t}), SHORT).map(|_| ())
    }

    pub fn call_in(&mut self, f: Option<&Frame>, method: &str, params: Value) -> Result<Value, String> {
        let s = f.map_or_else(|| self.here(), |f| f.session.clone());
        self.call_at(&s, method, params, SHORT)
    }

    /// What can be clicked or filled, numbered through the page and its frames: the lines, how many in
    /// all, links that aren't shown now; and what the frames say.
    pub fn list(&mut self, most: usize) -> Listing {
        let mut out = Listing::default();
        let main = self.js(None, &format!("list({most}, 0)")).unwrap_or(Value::Null);
        let strings = |v: &Value| v.as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect::<Vec<_>>();
        out.lines = strings(&main["lines"]);
        out.hidden = strings(&main["hidden"]);
        out.all = main["n"].as_u64().unwrap_or(0) as usize;
        let mut last = out.all;
        self.numbers = vec![(last, None)];
        for f in self.frames() {
            let room = most.saturating_sub(out.lines.len()).max(5).min(most);
            let Ok(l) = self.js(Some(&f), &format!("list({room}, {last}, true)")) else { continue };
            let n = l["n"].as_u64().unwrap_or(0) as usize;
            let host = f.url.split("://").nth(1).unwrap_or(&f.url).split(['/', '?', '#']).next().unwrap_or("").to_string();
            let named = format!("in a frame of {}", if host.is_empty() { "its own".into() } else { host });
            let says = html::cut(text(&l, "/text").trim(), 600).to_string();
            if n > 0 {
                out.lines.push(format!("({named}:)"));
                out.lines.extend(strings(&l["lines"]));
                last += n;
                self.numbers.push((last, Some(f)));
            }
            if !says.is_empty() {
                out.says.push(format!("[{named}] {says}"));
            }
        }
        out.all = last;
        out
    }
}

#[derive(Default)]
pub(crate) struct Listing {
    pub lines: Vec<String>,
    pub all: usize,
    pub hidden: Vec<String>,
    pub says: Vec<String>,
}

pub(crate) const CLOSED: &str = "that tab is closed";

pub(crate) fn script(call: &str) -> String {
    format!("{}.{call}", include_str!("page.js").trim())
}

/// "5", "[5]": the number of something on the list.
fn number(t: &str) -> Option<usize> {
    let t = t.trim();
    t.strip_prefix('[').and_then(|x| x.strip_suffix(']')).unwrap_or(t).parse().ok()
}
