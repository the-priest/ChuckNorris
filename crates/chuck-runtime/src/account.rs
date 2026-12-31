//! Whose model answers: the service the user chose, its key and models, as
//! settings.json keeps them.
//!
//! `provider` names the one in use; `providers` holds what each needs
//! (`{"openai": {"key": …, "model": …, "vision": …, "base": …}}`), so
//! switching back and forth loses nothing. SiliconFlow's stay under the
//! names older versions of Chuck saved them in.

use chuck_model::{is_local, provider, ChatModel, ModelError, Provider, Tuning, PROVIDERS};
use chuck_store::Settings;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

/// What to do when there is no one to ask.
pub const NOT_CONNECTED: &str = "Chuck isn't connected to an AI yet. Run `chuck setup` (or open its window) \
    and paste an API key: OpenRouter (it has free models, no card needed: https://openrouter.ai/keys), SiliconFlow (DeepSeek V4.1, \
    very cheap), Claude, OpenAI, Google, DeepSeek…, or run a free model on this computer with Ollama (https://ollama.com)";

/// A service, ready to be asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub provider: &'static Provider,
    pub base: String,
    /// "" for a server that wants none.
    pub key: String,
    /// The environment variable the key came from, when it wasn't saved in Chuck.
    pub from_env: Option<&'static str>,
    /// Left to Chuck, he takes a free model there (see [`connecting`]).
    pub free: bool,
}

/// The services, the one that came first in older Chucks before the others: who has two keys and never chose stays where he is.
fn as_ever() -> impl Iterator<Item = &'static Provider> {
    provider("siliconflow").into_iter().chain(PROVIDERS.iter().filter(|p| p.id != "siliconflow"))
}

/// The first with a key of its own.
pub fn with_key(s: &Settings) -> Option<&'static Provider> {
    as_ever().find(|p| get(s, p.id, "key").is_some())
}

/// A key is about to be saved. For one who is new at OpenRouter, Chuck begins with a free model; who has been there before
/// keeps what he has.
pub fn connecting(s: &mut Settings, p: &Provider, key: &str) {
    if p.id == "openrouter" && !key.trim().is_empty() && get(s, p.id, "key").is_none() && get(s, p.id, "model").is_none() {
        put(s, p.id, "free", "yes");
    }
    put(s, p.id, "key", key);
}

/// Where a service's `field` (key, base, model, vision) is kept, for the
/// one that has names of its own.
fn legacy(id: &str, field: &str) -> Option<&'static str> {
    (id == "siliconflow").then_some(match field {
        "key" => "siliconflow_api_key",
        "base" => "siliconflow_base_url",
        "model" => "fleet_deepseek_model",
        _ => "fleet_glm_model",
    })
}

/// What is saved for a service.
pub fn get(s: &Settings, id: &str, field: &str) -> Option<String> {
    let v = match legacy(id, field) {
        Some(k) => s.str(k),
        None => s.map.get("providers").and_then(|p| p.get(id)).and_then(|p| p.get(field)).and_then(Value::as_str),
    };
    v.map(str::trim).filter(|v| !v.is_empty()).map(String::from)
}

/// Save it ("" forgets it). The settings still have to be saved.
pub fn put(s: &mut Settings, id: &str, field: &str, value: &str) {
    let value = value.trim();
    if let Some(k) = legacy(id, field) {
        if value.is_empty() { s.map.remove(k); } else { s.set(k, value.into()); }
        return;
    }
    let all = s.map.entry("providers").or_insert_with(|| json!({}));
    if !all.is_object() {
        *all = json!({});
    }
    let one = all.as_object_mut().unwrap().entry(id).or_insert_with(|| json!({}));
    if !one.is_object() {
        *one = json!({});
    }
    let one = one.as_object_mut().unwrap();
    if value.is_empty() { one.remove(field); } else { one.insert(field.into(), value.into()); }
}

fn env_key(p: &'static Provider) -> Option<(String, &'static str)> {
    p.env.iter().find_map(|v| std::env::var(v).ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).map(|k| (k, *v)))
}

/// Is Ollama running on this computer?
pub fn ollama_here() -> bool {
    let a = std::net::SocketAddr::from(([127, 0, 0, 1], 11434));
    std::net::TcpStream::connect_timeout(&a, Duration::from_millis(150)).is_ok()
}

/// The service in use: the one chosen, else the only sign of one there is
/// (a saved key, a key in the environment, Ollama running here).
pub fn chosen(s: &Settings) -> Option<&'static Provider> {
    if let Some(p) = s.str("provider").and_then(provider) {
        return Some(p);
    }
    with_key(s).or_else(|| as_ever().find(|p| env_key(p).is_some()))
        .or_else(|| provider("ollama").filter(|_| ollama_here()))
}

/// A machine on the same local network (a home server running Ollama).
fn is_lan(base: &str) -> bool {
    let host = base.split("://").nth(1).unwrap_or("").split(['/', ':']).next().unwrap_or("");
    host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_private() || ip.is_link_local())
        || host.ends_with(".local") || host.ends_with(".lan") || (!host.is_empty() && !host.contains('.'))
}

/// Everything needed to ask it. Err: what the user has to do first.
pub fn account(s: &Settings) -> Result<Account, String> {
    let p = chosen(s).ok_or_else(|| match &s.problem {
        // (the key was in there: say where it went)
        Some(lost) => format!("{lost}. {NOT_CONNECTED}"),
        None => NOT_CONNECTED.to_string(),
    })?;
    account_of(s, p)
}

pub fn account_of(s: &Settings, p: &'static Provider) -> Result<Account, String> {
    let base = get(s, p.id, "base").unwrap_or_else(|| p.base.to_string());
    if base.is_empty() {
        return Err("no address for your own service yet: run `chuck setup`, or set it in Settings".into());
    }
    let (key, from_env) = match get(s, p.id, "key") {
        Some(k) => (k, None),
        None => env_key(p).map_or((String::new(), None), |(k, v)| (k, Some(v))),
    };
    if key.is_empty() && p.needs_key() && !is_local(&base) {
        return Err(format!("no API key for {} yet: run `chuck setup`, or add it in Settings (make one at {})", p.name, p.keys));
    }
    if !base.starts_with("https://") && !is_local(&base) && !is_lan(&base) {
        return Err(format!("{base} isn't https: your key and everything Chuck reads would travel in the open"));
    }
    Ok(Account { provider: p, base, key, from_env, free: get(s, p.id, "free").is_some() })
}

impl Account {
    /// What it is called in a sentence. (One of the user's own: where it is.)
    pub fn name(&self) -> &str {
        match self.provider.id {
            "custom" => self.base.split("://").last().and_then(|b| b.split('/').next()).unwrap_or(&self.base),
            _ => self.provider.name.split(" (").next().unwrap_or(self.provider.name),
        }
    }

    /// What a model there costs, in words. (None: nothing, or it isn't known.)
    pub fn price(&self, model: &str) -> Option<String> {
        if chuck_model::is_near(&self.base) { None } else { chuck_model::price_words(model) }
    }

    /// The computer it runs on is this one.
    pub fn local(&self) -> bool {
        is_local(&self.base)
    }

    /// Tells one account's model list from another's (the key isn't in it).
    pub fn tag(&self) -> String {
        format!("{} {} {}", self.provider.id, self.base,
                &chuck_store::checkpoint::sha1_hex(self.key.as_bytes())[..12])
    }

    pub fn tuning(&self, s: &Settings) -> Tuning {
        // how long a silence is normal: a queue on SiliconFlow is worth asking again; others may think for
        // minutes without a word, and this computer may first have to load the model
        let quiet = if self.local() { 900.0 } else if self.provider.id == "siliconflow" { 90.0 } else { 300.0 };
        // (Claude is told once for the whole job: it thinks by itself where it helps, and this is how hard)
        let effort = match crate::setup::thinking(s) {
            crate::setup::Thinking::Always(e) => e.key(),
            crate::setup::Thinking::Off => "low",
            crate::setup::Thinking::Smart => s.str("effort").unwrap_or("medium"),
        };
        Tuning { stall: Duration::from_secs_f64(s.num("stall_seconds", quiet, 20.0, 1800.0)),
                 effort: effort.to_string(), local_ctx: local_context(s) }
    }

    pub fn connect(&self, s: &Settings) -> Arc<dyn ChatModel> {
        chuck_model::connect(self.provider, &self.base, &self.key, &self.tuning(s))
    }

    /// Its models, asked for now: that it answers and takes the key.
    pub fn check(&self, s: &Settings) -> Result<Vec<String>, String> {
        let live = self.connect(s).list_models().map_err(|e| self.explain(&e))?;
        if live.is_empty() && self.provider.id == "ollama" {
            return Err("Ollama is running but has no model yet: run `ollama pull qwen3` (or any other), then try again".into());
        }
        Ok(live)
    }

    /// What an error from it means, in words that say what to do.
    pub fn explain(&self, e: &ModelError) -> String {
        match e {
            ModelError::Unauthorized => format!("{} rejected the key{}: make one at {} and run `chuck setup` (or paste it in \
                Settings)", self.provider.name, self.from_env.map(|v| format!(" in {v}")).unwrap_or_default(), self.provider.keys),
            ModelError::Network(_) | ModelError::Timeout if self.provider.id == "ollama" =>
                format!("Ollama isn't answering at {}: start it with `ollama serve` (get it from https://ollama.com)", self.base),
            ModelError::Network(_) | ModelError::Timeout if self.local() =>
                format!("nothing answers at {}: start {} first", self.base, if self.provider.id == "custom" { "the server there".into() } else { format!("{} and its server", self.provider.name) }),
            e => format!("{}: {e}", self.provider.name),
        }
    }
}

/// Tokens of context for a model on this computer. What a bigger one costs
/// is memory; a smaller one forgets the job's beginning.
pub fn local_context(s: &Settings) -> u32 {
    s.num("local_context", 32_768.0, 8_192.0, 1_048_576.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(pairs: &[(&str, &str, &str)]) -> Settings {
        let mut s = Settings::default();
        for (id, field, v) in pairs {
            put(&mut s, id, field, v);
        }
        s
    }

    #[test]
    fn each_service_keeps_its_own_and_the_old_names_still_work() {
        let mut s = with(&[("openai", "key", "sk-proj-1"), ("anthropic", "key", " sk-ant-2 "), ("siliconflow", "key", "sk-3")]);
        assert_eq!(s.api_key(), Some("sk-3"), "where older versions look");
        s.set("provider", "anthropic".into());
        let a = account(&s).unwrap();
        assert_eq!((a.provider.id, a.key.as_str(), a.base.as_str()), ("anthropic", "sk-ant-2", "https://api.anthropic.com"));
        s.set("provider", "openai".into());
        assert_eq!(account(&s).unwrap().key, "sk-proj-1");
        put(&mut s, "openai", "key", "");
        assert!(account(&s).unwrap_err().contains("platform.openai.com"), "says where to make one");
        assert_ne!(a.tag(), account_of(&s, provider("siliconflow").unwrap()).unwrap().tag());
        assert!(!a.tag().contains("sk-ant"));
    }

    #[test]
    fn a_saved_key_is_enough_and_an_open_line_is_refused() {
        // no `provider` chosen (every older settings.json): the saved key says who
        assert_eq!(account(&with(&[("openrouter", "key", "sk-or-1"), ("siliconflow", "key", "sk-x")])).unwrap().provider.id, "siliconflow", "who never chose stays where he was");
        // new at OpenRouter: free. One who was there already isn't moved to another model by a new key
        let mut new = with(&[]);
        connecting(&mut new, provider("openrouter").unwrap(), "sk-or-1");
        let mut old = with(&[("openrouter", "key", "sk-or-1")]);
        connecting(&mut old, provider("openrouter").unwrap(), "sk-or-2");
        assert_eq!((account(&new).unwrap().free, account(&old).unwrap().free, account(&old).unwrap().key.as_str()), (true, false, "sk-or-2"));
        assert_eq!(account(&with(&[("siliconflow", "key", "sk-x")])).unwrap().provider.id, "siliconflow");
        assert_eq!(account(&with(&[("groq", "key", "gsk_x")])).unwrap().provider.id, "groq");
        let mut s = with(&[("custom", "base", "http://models.example.com/v1"), ("custom", "key", "k")]);
        s.set("provider", "custom".into());
        assert!(account(&s).unwrap_err().contains("https"));
        for ok in ["https://models.example.com/v1", "http://192.168.1.20:11434", "http://localhost:8080/v1", "http://nas.local:1234/v1"] {
            put(&mut s, "custom", "base", ok);
            assert!(account(&s).is_ok(), "{ok}");
        }
    }
}
