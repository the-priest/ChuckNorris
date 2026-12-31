//! Who can answer: every service Chuck knows how to talk to, where its keys
//! come from, and which of its models to start with. Anything else that
//! speaks the OpenAI chat API works too, through `custom` (a base URL).
//!
//! The model lists are an order of preference, not a promise: the ids are
//! checked against the account's live list, so a renamed or retired model
//! falls through to the next one (see `chuck_core::Models::resolve`).

/// How a service is spoken to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Api {
    /// `POST /chat/completions`, streamed.
    OpenAi,
    /// `POST /v1/messages`, streamed.
    Anthropic,
    /// `POST /api/chat`: Ollama's own, because its OpenAI-style endpoint
    /// can't set the context size and quietly cuts a long prompt short.
    Ollama,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Provider {
    /// As it is saved in settings.json.
    pub id: &'static str,
    pub name: &'static str,
    pub base: &'static str,
    pub api: Api,
    /// The page where a key is made ("" for a server of your own).
    pub keys: &'static str,
    /// Environment variables other tools keep this key in.
    pub env: &'static [&'static str],
    /// How its keys start, when that tells it apart from every other.
    pub prefix: &'static str,
    /// Models that do the work, best choice first: an id, or the start of one.
    pub main: &'static [&'static str],
    /// Models that read screenshots, best choice first (none: `main` does, or nothing can).
    pub vision: &'static [&'static str],
    /// One line for the list you choose from.
    pub about: &'static str,
}

impl Provider {
    /// Does it want a key? (A server on your own machine doesn't.)
    pub fn needs_key(&self) -> bool {
        !self.keys.is_empty()
    }
}

pub const PROVIDERS: &[Provider] = &[
    // (the first is the one that is offered: it costs nothing to begin with)
    Provider { id: "openrouter", name: "OpenRouter", base: "https://openrouter.ai/api/v1", api: Api::OpenAi,
               keys: "https://openrouter.ai/keys", env: &["OPENROUTER_API_KEY"], prefix: "sk-or-",
               main: &["deepseek/deepseek-v4.1-flash", "deepseek/deepseek-v4-pro", "deepseek/deepseek-v4-flash"], vision: &["google/gemini-4-hydrogen"],
               about: "free models, no card needed, and nearly every other one" },
    Provider { id: "siliconflow", name: "SiliconFlow", base: "https://api.siliconflow.com/v1", api: Api::OpenAi,
               keys: "https://cloud.siliconflow.com/account/ak", env: &["SILICONFLOW_API_KEY"], prefix: "",
               main: &["deepseek-ai/DeepSeek-V4.1-Flash-1017", "deepseek-ai/DeepSeek-V4.1-Flash", "deepseek-ai/DeepSeek-V4"],
               vision: &["zai-org/GLM-5.3-Flash"], about: "DeepSeek V4.1 and other open models, very cheap" },
    Provider { id: "anthropic", name: "Anthropic (Claude)", base: "https://api.anthropic.com", api: Api::Anthropic,
               keys: "https://platform.claude.com/settings/keys", env: &["ANTHROPIC_API_KEY"], prefix: "sk-ant-",
               main: &["claude-opus-5-6", "claude-opus-5-5", "claude-opus-5"], vision: &[],
               about: "Claude, strongest on long jobs and code" },
    Provider { id: "openai", name: "OpenAI (GPT)", base: "https://api.openai.com/v1", api: Api::OpenAi,
               keys: "https://platform.openai.com/api-keys", env: &["OPENAI_API_KEY"], prefix: "sk-proj-",
               main: &["gpt-6.2-sol", "gpt-6.1-sol", "gpt-6-sol", "gpt-5.6-terra", "gpt-5.4"], vision: &[],
               about: "the GPT models" },
    Provider { id: "gemini", name: "Google (Gemini)", base: "https://generativelanguage.googleapis.com/v1beta/openai",
               api: Api::OpenAi, keys: "https://aistudio.google.com/apikey", env: &["GEMINI_API_KEY"], prefix: "AIza",
               main: &["gemini-4-hydrogen", "gemini-3.8-flash", "gemini-flash-latest", "gemini-3"], vision: &[],
               about: "the Gemini models" },
    Provider { id: "deepseek", name: "DeepSeek", base: "https://api.deepseek.com/v1", api: Api::OpenAi,
               keys: "https://platform.deepseek.com/api_keys", env: &["DEEPSEEK_API_KEY"], prefix: "",
               main: &["deepseek-v4.1-flash", "deepseek-flash", "deepseek-v4-flash", "deepseek-chat"], vision: &[], about: "cheap and good at code" },
    Provider { id: "groq", name: "Groq", base: "https://api.groq.com/openai/v1", api: Api::OpenAi,
               keys: "https://console.groq.com/keys", env: &["GROQ_API_KEY"], prefix: "gsk_",
               main: &["openai/gpt-oss-120b", "qwen/qwen3"], vision: &["qwen/qwen3.8-27b"], about: "open models, very fast" },
    Provider { id: "mistral", name: "Mistral", base: "https://api.mistral.ai/v1", api: Api::OpenAi,
               keys: "https://console.mistral.ai/api-keys", env: &["MISTRAL_API_KEY"], prefix: "",
               main: &["mistral-large-latest", "mistral-medium-latest"], vision: &[], about: "European models" },
    Provider { id: "xai", name: "xAI (Grok)", base: "https://api.x.ai/v1", api: Api::OpenAi, keys: "https://console.x.ai",
               env: &["XAI_API_KEY"], prefix: "xai-", main: &["grok-4.7", "grok-4.6", "grok-4"], vision: &[],
               about: "the Grok models" },
    Provider { id: "ollama", name: "Ollama (on this computer)", base: "http://127.0.0.1:11434", api: Api::Ollama, keys: "",
               env: &[], prefix: "", main: &["qwen3-coder", "gpt-oss", "qwen3", "devstral", "llama"],
               vision: &["qwen3-vl", "gemma3", "llava"], about: "free and private: runs here, no key" },
    Provider { id: "lmstudio", name: "LM Studio (on this computer)", base: "http://127.0.0.1:1234/v1", api: Api::OpenAi,
               keys: "", env: &[], prefix: "", main: &["qwen3-coder", "qwen/qwen3", "openai/gpt-oss"], vision: &[],
               about: "free and private: runs here, no key" },
    Provider { id: "custom", name: "Another service", base: "", api: Api::OpenAi, keys: "", env: &[], prefix: "",
               main: &[], vision: &[], about: "any OpenAI-compatible address" },
];

/// What somebody should know who begins with the free models there.
pub const FREE_MEANS: &str = "The free models answer about 50 requests a day, and some of them learn from what they are sent";

/// The provider saved under this id.
pub fn provider(id: &str) -> Option<&'static Provider> {
    let id = id.trim().to_lowercase();
    PROVIDERS.iter().find(|p| p.id == id)
}

/// Whose key this is, when its beginning says so.
pub fn by_key(key: &str) -> Option<&'static Provider> {
    let k = key.trim();
    PROVIDERS.iter().filter(|p| !p.prefix.is_empty() && k.starts_with(p.prefix)).max_by_key(|p| p.prefix.len())
}

/// A server on this machine: no key needed, and slow to start answering.
pub fn is_local(base: &str) -> bool {
    let rest = base.split("://").nth(1).unwrap_or(base);
    let host = rest.split('/').next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, p)| if p.chars().all(|c| c.is_ascii_digit()) { h } else { host });
    matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

/// A server on this machine or in the same house: one that can be asked how
/// much it holds.
pub fn is_near(base: &str) -> bool {
    let host = crate::openai::host(base);
    is_local(base) || !host.is_empty() && !host.contains('.') || [".local", ".lan", ".home.arpa", ".internal"].iter().any(|e| host.ends_with(e))
        || host.parse::<std::net::Ipv4Addr>().is_ok_and(|a| a.is_private())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_says_whose_it_is_when_it_can() {
        assert_eq!(by_key(" sk-ant-api03-x ").unwrap().id, "anthropic");
        assert_eq!(by_key("sk-or-v1-x").unwrap().id, "openrouter");
        assert_eq!(by_key("sk-proj-x").unwrap().id, "openai");
        assert_eq!(by_key("gsk_x").unwrap().id, "groq");
        // DeepSeek's, SiliconFlow's and OpenAI's older keys all start like this: asked, never guessed
        assert!(by_key("sk-0123456789").is_none());
    }

    #[test]
    fn the_table_is_sound() {
        let mut ids = std::collections::HashSet::new();
        for p in PROVIDERS {
            assert!(ids.insert(p.id), "{} twice", p.id);
            assert!(p.base.is_empty() || p.base.starts_with("https://") || is_local(p.base), "{}: keys go over TLS", p.id);
            assert!(!p.base.ends_with('/'));
            assert_eq!(provider(p.id), Some(p));
        }
        assert!(!provider("ollama").unwrap().needs_key() && provider("openai").unwrap().needs_key());
    }

    #[test]
    fn local_means_this_machine() {
        assert!(is_local("http://127.0.0.1:8080/v1") && is_local("http://localhost/v1") && is_local("http://[::1]:1/v1"));
        assert!(is_near("http://192.168.1.4:8000/v1") && is_near("http://gpu.local:8000/v1") && is_near("http://tower:1234/v1") && !is_near("https://api.siliconflow.com/v1") && !is_near("http://8.8.8.8/v1"));
        assert!(!is_local("https://api.openai.com/v1") && !is_local("https://localhost.evil.com/v1"));
    }
}
