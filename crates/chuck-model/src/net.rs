//! What every client shares: the connection, how a failure is read, and the
//! retry loop around one streamed reply.

use crate::provider::is_local;
use crate::{ModelError, Notice, Outcome, Sink};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::time::{Duration, Instant};

/// No reply is allowed to stream more than this (a runaway server).
pub const MAX_STREAM_BYTES: usize = 256 << 20;
/// Tries at one call before its error is handed on.
pub const ATTEMPTS: u32 = 3;

pub type Reply = ureq::http::Response<ureq::Body>;
/// A stream that broke: why, and what had arrived.
pub type StreamErr = Box<(ModelError, Option<Outcome>)>;

/// Whose word is taken for who a server is: the system's trust store (a
/// company's inspecting proxy lives there), and Mozilla's list only on a
/// machine that has none (a bare server, a phone's terminal).
pub fn roots() -> ureq::tls::RootCerts {
    use std::path::Path;
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let has = *HAS.get_or_init(|| {
        let full = |p: &Path| p.is_file() || std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some());
        ["SSL_CERT_FILE", "SSL_CERT_DIR"].iter().any(|v| std::env::var_os(v).is_some_and(|p| full(Path::new(&p))))
            || ["/etc/ssl/certs", "/etc/pki/tls/certs", "/etc/pki/ca-trust/extracted/pem", "/etc/ssl/cert.pem", "/etc/ca-certificates/extracted",
                "/usr/share/ca-certificates", "/data/data/com.termux/files/usr/etc/tls/cert.pem"].iter().any(|p| full(Path::new(p)))
    });
    if has { ureq::tls::RootCerts::PlatformVerifier } else { ureq::tls::RootCerts::WebPki }
}

pub fn agent(base: &str, stall: Duration) -> ureq::Agent {
    let mut cfg = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(stall.max(Duration::from_secs(1))))
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(roots()).build());
    if is_local(base) {
        cfg = cfg.proxy(None);
    }
    cfg.build().new_agent()
}

/// Ask `url`, and wherever it sends us on to. The agent asked mustn't do that
/// itself (`max_redirects(0)`): ureq takes a redirect whose long header comes
/// in two pieces (GitHub's does) for a whole one, and the rest for its body.
pub fn follow(url: &str, ask: impl Fn(&str) -> Result<Reply, ureq::Error>) -> Result<Reply, ureq::Error> {
    let mut at = url.to_string();
    for _ in 0..10 {
        let r = ask(&at)?;
        let on = r.headers().get("location").and_then(|l| l.to_str().ok()).filter(|_| r.status().is_redirection());
        let Some(on) = on.and_then(|l| onward(&at, l)) else { return Ok(r) };
        at = on;
    }
    Err(ureq::Error::TooManyRedirects)
}

/// Where a `Location` leads from `at`: never from a guarded address to an open one.
fn onward(at: &str, to: &str) -> Option<String> {
    let (scheme, rest) = at.split_once("://")?;
    let to = if to.contains("://") { to.to_string() } else if let Some(host) = to.strip_prefix("//") { format!("{scheme}://{host}") }
        else if to.starts_with('/') { format!("{scheme}://{}{to}", rest.split(['/', '?', '#']).next()?) } else { return None };
    (to.starts_with("https://") || scheme == "http" && to.starts_with("http://")).then_some(to)
}

pub fn net_err(e: ureq::Error) -> ModelError {
    match e {
        ureq::Error::Timeout(_) => ModelError::Timeout,
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::TimedOut
            || io.kind() == std::io::ErrorKind::WouldBlock => ModelError::Timeout,
        other => ModelError::Network(cause(&other)),
    }
}

/// What broke, in words: "io: Peer disconnected" tells nobody anything.
pub fn cause(e: &ureq::Error) -> String {
    use std::io::ErrorKind as K;
    const CUT: &str = "the connection was cut";
    const NOBODY: &str = "nothing answers at its address";
    const UNKNOWN: &str = "its address can't be found";
    match e {
        ureq::Error::HostNotFound => UNKNOWN.into(),
        ureq::Error::ConnectionFailed => NOBODY.into(),
        ureq::Error::Io(io) => match io.kind() {
            K::ConnectionRefused => NOBODY.into(),
            K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe | K::UnexpectedEof | K::NotConnected => CUT.into(),
            K::NetworkUnreachable | K::HostUnreachable | K::NetworkDown => "no way leads there from this computer".into(),
            _ => match io.to_string() {
                t if t.contains("lookup") || t.contains("resolve") => UNKNOWN.into(),
                t if t.to_lowercase().contains("disconnect") || t.contains("closed") => CUT.into(),
                t => t.split(" (os error").next().unwrap_or(&t).to_string(),
            },
        },
        ureq::Error::Timeout(_) => "no answer came in time".into(),
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => format!("no safe connection can be made ({})", e.to_string().trim_start_matches("rustls: ")),
        ureq::Error::BadUri(u) => format!("this is no address: {u}"),
        ureq::Error::ConnectProxyFailed(w) => format!("the proxy doesn't let it through: {w}"),
        ureq::Error::TooManyRedirects => "it only ever sends on to another address".into(),
        o => o.to_string(),
    }
}

/// A question whose answer is there at once or not at all (which models there
/// are): it doesn't get the minutes a reply may take.
pub fn short(q: ureq::RequestBuilder<ureq::typestate::WithoutBody>) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    q.config().timeout_global(Some(Duration::from_secs(10))).build()
}

/// A short question (a list, a picture): asked once more when the line broke,
/// as one kept open since the last question does when the service closed it.
pub fn once_more(ask: impl Fn() -> Result<Reply, ureq::Error>) -> Result<Reply, ModelError> {
    match ask().map_err(net_err) {
        Err(ModelError::Network(_)) => ask().map_err(net_err),
        r => r,
    }
}

/// Does this refusal say the conversation doesn't fit the model?
pub fn too_long(low: &str) -> bool {
    ["maximum context", "context length", "context_length", "prompt is too long", "context window", "too many tokens",
     "input is too long"].iter().any(|p| low.contains(p))
}

/// Does this refusal say the account has no money left?
fn broke(low: &str) -> bool {
    ["insufficient_quota", "insufficient balance", "insufficient credit", "balance is insufficient", "balance is not enough", "billing", "credit balance",
     "exceeded your current quota", "余额不足"].iter().any(|p| low.contains(p))
}

/// What a page (a gateway's, a login wall's) says in place of an answer: its title.
fn of_page(body: &str) -> Option<String> {
    let low = body.to_ascii_lowercase();
    if !low.trim_start().starts_with("<!doctype") && !low.contains("<html") {
        return None;
    }
    let from = low.find("<title")? + low[low.find("<title")?..].find('>')? + 1;
    let title = body.get(from..from + low[from..].find("</title")?)?.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(format!("it answered with a web page: “{title}”"))
}

/// A trouble told in the middle of a reply, or in place of one that began well: its number is a status, or the service's own
/// (SiliconFlow's have five digits: 50505 for one that is overloaded, 50603 for too many requests).
pub fn told_midway(d: &Value) -> Option<ModelError> {
    let e = d.get("error").filter(|e| !e.is_null()).or_else(|| Some(d).filter(|d| d.get("choices").is_none() && d["message"].is_string() && d.get("code").is_some()))?;
    let code = e["code"].as_u64().or(e["code"].as_str().and_then(|c| c.parse().ok())).unwrap_or(502);
    let status = match code { 100..=599 => code, 50_600..=50_699 => 429, 10_000..=49_999 => 403, 50_000..=59_999 => 503, _ => 502 };
    Some(status_err(status as u16, &d.to_string()))
}

pub fn status_err(status: u16, body: &str) -> ModelError {
    let parsed = serde_json::from_str::<Value>(body).ok();
    // Gemini wraps its error in a list
    let v = parsed.as_ref().map(|v| v.get(0).unwrap_or(v));
    let msg = v.and_then(|v| v.get("message").or_else(|| v.get("error").and_then(|e| e.get("message")))
            .or_else(|| v.get("error")))
        .and_then(|m| m.as_str().map(str::to_string))
        .or_else(|| of_page(body))
        .unwrap_or_else(|| body.trim().chars().take(300).collect());
    let low = body.to_lowercase();
    match status {
        // (SiliconFlow says so with a 403)
        400 | 401 | 403 if broke(&low) => ModelError::NoCredit(msg),
        401 => ModelError::Unauthorized,
        // a 403 is a bad key only where it says so: most are a model this account may not use, or a country
        403 if msg.is_empty() || ["api key", "api_key", "apikey", "invalid token", "invalid key", "credential"].iter().any(|p| low.contains(p)) =>
            ModelError::Unauthorized,
        403 => ModelError::Forbidden(msg),
        // some answer a bad key with 400
        400 if low.contains("api key not valid") || low.contains("api_key_invalid") || low.contains("invalid api key") =>
            ModelError::Unauthorized,
        // out of credit isn't "busy": waiting won't bring it back
        402 | 429 if status == 402 || broke(&low) => ModelError::NoCredit(msg),
        429 if low.contains("free-models-per-day") => ModelError::FreeUsedUp,
        429 => ModelError::RateLimited,
        413 => ModelError::TooLong(msg),
        400 | 422 if too_long(&low) => ModelError::TooLong(msg),
        _ => ModelError::Http { status, message: msg },
    }
}

/// The body of a refusal, as far as it's worth reading.
pub fn error_body(resp: Reply) -> String {
    let mut body = String::new();
    let _ = resp.into_body().into_reader().take(8192).read_to_string(&mut body);
    body
}

/// One call, tried again while its failure may pass. `send` makes the
/// request; `adapt` reads a refusal and changes what `send` asks for next
/// (true: ask again at once); `read` reads the reply as it streams.
pub fn run(sink: &mut dyn Sink, model: &str, mut send: impl FnMut() -> Result<Reply, ModelError>,
           mut adapt: impl FnMut(u16, &str, &mut dyn Sink) -> bool,
           read: impl Fn(Reply, &mut dyn Sink) -> Result<Outcome, StreamErr>) -> Result<Outcome, ModelError>
{
    let mut attempt = 0;
    loop {
        if sink.should_stop() {
            return Err(ModelError::Stopped);
        }
        let e = match send() {
            Ok(resp) if resp.status().as_u16() >= 400 => {
                let status = resp.status().as_u16();
                let body = error_body(resp);
                if adapt(status, &body, sink) {
                    continue;
                }
                status_err(status, &body)
            }
            Ok(resp) => match read(resp, sink) {
                Ok(mut out) => {
                    if out.model.is_empty() {
                        out.model = model.to_string();
                    }
                    return Ok(out);
                }
                Err(boxed) => {
                    let (e, partial) = *boxed;
                    if let Some(mut out) = partial.filter(|_| e != ModelError::Stopped) {
                        // text already reached the user: kept as a CUT reply (the agent continues it)
                        // rather than replayed and doubled
                        out.finish = Some("broken".into());
                        out.model = model.to_string();
                        return Ok(out);
                    }
                    e
                }
            },
            Err(e) => e,
        };
        attempt += 1;
        // (an account with money in it is now and then told it has none: asked once more before that is believed)
        let once_more = matches!(e, ModelError::NoCredit(_)) && attempt == 1;
        if !once_more && (!e.transient() || attempt >= ATTEMPTS) {
            return Err(e);
        }
        sink.notice(Notice::Retrying { attempt, why: e.why() });
        std::thread::sleep(Duration::from_millis(500 * attempt as u64));
    }
}

/// So much of a thought is worth keeping when the line breaks (what was only just begun is begun again).
pub const A_THOUGHT: usize = 2000;

/// What there is of a reply that broke off: its words, and its thoughts when it had come far.
pub fn so_far(out: Outcome) -> Option<Outcome> {
    (!out.text.is_empty() || !out.calls.is_empty() || out.reasoning.len() >= A_THOUGHT).then_some(out)
}

/// How long a silence may be: before the first word, and after it.
#[derive(Clone, Copy)]
pub struct Patience {
    pub first: Duration,
    pub then: Duration,
}

impl From<Duration> for Patience {
    fn from(d: Duration) -> Patience {
        Patience { first: d, then: d }
    }
}

/// The reply's lines, one at a time, checked for a stop and for silence.
/// `line` gets each non-empty one and says whether the reply is over.
/// Ok(false): the server closed the connection before it was.
pub fn each_line(resp: Reply, sink: &mut dyn Sink, stall: impl Into<Patience>,
                 mut line: impl FnMut(&str, &mut dyn Sink) -> Result<Said, ModelError>) -> Result<bool, ModelError>
{
    let mut lines = BufReader::new(resp.into_body().into_reader().take(MAX_STREAM_BYTES as u64));
    let (stall, mut heard, mut spoke) = (stall.into(), Instant::now(), false);
    let mut buf = Vec::new();
    loop {
        if sink.should_stop() {
            return Err(ModelError::Stopped);
        }
        buf.clear();
        match lines.read_until(b'\n', &mut buf) {
            Ok(0) => return Ok(false),
            Ok(_) => {}
            Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) =>
                return Err(ModelError::Timeout),
            Err(e) => return Err(ModelError::Network(e.to_string())),
        }
        // (a byte that isn't text costs a character, not the reply)
        let t = String::from_utf8_lossy(&buf);
        let t = t.trim().trim_start_matches('\u{feff}');
        if !t.is_empty() {
            match line(t, sink)? {
                Said::Words => (heard, spoke) = (Instant::now(), true),
                Said::Nothing => {}
                Said::End => {
                    // what's left is read on its own thread: a connection read to its end goes back to the
                    // agent's pool, so the next call skips a new TLS handshake; the reply never waits
                    let _ = std::thread::Builder::new().name("chuck-drain".into()).spawn(move || {
                        let _ = std::io::copy(&mut lines, &mut std::io::sink());
                    });
                    return Ok(true);
                }
            }
        }
        if heard.elapsed() > if spoke { stall.then } else { stall.first } {
            return Err(ModelError::Network(format!("the API sent nothing to read for {}s (it may be queueing the \
                request)", heard.elapsed().as_secs())));
        }
    }
}

/// The events of a stream, put together from its lines: as a rule one line is one event, and one event may stand on
/// many lines. A line that is no event and belongs to none arrived damaged. What it said is lost, and the reply without
/// it says something else (`rm -rf ~/old` of `rm -rf ~/old/cache`): it ends there, as one that was cut off.
#[derive(Default)]
pub struct Events {
    held: String,
}

impl Events {
    /// One more line, without its `data:`. Ok(None): no event yet, or a word that is none.
    pub fn add(&mut self, line: &str) -> Result<Option<Value>, ModelError> {
        const MOST: usize = 8 << 20;
        let lost = || ModelError::Network("a part of the reply arrived damaged".into());
        let alone = serde_json::from_str::<Value>(line).ok();
        if self.held.is_empty() {
            match alone {
                Some(v) => return Ok(Some(v).filter(|v| v.is_object())),
                // (some keep the line open with a word)
                None if !line.contains(['{', '}', '"']) => return Ok(None),
                None if !line.starts_with('{') => return Err(lost()),
                None => {}
            }
        } else if alone.is_some_and(|v| ["choices", "error", "type", "message", "done"].iter().any(|k| v.get(k).is_some())) || self.held.len() + line.len() > MOST {
            return Err(lost());
        }
        self.held.push_str(line);
        self.held.push('\n');
        let whole = if line.ends_with('}') { serde_json::from_str::<Value>(&self.held).ok() } else { None };
        if whole.is_some() {
            self.held.clear();
        }
        Ok(whole)
    }

    /// In the middle of one?
    pub fn open(&self) -> bool {
        !self.held.is_empty()
    }
}

/// How a reply ended, as a service puts it. Many have words of their own.
pub enum Ended {
    /// It says nothing about that ("" or "null", which some write under every piece).
    No,
    Whole,
    /// It would have gone on: its limit was reached.
    Limit,
    /// Something went wrong with it: out of machines, taken off, stopped by a filter.
    Broken,
}

pub fn ended(why: &str) -> Ended {
    let w = why.trim().to_ascii_lowercase();
    let has = |of: &[&str]| of.iter().any(|x| w.contains(x));
    if w.is_empty() || w == "null" || w == "none" {
        Ended::No
    } else if has(&["length", "max_token", "token_limit", "context_window"]) {
        Ended::Limit
    } else if has(&["insufficient", "abort", "error", "cancel", "timeout", "timed", "overload", "interrupt", "fail", "filter", "safety", "recitation", "blocked", "prohibited"]) {
        Ended::Broken
    } else {
        Ended::Whole
    }
}

/// What one line of a stream was.
pub enum Said {
    Words,
    Nothing,
    End,
}

/// A NUL in what a model streams can't be shown or stored as text: it never
/// gets further.
pub fn no_nul(s: &str) -> String {
    if s.contains('\0') { s.replace('\0', "") } else { s.to_string() }
}

/// An OpenAI-style message's content: its text, and its pictures as
/// (media type, base64).
pub fn parts(content: &Value) -> (String, Vec<(String, String)>) {
    if let Some(s) = content.as_str() {
        return (s.to_string(), Vec::new());
    }
    let (mut text, mut pics) = (String::new(), Vec::new());
    for p in content.as_array().into_iter().flatten() {
        if let Some(t) = p.get("text").and_then(Value::as_str) {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(t);
        } else if let Some((head, data)) = p.pointer("/image_url/url").and_then(Value::as_str)
            .and_then(|u| u.strip_prefix("data:")).and_then(|u| u.split_once(";base64,"))
        {
            pics.push((head.to_string(), data.to_string()));
        }
    }
    (text, pics)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn what_is_given_away_is_used_up_for_today() {
        let day = r#"{"error":{"message":"Rate limit exceeded: free-models-per-day. Add 10 credits to unlock 1000 free model requests per day","code":429}}"#;
        let e = status_err(429, day);
        assert!(e == ModelError::FreeUsedUp && !e.transient() && e.to_string().contains("tomorrow"), "{e:?}");
        assert_eq!(told_midway(&serde_json::from_str(day).unwrap()), Some(ModelError::FreeUsedUp));
        // too many in a minute, or one that is crowded: waiting helps
        assert_eq!(status_err(429, &day.replace("per-day", "per-min")), ModelError::RateLimited);
        assert_eq!(status_err(429, r#"{"error":{"message":"z-ai/glm-5.3:free is temporarily rate-limited upstream"}}"#), ModelError::RateLimited);
    }

    #[test]
    fn a_redirect_that_comes_in_pieces_is_followed() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut line = String::new();
                let mut r = BufReader::new(s.try_clone().unwrap());
                r.read_line(&mut line).unwrap();
                let mut rest = String::new();
                while r.read_line(&mut rest).is_ok_and(|n| n > 2) {}
                if line.starts_with("GET /here") {
                    let _ = s.write_all(b"HTTP/1.1 302 Found\r\nConnection: close\r\nTransfer-Encoding: chunked\r\nLocation: /there\r\nX-Long: a");
                    let _ = s.flush();
                    std::thread::sleep(Duration::from_millis(120));
                    let _ = s.write_all(b"bc\r\nX-More: d\r\n\r\n0\r\n\r\n");
                } else {
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 5\r\n\r\nhello");
                }
            }
        });
        let a = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).proxy(None).build().new_agent();
        let mut r = follow(&format!("{at}/here"), |u| a.get(u).call()).unwrap();
        assert_eq!((r.status().as_u16(), r.body_mut().read_to_string().unwrap().as_str()), (200, "hello"));
    }

    #[test]
    fn a_redirect_leads_on_and_never_out_into_the_open() {
        let on = |l: &str| onward("https://a.example/x/y?z", l);
        assert_eq!(on("https://b.example/q").as_deref(), Some("https://b.example/q"));
        assert_eq!(on("/q").as_deref(), Some("https://a.example/q"));
        assert_eq!(on("//b.example/q").as_deref(), Some("https://b.example/q"));
        assert_eq!((on("http://b.example/q"), on("file:///etc/passwd")), (None, None));
        assert_eq!(onward("http://a.example", "http://b.example/").as_deref(), Some("http://b.example/"));
    }
}
