//! A Model Context Protocol client: more tools for Chuck, from servers that run on this computer or on the web.
//!
//! MCP is how the agent ecosystem ships tools (GitHub, databases, calendars, issue trackers…). Which servers there are
//! stands in `~/.config/chucknorris/mcp.json`, in the form every program that uses MCP has:
//!
//! ```json
//! {"mcpServers": {"github": {"command": "npx", "args": ["-y", "@modelcontextprotocol/server-github"],
//!                            "env": {"GITHUB_TOKEN": "${GITHUB_TOKEN}"}},
//!                 "linear": {"url": "https://mcp.linear.app/mcp"}}}
//! ```
//!
//! Chuck's own keys: `"disabled": true` switches a server off; `"trust": true` lets its tools that change things run
//! without asking (see `Tool::needs_yes`).
//!
//! `config` reads and changes that file, `pipe` is a server that is a program, `web` one that is an address, `signin`
//! gets the user signed in there. What is said is the same everywhere: tools/list (paginated), tools/call (text, image,
//! resource and structured content), and the server's own ping and roots/list. Two generations of the protocol are
//! spoken: the one that begins with `initialize`, and the one since 2026-07-28 in which nothing is begun.
//!
//! Every server that is a program runs in its own session and process group, is killed if Chuck dies, and is ended with
//! everything else when Chuck quits.

mod config;
mod pipe;
mod signin;
mod web;

pub use config::{all, config_path, each_mut, elsewhere, filled, load_config, name_for, name_of, name_ok, put, put_off, remove, spec, switch, trust, typed, Known, Service, SERVICES};
pub use pipe::which;
pub use signin::{Asked, Hands};

use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The newest of the generation that begins with a handshake, and the one that needs none.
pub const PROTOCOL: &str = "2025-11-25";
pub const MODERN: &str = "2026-07-28";
pub const CALL_TIMEOUT: Duration = Duration::from_secs(120);
pub const START_TIMEOUT: Duration = Duration::from_secs(45);
const MAX_TOOLS: usize = 500;

/// One server as configured.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Spec {
    /// A program and what it gets…
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub cwd: Option<PathBuf>,
    /// …or an address, and what goes along with every message to it.
    pub url: String,
    pub headers: BTreeMap<String, String>,
    /// It is said to be of the oldest kind on the web.
    pub sse: bool,
    /// Who Chuck is there, when somebody registered it by hand: (its name, its secret).
    pub client: Option<(String, Option<String>)>,
    /// Its tools that change things may run without the user's yes.
    pub trust: bool,
}

/// Why something came to nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// The server says so.
    Rpc { code: i64, message: String, data: Value },
    /// It answered with a status that isn't an answer, and what stood in it.
    Status(u16, String),
    /// Nobody gets in without signing in.
    SignIn(Asked),
    /// It has forgotten that we had begun.
    Lost,
    /// Nothing was heard from it.
    Net(String),
    Other(String),
}

impl Fail {
    pub(crate) fn rpc(e: &Value) -> Fail {
        Fail::Rpc { code: e.get("code").and_then(|c| c.as_i64()).unwrap_or(0), message: e.get("message").and_then(Value::as_str).unwrap_or("it says no").chars().take(2000).collect(),
                    data: e.get("data").cloned().unwrap_or(Value::Null) }
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let with = |f: &mut std::fmt::Formatter, what: &str, said: &str| if said.is_empty() { write!(f, "{what}") } else { write!(f, "{what}: {said}") };
        match self {
            Fail::Rpc { code: 0 | -32022, message, .. } => write!(f, "{message}"),
            Fail::Rpc { code, message, .. } => write!(f, "{message} ({code})"),
            Fail::Status(401, said) => with(f, "it doesn't accept the key it was given (HTTP 401)", said),
            Fail::Status(403, said) => with(f, "it doesn't let this account do that (HTTP 403)", said),
            Fail::Status(404 | 405 | 410, said) => with(f, "there is no MCP server at its address", said),
            Fail::Status(429, said) => with(f, "it gets too many questions just now (HTTP 429)", said),
            Fail::Status(s @ 500..=599, said) => with(f, &format!("it is in trouble itself (HTTP {s})"), said),
            Fail::Status(s, said) => with(f, &format!("it refuses (HTTP {s})"), said),
            Fail::SignIn(a) if a.more => write!(f, "the account that is signed in may not do that: signing in again asks for more"),
            Fail::SignIn(_) => write!(f, "you have to sign in first"),
            Fail::Lost => write!(f, "it has forgotten this conversation"),
            Fail::Net(e) | Fail::Other(e) => write!(f, "{e}"),
        }
    }
}

/// A server's tool, made safe to put in a prompt.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub description: String,
    /// Argument names, those it can't do without first, and which those are.
    pub props: Vec<String>,
    pub required: Vec<String>,
    /// What an argument is, where it's something else than text.
    kinds: BTreeMap<String, String>,
    /// All it says of its arguments.
    schema: Value,
    /// Arguments a server on the web wants to see in the head of the message too: (where in them, under what name).
    heads: Vec<(Vec<String>, String)>,
    /// The server says it only reads (annotations.readOnlyHint).
    pub read_only: bool,
    /// It may destroy or overwrite things. The protocol's default when a
    /// tool doesn't say: true.
    pub destructive: bool,
    /// Its server says outright that it destroys (`destructiveHint: true`).
    pub says_so: bool,
}

/// What an argument is, in a word or two; "" for text.
fn kind(s: &Value) -> String {
    let all = |v: &Value| v.as_array().map(|a| a.iter().map(|x| x.as_str().map_or_else(|| x.to_string(), String::from)).collect::<Vec<_>>());
    if let Some(o) = s.get("enum").and_then(all).filter(|o| !o.is_empty()) {
        let t = o.join("|");
        return if o.len() <= 8 && t.len() <= 70 { t } else { format!("{}|…", o.iter().take(3).cloned().collect::<Vec<_>>().join("|")) };
    }
    if let Some(c) = s.get("const") {
        return c.as_str().map_or_else(|| c.to_string(), String::from);
    }
    for k in ["anyOf", "oneOf"] {
        if let Some(a) = s.get(k).and_then(Value::as_array) {
            let mut ks: Vec<String> = a.iter().filter(|x| x["type"] != "null").map(|x| match kind(x) { t if t.is_empty() => "text".into(), t => t }).collect();
            ks.dedup();
            return match ks.join("|") { t if t == "text" || t.len() > 70 => String::new(), t => t };
        }
    }
    let one = |t: &str| match t {
        "string" | "null" => String::new(),
        "integer" => "whole number".into(),
        "boolean" => "true|false".into(),
        "array" => match s.get("items").map(kind) {
            Some(t) if !t.is_empty() => format!("list of {t}"),
            _ => "list".into(),
        },
        "object" => "object".into(),
        t => t.chars().filter(|c| c.is_ascii_alphanumeric()).take(20).collect(),
    };
    match s.get("type") {
        Some(Value::String(t)) => one(t),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).find(|t| *t != "null").map(one).unwrap_or_default(),
        _ if s.get("properties").is_some() => "object".into(),
        _ => String::new(),
    }
}

/// One line, however it was written.
fn line(t: &str, most: usize) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > most { t.chars().take(most).chain(['…']).collect() } else { t }
}

/// The arguments a schema tells of, a line each, and what is in them.
fn told(schema: &Value, deep: usize, out: &mut String) {
    let must: Vec<&str> = schema.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    for (k, p) in schema.get("properties").and_then(Value::as_object).into_iter().flatten().take(60) {
        let mut about: Vec<String> = Vec::new();
        about.push(match kind(p) { t if t.is_empty() => "text".into(), t => t });
        about.push(if must.contains(&k.as_str()) { "needed" } else { "may be left out" }.into());
        for (key, word) in [("format", "as"), ("minimum", "from"), ("maximum", "to"), ("default", "else"), ("pattern", "like")] {
            if let Some(v) = p.get(key).filter(|v| !v.is_null()) {
                about.push(format!("{word} {}", line(&v.as_str().map_or_else(|| v.to_string(), String::from), 60)));
            }
        }
        let d = p.get("description").and_then(Value::as_str).map(|d| format!(": {}", line(d, 300))).unwrap_or_default();
        out.push_str(&format!("{}- {} ({}){d}\n", "  ".repeat(deep), line(k, 60), about.join(", ")));
        if deep < 3 && out.len() < 12_000 {
            told(p, deep + 1, out);
            if let Some(i) = p.get("items") {
                told(i, deep + 1, out);
            }
        }
    }
}

/// Where a schema wants an argument in the head of the message. None: it says so in a way that isn't allowed.
fn in_head(schema: &Value) -> Option<Vec<(Vec<String>, String)>> {
    fn walk(s: &Value, at: &mut Vec<String>, out: &mut Vec<(Vec<String>, String)>) -> bool {
        for (k, p) in s.get("properties").and_then(Value::as_object).into_iter().flatten() {
            at.push(k.clone());
            if let Some(h) = p.get("x-mcp-header") {
                let simple = matches!(p.get("type").and_then(Value::as_str), Some("string" | "integer" | "boolean"));
                match h.as_str() {
                    Some(n) if simple && !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
                        && !out.iter().any(|(_, o)| o.eq_ignore_ascii_case(n)) => out.push((at.clone(), n.into())),
                    _ => return false,
                }
            }
            if at.len() < 12 && !walk(p, at, out) {
                return false;
            }
            at.pop();
        }
        true
    }
    let mut out = Vec::new();
    walk(schema, &mut Vec::new(), &mut out).then_some(out)
}

impl Tool {
    /// From a tools/list entry; None for a malformed one (it is dropped,
    /// not allowed to break every prompt).
    pub fn from_json(t: &Value) -> Option<Tool> {
        let name = t.get("name")?.as_str()?.trim();
        if !name_ok(name) {
            return None;
        }
        let description = line(t.get("description").and_then(Value::as_str).or_else(|| t.get("title").and_then(Value::as_str)).unwrap_or(""), 400);
        let schema = t.get("inputSchema").cloned().unwrap_or(Value::Null);
        let all = schema.get("properties").and_then(Value::as_object);
        let required: Vec<String> = schema.get("required").and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).filter(|r| name_ok(r) && all.is_some_and(|m| m.contains_key(*r))).map(String::from).collect()).unwrap_or_default();
        let mut props = required.clone();
        props.extend(all.into_iter().flat_map(|m| m.keys()).filter(|k| name_ok(k) && !required.contains(k)).take(30usize.saturating_sub(required.len())).cloned());
        let kinds = props.iter().filter_map(|p| Some((p.clone(), Some(kind(&schema["properties"][p])).filter(|k| !k.is_empty())?))).collect();
        let heads = in_head(&schema)?;
        let ann = t.get("annotations");
        let hint = |k: &str| ann.and_then(|a| a.get(k)).and_then(Value::as_bool);
        let read_only = hint("readOnlyHint") == Some(true);
        let destructive = !read_only && hint("destructiveHint") != Some(false);
        let says_so = destructive && hint("destructiveHint") == Some(true);
        Some(Tool { name: name.to_string(), description, props, required, kinds, schema, heads, read_only, destructive, says_so })
    }

    /// `name(req, opt?: whole number)`
    pub fn signature(&self) -> String {
        let args: Vec<String> = self.props.iter().map(|p| {
            let opt = if self.required.contains(p) { "" } else { "?" };
            format!("{p}{opt}{}", self.kinds.get(p).map(|k| format!(": {k}")).unwrap_or_default())
        }).collect();
        format!("{}({})", self.name, args.join(", "))
    }

    /// Everything there is to know before calling it.
    pub fn explained(&self, server: &str) -> String {
        let mut out = format!("{server}.{}", self.signature());
        if !self.description.is_empty() {
            out.push_str(&format!("\n{}", self.description));
        }
        let mut args = String::new();
        told(&self.schema, 0, &mut args);
        if !args.is_empty() {
            out.push_str(&format!("\nIts arguments:\n{}", args.trim_end()));
        }
        out
    }

    /// Whether the user must say yes before it runs. `full`: with Full access only what its own server calls destructive
    /// is asked about.
    pub fn needs_yes(&self, trusted: bool, full: bool) -> bool {
        !trusted && if full { self.says_so } else { self.destructive }
    }

    /// What it is for, to be read by a person: its description is written for an AI, and often long.
    pub fn short(&self) -> String {
        let t = self.description.split(" **").next().unwrap_or("").replace(['*', '`'], "");
        let t = t.trim();
        // (whole sentences, as many as fit in two or three lines)
        let end = t.match_indices(". ").map(|(i, _)| i + 1).filter(|i| *i <= 220).last();
        match end {
            _ if t.chars().count() <= 220 => t.into(),
            Some(i) => t[..i].into(),
            None => {
                let l = line(t, 200);
                l.rsplit_once(' ').map_or(l.clone(), |(whole, _)| format!("{}…", whole.trim_end_matches([',', ';', ':'])))
            }
        }
    }

    /// What it does with things, in a few words.
    pub fn does(&self) -> &'static str {
        if self.read_only { "only reads" } else if self.says_so { "may destroy things" } else if self.destructive { "may change things" } else { "adds things" }
    }
}

/// What a tool call returned.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Reply {
    pub ok: bool,
    pub text: String,
    /// (mime type, base64)
    pub images: Vec<(String, String)>,
}

pub type Roots = Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>;

/// Where everything a server says arrives, however it comes: answers go to who waits for them, and what it asks itself
/// is answered.
pub(crate) struct Ear {
    pending: Mutex<HashMap<u64, Sender<Result<Value, Fail>>>>,
    /// Why nothing more will be heard.
    over: Mutex<Option<String>>,
    roots: Roots,
    /// Its tools aren't those any more that it listed.
    changed: AtomicBool,
}

impl Ear {
    fn new(roots: Roots) -> Arc<Ear> {
        Arc::new(Ear { pending: Mutex::default(), over: Mutex::default(), roots, changed: AtomicBool::new(false) })
    }

    fn pending(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Sender<Result<Value, Fail>>>> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn places(&self) -> Value {
        json!({"roots": (self.roots)().iter().map(|r| json!({
            "uri": format!("file://{}", r.display()),
            "name": r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| r.display().to_string()),
        })).collect::<Vec<_>>()})
    }

    /// One message. -> what to answer, when it is a question
    pub fn hear(&self, msg: Value) -> Option<Value> {
        let id = msg.get("id").filter(|i| i.is_number() || i.is_string());
        if let Some(method) = msg.get("method").and_then(Value::as_str) {
            if method == "notifications/tools/list_changed" {
                self.changed.store(true, Ordering::SeqCst);
            }
            let (key, v) = match method {
                "ping" => ("result", json!({})),
                "roots/list" => ("result", self.places()),
                m => ("error", json!({"code": -32601, "message": format!("Chuck doesn't support {m}")})),
            };
            return id.map(|id| json!({"jsonrpc": "2.0", "id": id, key: v}));
        }
        // (some write the number they were given as text, or with a point)
        let n = id.and_then(|i| i.as_u64().or_else(|| i.as_f64().map(|f| f as u64)).or_else(|| i.as_str()?.parse().ok()));
        if let Some(n) = n {
            self.settle(n, match msg.get("error").filter(|e| !e.is_null()) {
                Some(e) => Err(Fail::rpc(e)),
                None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
            });
        }
        None
    }

    /// That is the answer to `id`, unless there was one before.
    pub fn settle(&self, id: u64, r: Result<Value, Fail>) {
        let tx = self.pending().remove(&id);
        if let Some(tx) = tx {
            let _ = tx.send(r);
        }
    }

    pub fn waits(&self, id: u64) -> bool {
        self.pending().contains_key(&id)
    }

    pub fn alive(&self) -> bool {
        self.over.lock().unwrap_or_else(|e| e.into_inner()).is_none()
    }

    fn why(&self) -> Option<String> {
        self.over.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Nothing more comes: whoever waits hears that.
    pub fn gone(&self, why: &str) {
        self.over.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| why.into());
        for (_, tx) in self.pending().drain() {
            let _ = tx.send(Err(Fail::Other(why.into())));
        }
    }
}

enum Way {
    Pipe(pipe::Pipe),
    Web(Arc<web::Web>),
}

/// One server that is there to be asked.
pub struct Server {
    pub name: String,
    pub spec: Spec,
    tools: Mutex<Vec<Tool>>,
    /// serverInfo from the handshake.
    pub info: Value,
    /// Nothing was begun with it: each message says all it needs.
    modern: bool,
    way: Way,
    ear: Arc<Ear>,
    next: AtomicU64,
    /// It shows its tools, and turned a call away until the user signs in (or signs in for more): what it said to that.
    wants: Mutex<Option<Asked>>,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Server").field("name", &self.name).field("tools", &self.tools().len()).field("alive", &self.alive()).finish()
    }
}

fn me() -> Value {
    json!({"name": "chuck", "version": env!("CARGO_PKG_VERSION")})
}

impl Server {
    /// Start `spec`, or reach it, and learn its tools. `roots`: the folders the server may be told about.
    pub fn start(name: &str, spec: &Spec, roots: Roots) -> Result<Server, Fail> {
        Server::begin(name, spec, roots, signin::logins_path())
    }

    /// The same, with what signing in gave kept at `logins`.
    pub fn begin(name: &str, spec: &Spec, roots: Roots, logins: PathBuf) -> Result<Server, Fail> {
        let full = spec.filled().map_err(Fail::Other)?;
        let ear = Ear::new(roots);
        let way = if full.url.is_empty() { Way::Pipe(pipe::Pipe::start(name, &full, ear.clone()).map_err(Fail::Other)?) }
            else { Way::Web(Arc::new(web::Web::new(&full, logins, CALL_TIMEOUT).map_err(Fail::Other)?)) };
        let mut s = Server { name: name.to_string(), spec: spec.clone(), tools: Mutex::default(), info: Value::Null, modern: false, way, ear, next: AtomicU64::new(0), wants: Mutex::default() };
        match s.greet().and_then(|()| s.list(Duration::from_secs(30))) {
            Ok(()) => Ok(s),
            Err(e) => {
                s.stop();
                Err(e)
            }
        }
    }

    fn greet(&mut self) -> Result<(), Fail> {
        match self.way {
            // (a program of the generation before might fall over a question it doesn't know before it was greeted; one of
            // the newest says no to the greeting, and can be asked then)
            Way::Pipe(_) => match self.handshake() {
                Err(Fail::Rpc { .. }) => self.discover(START_TIMEOUT),
                r => r,
            },
            Way::Web(_) if self.spec.sse => match self.old_stream() {
                Err(Fail::Other(_)) => self.handshake(),
                r => r,
            },
            Way::Web(_) => {
                let why = match self.discover(Duration::from_secs(12)) {
                    // (such numbers only the newest generation has)
                    Err(e) if !matches!(e, Fail::SignIn(_) | Fail::Net(_) | Fail::Rpc { code: -32099..=-32020, .. }) => e,
                    r => return r,
                };
                self.forget();
                match self.handshake() {
                    Err(Fail::Status(400 | 404 | 405 | 406 | 415, _) | Fail::Lost) => self.old_stream().map_err(|e| match e {
                        Fail::Other(_) => why,
                        e => e,
                    }),
                    r => r,
                }
            }
        }
    }

    fn forget(&self) {
        if let Way::Web(w) = &self.way {
            w.anew();
        }
    }

    /// The greeting of the generation that has one.
    fn handshake(&mut self) -> Result<(), Fail> {
        let init = self.ask("initialize", json!({"protocolVersion": PROTOCOL, "capabilities": {"roots": {"listChanged": false}}, "clientInfo": me()}), START_TIMEOUT, &|| false)?;
        self.modern = false;
        self.info = init.get("serverInfo").cloned().unwrap_or(Value::Null);
        let done = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        match &self.way {
            Way::Pipe(p) => p.send(&done).map_err(Fail::Other),
            Way::Web(w) => {
                w.agreed(init.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL));
                // (one that has nothing to say to this is there all the same)
                match w.tell_now(&done) {
                    Err(e @ (Fail::SignIn(_) | Fail::Net(_))) => Err(e),
                    _ => Ok(()),
                }
            }
        }
    }

    /// Is it of the generation that needs no greeting?
    fn discover(&mut self, most: Duration) -> Result<(), Fail> {
        self.modern = true;
        if let Way::Web(w) = &self.way {
            w.agreed(MODERN);
        }
        let r = self.ask("server/discover", json!({}), most, &|| false);
        let ours = |v: Option<&Value>| v.and_then(Value::as_array).map(|a| a.iter().any(|x| x == MODERN));
        let r = match r {
            Ok(v) => match ours(v.get("supportedVersions")) {
                Some(true) => {
                    self.info = v.pointer("/_meta/io.modelcontextprotocol~1serverInfo").cloned().unwrap_or(Value::Null);
                    Ok(())
                }
                _ => Err(Fail::Other("it speaks another version of the protocol".into())),
            },
            Err(Fail::Rpc { code: -32022, data, .. }) => {
                let known = data.clone();
                let all: Vec<&str> = data.get("supported").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
                Err(Fail::Rpc { code: -32022, message: format!("it speaks versions of the protocol that Chuck doesn't know ({})", line(&all.join(", "), 80)), data: known })
            }
            Err(e) => Err(e),
        };
        self.modern = r.is_ok();
        r
    }

    /// The oldest kind on the web: one stream for all the answers.
    fn old_stream(&mut self) -> Result<(), Fail> {
        let Way::Web(w) = &self.way else { return Err(Fail::Other(String::new())) };
        if !w.open_old(self.ear.clone(), Duration::from_secs(15)) {
            return Err(Fail::Other("there is no MCP server at its address".into()));
        }
        self.handshake()
    }

    fn list(&self, most: Duration) -> Result<(), Fail> {
        let (mut all, mut cursor): (Vec<Tool>, Option<String>) = Default::default();
        for _ in 0..40 {
            let r = self.ask("tools/list", cursor.as_ref().map_or(json!({}), |c| json!({"cursor": c})), most, &|| false);
            let r = match r {
                // (a server without any has nothing to list)
                Err(Fail::Rpc { code: -32601, .. }) => Value::Null,
                r => r?,
            };
            all.extend(r.get("tools").and_then(Value::as_array).into_iter().flatten().filter_map(Tool::from_json));
            let next = r.get("nextCursor").and_then(Value::as_str).map(String::from);
            if next.is_none() || next == cursor || all.len() >= MAX_TOOLS {
                break;
            }
            cursor = next;
        }
        all.truncate(MAX_TOOLS);
        *self.tools.lock().unwrap() = all;
        Ok(())
    }

    /// Its tools, as they are now.
    pub fn tools(&self) -> Vec<Tool> {
        if self.ear.changed.swap(false, Ordering::SeqCst) && self.alive() {
            let _ = self.list(Duration::from_secs(5));
        }
        self.tools.lock().unwrap().clone()
    }

    pub fn alive(&self) -> bool {
        self.ear.alive()
    }

    /// Why it isn't there any more: the last thing it said, usually.
    pub fn last_error(&self) -> Option<String> {
        let said = match &self.way {
            Way::Pipe(p) => p.last_words(),
            Way::Web(_) => None,
        };
        said.or_else(|| self.ear.why())
    }

    /// Ask it something, until the answer is there, the time is up, or `stop` says so (the user's Stop).
    fn ask(&self, method: &str, mut params: Value, most: Duration, stop: &dyn Fn() -> bool) -> Result<Value, Fail> {
        if !self.alive() {
            return Err(Fail::Other(format!("the server isn't running{}", self.last_error().map(|e| format!(": {e}")).unwrap_or_default())));
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let mut heads = Vec::new();
        if self.modern {
            params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": MODERN, "io.modelcontextprotocol/clientInfo": me(), "io.modelcontextprotocol/clientCapabilities": {"roots": {}}});
            heads.push(("Mcp-Method".to_string(), method.to_string()));
            if let Some(n) = params.get("name").and_then(Value::as_str) {
                heads.push(("Mcp-Name".into(), web::plain(n)));
                if let Some(t) = self.tools.lock().unwrap().iter().find(|t| t.name == n) {
                    heads.extend(web::heads(&t.heads, &params["arguments"]));
                }
            }
        }
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let (tx, rx) = channel();
        self.ear.pending().insert(id, tx);
        match &self.way {
            Way::Pipe(p) => p.send(&msg).map_err(|e| {
                self.ear.pending().remove(&id);
                Fail::Other(e)
            })?,
            Way::Web(w) => w.ask(id, msg, heads, self.ear.clone()),
        }
        let deadline = Instant::now() + most;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let why = if stop() { "stopped".to_string() } else if left.is_zero() { format!("no answer came within {} seconds", most.as_secs().max(1)) } else {
                match rx.recv_timeout(left.min(Duration::from_millis(200))) {
                    Ok(r) => return r,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => "its answer was lost".into(),
                }
            };
            self.ear.pending().remove(&id);
            // (it can stop working on it)
            match &self.way {
                Way::Pipe(p) => p.cancel(id, &why),
                Way::Web(w) if !self.modern && method != "initialize" => w.cancel(id, &why),
                Way::Web(_) => {}
            }
            return Err(Fail::Other(why));
        }
    }

    pub fn call(&self, tool: &str, args: Value, timeout: Duration) -> Result<Reply, Fail> {
        self.call_until(tool, args, timeout, &|| false)
    }

    pub fn call_until(&self, tool: &str, args: Value, timeout: Duration, stop: &dyn Fn() -> bool) -> Result<Reply, Fail> {
        let mut params = json!({"name": tool, "arguments": args});
        let (mut lost, mut stale) = (false, false);
        for _ in 0..8 {
            let r = match self.ask("tools/call", params.clone(), timeout, stop) {
                // (nothing was done: it doesn't know who asks, or wants something else in the head)
                Err(Fail::Lost) if !lost => {
                    lost = true;
                    self.again()?;
                    continue;
                }
                Err(Fail::Rpc { code: -32020, .. }) if !stale => {
                    stale = true;
                    self.list(Duration::from_secs(30))?;
                    continue;
                }
                Err(Fail::SignIn(a)) => {
                    *self.wants.lock().unwrap() = Some(a.clone());
                    return Err(Fail::SignIn(a));
                }
                r => r?,
            };
            match r.get("resultType").and_then(Value::as_str) {
                None | Some("complete") => return Ok(reply(&r)),
                Some("input_required") => {}
                Some(o) => return Err(Fail::Other(format!("its answer is of a kind Chuck doesn't know ({})", line(o, 40)))),
            }
            // it wants to know something first
            let mut answers = serde_json::Map::new();
            for (k, q) in r.get("inputRequests").and_then(Value::as_object).into_iter().flatten() {
                match q["method"].as_str() {
                    Some("roots/list") => answers.insert(k.clone(), self.ear.places()),
                    m => return Err(Fail::Other(format!("it asks for something Chuck can't give it ({})", line(m.unwrap_or("?"), 40)))),
                };
            }
            let o = params.as_object_mut().unwrap();
            o.remove("requestState");
            o.insert("inputResponses".into(), Value::Object(answers));
            if let Some(s) = r.get("requestState") {
                o.insert("requestState".into(), s.clone());
            }
        }
        Err(Fail::Other("it asks and asks, and gives no answer".into()))
    }

    /// Begin once more with a server that has forgotten us.
    fn again(&self) -> Result<(), Fail> {
        let Way::Web(w) = &self.way else { return Ok(()) };
        w.anew();
        let init = self.ask("initialize", json!({"protocolVersion": PROTOCOL, "capabilities": {"roots": {"listChanged": false}}, "clientInfo": me()}), START_TIMEOUT, &|| false)?;
        w.agreed(init.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL));
        let _ = w.tell_now(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        Ok(())
    }

    pub fn stop(&self) {
        match &self.way {
            Way::Pipe(p) => p.stop(&self.ear),
            Way::Web(w) => w.stop(),
        }
        self.ear.gone("the server was stopped");
    }
}

fn reply(r: &Value) -> Reply {
    let (mut texts, mut images) = (Vec::new(), Vec::new());
    let of = |c: &Value, k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let kind = |c: &Value| Some(of(c, "mimeType")).filter(|m| !m.is_empty());
    for c in r.get("content").and_then(Value::as_array).into_iter().flatten() {
        match c.get("type").and_then(Value::as_str) {
            Some("text") => texts.push(of(c, "text")),
            Some("image") if c.get("data").is_some_and(Value::is_string) => images.push((kind(c).unwrap_or_else(|| "image/png".into()), of(c, "data"))),
            Some("audio") => texts.push(format!("[a sound ({}) that Chuck can't pass on]", kind(c).unwrap_or_default())),
            Some("resource") => {
                let res = c.get("resource").cloned().unwrap_or(Value::Null);
                match (res.get("text").and_then(Value::as_str), res.get("blob").and_then(Value::as_str), kind(&res)) {
                    (Some(t), ..) => texts.push(t.to_string()),
                    (None, Some(b), Some(m)) if m.starts_with("image/") => images.push((m, b.to_string())),
                    (.., m) => texts.push(format!("[resource {}{}]", of(&res, "uri"), m.map(|m| format!(", {m}")).unwrap_or_default())),
                }
            }
            Some("resource_link") => texts.push(format!("[resource {}] {}", of(c, "uri"), of(c, "name"))),
            _ => {}
        }
    }
    if texts.iter().all(|t| t.trim().is_empty()) {
        if let Some(sc) = r.get("structuredContent").filter(|v| !v.is_null()) {
            texts.push(serde_json::to_string_pretty(sc).unwrap_or_default().chars().take(60_000).collect());
        }
    }
    Reply { ok: r.get("isError").and_then(Value::as_bool) != Some(true), text: texts.join("\n").replace('\0', ""), images }
}

/// How a server is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    Starting,
    Failed,
    /// It wants the user to sign in.
    SignIn,
    /// Switched off by the user.
    Off,
    Stopped,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Running => "running",
            State::Starting => "starting",
            State::Failed => "failed",
            State::SignIn => "sign in",
            State::Off => "off",
            State::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub name: String,
    pub state: State,
    pub detail: String,
    /// Its address, or its command.
    pub what: String,
    /// The user is signed in to it.
    pub signed_in: bool,
    /// The user can sign in to it: it is on the web, and has no key of its own.
    pub can_sign_in: bool,
}

/// Every configured server.
pub struct Manager {
    path: PathBuf,
    logins: PathBuf,
    servers: Mutex<BTreeMap<String, Arc<Server>>>,
    /// Those that aren't there though they should be: why, and what was tried.
    errors: Mutex<BTreeMap<String, (Fail, Spec)>>,
    /// mcp.json can't be read.
    unread: Mutex<Option<String>>,
    roots: Arc<Mutex<Vec<PathBuf>>>,
    /// Those that are being started now.
    loading: Mutex<Vec<String>>,
    /// When each was last started.
    tried: Mutex<HashMap<String, Instant>>,
    /// Bumped by every (re)start, so a server that finishes booting after a
    /// reload stands down.
    gen: AtomicU64,
}

/// A server that isn't there is tried again when it's wanted, this long after the last time at the earliest.
const REST: Duration = Duration::from_secs(20);

impl Manager {
    pub fn new(path: PathBuf) -> Manager {
        let logins = path.with_file_name("mcp-logins.json");
        Manager { path, logins, servers: Mutex::default(), errors: Mutex::default(), unread: Mutex::default(), roots: Arc::default(), loading: Mutex::default(),
                  tried: Mutex::default(), gen: AtomicU64::new(0) }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// The folders servers are told about (the project, when there is one).
    pub fn set_roots(&self, roots: Vec<PathBuf>) {
        *self.roots.lock().unwrap() = roots;
    }

    pub fn configured(&self) -> bool {
        load_config(&self.path).is_ok_and(|c| !c.is_empty())
    }

    fn signed_in(&self, spec: &Spec) -> bool {
        !spec.url.is_empty() && spec.filled().is_ok_and(|s| signin::load(&self.logins, &s.url).is_some())
    }

    /// End what mcp.json doesn't name any more, or names differently now. -> those that have to be started: they aren't
    /// there, and nothing says that trying is in vain (`only`: just this one)
    fn due(&self, only: Option<&str>) -> Vec<(String, Spec)> {
        let cfg = match load_config(&self.path) {
            Ok(c) => c,
            Err(e) => {
                *self.unread.lock().unwrap() = Some(e);
                return Vec::new();
            }
        };
        *self.unread.lock().unwrap() = None;
        let mut servers = self.servers.lock().unwrap();
        let (stay, gone): (BTreeMap<_, _>, BTreeMap<_, _>) = std::mem::take(&mut *servers).into_iter().partition(|(n, s)| cfg.get(n) == Some(&s.spec));
        *servers = stay;
        if !gone.is_empty() {
            std::thread::spawn(move || gone.values().for_each(|s| s.stop()));
        }
        let mut errors = self.errors.lock().unwrap();
        errors.retain(|n, (_, spec)| cfg.get(n) == Some(spec));
        let mut loading = self.loading.lock().unwrap();
        let mut tried = self.tried.lock().unwrap();
        let due: Vec<(String, Spec)> = cfg.into_iter().filter(|(n, spec)| {
            let rested = || tried.get(n).is_none_or(|t| t.elapsed() >= REST);
            only.is_none_or(|o| o == n) && !loading.contains(n) && match (servers.get(n), errors.get(n)) {
                (Some(s), _) => !s.alive() && rested(),
                (None, Some((Fail::SignIn(a), _))) => !a.more && self.signed_in(spec),
                (None, Some(_)) => rested(),
                (None, None) => true,
            }
        }).collect();
        loading.extend(due.iter().map(|d| d.0.clone()));
        tried.extend(due.iter().map(|d| (d.0.clone(), Instant::now())));
        due
    }

    /// (Re)start every configured server, all at once; returns when each has
    /// started or failed (at most START_TIMEOUT, plus listing its tools).
    pub fn start_all(&self) {
        self.stop_all();
        self.errors.lock().unwrap().clear();
        let gen = self.gen.load(Ordering::SeqCst);
        let due = self.due(None);
        std::thread::scope(|sc| {
            for (name, spec) in &due {
                sc.spawn(move || self.start(name, spec, gen));
            }
        });
    }

    /// Bring what runs in line with mcp.json, wherever it was changed, and try those again that failed (the network may be
    /// back, a program may be installed now). It goes on by itself.
    pub fn sync(self: &Arc<Self>) {
        let gen = self.gen.load(Ordering::SeqCst);
        for (name, spec) in self.due(None) {
            let me = self.clone();
            let _ = std::thread::Builder::new().name("mcp-start".into()).spawn(move || me.start(&name, &spec, gen));
        }
    }

    /// Before a job begins: `sync`, and a moment for those that are quickly there.
    pub fn ready(self: &Arc<Self>, most: Duration) {
        self.sync();
        self.wait(|| self.loading.lock().unwrap().is_empty(), most);
    }

    fn wait(&self, done: impl Fn() -> bool, most: Duration) {
        let until = Instant::now() + most;
        while !done() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn start(&self, name: &str, spec: &Spec, gen: u64) -> Result<Arc<Server>, Fail> {
        let roots = self.roots.clone();
        let r = Server::begin(name, spec, Arc::new(move || roots.lock().unwrap().clone()), self.logins.clone()).map(Arc::new);
        // (it may have been taken out, or changed, in the meantime)
        let wanted = self.gen.load(Ordering::SeqCst) == gen && load_config(&self.path).is_ok_and(|c| c.get(name) == Some(spec));
        let old = match &r {
            Ok(s) if wanted => {
                self.errors.lock().unwrap().remove(name);
                self.servers.lock().unwrap().insert(name.into(), s.clone())
            }
            Ok(s) => Some(s.clone()),
            Err(e) if wanted => {
                self.errors.lock().unwrap().insert(name.into(), (e.clone(), spec.clone()));
                self.servers.lock().unwrap().remove(name)
            }
            Err(_) => None,
        };
        if self.gen.load(Ordering::SeqCst) == gen {
            self.loading.lock().unwrap().retain(|n| n != name);
        }
        if let Some(old) = old {
            old.stop();
        }
        r
    }

    /// (Re)start one of them, and leave the others alone.
    pub fn start_one(&self, name: &str) -> Result<Arc<Server>, Fail> {
        let old = self.servers.lock().unwrap().remove(name);
        if let Some(old) = old {
            old.stop();
        }
        self.errors.lock().unwrap().remove(name);
        let spec = load_config(&self.path).map_err(Fail::Other)?.remove(name).ok_or_else(|| Fail::Other(format!("there is no server {name}, or it is off")))?;
        self.loading.lock().unwrap().push(name.into());
        self.tried.lock().unwrap().insert(name.into(), Instant::now());
        self.start(name, &spec, self.gen.load(Ordering::SeqCst))
    }

    pub fn stop_all(&self) {
        self.gen.fetch_add(1, Ordering::SeqCst);
        self.loading.lock().unwrap().clear();
        let all: Vec<Arc<Server>> = std::mem::take(&mut *self.servers.lock().unwrap()).into_values().collect();
        std::thread::scope(|sc| {
            for s in &all {
                sc.spawn(move || s.stop());
            }
        });
    }

    /// Sign the user in to one of them, and start it.
    pub fn sign_in(&self, name: &str, hands: &Hands) -> Result<Arc<Server>, String> {
        let spec = load_config(&self.path)?.get(name).ok_or_else(|| format!("there is no server {name}, or it is off"))?.filled()?;
        if spec.url.is_empty() {
            return Err(format!("{name} is a program on this computer: there is nothing to sign in to"));
        }
        let said = self.servers.lock().unwrap().get(name).and_then(|s| s.wants.lock().unwrap().clone());
        let asked = said.unwrap_or_else(|| match self.errors.lock().unwrap().get(name) {
            Some((Fail::SignIn(a), _)) => a.clone(),
            _ => Asked::default(),
        });
        signin::sign_in(&self.logins, &spec.url, &asked, spec.client.as_ref(), hands)?;
        self.start_one(name).map_err(|e| e.to_string())
    }

    /// Forget what signing in gave. -> whether there was anything
    pub fn sign_out(&self, name: &str) -> bool {
        self.forget(name) && {
            let _ = self.start_one(name);
            true
        }
    }

    /// `sign_out`, when it is going to be taken out: it isn't started again.
    pub fn forget(&self, name: &str) -> bool {
        let url = all(&self.path).ok().and_then(|c| c.get(name)?.0.filled().ok()).map(|s| s.url).unwrap_or_default();
        !url.is_empty() && signin::forget(&self.logins, &url)
    }

    /// The tools of one that is running.
    pub fn tools_of(&self, name: &str) -> Vec<Tool> {
        let s = self.servers.lock().unwrap().get(name).cloned();
        s.map(|s| s.tools()).unwrap_or_default()
    }

    /// The tool list for a prompt ("" when there are none). `read_only`: only the tools that say they only read. Of a
    /// server with very many, the rest stand there by their names.
    pub fn index(&self, read_only: bool, full: bool, max_tools: usize) -> String {
        let servers: Vec<(String, Arc<Server>)> = self.servers.lock().unwrap().iter().filter(|(_, s)| s.alive()).map(|(n, s)| (n.clone(), s.clone())).collect();
        let lists: Vec<(String, bool, Vec<Tool>)> = servers.into_iter()
            .map(|(n, s)| (n, s.spec.trust, s.tools().into_iter().filter(|t| !read_only || t.read_only).collect::<Vec<_>>())).filter(|(_, _, t)| !t.is_empty()).collect();
        // (small ones whole; the big ones share what is left)
        let mut lens: Vec<usize> = lists.iter().map(|(_, _, t)| t.len()).collect();
        lens.sort_unstable();
        let (mut left, mut most) = (max_tools, max_tools);
        for (i, l) in lens.iter().enumerate() {
            most = left / (lens.len() - i);
            if *l > most {
                break;
            }
            (left, most) = (left - l, usize::MAX);
        }
        let mut lines = Vec::new();
        for (name, trust, tools) in &lists {
            for t in tools.iter().take(most) {
                let mark = if t.read_only { " [reads]" } else if t.needs_yes(*trust, full) { " [asks the user]" } else { "" };
                lines.push(format!("- {name}.{}{mark}{}", t.signature(), if t.description.is_empty() { String::new() } else { format!(": {}", line(&t.description, 110)) }));
            }
            if let Some(more) = tools.get(most..).filter(|m| !m.is_empty()) {
                lines.push(format!("- {name} has {} more: {}{}", more.len(), more.iter().take(60).map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "), if more.len() > 60 { "…" } else { "" }));
            }
        }
        let mut missing: Vec<String> = self.errors.lock().unwrap().iter().map(|(n, (e, _))| format!("{n} ({})", line(&e.to_string(), 120))).collect();
        missing.extend(self.loading.lock().unwrap().iter().map(|n| format!("{n} (still starting: ```mcp {n}``` waits for it)")));
        if lines.is_empty() && missing.is_empty() {
            return String::new();
        }
        let gone = if missing.is_empty() { String::new() } else { format!("\nSet up, and not there now: {}. The user sees to them in Settings › Tools, or with `chuck mcp`.", missing.join("; ")) };
        if lines.is_empty() {
            return format!("MCP TOOLS — none just now.{gone}");
        }
        format!("MCP TOOLS — call one with ```mcp <server>.<tool>``` + its JSON arguments + ``` (? = may be left out; ```mcp <server>``` or ```mcp <server>.<tool> ?``` tells more):\n{}{gone}", lines.join("\n"))
    }

    /// The server a call names, started again when it has gone.
    fn server(&self, name: &str) -> Result<Arc<Server>, String> {
        let there = || self.servers.lock().unwrap().get(name).filter(|s| s.alive()).cloned();
        if let Some(s) = there() {
            return Ok(s);
        }
        let gen = self.gen.load(Ordering::SeqCst);
        for (n, spec) in self.due(Some(name)) {
            let _ = self.start(&n, &spec, gen);
        }
        // (one that is just being started is waited for)
        self.wait(|| !self.loading.lock().unwrap().iter().any(|n| n == name), START_TIMEOUT);
        if let Some(s) = there() {
            return Ok(s);
        }
        if let Some((e, _)) = self.errors.lock().unwrap().get(name) {
            return Err(match e {
                Fail::SignIn(_) => format!("the user has to sign in to {name} first: in Settings › Tools, or with `chuck mcp login {name}`"),
                e => format!("the MCP server '{name}' isn't there: {e}"),
            });
        }
        let servers = self.servers.lock().unwrap();
        if let Some(s) = servers.get(name) {
            return Err(format!("the MCP server '{name}' has ended: {}", s.last_error().unwrap_or_else(|| "it doesn't say why".into())));
        }
        let running = servers.iter().filter(|(_, s)| s.alive()).map(|(n, _)| n.clone()).collect::<Vec<_>>().join(", ");
        Err(format!("no MCP server '{name}' — running: {}", if running.is_empty() { "none" } else { &running }))
    }

    /// The server and tool a call names, with its arguments checked.
    pub fn resolve(&self, target: &str, args: &Value) -> Result<(Arc<Server>, Tool), String> {
        let (server, tool) = target.trim().split_once('.').ok_or("name the tool as server.tool")?;
        let s = self.server(server)?;
        let tools = s.tools();
        // (some write _ where the name has a - , or the other way round)
        let like = |n: &str| n.to_lowercase().replace('-', "_");
        let Some(t) = tools.iter().find(|t| t.name == tool).or_else(|| tools.iter().find(|t| like(&t.name) == like(tool))).cloned() else {
            return Err(format!("{server} has no tool '{tool}' — it has: {}", tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")));
        };
        let missing: Vec<&str> = t.required.iter().filter(|r| args.get(r.as_str()).is_none()).map(String::as_str).collect();
        if !missing.is_empty() {
            return Err(format!("{server}.{} is missing: {}\n{}", t.name, missing.join(", "), t.explained(server)));
        }
        Ok((s, t))
    }

    /// What there is to know of a server ("github") or of one of its tools ("github.create_issue").
    pub fn explain(&self, what: &str) -> Result<String, String> {
        let (server, tool) = what.trim().split_once('.').map_or((what.trim(), None), |(s, t)| (s, Some(t)));
        let s = self.server(server)?;
        let tools = s.tools();
        match tool {
            Some(t) => tools.iter().find(|x| x.name == t).map(|x| x.explained(server)).ok_or_else(|| format!("{server} has no tool '{t}' — it has: {}",
                tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "))),
            None => Ok(format!("The tools of {server}:\n{}", tools.iter().map(|t| format!("- {server}.{}{}", t.signature(),
                if t.description.is_empty() { String::new() } else { format!(": {}", line(&t.description, 160)) })).collect::<Vec<_>>().join("\n"))),
        }
    }

    pub fn status(&self) -> Vec<Status> {
        let cfg = match all(&self.path) {
            Ok(c) => c,
            Err(e) => return vec![Status { name: "mcp.json".into(), state: State::Failed, detail: e, what: self.path.display().to_string(), signed_in: false, can_sign_in: false }],
        };
        let servers = self.servers.lock().unwrap();
        let errors = self.errors.lock().unwrap();
        let loading = self.loading.lock().unwrap();
        cfg.iter().map(|(name, (spec, on))| {
            let wants = |s: &Server| s.wants.lock().unwrap().clone().map(|a| Fail::SignIn(a).to_string());
            let (state, detail) = match (servers.get(name), errors.get(name)) {
                _ if !on => (State::Off, String::new()),
                _ if loading.contains(name) => (State::Starting, String::new()),
                (Some(s), _) if s.alive() && wants(s).is_some() => (State::SignIn, wants(s).unwrap_or_default()),
                (Some(s), _) if s.alive() => (State::Running, {
                    let n = s.tools.lock().unwrap().len();
                    // (some give a word for it, or the name of what they run on)
                    let version = s.info.get("version").and_then(Value::as_str).map(|v| v.trim_start_matches('v')).filter(|v| v.starts_with(|c: char| c.is_ascii_digit())).map(|v| format!(" · v{}", line(v, 20))).unwrap_or_default();
                    format!("{n} tool{}{version}", if n == 1 { "" } else { "s" })
                }),
                (Some(s), _) => (State::Failed, s.last_error().unwrap_or_else(|| "it ended".into())),
                (None, Some((e @ Fail::SignIn(_), _))) => (State::SignIn, e.to_string()),
                (None, Some((e, _))) => (State::Failed, e.to_string()),
                (None, None) => (State::Stopped, String::new()),
            };
            Status { name: name.clone(), state, detail, what: spec.what(), signed_in: self.signed_in(spec),
                     can_sign_in: !spec.url.is_empty() && !spec.headers.keys().any(|k| k.eq_ignore_ascii_case("authorization")) }
        }).collect()
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

/// What a block asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    /// This tool ("server.tool"), with these arguments.
    Call(String, Value),
    /// To be told more about a server, or about one of its tools.
    More(String),
}

/// Read a block: the target on the first line and the arguments after it, or all on one line.
pub fn parse_call(arg: &str, body: &str) -> Result<Wanted, String> {
    let (mut target, mut rest) = (arg.trim().to_string(), body.trim().to_string());
    if target.is_empty() {
        let (first, more) = rest.split_once('\n').map_or((rest.clone(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
        target = first.trim().to_string();
        rest = more.trim().to_string();
    }
    if let Some((t, a)) = target.clone().split_once(char::is_whitespace) {
        target = t.to_string();
        rest = format!("{}\n{rest}", a.trim()).trim().to_string();
    }
    let asks = |t: &str| matches!(t.to_lowercase().as_str(), "?" | "help" | "--help" | "tools" | "list" | "schema");
    let named = target.trim_end_matches(['?', '.']);
    if name_ok(named) && (asks(&rest) || rest.is_empty() && (target.ends_with('?') || !target.contains('.'))) {
        return Ok(Wanted::More(named.into()));
    }
    if !target.contains('.') {
        return Err("name the tool as server.tool on the first line".into());
    }
    let args: Value = if rest.is_empty() { json!({}) } else {
        serde_json::from_str(&rest).map_err(|e| format!("the arguments aren't valid JSON ({e})"))?
    };
    if !args.is_object() {
        return Err("the arguments must be a JSON object".into());
    }
    Ok(Wanted::Call(target, args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_are_cleaned_and_their_hints_read() {
        let t = Tool::from_json(&json!({"name": "search_issues", "description": "Find   issues\n in a repo",
            "inputSchema": {"properties": {"q": {}, "repo": {}, "bad key!": {}}, "required": ["q", "nope"]},
            "annotations": {"readOnlyHint": true}})).unwrap();
        assert_eq!(t.signature(), "search_issues(q, repo?)");
        assert_eq!(t.description, "Find issues in a repo");
        assert!(t.read_only && !t.destructive && !t.needs_yes(false, false));
        let w = Tool::from_json(&json!({"name": "create_issue"})).unwrap();
        assert!(!w.read_only && w.destructive, "unannotated: presumed destructive, as the protocol says");
        assert!(w.needs_yes(false, false) && !w.needs_yes(true, false) && !w.needs_yes(false, true) && !w.says_so);
        let safe = Tool::from_json(&json!({"name": "add_label", "annotations": {"destructiveHint": false}})).unwrap();
        assert!(!safe.needs_yes(false, false));
        let long = |d: &str| Tool::from_json(&json!({"name": "x", "description": d})).unwrap().short();
        assert_eq!(long("Finds `places`. **Input Requirements (CRITICAL):** 1. **`text_query`** ..."), "Finds places.");
        assert_eq!(long(&format!("Finds places. {}", "And so on and on. ".repeat(30))).len(), 211);
        assert!(long(&"no end ".repeat(80)).chars().count() <= 201);
        assert_eq!((long(""), long("**Bold** it is.")), (String::new(), "Bold it is.".into()));
        assert!(Tool::from_json(&json!({"name": "rm -rf /"})).is_none());
        assert!(Tool::from_json(&json!({"description": "no name"})).is_none());
    }

    #[test]
    fn what_an_argument_is_stands_with_it() {
        let t = Tool::from_json(&json!({"name": "list", "description": "List them", "inputSchema": {"type": "object", "required": ["repo", "state"], "properties": {
            "after": {"type": ["string", "null"], "format": "date-time", "description": "Only  newer ones"}, "labels": {"type": "array", "items": {"type": "string"}},
            "limit": {"type": "integer", "minimum": 1, "maximum": 100, "default": 30}, "repo": {"type": "string"}, "state": {"enum": ["open", "closed"]},
            "deep": {"anyOf": [{"type": "boolean"}, {"type": "null"}]}, "who": {"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}}}}}})).unwrap();
        assert_eq!(t.signature(), "list(repo, state: open|closed, after?, deep?: true|false, labels?: list, limit?: whole number, who?: object)");
        let all = t.explained("gh");
        for l in ["gh.list(repo, state: open|closed", "List them", "- repo (text, needed)", "- limit (whole number, may be left out, from 1, to 100, else 30)",
                  "- after (text, may be left out, as date-time): Only newer ones", "- who (object, may be left out)\n  - name (text, needed)"] {
            assert!(all.contains(l), "{l}\n{all}");
        }
    }

    #[test]
    fn what_goes_in_the_head_is_read_from_the_schema() {
        let t = |s: Value| Tool::from_json(&json!({"name": "q", "inputSchema": {"properties": s}}));
        let ok = t(json!({"region": {"type": "string", "x-mcp-header": "Region"}, "in": {"type": "object", "properties": {"n": {"type": "integer", "x-mcp-header": "N"}}}})).unwrap();
        assert_eq!(ok.heads, [(vec!["in".to_string(), "n".into()], "N".to_string()), (vec!["region".into()], "Region".into())]);
        for bad in [json!({"a": {"type": "string", "x-mcp-header": ""}}), json!({"a": {"type": "string", "x-mcp-header": "a b"}}), json!({"a": {"type": "number", "x-mcp-header": "A"}}),
                    json!({"a": {"type": "string", "x-mcp-header": "A"}, "b": {"type": "string", "x-mcp-header": "a"}})] {
            assert!(t(bad.clone()).is_none(), "{bad}");
        }
    }

    #[test]
    fn calls_parse_in_every_shape() {
        let call = |t: &str, a: Value| Wanted::Call(t.into(), a);
        assert_eq!(parse_call("gh.search", "{\"q\": \"bug\"}").unwrap(), call("gh.search", json!({"q": "bug"})));
        assert_eq!(parse_call("", "gh.search\n{\"q\": 1}").unwrap(), call("gh.search", json!({"q": 1})));
        assert_eq!(parse_call("gh.search {\"q\": 2}", "").unwrap(), call("gh.search", json!({"q": 2})));
        assert_eq!(parse_call("gh.search {\"q\":", "2}").unwrap(), call("gh.search", json!({"q": 2})));
        assert_eq!(parse_call("gh.list", "").unwrap(), call("gh.list", json!({})));
        for (a, b, is) in [("gh", "", "gh"), ("gh", "?", "gh"), ("gh.list ?", "", "gh.list"), ("gh.list?", "", "gh.list"), ("gh.list", "help", "gh.list"), ("", "gh\ntools", "gh")] {
            assert_eq!(parse_call(a, b).unwrap(), Wanted::More(is.into()), "{a} {b}");
        }
        assert!(parse_call("search", "{}").is_err());
        assert!(parse_call("", "").is_err());
        assert!(parse_call("gh.x", "[1]").is_err());
        assert!(parse_call("gh.x", "{oops").unwrap_err().contains("valid JSON"));
    }
}
