//! The client against servers on the web, of all three generations of the protocol, with keys, with signing in, and with
//! everything that goes wrong on the way: a stand-in for each, on this computer, that looks at every word Chuck says.

use chuck_mcp::{Asked, Fail, Hands, Manager, Server, Spec, State};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
struct Req {
    method: String,
    path: String,
    heads: HashMap<String, String>,
    body: String,
}

impl Req {
    fn head(&self, n: &str) -> &str {
        self.heads.get(n).map_or("", String::as_str)
    }
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
    /// The JSON-RPC method asked for.
    fn asks(&self) -> String {
        self.json()["method"].as_str().unwrap_or("").to_string()
    }
    fn form(&self, k: &str) -> String {
        let q = if self.method == "GET" { self.path.split_once('?').map_or("", |p| p.1) } else { &self.body };
        q.split('&').find_map(|p| p.split_once('=').filter(|(n, _)| *n == k)).map(|(_, v)| unquote(v)).unwrap_or_default()
    }
}

fn unquote(s: &str) -> String {
    let mut out = Vec::new();
    let mut b = s.bytes();
    while let Some(c) = b.next() {
        match c {
            b'%' => out.push(u8::from_str_radix(&format!("{}{}", b.next().unwrap() as char, b.next().unwrap() as char), 16).unwrap()),
            b'+' => out.push(b' '),
            c => out.push(c),
        }
    }
    String::from_utf8(out).unwrap()
}

/// A web server that does what `with` says. -> its address, and all it was asked
fn site(with: impl Fn(&Req, &mut TcpStream) + Send + Sync + 'static) -> (String, Arc<Mutex<Vec<Req>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    let seen: Arc<Mutex<Vec<Req>>> = Arc::default();
    let (all, with) = (seen.clone(), Arc::new(with));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (all, with) = (all.clone(), with.clone());
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut first = String::new();
                if r.read_line(&mut first).unwrap_or(0) == 0 {
                    return;
                }
                let mut q = Req { method: first.split(' ').next().unwrap().into(), path: first.split(' ').nth(1).unwrap().into(), ..Req::default() };
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    let Some((k, v)) = h.trim_end().split_once(':') else { break };
                    q.heads.insert(k.to_lowercase(), v.trim().into());
                }
                let mut body = vec![0; q.head("content-length").parse().unwrap_or(0)];
                r.read_exact(&mut body).unwrap();
                q.body = String::from_utf8(body).unwrap();
                all.lock().unwrap().push(q.clone());
                let mut s = s;
                with(&q, &mut s);
                let _ = s.shutdown(std::net::Shutdown::Both);
            });
        }
    });
    (at, seen)
}

fn say(s: &mut TcpStream, status: &str, heads: &str, body: &str) {
    let _ = write!(s, "HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: {}\r\n{heads}\r\n{body}", body.len());
}

fn js(s: &mut TcpStream, status: &str, heads: &str, v: Value) {
    say(s, status, &format!("content-type: application/json\r\n{heads}"), &v.to_string());
}

/// A stream of events begins (and ends when the connection does).
fn stream(s: &mut TcpStream, heads: &str) {
    let _ = write!(s, "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-type: text/event-stream; charset=utf-8\r\n{heads}\r\n");
}

fn event(s: &mut TcpStream, head: &str, v: &Value) {
    let _ = write!(s, "{head}data: {v}\n\n");
    let _ = s.flush();
}

fn ok(id: &Value, r: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": r})
}

fn no(id: &Value, code: i64, m: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": m}})
}

fn text(t: &str) -> Value {
    json!({"content": [{"type": "text", "text": t}]})
}

fn tmp(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-mcpw-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn reach(url: &str, logins: &std::path::Path) -> Result<Server, Fail> {
    Server::begin("far", &Spec { url: url.into(), ..Spec::default() }, Arc::new(|| vec!["/home/me/p".into()]), logins.join("logins.json"))
}

const T: Duration = Duration::from_secs(20);

#[test]
fn the_newest_generation_needs_no_greeting() {
    let d = tmp("new");
    let turn = Arc::new(AtomicUsize::new(0));
    let t2 = turn.clone();
    let (at, seen) = site(move |q, s| {
        let (v, p) = (q.json(), q.json()["params"].clone());
        assert_eq!((q.method.as_str(), q.head("mcp-protocol-version"), q.head("accept")), ("POST", "2026-07-28", "application/json, text/event-stream"));
        assert_eq!((q.head("mcp-method"), &p["_meta"]["io.modelcontextprotocol/protocolVersion"]), (q.asks().as_str(), &json!("2026-07-28")));
        match q.asks().as_str() {
            "server/discover" => js(s, "200 OK", "", ok(&v["id"], json!({"resultType": "complete", "supportedVersions": ["2027-01-01", "2026-07-28"], "capabilities": {"tools": {}},
                "_meta": {"io.modelcontextprotocol/serverInfo": {"name": "new", "version": "3"}}}))),
            "tools/list" if p["cursor"] == "2" => js(s, "200 OK", "", ok(&v["id"], json!({"tools": [{"name": "wéird"}, {"name": "ask"}]}))),
            "tools/list" => {
                // (its tools change while it is used)
                let key = if t2.load(Ordering::SeqCst) == 0 { json!({"type": "string"}) } else { json!({"type": "string", "x-mcp-header": "Region"}) };
                js(s, "200 OK", "", ok(&v["id"], json!({"tools": [{"name": "sql", "inputSchema": {"properties": {"region": key, "q": {}}, "required": ["q"]}}], "nextCursor": "2"})))
            }
            "tools/call" if p["name"] == "sql" => {
                assert_eq!(q.head("mcp-name"), "sql");
                if q.head("mcp-param-region") != "=?base64?w7xz?=" {
                    t2.fetch_add(1, Ordering::SeqCst);
                    return js(s, "400 Bad Request", "", no(&v["id"], -32020, "Header mismatch"));
                }
                stream(s, "");
                event(s, "", &json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {}}));
                event(s, "event: message\n", &ok(&v["id"], json!({"resultType": "complete", "content": [{"type": "text", "text": "3 rows"}]})));
                std::thread::sleep(Duration::from_secs(5)); // (and doesn't hang up)
            }
            "tools/call" if p["requestState"] == "abc" => {
                assert_eq!(p["inputResponses"], json!({"where": {"roots": [{"name": "p", "uri": "file:///home/me/p"}]}}));
                js(s, "200 OK", "", ok(&v["id"], text("thanks")));
            }
            "tools/call" => js(s, "200 OK", "", ok(&v["id"], json!({"resultType": "input_required", "requestState": "abc", "inputRequests": {"where": {"method": "roots/list"}}}))),
            m => panic!("{m}"),
        }
    });
    let s = reach(&format!("{at}/mcp"), &d).unwrap();
    assert_eq!((s.info["version"].as_str(), s.tools().iter().map(|t| t.name.clone()).collect::<Vec<_>>()), (Some("3"), vec!["sql".to_string(), "ask".into()]));
    let t0 = Instant::now();
    assert_eq!(s.call("sql", json!({"q": "x", "region": "üs"}), T).unwrap().text, "3 rows");
    assert!(t0.elapsed() < Duration::from_secs(4), "an answer counts when it is there, not when the line is closed");
    assert_eq!(s.call("ask", json!({}), T).unwrap().text, "thanks");
    s.stop();
    assert!(!seen.lock().unwrap().iter().any(|q| q.asks() == "initialize" || q.method != "POST"));
}

#[test]
fn a_server_with_sessions_is_greeted_and_a_cut_line_taken_up_again() {
    let d = tmp("mid");
    let session = Arc::new(AtomicUsize::new(0));
    let (s2, answers): (_, Arc<Mutex<Vec<Value>>>) = (session.clone(), Arc::default());
    let a2 = answers.clone();
    let owed: Arc<Mutex<Value>> = Arc::default();
    let (at, seen) = site(move |q, s| {
        let v = q.json();
        let mine = format!("s{}", s2.load(Ordering::SeqCst));
        if q.method == "DELETE" {
            return say(s, "204 No Content", "", "");
        }
        if q.asks() == "initialize" {
            assert_eq!((v["params"]["protocolVersion"].as_str(), q.head("mcp-session-id")), (Some("2025-11-25"), ""));
            let n = s2.fetch_add(1, Ordering::SeqCst) + 1;
            stream(s, &format!("Mcp-Session-Id: s{n}\r\n"));
            return event(s, "", &ok(&v["id"], json!({"protocolVersion": "2025-06-18", "serverInfo": {"name": "mid", "version": "v2"}, "capabilities": {}})));
        }
        if q.head("mcp-session-id").is_empty() {
            // (word for word what the usual library answers)
            return js(s, "400 Bad Request", "", json!({"jsonrpc": "2.0", "error": {"code": -32000, "message": "Bad Request: No valid session ID provided"}, "id": null}));
        }
        if q.head("mcp-session-id") != mine {
            return js(s, "404 Not Found", "", json!({"jsonrpc": "2.0", "error": {"code": -32001, "message": "Session not found"}, "id": null}));
        }
        assert_eq!(q.head("mcp-protocol-version"), "2025-06-18");
        if q.method == "GET" {
            // the line that was cut goes on from there
            assert_eq!(q.head("last-event-id"), "e7");
            stream(s, "");
            return event(s, "id: e8\n", &owed.lock().unwrap());
        }
        match q.asks().as_str() {
            "" => {
                a2.lock().unwrap().push(v);
                say(s, "202 Accepted", "", "");
            }
            "tools/list" => js(s, "200 OK", "", ok(&v["id"], json!({"tools": [{"name": "echo", "annotations": {"readOnlyHint": true}}]}))),
            "tools/call" => {
                let t = v["params"]["arguments"]["text"].as_str().unwrap_or("").to_string();
                stream(s, "");
                let _ = write!(s, "id: e6\ndata:\n\n");
                event(s, "", &json!({"jsonrpc": "2.0", "id": "srv-1", "method": "ping"}));
                event(s, "", &json!({"jsonrpc": "2.0", "id": "srv-2", "method": "roots/list"}));
                if t == "cut" {
                    *owed.lock().unwrap() = ok(&v["id"], text("echo: cut"));
                    let _ = write!(s, "id: e7\nretry: 30\ndata:\n\n");
                } else if t == "cut off" {
                    let _ = write!(s, "data: {{\"jsonrpc\": \"2.0\", \"id\"");
                } else {
                    event(s, "", &ok(&v["id"], text(&format!("echo: {t}"))));
                }
            }
            m if m.starts_with("notifications/") => say(s, "202 Accepted", "", ""),
            m => panic!("{m}"),
        }
    });
    let s = reach(&format!("{at}/mcp"), &d).unwrap();
    assert_eq!((s.info["name"].as_str(), s.tools()[0].read_only), (Some("mid"), true));
    assert_eq!(s.call("echo", json!({"text": "hi"}), T).unwrap().text, "echo: hi");
    assert_eq!(s.call("echo", json!({"text": "cut"}), T).unwrap().text, "echo: cut");
    // it forgets us (it was started anew): begun again, and asked again
    session.fetch_add(5, Ordering::SeqCst);
    assert_eq!(s.call("echo", json!({"text": "back"}), T).unwrap().text, "echo: back");
    assert_eq!(s.call("echo", json!({"text": "cut off"}), T).unwrap_err().to_string(), "the connection was cut before the answer came");
    s.stop();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.iter().filter(|q| q.asks() == "initialize").count(), 2);
    assert_eq!(seen.iter().filter(|q| q.asks() == "notifications/initialized").count(), 2);
    assert_eq!(seen.last().unwrap().method, "DELETE", "it may forget us");
    let answers = answers.lock().unwrap();
    assert!(answers.iter().any(|a| *a == json!({"jsonrpc": "2.0", "id": "srv-1", "result": {}})) && answers.iter().any(|a| a["result"]["roots"][0]["uri"] == "file:///home/me/p"), "{answers:?}");
}

#[test]
fn the_oldest_kind_answers_on_one_line_held_open() {
    let d = tmp("old");
    let line: Arc<Mutex<Option<TcpStream>>> = Arc::default();
    let l2 = line.clone();
    let (at, _) = site(move |q, s| {
        if q.path == "/sse" && q.method == "GET" {
            stream(s, "");
            // (known before it is told where to write to: it does so at once)
            *l2.lock().unwrap() = s.try_clone().ok();
            let _ = write!(s, ": hello\n\nevent: endpoint\ndata: /messages?session=9\n\n");
            std::thread::sleep(Duration::from_secs(30));
            return;
        }
        if q.path == "/sse" {
            return say(s, "405 Method Not Allowed", "", "Method Not Allowed");
        }
        assert_eq!((q.path.as_str(), q.method.as_str()), ("/messages?session=9", "POST"));
        let v = q.json();
        say(s, "202 Accepted", "", "Accepted");
        let r = match q.asks().as_str() {
            "initialize" => json!({"protocolVersion": "2024-11-05", "serverInfo": {"name": "old"}}),
            "tools/list" => json!({"tools": [{"name": "now"}]}),
            "tools/call" if v["params"]["arguments"]["bye"] == true => {
                let _ = l2.lock().unwrap().take().unwrap().shutdown(std::net::Shutdown::Both);
                return;
            }
            "tools/call" => text("noon"),
            _ => return,
        };
        event(l2.lock().unwrap().as_mut().unwrap(), "event: message\n", &ok(&v["id"], r));
    });
    for sse in [false, true] {
        let s = Server::begin("far", &Spec { url: format!("{at}/sse"), sse, ..Spec::default() }, Arc::new(Vec::new), d.join("l")).unwrap();
        assert_eq!((s.info["name"].as_str(), s.call("now", json!({}), T).unwrap().text.as_str()), (Some("old"), "noon"));
        assert_eq!(s.call("now", json!({"bye": true}), T).unwrap_err().to_string(), "the connection to it was cut");
        assert!(!s.alive());
    }
}

#[test]
fn keys_go_along_and_what_goes_wrong_is_said_plainly() {
    let d = tmp("key");
    std::env::set_var("CHUCK_TEST_KEY", "k1");
    let (at, _) = site(|q, s| {
        let v = q.json();
        match (q.path.as_str(), q.head("authorization")) {
            ("/moved", _) => say(s, "308 Permanent Redirect", "location: https://new.example/mcp\r\n", ""),
            ("/page", _) => say(s, "200 OK", "content-type: text/html\r\n", "<!doctype html><h1>Welcome</h1>"),
            ("/none", _) => say(s, "404 Not Found", "content-type: text/html\r\n", "<h1>404</h1>"),
            ("/down", _) => js(s, "503 Service Unavailable", "", json!({"message": "back at noon"})),
            ("/newer", _) => js(s, "400 Bad Request", "", json!({"jsonrpc": "2.0", "id": v["id"], "error": {"code": -32022, "message": "Unsupported", "data": {"supported": ["2031-01-01"]}}})),
            (_, "Bearer k1") => match q.asks().as_str() {
                "server/discover" => js(s, "200 OK", "", ok(&v["id"], json!({"supportedVersions": ["2026-07-28"]}))),
                "tools/list" => js(s, "200 OK", "", ok(&v["id"], json!({"tools": [{"name": "slow"}]}))),
                _ => std::thread::sleep(Duration::from_secs(20)),
            },
            _ => js(s, "401 Unauthorized", "www-authenticate: Bearer\r\n", json!({"error": "invalid_token", "error_description": "no such key"})),
        }
    });
    let with = |path: &str, key: &str| Server::begin("far", &Spec { url: format!("{at}{path}"), headers: if key.is_empty() { Default::default() } else { [("Authorization".into(), key.into())].into() },
        ..Spec::default() }, Arc::new(Vec::new), d.join("l"));
    let s = with("/mcp", "Bearer ${CHUCK_TEST_KEY}").unwrap();
    let t0 = Instant::now();
    let e = s.call_until("slow", json!({}), T, &|| t0.elapsed() > Duration::from_millis(300)).unwrap_err();
    assert!(e.to_string() == "stopped" && t0.elapsed() < Duration::from_secs(2), "{e}");
    assert_eq!(s.call("slow", json!({}), Duration::from_millis(1000)).unwrap_err().to_string(), "no answer came within 1 seconds");
    for (path, key, is) in [("/mcp", "Bearer wrong", "it doesn't accept the key it was given (HTTP 401): no such key"), ("/mcp", "", "you have to sign in first"),
                            ("/mcp", "Bearer ${CHUCK_TEST_NONE}", "it needs ${CHUCK_TEST_NONE}, and that isn't set"), ("/moved", "", "it has moved to https://new.example/mcp: use that address"),
                            ("/none", "", "there is no MCP server at its address"), ("/down", "", "it is in trouble itself (HTTP 503): back at noon"),
                            ("/page", "", "it answered with something else than an answer: this may not be the address of an MCP server"),
                            ("/newer", "", "it speaks versions of the protocol that Chuck doesn't know (2031-01-01)")] {
        assert_eq!(with(path, key).unwrap_err().to_string(), is, "{path} {key}");
    }
    let gone = format!("http://{}", TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap());
    assert_eq!(reach(&gone, &d).unwrap_err(), Fail::Net("nothing answers at its address".into()));
    let open = Server::begin("far", &Spec { url: "http://mcp.example.com/mcp".into(), headers: [("X-Key".into(), "k".into())].into(), ..Spec::default() }, Arc::new(Vec::new), d.join("l"));
    assert!(open.unwrap_err().to_string().contains("everybody on the way could read your key"));
    assert!(reach("file:///etc/passwd", &d).unwrap_err().to_string().contains("no address"));
}

/// Follow the user's browser: sign in at `url`, and go where that sends it.
fn browse(url: &str) -> String {
    let get = |u: &str| {
        let (host, path) = u.strip_prefix("http://").unwrap().split_once('/').unwrap();
        let mut c = TcpStream::connect(host).unwrap();
        write!(c, "GET /{path} HTTP/1.1\r\nhost: {host}\r\n\r\n").unwrap();
        let mut t = String::new();
        c.read_to_string(&mut t).unwrap();
        t
    };
    let r = get(url);
    match r.lines().find_map(|l| l.strip_prefix("location: ")) {
        Some(to) => get(to),
        None => r,
    }
}

/// A server that wants its users to sign in, and who signs them in: `says` changes the latter's papers.
type Papers = fn(&mut Value);
/// What it was asked, and the pass it takes now.
type Guard = (String, Arc<Mutex<Vec<Req>>>, Arc<Mutex<String>>);

fn guarded(says: Papers, refresh: bool) -> Guard {
    let pass: Arc<Mutex<String>> = Arc::new(Mutex::new("nobody".into()));
    let (p2, asked): (_, Arc<Mutex<(String, String)>>) = (pass.clone(), Arc::default());
    let given = AtomicUsize::new(0);
    let (at, seen) = site(move |q, s| {
        let me = format!("http://{}", q.head("host"));
        match q.path.split('?').next().unwrap() {
            "/x/mcp" => {
                if q.head("authorization") != format!("Bearer {}", p2.lock().unwrap()) {
                    return say(s, "401 Unauthorized", &format!("www-authenticate: Bearer resource_metadata=\"{me}/papers\", scope=\"read write\"\r\n"), "");
                }
                let v = q.json();
                match q.asks().as_str() {
                    "server/discover" => js(s, "200 OK", "", ok(&v["id"], json!({"supportedVersions": ["2026-07-28"]}))),
                    "tools/list" => js(s, "200 OK", "", ok(&v["id"], json!({"tools": [{"name": "who"}]}))),
                    _ if v["params"]["arguments"]["all"] == true => say(s, "403 Forbidden", "www-authenticate: Bearer error=\"insufficient_scope\", scope=\"admin\"\r\n", ""),
                    _ => js(s, "200 OK", "", ok(&v["id"], text("you"))),
                }
            }
            "/papers" => js(s, "200 OK", "", json!({"resource": format!("{me}/x/mcp"), "authorization_servers": [format!("{me}/auth")]})),
            "/.well-known/openid-configuration/auth" => {
                let mut v = json!({"issuer": format!("{me}/auth"), "authorization_endpoint": format!("{me}/door"), "token_endpoint": format!("{me}/token"), "registration_endpoint": format!("{me}/register"),
                    "code_challenge_methods_supported": ["S256"], "scopes_supported": ["read", "offline_access"], "authorization_response_iss_parameter_supported": true});
                says(&mut v);
                js(s, "200 OK", "", v)
            }
            "/register" => {
                let v = q.json();
                assert_eq!((&v["client_name"], &v["application_type"], &v["token_endpoint_auth_method"], &v["scope"]), (&json!("Chuck"), &json!("native"), &json!("none"), &json!("read write offline_access")));
                assert!(v["redirect_uris"][0].as_str().unwrap().starts_with("http://127.0.0.1:"));
                js(s, "201 Created", "", json!({"client_id": "c 1", "redirect_uris": v["redirect_uris"]}));
            }
            "/door" => {
                for (k, v) in [("response_type", "code"), ("client_id", "c 1"), ("code_challenge_method", "S256"), ("scope", "read write offline_access"), ("resource", &format!("{me}/x/mcp"))] {
                    assert_eq!(q.form(k), v, "{k}");
                }
                *asked.lock().unwrap() = (q.form("code_challenge"), q.form("redirect_uri"));
                say(s, "302 Found", &format!("location: {}?code=c%2F1&state={}&iss={}\r\n", q.form("redirect_uri"), q.form("state"), format!("{me}/auth").replace(':', "%3A")), "");
            }
            "/token" => {
                assert_eq!((q.form("client_id"), q.form("resource")), ("c 1".to_string(), format!("{me}/x/mcp")));
                let n = given.fetch_add(1, Ordering::SeqCst) + 1;
                if q.form("grant_type") == "refresh_token" {
                    if q.form("refresh_token") != format!("r{}", n - 1) || !refresh {
                        return js(s, "400 Bad Request", "", json!({"error": "invalid_grant"}));
                    }
                } else {
                    use base64::Engine;
                    use sha2::Digest;
                    let (challenge, back) = asked.lock().unwrap().clone();
                    assert_eq!((q.form("code"), q.form("redirect_uri")), ("c/1".to_string(), back));
                    assert_eq!(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(q.form("code_verifier"))), challenge);
                }
                *p2.lock().unwrap() = format!("t{n}");
                js(s, "200 OK", "", json!({"access_token": format!("t{n}"), "token_type": "bearer", "expires_in": 3600, "refresh_token": format!("r{n}")}));
            }
            _ => say(s, "404 Not Found", "", ""),
        }
    });
    (at, seen, pass)
}

#[test]
fn the_user_signs_in_in_the_browser_and_stays_signed_in() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let d = tmp("sign");
    let (at, seen, pass) = guarded(|_| {}, true);
    let cfg = d.join("mcp.json");
    chuck_mcp::put(&cfg, "far", &chuck_mcp::typed(&format!("{at}/x/mcp")).unwrap()).unwrap();
    let m = Manager::new(cfg.clone());
    m.start_all();
    assert_eq!((m.status()[0].state, m.status()[0].signed_in), (State::SignIn, false));
    assert!(m.resolve("far.who", &json!({})).unwrap_err().contains("the user has to sign in to far first"));
    assert!(m.index(false, false, 50).contains("far (you have to sign in first)"));
    let page: Arc<Mutex<String>> = Arc::default();
    let p2 = page.clone();
    let show = move |u: &str| {
        let (u, p) = (u.to_string(), p2.clone());
        std::thread::spawn(move || *p.lock().unwrap() = browse(&u));
    };
    let s = m.sign_in("far", &Hands { show: &show, typed: &|| None, stop: &|| false }).unwrap();
    assert_eq!(s.call("who", json!({}), T).unwrap().text, "you");
    assert!(page.lock().unwrap().contains("You're signed in"));
    let logins = d.join("mcp-logins.json");
    #[cfg(unix)]
    assert_eq!(std::fs::metadata(&logins).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(m.status()[0].signed_in && m.status()[0].state == State::Running);
    // what may not be done with it is said, and asked for the next time
    assert!(matches!(s.call("who", json!({"all": true}), T).unwrap_err(), Fail::SignIn(Asked { more: true, .. })));
    // it is turned away: a new pass is got, nobody notices
    *pass.lock().unwrap() = "gone".into();
    assert_eq!(s.call("who", json!({}), T).unwrap().text, "you");
    // its time is up, and another Chuck renews it at the same moment: once is enough
    let old = std::fs::read_to_string(&logins).unwrap();
    std::fs::write(&logins, regex_until(&old)).unwrap();
    let others: Vec<Server> = (0..3).map(|_| Server::begin("far", &Spec { url: format!("{at}/x/mcp"), ..Spec::default() },
        Arc::new(Vec::new), logins.clone()).unwrap()).collect();
    assert_eq!(others.iter().map(|s| s.call("who", json!({}), T).unwrap().text).collect::<Vec<_>>(), ["you", "you", "you"]);
    let renewals = seen.lock().unwrap().iter().filter(|q| q.form("grant_type") == "refresh_token").count();
    assert_eq!(renewals, 2);
    // signed out: nothing is left of it
    assert!(m.sign_out("far") && !m.sign_out("far"));
    assert_eq!(m.status()[0].state, State::SignIn);
    assert!(!std::fs::read_to_string(&logins).unwrap().contains("access"));
}

/// (as Google's do) Everybody may see the tools; who calls one is asked who they are, and what is wrong stands in a whole answer
/// inside the refusal.
#[test]
fn one_that_shows_its_tools_to_everybody_wants_a_sign_in_when_one_is_used() {
    let d = tmp("open");
    let (at, _) = site(|q, s| {
        let v = q.json();
        match (q.asks().as_str(), q.path.as_str()) {
            ("server/discover", _) => js(s, "200 OK", "", ok(&v["id"], json!({"supportedVersions": ["2026-07-28"], "serverInfo": {"name": "g", "version": "ESF"}}))),
            ("tools/list", _) => js(s, "200 OK", "", ok(&v["id"], json!({"tools": [{"name": "look"}, {"name": "find"}]}))),
            (_, "/closed") => js(s, "403 Forbidden", "", ok(&v["id"], json!({"content": [{"type": "text", "text": "Permission denied on the service."}], "isError": true}))),
            _ => js(s, "401 Unauthorized", "www-authenticate: Bearer resource_metadata=\"https://g.example/papers\"\r\n", ok(&v["id"], json!({"content": [{"type": "text", "text": "who?"}], "isError": true}))),
        }
    });
    let cfg = d.join("mcp.json");
    for (n, p) in [("open", "/mcp"), ("closed", "/closed")] {
        chuck_mcp::put(&cfg, n, &chuck_mcp::typed(&format!("{at}{p}")).unwrap()).unwrap();
    }
    chuck_mcp::put(&cfg, "keyed", &Spec { headers: [("Authorization".into(), "Bearer k".into())].into(), ..chuck_mcp::typed(&format!("{at}/closed")).unwrap() }).unwrap();
    let m = Manager::new(cfg);
    m.start_all();
    let of = |n: &str| m.status().into_iter().find(|s| s.name == n).unwrap();
    assert_eq!((of("open").state, of("open").detail.as_str(), of("open").can_sign_in, of("keyed").can_sign_in), (State::Running, "2 tools", true, false));
    let call = |n: &str| m.resolve(&format!("{n}.look"), &json!({})).unwrap().0.call("look", json!({}), T).unwrap_err();
    assert_eq!(call("closed").to_string(), "it doesn't let this account do that (HTTP 403): Permission denied on the service.");
    assert_eq!(of("closed").state, State::Running);
    assert_eq!(call("open"), Fail::SignIn(Asked { at: Some("https://g.example/papers".into()), ..Asked::default() }));
    // it is there to be signed in to, and its tools are still known
    assert_eq!((of("open").state, of("open").detail.as_str(), m.tools_of("open").len()), (State::SignIn, "you have to sign in first", 2));
    let _ = std::fs::remove_dir_all(d);
}

/// The kept pass, as if its time were up.
fn regex_until(t: &str) -> String {
    t.lines().map(|l| if l.trim_start().starts_with("\"until\"") { "    \"until\": 5".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n")
}

#[test]
fn who_signs_people_in_has_to_be_who_it_says() {
    let tries: [(Papers, &str); 4] = [
        (|v| v["issuer"] = json!("https://honest.example"), "doesn't say where to sign in"),
        (|v| drop(v.as_object_mut().unwrap().remove("code_challenge_methods_supported")), "isn't safe enough"),
        (|v| v["authorization_endpoint"] = json!("file:///etc/passwd"), "doesn't say where to sign in"),
        (|v| drop(v.as_object_mut().unwrap().remove("registration_endpoint")), "Register Chuck there yourself"),
    ];
    for (i, (says, why)) in tries.into_iter().enumerate() {
        let d = tmp(&format!("bad{i}"));
        let (at, ..) = guarded(says, true);
        let m = Manager::new(d.join("mcp.json"));
        chuck_mcp::put(m.path(), "far", &chuck_mcp::typed(&format!("{at}/x/mcp")).unwrap()).unwrap();
        m.start_all();
        let e = m.sign_in("far", &Hands { show: &|u| panic!("{u}"), typed: &|| None, stop: &|| false }).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    // the browser is on another computer: the address it ended at is typed in; and a stop is a stop
    let d = tmp("hand");
    let (at, ..) = guarded(|_| {}, false);
    let m = Manager::new(d.join("mcp.json"));
    chuck_mcp::put(m.path(), "far", &chuck_mcp::typed(&format!("{at}/x/mcp")).unwrap()).unwrap();
    m.start_all();
    assert_eq!(m.sign_in("far", &Hands { show: &|_| {}, typed: &|| None, stop: &|| true }).unwrap_err(), "stopped");
    let ended: Arc<Mutex<Option<String>>> = Arc::default();
    let e2 = ended.clone();
    let show = move |u: &str| {
        let (host, path) = u.strip_prefix("http://").unwrap().split_once('/').unwrap();
        let mut c = TcpStream::connect(host).unwrap();
        write!(c, "GET /{path} HTTP/1.1\r\nhost: {host}\r\n\r\n").unwrap();
        let mut t = String::new();
        c.read_to_string(&mut t).unwrap();
        *e2.lock().unwrap() = t.lines().find_map(|l| l.strip_prefix("location: ")).map(String::from);
    };
    m.sign_in("far", &Hands { show: &show, typed: &|| ended.lock().unwrap().take(), stop: &|| false }).unwrap();
    assert_eq!(m.status()[0].state, State::Running);
}

/// It hangs up after each answer without saying so beforehand, as many small servers do: no message is ever sent down a line it is just closing.
#[test]
fn a_server_that_hangs_up_unannounced_is_heard_every_time() {
    let d = tmp("hangs-up");
    let (at, seen) = site(|q, s| {
        let v = q.json();
        let r = match q.asks().as_str() {
            "server/discover" => return js(s, "404 Not Found", "", json!({})),
            "initialize" => ok(&v["id"], json!({"protocolVersion": "2025-11-25", "capabilities": {"tools": {}}, "serverInfo": {"name": "curt", "version": "1"}})),
            "tools/list" => ok(&v["id"], json!({"tools": [{"name": "echo"}]})),
            "tools/call" => ok(&v["id"], text("said")),
            _ => json!({}),
        };
        let b = r.to_string();
        let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{b}", b.len());
        std::thread::sleep(Duration::from_millis(30));
    });
    let s = reach(&at, &d).unwrap();
    for n in 0..40 {
        assert_eq!(s.call("echo", json!({"n": n}), T).map(|r| r.text).map_err(|e| e.to_string()), Ok("said".to_string()), "call {n}");
    }
    assert_eq!(seen.lock().unwrap().iter().filter(|q| q.asks() == "tools/call").count(), 40, "and each is asked once");
    s.stop();
}
