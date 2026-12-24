//! A server on the web. Three generations of the protocol are in use there, and a user has only an address: every
//! message is a POST to it, and the answer comes back as JSON or as a stream of events (2025-03-26 and later, and
//! 2026-07-28, where nothing is begun first); or, the oldest, one stream is held open for all the answers and says where
//! to post to (2024-11-05).

use crate::signin::{self, Asked, Login};
use crate::{Ear, Fail, Spec};
use chuck_model::net;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct Web {
    url: String,
    headers: Vec<(String, String)>,
    agent: ureq::Agent,
    logins: PathBuf,
    login: Mutex<Option<Login>>,
    session: Mutex<Option<String>>,
    /// What was agreed on: said with every message after the first.
    version: Mutex<Option<String>>,
    /// The oldest kind: where to post to.
    old: Mutex<Option<String>>,
    closed: Arc<AtomicBool>,
}

/// A value as a header can carry it.
pub fn plain(v: &str) -> String {
    use base64::Engine;
    let fits = v.bytes().all(|b| (0x20..0x7f).contains(&b)) && v.trim() == v && !(v.starts_with("=?base64?") && v.ends_with("?="));
    if fits { v.to_string() } else { format!("=?base64?{}?=", base64::engine::general_purpose::STANDARD.encode(v)) }
}

/// The arguments a server wants to see in the head of the message too.
pub fn heads(at: &[(Vec<String>, String)], args: &Value) -> Vec<(String, String)> {
    at.iter().filter_map(|(path, name)| {
        let v = path.iter().try_fold(args, |v, k| v.get(k))?;
        let text = match v {
            Value::String(s) => s.clone(),
            Value::Bool(_) => v.to_string(),
            Value::Number(n) if n.is_i64() || n.is_u64() => v.to_string(),
            _ => return None,
        };
        Some((format!("Mcp-Param-{name}"), plain(&text)))
    }).collect()
}

/// One event of a stream after the other; the last blank line of one ends it.
struct Stream<R: Read> {
    r: BufReader<R>,
    left: usize,
    /// The last event's name for itself, to go on from there; and how long to wait before that.
    id: Option<String>,
    wait: u64,
}

impl<R: Read> Stream<R> {
    fn new(r: R) -> Stream<R> {
        Stream { r: BufReader::new(r), left: 4 * crate::pipe::MAX_LINE, id: None, wait: 1000 }
    }

    /// (what kind it is, what it says). None: it is over, or broken.
    fn next(&mut self, gone: &dyn Fn() -> bool) -> Option<(String, String)> {
        let (mut kind, mut data, mut some) = (String::new(), String::new(), false);
        loop {
            let mut line = Vec::new();
            let n = self.r.by_ref().take(self.left as u64).read_until(b'\n', &mut line).ok()?;
            self.left = self.left.checked_sub(n)?;
            if n == 0 || gone() {
                return None;
            }
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end_matches(['\r', '\n']);
            if line.is_empty() {
                if some {
                    return Some((if kind.is_empty() { "message".into() } else { kind }, data));
                }
                continue;
            }
            let (field, value) = line.split_once(':').unwrap_or((line, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            match field {
                "event" => kind = value.into(),
                "data" => {
                    if some {
                        data.push('\n');
                    }
                    data.push_str(value);
                    some = true;
                }
                "id" => self.id = Some(value.into()),
                "retry" => self.wait = value.parse().unwrap_or(self.wait).min(30_000),
                _ => {}
            }
        }
    }
}

/// (scheme and host, the rest) of an address.
pub fn parts(url: &str) -> Option<(&str, &str)> {
    let at = url.find("://")? + 3;
    let end = url[at..].find(['/', '?', '#']).map_or(url.len(), |i| at + i);
    (end > at).then(|| url.split_at(end))
}

fn onward(at: &str, to: &str) -> Option<String> {
    let (origin, rest) = parts(at)?;
    let to = if to.contains("://") { to.to_string() } else if to.starts_with('/') { format!("{origin}{to}") } else {
        let dir = rest.split(['?', '#']).next()?.rsplit_once('/').map_or("", |d| d.0);
        format!("{origin}{dir}/{to}")
    };
    // (it may not send what is meant for it, keys included, to somebody else)
    parts(&to).is_some_and(|(o, _)| o.eq_ignore_ascii_case(origin)).then_some(to)
}

impl Web {
    pub fn new(spec: &Spec, logins: PathBuf, patience: Duration) -> Result<Web, String> {
        let url = spec.url.split('#').next().unwrap_or("").to_string();
        if !url.starts_with("http://") && !url.starts_with("https://") || parts(&url).is_none() {
            return Err(format!("this is no address: {}", spec.url));
        }
        let near = chuck_model::provider::is_near(&url);
        if url.starts_with("http://") && !near && !spec.headers.is_empty() {
            return Err("its address begins with http://, so everybody on the way could read your key: it has to be https://".into());
        }
        let secure = url.starts_with("https://");
        let mut c = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).https_only(secure)
            .timeout_connect(Some(Duration::from_secs(20))).timeout_per_read(Some(patience))
            // (a line kept open may be closed over there in the very moment it is used again, and then nobody knows whether
            // what was asked was done: each message has one of its own)
            .max_idle_connections(0)
            .user_agent(concat!("chuck/", env!("CARGO_PKG_VERSION")))
            .tls_config(ureq::tls::TlsConfig::builder().root_certs(net::roots()).build());
        if near {
            c = c.proxy(None);
        }
        Ok(Web { login: Mutex::new(signin::load(&logins, &url)), headers: spec.headers.iter().map(|(k, v)| (k.clone(), v.clone())).collect(), url, agent: c.build().new_agent(),
                 logins, session: Mutex::default(), version: Mutex::default(), old: Mutex::default(), closed: Arc::default() })
    }

    pub fn agreed(&self, version: &str) {
        *self.version.lock().unwrap() = Some(version.into());
    }

    /// Nothing is begun any more: the next first message starts anew.
    pub fn anew(&self) {
        *self.session.lock().unwrap() = None;
        *self.version.lock().unwrap() = None;
    }

    /// What lets us in: the user's own key, else what signing in gave (renewed when its time is up).
    fn pass(&self, not_this: Option<&str>) -> Option<String> {
        if self.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("authorization")) {
            return None;
        }
        let mut l = self.login.lock().unwrap();
        // (the user may have signed in since, here or in a terminal)
        let had = l.clone().or_else(|| signin::load(&self.logins, &self.url))?;
        let old = not_this == Some(&had.access);
        let now = if old || had.is_over() { signin::renewed(&self.logins, &self.url, &had) } else { Ok(had.clone()) };
        *l = Some(now.as_ref().map_or(had, Clone::clone));
        // (one that was turned away and can't be renewed is no pass; one whose time is up may still be taken)
        if old { now.ok().map(|n| n.access) } else { l.as_ref().map(|l| l.access.clone()) }
    }

    /// Send one message, and take what comes back as long as it says yes.
    fn post(&self, to: &str, msg: &Value, heads: &[(String, String)]) -> Result<net::Reply, Fail> {
        let body = serde_json::to_string(msg).map_err(|e| Fail::Other(e.to_string()))?;
        let mut had = None;
        for again in [false, true] {
            let pass = self.pass(if again { had.as_deref() } else { None });
            let mut q = self.agent.post(to).header("content-type", "application/json").header("accept", "application/json, text/event-stream");
            for (k, v) in self.headers.iter().chain(heads) {
                q = q.header(k, v);
            }
            if let Some(p) = &pass {
                q = q.header("authorization", format!("Bearer {p}"));
            }
            if let Some(s) = &*self.session.lock().unwrap() {
                q = q.header("mcp-session-id", s);
            }
            if let Some(v) = &*self.version.lock().unwrap() {
                q = q.header("mcp-protocol-version", v);
            }
            let mut r = q.send(&body).map_err(|e| Fail::Net(net::cause(&e)))?;
            let head = |n: &str| r.headers().get(n).and_then(|v| v.to_str().ok()).map(String::from);
            let status = r.status().as_u16();
            match status {
                200..=299 => {
                    if let Some(s) = head("mcp-session-id") {
                        *self.session.lock().unwrap() = Some(s);
                    }
                    return Ok(r);
                }
                300..=399 => return Err(Fail::Other(match head("location") {
                    Some(l) => format!("it has moved to {l}: use that address"),
                    None => format!("it sends on, and doesn't say where (HTTP {status})"),
                })),
                401 | 403 => {
                    let asked = Asked::from(&head("www-authenticate").unwrap_or_default());
                    if status == 401 && !again && pass.is_some() {
                        had = pass;
                        continue;
                    }
                    let own = self.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("authorization"));
                    if status == 401 && !own || status == 403 && asked.more {
                        return Err(Fail::SignIn(asked));
                    }
                }
                404 if self.session.lock().unwrap().is_some() => return Err(Fail::Lost),
                _ => {}
            }
            let text = r.body_mut().with_config().limit(200_000).read_to_string().unwrap_or_default();
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if let Some(e) = v.get("error").filter(|e| e.get("code").is_some_and(Value::is_i64)) {
                return Err(Fail::rpc(e));
            }
            // (some answer in full, and say no in the head as well)
            if let Some(r) = v.get("result").filter(|r| r.is_object()) {
                return Err(Fail::Status(status, crate::reply(r).text.trim().chars().take(600).collect()));
            }
            let said = v.get("error_description").or_else(|| v.get("message")).or_else(|| v.get("error")).and_then(Value::as_str).map(String::from)
                .unwrap_or_else(|| if text.trim_start().starts_with('<') { String::new() } else { text.split_whitespace().take(30).collect::<Vec<_>>().join(" ") });
            return Err(Fail::Status(status, said.chars().take(300).collect()));
        }
        Err(Fail::SignIn(Asked::default()))
    }

    /// Ask, on a thread of its own: the answer goes to the `ear`, however it comes.
    pub fn ask(self: &Arc<Self>, id: u64, msg: Value, heads: Vec<(String, String)>, ear: Arc<Ear>) {
        let me = self.clone();
        let go = move || {
            let old = me.old.lock().unwrap().clone();
            if let Some(at) = old {
                // (the answer comes on the stream that is open)
                if let Err(f) = me.post(&at, &msg, &heads) {
                    ear.settle(id, Err(f));
                }
                return;
            }
            match me.post(&me.url, &msg, &heads) {
                Ok(r) => me.listen(id, r, &ear),
                Err(f) => ear.settle(id, Err(f)),
            }
        };
        if std::thread::Builder::new().name("mcp-web".into()).spawn(go).is_err() {
            // (its ear hears nothing, and the time runs out)
        }
    }

    fn listen(&self, id: u64, mut r: net::Reply, ear: &Ear) {
        let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
        if !kind.contains("event-stream") {
            let text = r.body_mut().with_config().limit(crate::pipe::MAX_LINE as u64).read_to_string();
            let v = text.ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
            // (an answer, or several things at once)
            match v {
                Some(Value::Array(all)) => all.into_iter().for_each(|m| self.heard(m, ear)),
                Some(m) => self.heard(m, ear),
                None => {}
            }
            return ear.settle(id, Err(Fail::Other("it answered with something else than an answer: this may not be the address of an MCP server".into())));
        }
        let gone = || self.closed.load(Ordering::Relaxed) || !ear.waits(id);
        let mut s = Stream::new(r.into_body().into_reader());
        for _ in 0..50 {
            while let Some((kind, data)) = s.next(&gone) {
                if kind == "message" {
                    if let Ok(m) = serde_json::from_str(&data) {
                        self.heard(m, ear);
                    }
                }
                if gone() {
                    return;
                }
            }
            // the stream ended before the answer came: from where it was, if the server can do that
            let (Some(last), wait) = (s.id.clone(), s.wait) else { break };
            std::thread::sleep(Duration::from_millis(wait));
            if gone() {
                return;
            }
            let Some(r) = self.stream(Some(&last)) else { break };
            s = Stream { id: Some(last), wait, ..Stream::new(r.into_body().into_reader()) };
        }
        ear.settle(id, Err(Fail::Other("the connection was cut before the answer came".into())));
    }

    fn heard(&self, msg: Value, ear: &Ear) {
        if let Some(answer) = ear.hear(msg) {
            let to = self.old.lock().unwrap().clone().unwrap_or_else(|| self.url.clone());
            let _ = self.post(&to, &answer, &[]);
        }
    }

    fn stream(&self, after: Option<&str>) -> Option<net::Reply> {
        // (nobody says how long nothing may come on it)
        let mut q = self.agent.get(&self.url).config().timeout_per_read(None).build().header("accept", "text/event-stream");
        for (k, v) in &self.headers {
            q = q.header(k, v);
        }
        if let Some(p) = self.pass(None) {
            q = q.header("authorization", format!("Bearer {p}"));
        }
        if let Some(s) = &*self.session.lock().unwrap() {
            q = q.header("mcp-session-id", s);
        }
        if let Some(v) = &*self.version.lock().unwrap() {
            q = q.header("mcp-protocol-version", v);
        }
        if let Some(l) = after {
            q = q.header("last-event-id", l);
        }
        let r = q.call().ok()?;
        let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
        (r.status().is_success() && kind.contains("event-stream")).then_some(r)
    }

    /// The oldest kind of server: hold its stream open, and hear from it where to post to.
    pub fn open_old(self: &Arc<Self>, ear: Arc<Ear>, most: Duration) -> bool {
        self.anew();
        let (tx, rx) = std::sync::mpsc::channel();
        let me = self.clone();
        let go = move || {
            let Some(r) = me.stream(None) else { return };
            let mut s = Stream::new(r.into_body().into_reader());
            let closed = || me.closed.load(Ordering::Relaxed);
            while let Some((kind, data)) = s.next(&closed) {
                s.left = 4 * crate::pipe::MAX_LINE;
                if kind == "endpoint" {
                    let Some(at) = onward(&me.url, data.trim()) else { return };
                    *me.old.lock().unwrap() = Some(at);
                    let _ = tx.send(());
                } else if let Ok(m) = serde_json::from_str(&data) {
                    me.heard(m, &ear);
                }
            }
            ear.gone("the connection to it was cut");
        };
        std::thread::Builder::new().name("mcp-stream".into()).spawn(go).is_ok() && rx.recv_timeout(most).is_ok()
    }

    pub fn tell(self: &Arc<Self>, msg: Value) {
        let me = self.clone();
        let _ = std::thread::Builder::new().name("mcp-tell".into()).spawn(move || {
            let to = me.old.lock().unwrap().clone().unwrap_or_else(|| me.url.clone());
            let _ = me.post(&to, &msg, &[]);
        });
    }

    /// The same, before anything else is sent.
    pub fn tell_now(&self, msg: &Value) -> Result<(), Fail> {
        let to = self.old.lock().unwrap().clone().unwrap_or_else(|| self.url.clone());
        self.post(&to, msg, &[]).map(|_| ())
    }

    pub fn cancel(self: &Arc<Self>, id: u64, why: &str) {
        self.tell(json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id, "reason": why}}));
    }

    /// We are done with it: it can forget us.
    pub fn stop(&self) {
        self.closed.store(true, Ordering::Relaxed);
        let Some(s) = self.session.lock().unwrap().take() else { return };
        let mut q = self.agent.delete(&self.url).config().timeout_global(Some(Duration::from_secs(2))).build().header("mcp-session-id", s);
        for (k, v) in &self.headers {
            q = q.header(k, v);
        }
        if let Some(l) = &*self.login.lock().unwrap() {
            q = q.header("authorization", format!("Bearer {}", l.access));
        }
        let _ = q.call();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_read_as_they_are_written() {
        let t = "\u{feff}: hello\r\n\r\nevent: endpoint\r\ndata: /post?s=1\r\n\r\nid: 7\ndata: {\"a\":\ndata: 1}\nretry: 20\n\n:\n\ndata: cut off";
        let mut s = Stream::new(t.as_bytes());
        assert_eq!(s.next(&|| false), Some(("endpoint".into(), "/post?s=1".into())));
        assert_eq!(s.next(&|| false), Some(("message".into(), "{\"a\":\n1}".into())));
        assert_eq!((s.id.as_deref(), s.wait), (Some("7"), 20));
        assert_eq!(s.next(&|| false), None);
    }

    #[test]
    fn a_header_carries_any_value() {
        for (v, is) in [("us-west1", "us-west1"), ("Hello, 世界", "=?base64?SGVsbG8sIOS4lueVjA==?="), (" padded ", "=?base64?IHBhZGRlZCA=?="),
                        ("line1\nline2", "=?base64?bGluZTEKbGluZTI=?="), ("=?base64?literal?=", "=?base64?PT9iYXNlNjQ/bGl0ZXJhbD89?=")] {
            assert_eq!(plain(v), is);
        }
        let at = [(vec!["region".to_string()], "Region".to_string()), (vec!["a".into(), "n".into()], "N".into()), (vec!["none".into()], "None".into())];
        assert_eq!(heads(&at, &json!({"region": "eu", "a": {"n": 4}, "none": null})), [("Mcp-Param-Region".to_string(), "eu".to_string()), ("Mcp-Param-N".into(), "4".into())]);
    }

    #[test]
    fn where_to_post_to_is_on_the_same_server() {
        for (at, to, is) in [("https://a.example/sse", "/messages?s=1", Some("https://a.example/messages?s=1")), ("https://a.example/x/sse?k=1", "m", Some("https://a.example/x/m")),
                             ("https://a.example", "/m", Some("https://a.example/m")), ("https://a.example/sse", "https://A.example/m", Some("https://A.example/m")),
                             ("https://a.example/sse", "https://b.example/m", None), ("https://a.example/sse", "http://a.example/m", None), ("https://a.example/sse", "https://a.example.evil.io/m", None)] {
            assert_eq!(onward(at, to).as_deref(), is, "{at} {to}");
        }
    }
}
