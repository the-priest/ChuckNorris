//! What a call costs, from the usage the API actually reports.
//!
//! List prices in USD per 1M tokens, by the id each service uses (SiliconFlow's
//! as of October 2026, the others December 2026). An unknown model shows
//! tokens without inventing a dollar figure.

use serde::{Deserialize, Serialize};

/// (input, cached input, output) per 1M tokens. Cached `None`: billed as input.
pub type Price = (f64, Option<f64>, f64);

/// What a model nobody here has a price for is counted as. With nothing at all, a spending limit would never be
/// reached; most cost less than this.
pub const UNKNOWN: Price = (1.0, Some(0.25), 5.0);

const PRICES: &[(&str, Price)] = &[
    ("deepseek-ai/deepseek-v4.1-flash", (0.158, Some(0.01), 0.633)),
    ("deepseek-ai/deepseek-v4-flash", (0.14, Some(0.028), 0.28)),
    ("deepseek-ai/deepseek-v4-flash-0731", (0.22, Some(0.014), 0.66)),
    ("zai-org/glm-5.3-flash", (0.15, None, 0.50)),
    ("zai-org/glm-5.3", (1.40, Some(0.26), 4.40)),
    ("zai-org/glm-5.1", (1.40, None, 4.40)),
    ("deepseek-ai/deepseek-v3.2", (0.27, Some(0.135), 0.42)),
    ("deepseek-ai/deepseek-v3", (0.25, None, 1.00)),
    ("qwen/qwen3-8b", (0.0, None, 0.0)),
    ("thudm/glm-4-9b-0414", (0.0, None, 0.0)),
    ("deepseek-ai/deepseek-r1-0528-qwen3-8b", (0.0, None, 0.0)),
    // Anthropic
    ("claude-fable-5-2", (8.0, Some(0.20), 40.0)),
    ("claude-opus-5-6", (4.0, Some(0.20), 20.0)),
    ("claude-opus-5-5", (4.0, Some(0.20), 20.0)),
    ("claude-opus-5", (5.0, Some(0.50), 25.0)),
    ("claude-sonnet-5-6", (2.0, Some(0.10), 10.0)),
    ("claude-sonnet-5-5", (2.0, Some(0.10), 10.0)),
    ("claude-sonnet-5", (2.0, Some(0.20), 10.0)),
    ("claude-haiku-5-5", (0.10, Some(0.01), 0.50)),
    ("claude-haiku-4-5", (1.0, Some(0.10), 5.0)),
    // OpenAI
    ("gpt-6.2-astra", (8.0, Some(0.40), 40.0)),
    ("gpt-6.2-sol", (2.0, Some(0.10), 10.0)),
    ("gpt-6.1-sol", (2.0, Some(0.10), 10.0)),
    ("gpt-6.1-terra", (1.0, Some(0.05), 5.0)),
    ("gpt-6-sol", (2.0, Some(0.20), 10.0)),
    ("gpt-6-luna", (0.10, Some(0.01), 0.50)),
    ("gpt-5.6-terra", (2.0, Some(0.20), 12.0)),
    ("gpt-5.6-luna", (0.20, Some(0.02), 1.20)),
    ("gpt-5.4", (2.5, Some(0.25), 15.0)),
    ("gpt-5.4-mini", (0.75, Some(0.075), 4.50)),
    // Google
    ("gemini-4-argon", (4.0, Some(0.20), 20.0)),
    ("gemini-4-neon", (3.0, Some(0.15), 15.0)),
    ("gemini-4-hydrogen", (1.5, Some(0.075), 7.50)),
    ("gemini-3.8-flash", (0.75, Some(0.075), 3.75)),
    ("gemini-flash-latest", (0.75, Some(0.075), 3.75)),
    // DeepSeek's own
    ("deepseek-v4.1-flash", (0.30, Some(0.006), 1.20)),
    ("deepseek-v4-flash", (0.30, Some(0.006), 1.20)),
    ("deepseek-flash", (0.30, Some(0.006), 1.20)),
    ("deepseek-v4-pro", (1.32, Some(0.044), 3.96)),
    // OpenRouter
    ("deepseek/deepseek-v4.1-flash", (0.05, Some(0.024), 0.24)),
    ("deepseek/deepseek-v4.1-flash-1214", (0.15, Some(0.003), 0.60)),
    ("deepseek/deepseek-v4-flash", (0.09, Some(0.018), 0.18)),
    ("deepseek/deepseek-v4-pro", (0.90, Some(0.20), 1.50)),
    ("google/gemini-4-hydrogen", (1.5, Some(0.075), 7.50)),
    ("openai/gpt-6.2-sol", (2.0, Some(0.10), 10.0)),
    // Groq, Mistral, xAI
    ("openai/gpt-oss-120b", (0.33, Some(0.165), 0.71)),
    ("openai/gpt-oss-20b", (0.17, Some(0.09), 0.36)),
    ("mistral-large-latest", (0.70, Some(0.07), 2.10)),
    ("mistral-medium-latest", (1.5, Some(0.15), 7.50)),
    ("grok-4.7", (2.0, Some(0.50), 6.0)),
    ("grok-4.6", (2.0, Some(0.50), 6.0)),
];

/// OpenRouter takes any free model that can do what is asked (see a picture, for example). There as long as there are free ones.
pub const ANY_FREE: &str = "openrouter/free";

/// One that OpenRouter gives away: `z-ai/glm-5.3:free`, or its own choice among those.
pub fn is_free(id: &str) -> bool {
    id.to_lowercase().ends_with(":free") || id.eq_ignore_ascii_case(ANY_FREE)
}

/// The price of a model: exact id first, then the longest listed id it
/// extends (`deepseek-v4.1-flash-1017` is priced as `deepseek-v4.1-flash`).
pub fn price_for(model: &str) -> Option<Price> {
    let m = model.trim().to_lowercase();
    if is_free(&m) {
        return Some((0.0, Some(0.0), 0.0));
    }
    if let Some((_, p)) = PRICES.iter().find(|(k, _)| *k == m) {
        return Some(*p);
    }
    PRICES.iter().filter(|(k, _)| m.starts_with(&format!("{k}-")))
        .max_by_key(|(k, _)| k.len()).map(|(_, p)| *p)
}

/// "$0.14 in, $0.28 out per million tokens" (None: free, or nobody told Chuck).
pub fn price_words(model: &str) -> Option<String> {
    price_for(model).filter(|(i, _, o)| i + o > 0.0).map(|(i, _, o)| format!("${i:.2} in, ${o:.2} out per million tokens"))
}

/// Models that read images natively.
pub fn sees_images(model: &str) -> bool {
    let m = model.trim().to_lowercase();
    if ["zai-org/glm-5.3-flash", "zai-org/glm-5.3", "qwen/qwen3.6-35b-a3b", "qwen/qwen3.6-27b"]
        .iter().any(|k| m == *k || m.starts_with(&format!("{k}-")))
    {
        return true;
    }
    if m.contains("deepseek-v4.1") {
        return true; // (a build that doesn't is found out by its refusal: see chuck-runtime's `sees`)
    }
    // whole families that do, under any service's name for them
    let name = m.rsplit('/').next().unwrap_or(&m);
    ["claude-", "gpt-5", "gpt-6", "gpt-4o", "gpt-4.1", "gemini-", "grok-4", "mistral-large", "mistral-medium", "mistral-small",
     "pixtral", "llava", "gemma3", "gemma-3", "deepseek-v4-flash", "deepseek-flash", "qwen3.8-27b"]
        .iter().any(|k| name.starts_with(k)) && !m.starts_with("deepseek-ai/") && !m.starts_with("deepseek/")
        || name.contains("-vl") || name.contains("vision")
}

/// Token counts as the API billed them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub prompt: u64,
    pub completion: u64,
    pub cached: u64,
    pub reasoning: u64,
    /// The part of the prompt written to the cache for later turns, where
    /// that costs extra (Claude: a quarter more than plain input).
    #[serde(default)]
    pub written: u64,
    /// What the service says it took for it, in dollars (OpenRouter does).
    #[serde(default)]
    pub paid: Option<f64>,
}

impl Usage {
    /// Read a response's usage block. SiliconFlow/DeepSeek put cache hits at
    /// the top level, OpenAI-style servers under prompt_tokens_details.
    pub fn from_chunk(d: &serde_json::Value) -> Option<Usage> {
        let u = d.get("usage")?.as_object()?;
        let n = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_u64()).unwrap_or(0);
        let prompt = n(u.get("prompt_tokens"));
        let completion = n(u.get("completion_tokens"));
        if prompt == 0 && completion == 0 {
            return None;
        }
        let cached = u.get("prompt_cache_hit_tokens").and_then(|x| x.as_u64())
            .or_else(|| u.get("prompt_tokens_details").and_then(|d| d.get("cached_tokens")).and_then(|x| x.as_u64()))
            .unwrap_or(0).min(prompt);
        let reasoning = n(u.get("completion_tokens_details").and_then(|d| d.get("reasoning_tokens")));
        let paid = u.get("cost").and_then(|x| x.as_f64()).filter(|c| (0.0..1000.0).contains(c));
        Some(Usage { prompt, completion, cached, reasoning, written: 0, paid })
    }

    /// Dollars, or None when the price is unknown. Reasoning tokens are
    /// already inside completion_tokens: never billed twice.
    pub fn cost(&self, price: Option<Price>) -> Option<f64> {
        if self.paid.is_some() {
            return self.paid;
        }
        let (p_in, p_cache, p_out) = price?;
        let fresh = self.prompt.saturating_sub(self.cached) as f64;
        Some((fresh * p_in + self.written as f64 * p_in * 0.25 + self.cached as f64 * p_cache.unwrap_or(p_in) + self.completion as f64 * p_out)
            / 1_000_000.0)
    }

    /// chars/4 when a response carried no usage block (labelled an estimate).
    pub fn estimate(sent_chars: usize, got_chars: usize) -> Usage {
        Usage { prompt: (sent_chars / 4) as u64, completion: (got_chars / 4) as u64, ..Usage::default() }
    }
}

pub fn fmt_usd(x: f64) -> String {
    // -0.0 (an empty sum) is zero dollars, not "$-0.0000"
    let x = if x == 0.0 { 0.0 } else { x };
    if x == 0.0 {
        "$0".into()
    } else if x < 0.01 {
        format!("${x:.4}")
    } else if x < 0.1 {
        format!("${x:.3}")
    } else {
        format!("${x:.2}")
    }
}

pub fn fmt_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fleet_models_are_priced() {
        assert_eq!(price_for("deepseek-ai/DeepSeek-V4.1-Flash-1017"), Some((0.158, Some(0.01), 0.633)));
        assert_eq!(price_for("zai-org/GLM-5.3-Flash"), Some((0.15, None, 0.50)));
        assert!(price_for("someone/unknown").is_none());
        assert_eq!((price_for("deepseek/deepseek-v4.1-flash:free"), price_words("openrouter/free")), (Some((0.0, Some(0.0), 0.0)), None));
        assert!(sees_images("zai-org/GLM-5.3-Flash"));
        assert!(sees_images("deepseek-ai/DeepSeek-V4.1-Flash-1017") && !sees_images("deepseek-ai/DeepSeek-V4-Pro"));
        assert!(sees_images("claude-opus-5-6") && sees_images("gpt-6.2-sol") && sees_images("google/gemini-4-hydrogen"));
        assert!(!sees_images("openai/gpt-oss-120b") && !sees_images("deepseek/deepseek-v4-pro"));
        // the first model each service starts with has a price (a spending cap needs one)
        for p in crate::PROVIDERS.iter().filter(|p| p.needs_key()) {
            assert!(price_for(p.main[0]).is_some(), "{}", p.main[0]);
        }
    }

    #[test]
    fn what_the_service_took_is_what_it_cost() {
        let u = |c: &str| Usage::from_chunk(&serde_json::from_str(&format!(r#"{{"usage":{{"prompt_tokens":1000,"completion_tokens":10{c}}}}}"#)).unwrap()).unwrap();
        assert_eq!(u(r#","cost":0.0123"#).cost(price_for("deepseek-ai/deepseek-v4.1-flash")), Some(0.0123));
        assert_eq!(u(r#","cost":0"#).cost(None), Some(0.0));
        for odd in ["", r#","cost":-1"#, r#","cost":"much""#, r#","cost":{"total":1}"#, r#","cost":null"#] {
            assert_eq!(u(odd).cost(None), None, "{odd}");
        }
    }

    #[test]
    fn usage_and_cost() {
        let d: serde_json::Value = serde_json::json!({"usage": {"prompt_tokens": 1000, "completion_tokens": 200,
            "prompt_cache_hit_tokens": 800, "completion_tokens_details": {"reasoning_tokens": 50}}});
        let u = Usage::from_chunk(&d).unwrap();
        assert_eq!((u.cached, u.reasoning), (800, 50));
        let c = u.cost(price_for("deepseek-ai/deepseek-v4.1-flash")).unwrap();
        assert!((c - (200.0 * 0.158 + 800.0 * 0.01 + 200.0 * 0.633) / 1e6).abs() < 1e-12);
        let w = Usage { prompt: 1000, written: 1000, ..Usage::default() };
        assert!((w.cost(Some((4.0, Some(0.2), 20.0))).unwrap() - 0.005).abs() < 1e-12, "a cache write costs a quarter more");
        assert_eq!(fmt_usd(0.0042), "$0.0042");
        assert_eq!(fmt_usd(-0.0), "$0");
        assert_eq!(fmt_usd([0.0f64; 0].iter().sum::<f64>()), "$0");
        assert_eq!(fmt_tokens(12_500), "12.5k");
    }
}
