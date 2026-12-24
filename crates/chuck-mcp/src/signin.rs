//! Signing in to a server on the web, in the user's own browser (OAuth 2.1 with PKCE). The server says who signs people in
//! (RFC 9728, RFC 8414), Chuck makes itself known there (RFC 7591, or by the address of its own page), and what comes
//! back is caught on a port of this computer. What it gives is kept beside mcp.json, for its owner's eyes only.

use base64::Engine;
use chuck_model::net;
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Who Chuck is, for a service that looks clients up instead of listing them.
const ME: &str = "https://raw.githubusercontent.com/the-priest/ChuckNorris/main/docs/mcp-client.json";
/// The answer is caught here when it's free (a client somebody registered by hand names one address).
const PORT: u16 = 48227;
/// So long the user may take in the browser.
const PATIENCE: Duration = Duration::from_secs(600);

pub fn logins_path() -> PathBuf {
    chuck_store::settings::config_dir().join("mcp-logins.json")
}

/// What a server says when it lets nobody in: where it's told who signs people in, and what to ask there for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub at: Option<String>,
    pub scope: Option<String>,
    /// Somebody is signed in, and may not do this.
    pub more: bool,
}

impl Asked {
    /// Out of a `WWW-Authenticate`.
    pub fn from(head: &str) -> Asked {
        let of = |key: &str| {
            let low = head.to_ascii_lowercase();
            let at = low.match_indices(key).find(|(i, _)| {
                let before = low[..*i].chars().next_back();
                before.is_none_or(|c| c == ' ' || c == ',' || c == '\t') && low[i + key.len()..].trim_start().starts_with('=')
            })?.0 + key.len();
            let v = head[at..].trim_start().strip_prefix('=')?.trim_start();
            match v.strip_prefix('"') {
                Some(q) => q.split('"').next(),
                None => v.split([',', ' ']).next(),
            }.filter(|t| !t.is_empty()).map(String::from)
        };
        Asked { at: of("resource_metadata"), scope: of("scope"), more: of("error").as_deref() == Some("insufficient_scope") }
    }
}

/// What signing in gave.
#[derive(Clone, Debug, PartialEq)]
pub struct Login {
    pub access: String,
    refresh: Option<String>,
    /// When its time is up, in seconds since 1970.
    until: Option<u64>,
    scope: Option<String>,
    issuer: String,
    tokens_at: String,
    resource: String,
    client: String,
    secret: Option<String>,
    /// Its secret goes in the head, not in the form.
    basic: bool,
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Login {
    pub fn is_over(&self) -> bool {
        // (a minute early: the call takes a moment too)
        self.until.is_some_and(|u| now() + 60 >= u)
    }

    fn from(v: &Value) -> Option<Login> {
        let t = |k: &str| v.get(k).and_then(Value::as_str).filter(|t| !t.is_empty()).map(String::from);
        Some(Login { access: t("access")?, refresh: t("refresh"), until: v.get("until").and_then(Value::as_u64), scope: t("scope"), issuer: t("issuer").unwrap_or_default(),
                     tokens_at: t("tokens_at")?, resource: t("resource")?, client: t("client")?, secret: t("secret"), basic: v["basic"] == json!(true) })
    }

    fn as_json(&self) -> Value {
        json!({"access": self.access, "refresh": self.refresh, "until": self.until, "scope": self.scope, "issuer": self.issuer, "tokens_at": self.tokens_at,
               "resource": self.resource, "client": self.client, "secret": self.secret, "basic": self.basic})
    }
}

fn kept(path: &Path) -> Map<String, Value> {
    chuck_store::read_json(path).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

pub fn load(path: &Path, url: &str) -> Option<Login> {
    kept(path).get(url).and_then(Login::from)
}

fn put(path: &Path, url: &str, l: Option<&Login>) -> Result<(), String> {
    let mut all = kept(path);
    match l {
        Some(l) => drop(all.insert(url.into(), l.as_json())),
        None if all.remove(url).is_none() => return Ok(()),
        None => {}
    }
    let text = serde_json::to_string_pretty(&Value::Object(all)).unwrap_or_default();
    chuck_store::write_whole(path, text.as_bytes()).map_err(|e| format!("what signing in gave can't be kept: {e}"))
}

/// Sign out: forget what was given. -> whether there was anything
pub fn forget(path: &Path, url: &str) -> bool {
    let _held = chuck_store::hold(path);
    load(path, url).is_some() && put(path, url, None).is_ok()
}

/// A new pass in the place of one whose time is up. (Two Chucks may want it at once, and the paper to get one with is
/// good for a single time: the second takes what the first got.)
pub fn renewed(path: &Path, url: &str, had: &Login) -> Result<Login, String> {
    let _held = chuck_store::hold(path);
    if let Some(l) = load(path, url).filter(|l| l.access != had.access && !l.is_over()) {
        return Ok(l);
    }
    let paper = had.refresh.as_deref().ok_or("signing in again is needed")?;
    let mut form = vec![("grant_type", "refresh_token".to_string()), ("refresh_token", paper.into()), ("resource", had.resource.clone())];
    if let Some(s) = &had.scope {
        form.push(("scope", s.clone()));
    }
    let mut l = tokens(had, &form)?;
    l.refresh = l.refresh.or_else(|| had.refresh.clone());
    put(path, url, Some(&l))?;
    Ok(l)
}

fn agent(near: bool) -> ureq::Agent {
    let mut c = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).timeout_global(Some(Duration::from_secs(30)))
        .user_agent(concat!("chuck/", env!("CARGO_PKG_VERSION"))).tls_config(ureq::tls::TlsConfig::builder().root_certs(net::roots()).build());
    if near {
        c = c.proxy(None);
    }
    c.build().new_agent()
}

fn near(url: &str) -> bool {
    chuck_model::provider::is_near(url)
}

/// An address signing in may lead to: a guarded one, or one at home when the server itself is there.
fn safe(url: &str, server: &str) -> bool {
    crate::web::parts(url).is_some() && !url.contains(char::is_whitespace) && (url.starts_with("https://") || url.starts_with("http://") && near(url) && near(server))
}

fn read(mut r: net::Reply) -> (u16, Value, String) {
    let status = r.status().as_u16();
    let text = r.body_mut().with_config().limit(1 << 20).read_to_string().unwrap_or_default();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null), text)
}

fn get(url: &str, server: &str) -> Option<Value> {
    if !safe(url, server) {
        return None;
    }
    let a = agent(near(url));
    let r = net::follow(url, |u| a.get(u).header("accept", "application/json").call()).ok()?;
    let (status, v, _) = read(r);
    (status == 200 && v.is_object()).then_some(v)
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn dec(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = |x: u8| (x as char).to_digit(16);
        match b[i] {
            b'%' if i + 2 < b.len() && hex(b[i + 1]).is_some() && hex(b[i + 2]).is_some() => {
                out.push((hex(b[i + 1]).unwrap() * 16 + hex(b[i + 2]).unwrap()) as u8);
                i += 2;
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn chance() -> Result<String, String> {
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(|e| format!("/dev/urandom: {e}"))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b))
}

/// What it says of itself went wrong, out of an answer.
fn trouble(status: u16, v: &Value, text: &str) -> String {
    let said = v.get("error_description").or_else(|| v.get("message")).or_else(|| v.get("error")).and_then(Value::as_str).map(String::from)
        .unwrap_or_else(|| if text.trim_start().starts_with('<') { String::new() } else { text.chars().take(200).collect() });
    if said.trim().is_empty() { format!("HTTP {status}") } else { format!("{} (HTTP {status})", said.trim()) }
}

/// Ask for tokens as `who` with `form`.
fn tokens(who: &Login, form: &[(&str, String)]) -> Result<Login, String> {
    let mut body: Vec<String> = form.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect();
    let mut q = agent(near(&who.tokens_at)).post(&who.tokens_at).header("content-type", "application/x-www-form-urlencoded").header("accept", "application/json");
    match &who.secret {
        Some(s) if who.basic => {
            let pair = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", enc(&who.client), enc(s)));
            q = q.header("authorization", format!("Basic {pair}"));
        }
        s => {
            body.push(format!("client_id={}", enc(&who.client)));
            if let Some(s) = s {
                body.push(format!("client_secret={}", enc(s)));
            }
        }
    }
    let (status, v, text) = read(q.send(body.join("&")).map_err(|e| net::cause(&e))?);
    let Some(access) = v.get("access_token").and_then(Value::as_str).filter(|_| (200..300).contains(&status)) else {
        return Err(format!("it gave no pass: {}", trouble(status, &v, &text)));
    };
    let secs = v.get("expires_in").and_then(|e| e.as_u64().or_else(|| e.as_str()?.parse().ok()));
    let text = |k: &str| v.get(k).and_then(Value::as_str).filter(|t| !t.is_empty()).map(String::from);
    Ok(Login { access: access.into(), refresh: text("refresh_token"), until: secs.map(|s| now() + s), scope: text("scope").or_else(|| who.scope.clone()), ..who.clone() })
}

/// The papers of who signs people in for the server: (what they're signed in to, what to ask for, whose papers, the papers).
fn papers(url: &str, asked: &Asked) -> Result<(String, Option<String>, String, Value), String> {
    let (origin, rest) = crate::web::parts(url).ok_or("this is no address")?;
    let path = rest.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    let mut places = Vec::new();
    match &asked.at {
        Some(at) => places.push(at.clone()),
        None => {
            if !path.is_empty() {
                places.push(format!("{origin}/.well-known/oauth-protected-resource{path}"));
            }
            places.push(format!("{origin}/.well-known/oauth-protected-resource"));
        }
    }
    let about = places.iter().find_map(|p| get(p, url));
    let mine = format!("{origin}{path}");
    let resource = match about.as_ref().and_then(|a| a["resource"].as_str()) {
        // (papers of another server would get its pass for this one)
        Some(r) => {
            let (o, p) = crate::web::parts(r).ok_or("its papers name no address")?;
            let p = p.trim_end_matches('/');
            if !o.eq_ignore_ascii_case(origin) || !(path == p || path.starts_with(&format!("{p}/")) || p.is_empty()) {
                return Err(format!("its papers are those of another server ({r})"));
            }
            r.to_string()
        }
        None => mine,
    };
    let scopes = about.as_ref().and_then(|a| a["scopes_supported"].as_array()).map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "));
    // (servers from before there were such papers sign people in themselves)
    let issuers: Vec<String> = match about.as_ref().and_then(|a| a["authorization_servers"].as_array()) {
        Some(a) => a.iter().filter_map(Value::as_str).map(String::from).collect(),
        None => vec![origin.to_string()],
    };
    for issuer in &issuers {
        let Some((o, p)) = crate::web::parts(issuer) else { continue };
        let p = p.trim_end_matches('/');
        let at = if p.is_empty() { vec![format!("{o}/.well-known/oauth-authorization-server"), format!("{o}/.well-known/openid-configuration")] } else {
            vec![format!("{o}/.well-known/oauth-authorization-server{p}"), format!("{o}/.well-known/openid-configuration{p}"), format!("{o}{p}/.well-known/openid-configuration")]
        };
        // (whoever hands out papers in another's name isn't believed; a slash at the end is no other name)
        let same = |v: &Value| v["issuer"].as_str().is_some_and(|i| i.trim_end_matches('/') == issuer.trim_end_matches('/'));
        if let Some(v) = at.iter().find_map(|a| get(a, url).filter(|v| same(v))) {
            let own = v["issuer"].as_str().unwrap_or(issuer).to_string();
            return Ok((resource, asked.scope.clone().or(scopes), own, v));
        }
    }
    Err("it doesn't say where to sign in. If it takes a key, give it that instead".into())
}

/// Make Chuck known there. -> (its name there, its secret, the secret goes in the head)
fn known(v: &Value, url: &str, back: &str, scope: Option<&str>, client: Option<&(String, Option<String>)>) -> Result<(String, Option<String>, bool), String> {
    let can = |m: &str| v["token_endpoint_auth_methods_supported"].as_array().map(|a| a.iter().any(|x| x == m));
    // (who doesn't say how, means in the head)
    let basic = can("client_secret_post") != Some(true);
    if let Some((id, secret)) = client {
        return Ok((id.clone(), secret.clone(), basic));
    }
    let mut why = String::new();
    if let Some(at) = v["registration_endpoint"].as_str().filter(|a| safe(a, url)) {
        let mut me = json!({"client_name": "Chuck", "client_uri": "https://github.com/the-priest/ChuckNorris", "redirect_uris": [back], "grant_types": ["authorization_code", "refresh_token"],
                            "response_types": ["code"], "token_endpoint_auth_method": "none", "application_type": "native"});
        if let Some(s) = scope {
            me["scope"] = json!(s);
        }
        let r = agent(near(at)).post(at).header("content-type", "application/json").header("accept", "application/json").send(me.to_string()).map_err(|e| net::cause(&e))?;
        let (status, got, text) = read(r);
        if let Some(id) = got["client_id"].as_str().filter(|_| (200..300).contains(&status)) {
            let how = got["token_endpoint_auth_method"].as_str().unwrap_or("none");
            let secret = got["client_secret"].as_str().filter(|s| !s.is_empty() && how != "none").map(String::from);
            return Ok((id.into(), secret, how != "client_secret_post"));
        }
        why = format!(": {}", trouble(status, &got, &text));
    }
    if v["client_id_metadata_document_supported"] == json!(true) {
        return Ok((ME.into(), None, false));
    }
    Err(format!("it doesn't take programs it wasn't told of before{why}. Register Chuck there yourself, with http://127.0.0.1:{PORT}/callback as the address to come back to, \
        and put the clientId it gives (and the clientSecret) beside the url in mcp.json"))
}

/// What came back from the browser: the code, once it's sure to be the answer to what was asked.
fn code(query: &str, state: &str, issuer: &str, says_who: bool) -> Result<String, String> {
    let of = |k: &str| query.split('&').find_map(|p| p.split_once('=').filter(|(n, _)| *n == k)).map(|(_, v)| dec(v));
    if of("state").as_deref() != Some(state) {
        return Err("that isn't the answer to this sign-in".into());
    }
    match of("iss") {
        Some(i) if i != issuer => return Err("the answer comes from somebody else than was asked".into()),
        None if says_who => return Err("the answer doesn't say who it is from".into()),
        _ => {}
    }
    if let Some(e) = of("error") {
        return Err(match e.as_str() {
            "access_denied" => "it was refused in the browser".into(),
            _ => format!("signing in failed: {}", of("error_description").unwrap_or(e)),
        });
    }
    of("code").filter(|c| !c.is_empty()).ok_or_else(|| "no code came back".into())
}

/// One visit of the browser. -> what the address says, when it is the answer
fn visit(mut s: TcpStream) -> Option<String> {
    let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
    let mut head = Vec::new();
    let mut b = [0u8; 4096];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 64 << 10 {
        match s.read(&mut b) {
            Ok(n) if n > 0 => head.extend_from_slice(&b[..n]),
            _ => return None,
        }
    }
    let head = String::from_utf8_lossy(&head);
    let at = head.split_whitespace().nth(1).unwrap_or("");
    let answer = at.strip_prefix("/callback?").filter(|_| head.starts_with("GET ")).map(String::from);
    let (status, text) = match &answer {
        Some(q) if q.split('&').any(|p| p.starts_with("code=")) => ("200 OK", "<h1>You're signed in</h1><p>Chuck goes on by itself. You can close this page."),
        Some(_) => ("200 OK", "<h1>That didn't work</h1><p>Chuck says why. You can close this page."),
        None => ("404 Not Found", "<h1>Nothing here</h1>"),
    };
    let page = format!("<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Chuck</title><style>body{{font:17px/1.5 system-ui,sans-serif;\
        display:grid;place-content:center;min-height:90vh;margin:0;text-align:center;color-scheme:light dark}}h1{{font-size:26px;margin:0}}p{{margin:.4em;opacity:.7}}</style>{text}");
    let _ = write!(s, "HTTP/1.1 {status}\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nreferrer-policy: no-referrer\r\nconnection: close\r\n\r\n{page}", page.len());
    answer
}

/// How the user takes part.
pub struct Hands<'a> {
    /// Open this address in the browser, or show it.
    pub show: &'a dyn Fn(&str),
    /// The address the browser ended at, when the user gives it by hand (the browser is on another computer).
    pub typed: &'a dyn Fn() -> Option<String>,
    pub stop: &'a dyn Fn() -> bool,
}

/// Sign in to the server at `url`, and keep what it gives.
pub fn sign_in(path: &Path, url: &str, asked: &Asked, client: Option<&(String, Option<String>)>, hands: &Hands) -> Result<(), String> {
    let (resource, mut scope, issuer, v) = papers(url, asked)?;
    let at = |k: &str| v[k].as_str().filter(|a| safe(a, url)).map(String::from).ok_or_else(|| "it doesn't say where to sign in".to_string());
    let (doors, tokens_at) = (at("authorization_endpoint")?, at("token_endpoint")?);
    if !v["code_challenge_methods_supported"].as_array().is_some_and(|a| a.iter().any(|m| m == "S256")) {
        return Err("its sign-in isn't safe enough: it doesn't guard the answer on its way back (PKCE). If it takes a key, give it that instead".into());
    }
    // (what somebody was allowed before stays allowed)
    if let Some(old) = load(path, url).and_then(|l| l.scope).filter(|_| asked.more) {
        let mut all: Vec<String> = scope.unwrap_or_default().split_whitespace().map(String::from).collect();
        all.extend(old.split_whitespace().map(String::from));
        all.sort();
        all.dedup();
        scope = Some(all.join(" "));
    }
    if v["scopes_supported"].as_array().is_some_and(|a| a.iter().any(|s| s == "offline_access")) {
        scope = scope.map(|s| if s.split_whitespace().any(|x| x == "offline_access") { s } else { format!("{s} offline_access") });
    }
    let l = TcpListener::bind(("127.0.0.1", PORT)).or_else(|_| TcpListener::bind(("127.0.0.1", 0))).map_err(|e| format!("no port to catch the answer on: {e}"))?;
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    let back = format!("http://127.0.0.1:{}/callback", l.local_addr().map_err(|e| e.to_string())?.port());
    let (id, secret, basic) = known(&v, url, &back, scope.as_deref(), client)?;
    let (verifier, state) = (chance()?, chance()?);
    let challenge = {
        use sha2::Digest;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()))
    };
    let mut q = vec![("response_type", "code"), ("client_id", &id), ("redirect_uri", &back), ("state", &state), ("code_challenge", &challenge), ("code_challenge_method", "S256"),
                     ("resource", &resource)];
    if let Some(s) = scope.as_deref().filter(|s| !s.is_empty()) {
        q.push(("scope", s));
        if s.split_whitespace().any(|x| x == "offline_access") {
            q.push(("prompt", "consent"));
        }
    }
    let q = q.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect::<Vec<_>>().join("&");
    (hands.show)(&format!("{doors}{}{q}", if doors.contains('?') { '&' } else { '?' }));
    let (tx, rx) = std::sync::mpsc::channel();
    let begun = Instant::now();
    let says_who = v["authorization_response_iss_parameter_supported"] == json!(true);
    let code = loop {
        if (hands.stop)() {
            return Err("stopped".into());
        }
        if begun.elapsed() > PATIENCE {
            return Err("nobody signed in within ten minutes".into());
        }
        // (a browser opens lines ahead that it never uses: each has a thread of its own)
        while let Ok((s, _)) = l.accept() {
            let _ = s.set_nonblocking(false);
            let tx = tx.clone();
            std::thread::spawn(move || visit(s).map(|q| tx.send(q)));
        }
        let by_hand = (hands.typed)().and_then(|t| t.trim().split_once('?').map(|(_, q)| q.split('#').next().unwrap_or(q).to_string()));
        if let Some(q) = by_hand.or_else(|| rx.recv_timeout(Duration::from_millis(100)).ok()) {
            match code(&q, &state, &issuer, says_who) {
                Ok(c) => break c,
                // (somebody else's visit doesn't end ours)
                Err(e) if e.starts_with("that isn't") => continue,
                Err(e) => return Err(e),
            }
        }
    };
    let who = Login { access: String::new(), refresh: None, until: None, scope, issuer, tokens_at, resource: resource.clone(), client: id, secret, basic };
    let l = tokens(&who, &[("grant_type", "authorization_code".into()), ("code", code), ("redirect_uri", back), ("code_verifier", verifier), ("resource", resource)])?;
    let _held = chuck_store::hold(path);
    put(path, url, Some(&l))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_server_asks_for_is_read() {
        let a = Asked::from(r#"Bearer error="insufficient_scope", scope="files:read files:write", resource_metadata="https://a.example/.well-known/x", error_description="scope=no""#);
        assert_eq!(a, Asked { at: Some("https://a.example/.well-known/x".into()), scope: Some("files:read files:write".into()), more: true });
        assert_eq!(Asked::from("Bearer realm=x, resource_metadata=https://a.example/y"), Asked { at: Some("https://a.example/y".into()), ..Asked::default() });
        assert_eq!(Asked::from("Basic"), Asked::default());
    }

    #[test]
    fn only_the_answer_to_what_was_asked_counts() {
        let c = |q: &str, who: bool| code(q, "s1", "https://a.example/t", who);
        assert_eq!(c("code=a%2Fb&state=s1&iss=https%3A%2F%2Fa.example%2Ft", true).unwrap(), "a/b");
        assert_eq!(c("state=s1&code=x", false).unwrap(), "x");
        for (q, who, why) in [("code=x&state=s2", false, "isn't the answer"), ("code=x", false, "isn't the answer"), ("code=x&state=s1&iss=https://b.example", false, "somebody else"),
                              ("code=x&state=s1&iss=https://a.example/t/", false, "somebody else"), ("code=x&state=s1", true, "doesn't say who"), ("error=access_denied&state=s1", false, "refused in the browser"),
                              ("error=x&error_description=no+way&state=s1", false, "no way"), ("error=x&error_description=evil&state=s1&iss=https://b.example", false, "somebody else")] {
            assert!(c(q, who).unwrap_err().contains(why), "{q}");
        }
    }

    #[test]
    fn signing_in_never_leads_out_into_the_open() {
        let far = "https://mcp.example.com/mcp";
        assert!(safe("https://a.example/x", far) && safe("http://127.0.0.1:9/x", "http://127.0.0.1:8/mcp"));
        for bad in ["http://a.example/x", "http://127.0.0.1:9/x", "file:///etc/passwd", "javascript:alert(1)", "https://", "https://a b"] {
            assert!(!safe(bad, far), "{bad}");
        }
        assert_eq!((enc("a b/ü~"), dec("a+b%2F%C3%BC%7E%zz")), ("a%20b%2F%C3%BC~".into(), "a b/ü~%zz".into()));
    }
}
