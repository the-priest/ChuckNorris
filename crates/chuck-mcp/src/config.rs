//! mcp.json: read as every program that uses MCP writes it, and changed one server at a time, with everything else in
//! it left as it is. Servers that Claude Code, Cursor and others know already can be taken over.

use crate::Spec;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub fn config_path() -> PathBuf {
    chuck_store::settings::config_dir().join("mcp.json")
}

pub fn name_ok(n: &str) -> bool {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"^[A-Za-z0-9_.:-]{1,64}$").unwrap()).is_match(n)
}

/// A name a server can have, out of what somebody calls it. (A dot parts the server from its tool.)
pub fn name_for(n: &str) -> String {
    let t: String = n.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c.to_ascii_lowercase() } else { '-' }).collect();
    t.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-").chars().take(40).collect()
}

/// A service many people have, with a tool server of its own on the web.
pub struct Service {
    pub name: &'static str,
    pub title: &'static str,
    pub what: &'static str,
    pub url: &'static str,
    /// Nobody has to sign in.
    pub open: bool,
}

const fn service(name: &'static str, title: &'static str, what: &'static str, url: &'static str, open: bool) -> Service {
    Service { name, title, what, url, open }
}

/// To be chosen from, so that nobody has to look for an address. (From the list kept at github.com/jaw9c/awesome-remote-mcp-servers,
/// December 2026; only those that take a program they weren't told of before.)
pub const SERVICES: &[Service] = &[
    service("notion", "Notion", "Notes, pages and databases", "https://mcp.notion.com/mcp", false),
    service("todoist", "Todoist", "Your to-do lists", "https://ai.todoist.net/mcp", false),
    service("canva", "Canva", "Designs, posters and slides", "https://mcp.canva.com/mcp", false),
    service("calendly", "Calendly", "Appointments people book with you", "https://mcp.calendly.com", false),
    service("miro", "Miro", "Whiteboards", "https://mcp.miro.com/", false),
    service("airtable", "Airtable", "Tables and small databases", "https://mcp.airtable.com/mcp", false),
    service("monday", "monday.com", "Projects and teams", "https://mcp.monday.com/mcp", false),
    service("linear", "Linear", "Issues and projects", "https://mcp.linear.app/mcp", false),
    service("gitlab", "GitLab", "Code, issues and merge requests", "https://gitlab.com/api/v4/mcp", false),
    service("sentry", "Sentry", "Errors your programs report", "https://mcp.sentry.dev/mcp", false),
    service("supabase", "Supabase", "Databases and sign-ins for apps", "https://mcp.supabase.com/mcp", false),
    service("neon", "Neon", "Postgres databases", "https://mcp.neon.tech/mcp", false),
    service("vercel", "Vercel", "Sites and their logs", "https://mcp.vercel.com/", false),
    service("netlify", "Netlify", "Sites and forms", "https://netlify-mcp.netlify.app/mcp", false),
    service("webflow", "Webflow", "Sites and what's written on them", "https://mcp.webflow.com/mcp", false),
    service("wix", "Wix", "Sites and shops", "https://mcp.wix.com/mcp", false),
    service("stripe", "Stripe", "Payments and invoices", "https://mcp.stripe.com/", false),
    service("paypal", "PayPal", "Payments and invoices", "https://mcp.paypal.com/mcp", false),
    service("huggingface", "Hugging Face", "AI models, data sets and papers", "https://hf.co/mcp", true),
    service("context7", "Context7", "The docs of programming libraries, as they are today", "https://mcp.context7.com/mcp", true),
    service("deepwiki", "DeepWiki", "Questions about any public project on GitHub", "https://mcp.deepwiki.com/mcp", true),
];

/// What a server is called when nobody gave it a name: what its address or its command says of it.
pub fn name_of(s: &Spec) -> String {
    if let Some(k) = SERVICES.iter().find(|k| k.url == s.url) {
        return k.name.into();
    }
    const NOT: &[&str] = &["mcp", "server", "api", "www", "app", "npx", "uvx", "docker", "podman", "node", "python", "python3", "run", "latest", "bunx", "sse", "remote"];
    let good = |t: &str| {
        let n = name_for(t).split(['-', '_']).filter(|p| !NOT.contains(p)).collect::<Vec<_>>().join("-");
        (!n.is_empty()).then_some(n)
    };
    let name = if s.url.is_empty() {
        // (the package, not the switches before it or the folders behind it)
        let words: Vec<&String> = std::iter::once(&s.command).chain(&s.args).filter(|a| !a.starts_with('-') && !a.contains('=')).collect();
        words.iter().find_map(|w| {
            let w = w.trim_end_matches('/');
            let last = w.rsplit('/').next().unwrap_or(w);
            let bare = last.split('@').find(|p| !p.is_empty()).unwrap_or(last);
            good(bare.split_once('.').map_or(bare, |x| x.0))
        })
    } else {
        let (host, path) = crate::web::parts(&s.url).map_or(("", ""), |(o, p)| (o.split("://").nth(1).unwrap_or("").split(':').next().unwrap_or(""), p));
        let parts: Vec<&str> = host.split('.').collect();
        let own = if host.parse::<std::net::Ipv4Addr>().is_ok() { None } else { parts[..parts.len().saturating_sub(1).max(1)].iter().rev().find_map(|p| good(p)) };
        own.or_else(|| path.split(['/', '?']).find_map(good))
    };
    name.unwrap_or_else(|| "server".into())
}

fn read(path: &Path) -> Result<Value, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) if t.trim().is_empty() => return Ok(json!({})),
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Where in the file the servers are: under a name of their own, or it is nothing but servers.
const UNDER: &[&str] = &["mcpServers", "servers", "mcp_servers"];

fn servers(v: &Value) -> Option<&Map<String, Value>> {
    UNDER.iter().find_map(|k| v.get(k)).unwrap_or(v).as_object()
}

/// One server as any of the programs writes it. None: nothing that can be started or reached.
pub fn spec(s: &Value) -> Option<Spec> {
    let text = |ks: &[&str]| ks.iter().find_map(|k| s.get(k).and_then(Value::as_str)).map(str::trim).filter(|t| !t.is_empty()).map(String::from);
    let plain = |v: &Value| match v {
        Value::String(t) => t.clone(),
        other => other.to_string(),
    };
    let list = |v: Option<&Value>| -> Vec<String> { v.and_then(Value::as_array).map(|a| a.iter().map(plain).collect()).unwrap_or_default() };
    let map = |ks: &[&str]| -> BTreeMap<String, String> {
        ks.iter().find_map(|k| s.get(k).and_then(Value::as_object)).map(|m| m.iter().map(|(k, v)| (k.clone(), plain(v))).collect()).unwrap_or_default()
    };
    let url = text(&["url", "serverUrl", "httpUrl"]).unwrap_or_default();
    // (opencode writes the program and what it gets in one list)
    let mut words = list(s.get("command"));
    let command = text(&["command"]).or_else(|| (!words.is_empty()).then(|| words.remove(0))).unwrap_or_default();
    if url.is_empty() && command.is_empty() {
        return None;
    }
    words.extend(list(s.get("args")));
    Some(Spec {
        command: if url.is_empty() { command } else { String::new() },
        args: words,
        env: map(&["env", "environment"]),
        cwd: text(&["cwd"]).map(PathBuf::from),
        url,
        headers: map(&["headers", "http_headers"]),
        sse: s.get("type").or_else(|| s.get("transport")).and_then(Value::as_str) == Some("sse"),
        client: text(&["clientId", "client_id"]).map(|id| (id, text(&["clientSecret", "client_secret"]))),
        trust: s.get("trust").and_then(Value::as_bool) == Some(true),
    })
}

fn is_on(s: &Value) -> bool {
    s.get("disabled").and_then(Value::as_bool) != Some(true) && s.get("enabled").and_then(Value::as_bool) != Some(false)
}

/// Every server in the file, and whether it is on.
pub fn all(path: &Path) -> Result<BTreeMap<String, (Spec, bool)>, String> {
    let v = read(path)?;
    Ok(servers(&v).into_iter().flatten().filter(|(n, _)| name_ok(n)).filter_map(|(n, s)| Some((n.clone(), (spec(s)?, is_on(s))))).collect())
}

/// {name: spec} of those that are on. No file: no servers.
pub fn load_config(path: &Path) -> Result<BTreeMap<String, Spec>, String> {
    Ok(all(path)?.into_iter().filter(|(_, (_, on))| *on).map(|(n, (s, _))| (n, s)).collect())
}

/// `${NAME}`, `${NAME:-otherwise}` and `${env:NAME}` in what a server is started with. Err: what isn't set.
pub fn filled(text: &str) -> Result<String, String> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(r"\$\{(?:env:)?([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\}").unwrap());
    let mut missing = None;
    let out = r.replace_all(text, |c: &regex::Captures| {
        let set = match &c[1] {
            "userHome" => std::env::var("HOME").ok(),
            n => std::env::var(n).ok().filter(|v| !v.is_empty()),
        };
        set.or_else(|| c.get(2).map(|d| d.as_str().to_string())).unwrap_or_else(|| {
            missing = Some(c[1].to_string());
            String::new()
        })
    }).into_owned();
    match missing {
        Some(n) => Err(format!("it needs ${{{n}}}, and that isn't set")),
        None => Ok(out),
    }
}

impl Spec {
    /// With everything `${…}` in it filled in.
    pub fn filled(&self) -> Result<Spec, String> {
        let map = |m: &BTreeMap<String, String>| m.iter().map(|(k, v)| Ok((k.clone(), filled(v)?))).collect::<Result<_, String>>();
        Ok(Spec {
            command: filled(&self.command)?, args: self.args.iter().map(|a| filled(a)).collect::<Result<_, _>>()?, env: map(&self.env)?,
            url: filled(&self.url)?, headers: map(&self.headers)?, ..self.clone()
        })
    }

    /// What it is, in a line: its address, or its command.
    pub fn what(&self) -> String {
        if !self.url.is_empty() {
            return self.url.split(['?', '#']).next().unwrap_or("").to_string();
        }
        std::iter::once(&self.command).chain(&self.args).map(|a| if a.contains(char::is_whitespace) { format!("'{a}'") } else { a.clone() }).collect::<Vec<_>>().join(" ")
    }

    /// As it stands in mcp.json.
    pub fn as_json(&self) -> Value {
        let mut o = Map::new();
        let mut put = |k: &str, v: Value| {
            if !matches!(&v, Value::String(t) if t.is_empty()) && !matches!(&v, Value::Array(a) if a.is_empty()) && !matches!(&v, Value::Object(m) if m.is_empty()) {
                o.insert(k.into(), v);
            }
        };
        put("command", json!(self.command));
        put("args", json!(self.args));
        put("env", json!(self.env));
        if let Some(d) = &self.cwd {
            put("cwd", json!(d));
        }
        put("url", json!(self.url));
        put("headers", json!(self.headers));
        if self.sse {
            put("type", json!("sse"));
        }
        if let Some((id, secret)) = &self.client {
            put("clientId", json!(id));
            put("clientSecret", json!(secret.clone().unwrap_or_default()));
        }
        if self.trust {
            put("trust", json!(true));
        }
        Value::Object(o)
    }
}

/// Change the servers in the file; all else in it stays. A file that can't be read is left alone.
fn edit<T>(path: &Path, change: impl FnOnce(&mut Map<String, Value>) -> Result<T, String>) -> Result<T, String> {
    let _held = chuck_store::hold(path);
    let mut v = read(path)?;
    let Some(o) = v.as_object_mut() else { return Err(format!("{}: no list of servers", path.display())) };
    let under = UNDER.iter().copied().find(|k| o.contains_key(*k));
    // (a file that is nothing but servers stays one)
    let bare = under.is_none() && o.values().any(|s| spec(s).is_some());
    let r = if bare { change(o)? } else {
        let at = o.entry(under.unwrap_or("mcpServers")).or_insert_with(|| json!({}));
        change(at.as_object_mut().ok_or_else(|| format!("{}: no list of servers", path.display()))?)?
    };
    let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n";
    chuck_store::write_whole(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(r)
}

/// Put a server in, in the place of one of that name.
pub fn put(path: &Path, name: &str, s: &Spec) -> Result<(), String> {
    if !name_ok(name) || name.contains('.') {
        return Err(format!("{name:?} can't be a server's name: letters, digits, - and _, please"));
    }
    edit(path, |m| {
        m.insert(name.into(), s.as_json());
        Ok(())
    })
}

/// The same, switched off, if there is none of that name.
pub fn put_off(path: &Path, name: &str, s: &Spec) -> Result<(), String> {
    if !name_ok(name) {
        return Err(format!("{name:?} can't be a server's name"));
    }
    edit(path, |m| {
        let mut v = s.as_json();
        v["disabled"] = json!(true);
        m.entry(name).or_insert(v);
        Ok(())
    })
}

/// The servers in what such a file holds, to be looked at or changed.
pub fn each_mut(v: &mut Value) -> Vec<(String, &mut Value)> {
    let under = UNDER.iter().copied().find(|k| v.get(k).is_some());
    let list = match under { Some(k) => v.get_mut(k), None => Some(v) };
    list.and_then(Value::as_object_mut).into_iter().flatten().map(|(k, v)| (k.clone(), v)).collect()
}

pub fn remove(path: &Path, name: &str) -> Result<(), String> {
    edit(path, |m| m.remove(name).map(|_| ()).ok_or_else(|| format!("there is no server {name}")))
}

pub fn switch(path: &Path, name: &str, on: bool) -> Result<(), String> {
    edit(path, |m| {
        let s = m.get_mut(name).and_then(Value::as_object_mut).ok_or_else(|| format!("there is no server {name}"))?;
        s.remove("enabled");
        if on { s.remove("disabled") } else { s.insert("disabled".into(), json!(true)) };
        Ok(())
    })
}

/// May what it changes go without asking?
pub fn trust(path: &Path, name: &str, on: bool) -> Result<(), String> {
    edit(path, |m| {
        let s = m.get_mut(name).and_then(Value::as_object_mut).ok_or_else(|| format!("there is no server {name}"))?;
        if on { s.insert("trust".into(), json!(true)) } else { s.remove("trust") };
        Ok(())
    })
}

/// A server another program on this computer knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub from: &'static str,
    pub name: String,
    pub spec: Spec,
}

/// What other programs have set up, for this computer and for the folder: each server once, and none that `path` has already.
pub fn elsewhere(path: &Path, home: &Path, folder: Option<&Path>) -> Vec<Known> {
    let have = all(path).unwrap_or_default();
    let mut out: Vec<Known> = Vec::new();
    let mut take = |from: &'static str, m: &Map<String, Value>| {
        for (n, s) in m {
            let Some(spec) = spec(s).filter(|_| is_on(s)) else { continue };
            let name = name_for(n);
            // (the same one under another name is the same one)
            let same = |o: &Spec| (&o.command, &o.args, &o.url) == (&spec.command, &spec.args, &spec.url);
            if !name.is_empty() && !have.iter().any(|(k, (o, _))| *k == name || same(o)) && !out.iter().any(|k| k.name == name || same(&k.spec)) {
                out.push(Known { from, name, spec });
            }
        }
    };
    let mut file = |from: &'static str, p: PathBuf, under: &[&str]| {
        if let Some(m) = chuck_store::read_json(&p).as_ref().and_then(|v| under.iter().find_map(|k| v.get(k)).and_then(Value::as_object)) {
            take(from, m);
        }
    };
    file("Claude Desktop", home.join(".config/Claude/claude_desktop_config.json"), &["mcpServers"]);
    file("Claude Code", home.join(".claude.json"), &["mcpServers"]);
    file("Cursor", home.join(".cursor/mcp.json"), &["mcpServers"]);
    file("VS Code", home.join(".config/Code/User/mcp.json"), &["servers", "mcpServers"]);
    file("Windsurf", home.join(".codeium/windsurf/mcp_config.json"), &["mcpServers"]);
    file("Gemini CLI", home.join(".gemini/settings.json"), &["mcpServers"]);
    file("opencode", home.join(".config/opencode/opencode.json"), &["mcp"]);
    if let Some(d) = folder {
        file("this project", d.join(".mcp.json"), &["mcpServers"]);
        file("this project", d.join(".cursor/mcp.json"), &["mcpServers"]);
        file("this project", d.join(".vscode/mcp.json"), &["servers"]);
        let mine = chuck_store::read_json(&home.join(".claude.json")).and_then(|v| v.get("projects")?.get(d.to_str()?)?.get("mcpServers")?.as_object().cloned());
        if let Some(m) = mine {
            take("Claude Code", &m);
        }
    }
    out
}

/// What somebody typed for a server: an address, a command with what it gets, or the name of a service many have.
pub fn typed(what: &str) -> Result<Spec, String> {
    let what = what.trim();
    let bare = what.to_lowercase().replace(' ', "");
    if let Some(k) = SERVICES.iter().find(|k| k.name == bare || k.title.to_lowercase().replace(' ', "") == bare).filter(|_| crate::which(what).is_none()) {
        return Ok(Spec { url: k.url.into(), ..Spec::default() });
    }
    if what.starts_with("http://") || what.starts_with("https://") {
        if what.contains(char::is_whitespace) {
            return Err("an address has no blanks in it".into());
        }
        return Ok(Spec { url: what.into(), ..Spec::default() });
    }
    // (as other programs' pages give it to be pasted in)
    if what.starts_with('{') {
        let v: Value = serde_json::from_str(what).map_err(|e| format!("this isn't whole JSON ({e})"))?;
        return spec(&v).or_else(|| servers(&v).and_then(|m| m.values().find_map(spec))).ok_or_else(|| "there is no server in it".into());
    }
    let mut words = words(what)?;
    let mut env = BTreeMap::new();
    while let Some((k, v)) = words.first().and_then(|w| w.split_once('=')).filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
        env.insert(k.to_string(), v.to_string());
        words.remove(0);
    }
    if words.is_empty() {
        return Err("give its address (https://…) or its command (npx -y …)".into());
    }
    Ok(Spec { command: words.remove(0), args: words, env, ..Spec::default() })
}

/// The words of a command, with '…', "…" and \ as a shell reads them.
fn words(line: &str) -> Result<Vec<String>, String> {
    let (mut out, mut word, mut open, mut some) = (Vec::new(), String::new(), None, false);
    let mut letters = line.chars();
    while let Some(c) = letters.next() {
        match (open, c) {
            (Some(q), c) if c == q => open = None,
            (Some('"') | None, '\\') => word.extend(letters.next()),
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => (open, some) = (Some(c), true),
            (None, c) if c.is_whitespace() => {
                if some || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                some = false;
            }
            (None, c) => word.push(c),
        }
    }
    if open.is_some() {
        return Err("a quote is opened and not closed".into());
    }
    if some || !word.is_empty() {
        out.push(word);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("chuck-mcpc-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn servers_as_every_program_writes_them() {
        let d = dir("forms");
        let p = d.join("mcp.json");
        assert!(load_config(&p).unwrap().is_empty());
        std::fs::write(&p, r#"{"mcpServers": {
            "gh": {"command": "npx", "args": ["-y", "server", 3], "env": {"TOKEN": "x", "N": 5}, "cwd": "/tmp"},
            "web": {"type": "http", "url": "https://mcp.example.com/mcp", "headers": {"Authorization": "Bearer t"}},
            "surf": {"serverUrl": "https://surf.example.com/sse", "type": "sse"},
            "gem": {"httpUrl": "https://g.example.com/mcp"},
            "open": {"type": "local", "command": ["bun", "x", "it"], "environment": {"A": "b"}, "enabled": true},
            "off": {"command": "x", "disabled": true}, "out": {"command": "x", "enabled": false},
            "bad name!": {"command": "x"}, "empty": {}, "mine": {"command": "y", "trust": true}}}"#).unwrap();
        let c = load_config(&p).unwrap();
        assert_eq!(c.keys().map(String::as_str).collect::<Vec<_>>(), ["gem", "gh", "mine", "open", "surf", "web"]);
        assert_eq!(c["gh"], Spec { command: "npx".into(), args: vec!["-y".into(), "server".into(), "3".into()],
            env: [("TOKEN".into(), "x".into()), ("N".into(), "5".into())].into(), cwd: Some("/tmp".into()), ..Spec::default() });
        assert!(c["mine"].trust && !c["gh"].trust && c["surf"].sse && !c["web"].sse);
        assert_eq!((c["web"].url.as_str(), c["web"].headers["Authorization"].as_str()), ("https://mcp.example.com/mcp", "Bearer t"));
        assert_eq!((c["open"].what(), c["open"].env["A"].as_str()), ("bun x it".into(), "b"));
        assert_eq!(all(&p).unwrap().len(), 8);
        std::fs::write(&p, r#"{"a": {"command": "x"}}"#).unwrap(); // servers at the top level
        assert_eq!(load_config(&p).unwrap().len(), 1);
        std::fs::write(&p, "{ not json").unwrap();
        assert!(load_config(&p).unwrap_err().contains("mcp.json"));
        assert!(put(&p, "x", &typed("npx y").unwrap()).is_err(), "a damaged file isn't written over");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{ not json");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn one_server_is_changed_and_the_rest_stays() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;
        let d = dir("edit");
        let p = d.join("mcp.json");
        put(&p, "gh", &typed("TOKEN=abc npx -y '@x/server github' --all").unwrap()).unwrap();
        #[cfg(unix)]
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600, "there may be keys in it");
        let c = load_config(&p).unwrap();
        assert_eq!((c["gh"].what().as_str(), c["gh"].env["TOKEN"].as_str()), ("npx -y '@x/server github' --all", "abc"));
        std::fs::write(&p, r#"{"note": "mine", "mcpServers": {"old": {"command": "x", "autoApprove": ["a"]}}}"#).unwrap();
        put(&p, "web", &typed("https://a.example/mcp").unwrap()).unwrap();
        switch(&p, "old", false).unwrap();
        let v = read(&p).unwrap();
        assert_eq!((&v["note"], &v["mcpServers"]["old"]["autoApprove"][0], &v["mcpServers"]["old"]["disabled"]), (&json!("mine"), &json!("a"), &json!(true)));
        assert_eq!(load_config(&p).unwrap().len(), 1);
        switch(&p, "old", true).unwrap();
        assert_eq!(load_config(&p).unwrap().len(), 2);
        remove(&p, "old").unwrap();
        assert!(remove(&p, "old").unwrap_err().contains("no server old") && switch(&p, "old", true).is_err());
        for bad in ["", "a b", "a.b", "ä"] {
            assert!(put(&p, bad, &typed("x").unwrap()).is_err(), "{bad}");
        }
        for bad in ["", "A=b", "'open", "https://a b", "{}", "{"] {
            assert!(typed(bad).is_err(), "{bad}");
        }
        assert_eq!(typed(r#"{"mcpServers": {"x": {"url": "https://x.example/mcp"}}}"#).unwrap().url, "https://x.example/mcp");
        assert_eq!(name_for("GitHub (work)!"), "github-work");
        trust(&p, "web", true).unwrap();
        assert!(load_config(&p).unwrap()["web"].trust);
        for (what, name) in [("https://mcp.linear.app/mcp", "linear"), ("https://mcp.notion.com/sse", "notion"), ("https://api.githubcopilot.com/mcp/", "githubcopilot"), ("http://127.0.0.1:8080/files/mcp", "files"),
                             ("http://localhost:3000/mcp", "localhost"), ("npx -y @modelcontextprotocol/server-github", "github"), ("npx -y @playwright/mcp@latest", "server"), ("uvx mcp-server-time --local-timezone=x", "time"),
                             ("docker run -i --rm ghcr.io/github/github-mcp-server", "github"), ("python3 /home/me/my_tools.py", "my-tools"), ("/usr/bin/notes", "notes")] {
            assert_eq!(name_of(&typed(what).unwrap()), name, "{what}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_other_programs_know_is_found_once() {
        let d = dir("else");
        let w = |f: &str, t: &str| {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        w("mcp.json", r#"{"mcpServers": {"notes": {"command": "notes"}}}"#);
        w(".config/Claude/claude_desktop_config.json", r#"{"mcpServers": {"My Notes": {"command": "notes"}, "GitHub": {"command": "gh-mcp"}}}"#);
        w(".cursor/mcp.json", r#"{"mcpServers": {"gh": {"command": "gh-mcp"}, "Linear": {"url": "https://l.example/mcp"}}}"#);
        w(".config/Code/User/mcp.json", r#"{"servers": {"files": {"type": "stdio", "command": "files"}}}"#);
        w("p/.mcp.json", r#"{"mcpServers": {"db": {"command": "db", "disabled": true}, "web": {"command": "web"}}}"#);
        let got: Vec<(String, &str)> = elsewhere(&d.join("mcp.json"), &d, Some(&d.join("p"))).into_iter().map(|k| (k.name, k.from)).collect();
        assert_eq!(got, [("github".to_string(), "Claude Desktop"), ("linear".into(), "Cursor"), ("files".into(), "VS Code"), ("web".into(), "this project")]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_is_left_open_is_filled_in() {
        std::env::set_var("CHUCK_MCP_T", "secret");
        assert_eq!(filled("Bearer ${CHUCK_MCP_T}/${env:CHUCK_MCP_T}/${CHUCK_MCP_NONE:-or}").unwrap(), "Bearer secret/secret/or");
        assert_eq!(filled("$HOME {x} ${}").unwrap(), "$HOME {x} ${}");
        assert_eq!(filled("${CHUCK_MCP_NONE}").unwrap_err(), "it needs ${CHUCK_MCP_NONE}, and that isn't set");
    }

    #[test]
    fn a_service_many_have_is_put_in_by_its_name() {
        for k in SERVICES {
            let s = Spec { url: k.url.into(), ..Spec::default() };
            assert!(name_ok(k.name) && k.url.starts_with("https://") && name_of(&s) == k.name && !k.what.ends_with('.'), "{}", k.name);
            assert_eq!(typed(k.title).unwrap().url, k.url, "{}", k.title);
        }
        let mut names: Vec<&str> = SERVICES.iter().map(|k| k.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SERVICES.len());
        assert_eq!(typed("notion --flag").unwrap().command, "notion", "with something behind it, it is a program");
    }
}
