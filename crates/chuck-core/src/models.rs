//! The models Chuck thinks with: one does the whole job, and one with eyes
//! describes screenshots (the same one, when it can see).

use serde::{Deserialize, Serialize};

/// The model that does the work on SiliconFlow (and in tests).
pub const MAIN_MODEL: &str = "deepseek-ai/DeepSeek-V4.1-Flash-1017";
/// The eyes there: what a screenshot shows.
pub const VISION_MODEL: &str = "zai-org/GLM-5.3-Flash";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Models {
    pub main: String,
    pub vision: String,
}

impl Default for Models {
    fn default() -> Models {
        Models { main: MAIN_MODEL.into(), vision: VISION_MODEL.into() }
    }
}

/// Not for chatting with: pictures, voices, search indexes, filters.
fn other_kind(m: &str) -> bool {
    let m = m.to_lowercase();
    ["embed", "rerank", "whisper", "tts", "audio", "image", "imagen", "realtime", "transcri", "moderation", "guard", "ocr",
     "speech", "video", "dall-e", "sora", "veo", "omni", "live", "robotics", "computer-use", "multi-agent"].iter().any(|k| m.contains(k))
}

/// An id without its date or build number: `X-Flash-1017` is of the family `x-flash`.
fn family(id: &str) -> String {
    let id = id.to_lowercase();
    let cut = id.trim_end_matches(|c: char| c.is_ascii_digit());
    if cut.len() < id.len() && cut.ends_with('-') && id.len() - cut.len() >= 3 { cut.trim_end_matches('-').to_string() } else { id }
}

/// The best of `live` for `want`: the closest of its family, else the first
/// that one of `prefer` (ids, or how they start) names.
fn pick(live: &[String], want: &str, prefer: &[&str]) -> Option<String> {
    // a bigger sibling (`-Pro`, `-Max`) costs more: only when it's all there is
    let pricier = |m: &str| ["-pro", "-max"].iter().any(|x| m.to_lowercase().contains(x) && !want.to_lowercase().contains(x));
    let closest = |fam: &str, same: &str| live.iter().filter(|m| !other_kind(m) && m.to_lowercase().starts_with(fam))
        .min_by_key(|m| (pricier(m), strsim(m, same), m.len())).cloned();
    if !want.is_empty() {
        if let Some(m) = closest(&family(want), want) {
            return Some(m);
        }
    }
    prefer.iter().find_map(|p| live.iter().find(|m| m.eq_ignore_ascii_case(p)).cloned().or_else(|| closest(&p.to_lowercase(), p)))
}

/// The best DeepSeek V4.1 of `live`: the Pro when there is one, else the
/// Flash, and of those the newest build (`…-1214` is the 14th of December).
pub fn best_deepseek(live: &[String]) -> Option<String> {
    live.iter().filter(|m| !other_kind(m)).filter_map(|m| {
        let id = m.to_lowercase();
        let rest = id.rsplit('/').next()?.strip_prefix("deepseek-v4.1")?;
        if rest.contains(':') || !(rest.is_empty() || rest.starts_with('-')) {
            return None; // a free tier that is cut short, or another version (4.10)
        }
        let kind = if rest.contains("-pro") { 2 } else if rest.contains("-flash") { 1 } else { 0 };
        // month and day, no year: the first builds are from October 2026, so an early month is a later year
        let build = rest.rsplit('-').next().filter(|b| b.len() == 4).and_then(|b| b.parse::<u32>().ok())
            .map_or(0, |b| if b < 900 { b + 1200 } else { b });
        Some(((kind, build, std::cmp::Reverse(m.len())), m))
    }).max().map(|(_, m)| m.clone())
}

impl Models {
    /// Point the intended ids at the account's live model list: the exact id
    /// when it's there, else the closest of its family, else the first of
    /// the service's own (`main`, `vision`). An empty list changes nothing.
    /// Returns what changed.
    pub fn resolve_with(&mut self, live: &[String], main: &[&str], vision: &[&str]) -> Vec<(String, String)> {
        let mut changes = Vec::new();
        for (slot, prefer) in [(&mut self.main, main), (&mut self.vision, vision)] {
            if live.is_empty() || live.iter().any(|m| m == slot.as_str()) || (slot.is_empty() && prefer.is_empty()) {
                continue;
            }
            if let Some(b) = pick(live, slot, prefer) {
                changes.push((slot.clone(), b.clone()));
                *slot = b;
            }
        }
        changes
    }

    pub fn resolve(&mut self, live: &[String]) -> Vec<(String, String)> {
        self.resolve_with(live, &[], &[])
    }
}

/// The free model that is best at long work, of those there are today: they come and go. Never one that costs something.
pub fn best_free(live: &[String]) -> Option<String> {
    const GOOD: &[&str] = &["glm-5", "deepseek-v4", "kimi-k", "minimax-m", "qwen3.8", "qwen3.6", "qwen3.5", "qwen3-coder", "intellect-4", "particle-1", "nemotron-3-ultra", "nemotron-3-super",
                            "gpt-oss-120b", "glm", "deepseek", "qwen3"];
    for_chat(live).into_iter().rev().filter(|m| m.to_lowercase().ends_with(":free")).filter_map(|m| {
        let id = m.rsplit('/').next().unwrap_or(&m).to_lowercase();
        let small = ["-mini", "-nano", "-lite", "-tiny", "-air", "-small"].iter().any(|k| id.contains(k)) || id.split(['-', ':', '_']).filter_map(|p| p.strip_suffix('b')?.parse::<f32>().ok()).any(|b| b < 30.0);
        Some((GOOD.iter().position(|g| id.starts_with(g)).filter(|_| !small)?, m))
    }).min_by_key(|(n, _)| *n).map(|(_, m)| m)
}

/// The models of a list one can chat with, by name (to choose from).
pub fn for_chat(live: &[String]) -> Vec<String> {
    let mut l: Vec<String> = live.iter().filter(|m| !other_kind(m)).cloned().collect();
    l.sort_by_cached_key(|m| m.rsplit('/').next().unwrap_or(m).to_lowercase());
    l
}

/// For a service nobody told Chuck about: the model of its list that is best
/// known to see long work with tools through. DeepSeek V4.1 before all, open
/// models before those that cost many times as much, none of the tiny ones
/// while there is another.
pub fn best_known(live: &[String]) -> Option<String> {
    const GOOD: &[&str] = &["deepseek-v4", "glm-5", "kimi-k2", "qwen3.5", "minimax-m", "qwen3-coder", "gpt-oss-120b", "claude-sonnet", "claude-opus", "gpt-6",
                            "gpt-5", "gemini", "deepseek", "glm", "qwen3", "gpt-oss", "mistral-large", "devstral", "llama"];
    best_deepseek(live).or_else(|| {
        let chat = for_chat(live);
        let rank = |m: &String| {
            let id = m.rsplit('/').next().unwrap_or(m).to_lowercase();
            // `-8b`, `:4b`: how many billions it has
            let size = id.split(['-', ':', '_']).filter_map(|p| p.strip_suffix('b')?.parse::<f32>().ok()).fold(f32::MAX, f32::min);
            let small = size < 12.0 || ["-mini", "-nano", "-lite", "-tiny"].iter().any(|k| id.contains(k)) || id.contains(":free");
            (small, GOOD.iter().position(|g| id.starts_with(g)).unwrap_or(GOOD.len()))
        };
        // (of one family the newest: the last by name)
        chat.iter().rev().min_by_key(|m| rank(m)).cloned()
    })
}

fn strsim(a: &str, b: &str) -> usize {
    // characters not shared at the start: enough to prefer "...Flash-1017" over "...Flash-Pro"
    let common = a.chars().zip(b.chars()).take_while(|(x, y)| x.eq_ignore_ascii_case(y)).count();
    a.len().max(b.len()) - common
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_to_the_live_ids() {
        let mut f = Models::default();
        let live = vec!["deepseek-ai/DeepSeek-V4.1-Flash".to_string(), "zai-org/GLM-5.3-Flash".to_string(),
                        "deepseek-ai/DeepSeek-V4.1-Pro".to_string()];
        let ch = f.resolve(&live);
        assert_eq!(f.main, "deepseek-ai/DeepSeek-V4.1-Flash");
        assert_eq!(f.vision, VISION_MODEL);
        assert_eq!(ch.len(), 1);
        let mut g = Models::default();
        g.resolve(&["deepseek-ai/DeepSeek-V4.1-Flash-1017".into()]);
        assert_eq!(g.main, MAIN_MODEL);
        let mut m = Models::default();
        m.resolve(&["deepseek-ai/DeepSeek-V4.1-Flash-Max".into(), "deepseek-ai/DeepSeek-V4.1-Flash-0731".into()]);
        assert_eq!(m.main, "deepseek-ai/DeepSeek-V4.1-Flash-0731", "not the pricier Max");
    }

    #[test]
    fn the_best_deepseek_is_the_newest_build() {
        let best = |l: &[&str]| best_deepseek(&l.iter().map(|m| m.to_string()).collect::<Vec<_>>());
        let f = "deepseek-ai/DeepSeek-V4.1-Flash";
        assert_eq!(best(&["deepseek-ai/DeepSeek-V4-Pro", f, &format!("{f}-1017"), &format!("{f}-1214")]).unwrap(), format!("{f}-1214"));
        assert_eq!(best(&[&format!("{f}-1214"), &format!("{f}-0212")]).unwrap(), format!("{f}-0212"), "February comes after December");
        assert_eq!(best(&[&format!("{f}-1214"), "deepseek-ai/DeepSeek-V4.1-Pro", &format!("Pro/{f}")]).unwrap(), "deepseek-ai/DeepSeek-V4.1-Pro");
        assert_eq!(best(&["deepseek/deepseek-v4.1-flash:free", "deepseek/deepseek-v4.1-flash"]).unwrap(), "deepseek/deepseek-v4.1-flash");
        assert_eq!(best(&["deepseek-ai/DeepSeek-V4-Pro", "deepseek-ai/DeepSeek-V4.10-X", "deepseek-ai/DeepSeek-V4.1-Flash-OCR"]), None);
    }

    #[test]
    fn what_is_free_stays_free() {
        let best = |l: &[&str]| best_free(&l.iter().map(|m| m.to_string()).collect::<Vec<_>>()).unwrap_or_default();
        assert_eq!(best(&["z-ai/glm-5.3", "deepseek/deepseek-v4.1-flash", "nvidia/nemotron-3-super-120b-a12b:free", "z-ai/glm-5.2:free", "z-ai/glm-5.3:free", "google/gemma-4-31b-it:free"]), "z-ai/glm-5.3:free");
        assert_eq!(best(&["z-ai/glm-5.3", "qwen/qwen3-8b:free", "nvidia/nemotron-3-nano-30b-a3b:free", "openai/gpt-oss-120b:free"]), "openai/gpt-oss-120b:free");
        // none that is known to manage: not one that costs something instead
        assert_eq!((best(&["z-ai/glm-5.3", "some/new-thing:free"]), best(&[])), (String::new(), String::new()));
    }

    #[test]
    fn an_unknown_service_starts_with_a_model_that_can_work() {
        let best = |l: &[&str]| best_known(&l.iter().map(|m| m.to_string()).collect::<Vec<_>>());
        let many = ["MiniMaxAI/MiniMax-M2.5", "Qwen/Qwen3-8B", "Qwen/Qwen3.5-397B-A17B", "zai-org/GLM-4.6", "zai-org/GLM-5", "BAAI/bge-reranker"];
        assert_eq!(best(&many).unwrap(), "zai-org/GLM-5");
        assert_eq!(best(&[&many[..], &["deepseek-ai/DeepSeek-V4-Flash", "deepseek-ai/DeepSeek-V4.1-Flash"]].concat()).unwrap(), "deepseek-ai/DeepSeek-V4.1-Flash");
        assert_eq!(best(&["llama3.2:3b", "qwen3-coder:30b", "glm-5:4b"]).unwrap(), "qwen3-coder:30b", "not a tiny one");
        assert_eq!(best(&["phi-4:3b", "text-embedding-3"]).unwrap(), "phi-4:3b", "whatever it has");
        assert_eq!(best(&["text-embedding-3"]), None);
        assert_eq!(for_chat(&many.map(String::from)), ["zai-org/GLM-4.6", "zai-org/GLM-5", "MiniMaxAI/MiniMax-M2.5", "Qwen/Qwen3-8B", "Qwen/Qwen3.5-397B-A17B"]);
    }

    #[test]
    fn another_services_models_are_picked_from_its_own_list() {
        let live: Vec<String> = ["gpt-6.2-sol-audio", "gpt-6.2-sol", "gpt-6-luna", "text-embedding-3"].map(String::from).into();
        let mut m = Models { main: String::new(), vision: String::new() };
        m.resolve_with(&live, &["gpt-7", "gpt-6.2-sol"], &[]);
        assert_eq!((m.main.as_str(), m.vision.as_str()), ("gpt-6.2-sol", ""));
        // the start of an id is enough (Ollama's carry a size)
        let mut m = Models { main: String::new(), vision: String::new() };
        m.resolve_with(&["llama3.3:70b".into(), "qwen3-coder:30b".into()], &["qwen3-coder", "llama"], &["llava"]);
        assert_eq!((m.main.as_str(), m.vision.as_str()), ("qwen3-coder:30b", ""));
        // a model of the user's own choice that nothing on the list resembles stays theirs
        let mut m = Models { main: "my-tune".into(), vision: String::new() };
        assert!(m.resolve_with(&live, &[], &[]).is_empty());
        assert_eq!(for_chat(&live), vec!["gpt-6-luna", "gpt-6.2-sol"]);
        assert_eq!(family("claude-opus-5-6"), "claude-opus-5-6", "a version isn't a date");
    }
}
