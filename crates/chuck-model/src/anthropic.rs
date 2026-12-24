//! Claude, through Anthropic's own Messages API, streamed.
//!
//! Spoken as plain HTTP like every other provider here: Anthropic's Rust SDK
//! is async only and wants a newer compiler than Chuck does.

use crate::net::{self, each_line, no_nul, Reply, Said, StreamErr};
use crate::pricing::Usage;
use crate::{ChatModel, ChatRequest, ModelError, Notice, Outcome, Sink};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

const VERSION: &str = "2026-10-21";
/// A request Claude's safeguards decline is answered by another Claude
/// model instead of not at all (looking after a PC reads like security work).
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

pub struct Anthropic {
    base: String,
    key: String,
    agent: ureq::Agent,
    stall: Duration,
    /// How hard it works at each reply: low, medium, high, xhigh, max. One
    /// level for the whole job: changing it would empty the prompt cache.
    effort: String,
    /// (model, option) pairs its server refused: asked without them since.
    refused: Mutex<HashSet<(String, &'static str)>>,
}

/// (major, minor) in a model id: `claude-opus-5-6` is (5, 6), `claude-opus-5` (5, 0).
fn version(model: &str) -> (u32, u32) {
    let mut n = model.split(['-', '.', '@']).filter_map(|p| p.parse::<u32>().ok()).filter(|n| *n < 1000);
    (n.next().unwrap_or(0), n.next().unwrap_or(0))
}

/// Has another Claude model to turn to when it declines a request.
fn falls_back(model: &str) -> bool {
    let v = version(model);
    (["opus", "fable", "mythos"].iter().any(|f| model.contains(f)) && v >= (5, 0)) || (model.contains("sonnet") && v >= (5, 5))
}

impl Anthropic {
    pub fn new(base: &str, key: &str, stall: Duration, effort: &str) -> Anthropic {
        let base = base.trim().trim_end_matches('/').trim_end_matches("/v1").to_string();
        let effort = match effort.trim() {
            e @ ("low" | "medium" | "high" | "xhigh" | "max") => e.to_string(),
            _ => "medium".into(),
        };
        Anthropic { agent: net::agent(&base, stall), base, key: key.trim().to_string(), stall, effort,
                    refused: Mutex::default() }
    }

    fn payload(&self, req: &ChatRequest) -> Value {
        let took = |o: &'static str| !self.refused.lock().unwrap().contains(&(req.model.clone(), o));
        let mut system = String::new();
        let mut messages: Vec<Value> = Vec::new();
        for m in &req.messages {
            let (text, pics) = net::parts(&m["content"]);
            if m["role"] == "system" {
                if !system.is_empty() {
                    system.push_str("\n\n");
                }
                system.push_str(&text);
                continue;
            }
            let mut blocks: Vec<Value> = pics.into_iter().map(|(media, data)| json!({"type": "image",
                "source": {"type": "base64", "media_type": media, "data": data}})).collect();
            if !text.trim().is_empty() {
                blocks.push(json!({"type": "text", "text": text}));
            }
            if !blocks.is_empty() {
                messages.push(json!({"role": m["role"], "content": blocks}));
            }
        }
        let mut p = json!({
            "model": req.model,
            // what it thinks counts too, so a short answer still needs room
            "max_tokens": if version(&req.model) >= (4, 6) { 64_000 } else { req.max_tokens.clamp(16_000, 64_000) },
            "stream": true,
            "messages": messages,
        });
        let cache = took("cache_control");
        if !system.is_empty() {
            p["system"] = json!([{"type": "text", "text": system}]);
            if cache {
                p["system"][0]["cache_control"] = json!({"type": "ephemeral"});
            }
        }
        if cache {
            // the conversation so far, for the next turn to reuse
            p["cache_control"] = json!({"type": "ephemeral"});
        }
        if version(&req.model) >= (4, 6) {
            if took("thinking") {
                p["thinking"] = json!({"type": "adaptive", "display": "summarized"});
            }
            if took("effort") {
                p["output_config"] = json!({"effort": self.effort});
            }
        }
        if falls_back(&req.model) && took("fallbacks") {
            p["fallbacks"] = json!("default");
        }
        p
    }
}

fn read(resp: Reply, sink: &mut dyn Sink, stall: Duration) -> Result<Outcome, StreamErr> {
    let mut out = Outcome::default();
    let mut u = Usage::default();
    let mut stop: Option<(String, Value)> = None;
    let mut events = net::Events::default();
    let r = each_line(resp, sink, stall, |line, sink| {
        let Some(data) = line.strip_prefix("data:") else { return Ok(Said::Nothing) };
        let Some(d) = events.add(data.trim())? else { return Ok(Said::Nothing) };
        let count = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64);
        match d["type"].as_str().unwrap_or("") {
            "message_start" => {
                let m = &d["message"];
                out.model = m["model"].as_str().unwrap_or("").to_string();
                let us = &m["usage"];
                u.cached = count(us, "cache_read_input_tokens").unwrap_or(0);
                u.written = count(us, "cache_creation_input_tokens").unwrap_or(0);
                u.prompt = count(us, "input_tokens").unwrap_or(0) + u.cached + u.written;
                Ok(Said::Words)
            }
            "content_block_delta" => {
                let delta = &d["delta"];
                if let Some(t) = delta["text"].as_str().map(no_nul).filter(|t| !t.is_empty()) {
                    sink.delta(&t);
                    out.text.push_str(&t);
                } else if let Some(t) = delta["thinking"].as_str().map(no_nul).filter(|t| !t.is_empty()) {
                    sink.think(&t);
                    out.reasoning.push_str(&t);
                }
                Ok(Said::Words)
            }
            "message_delta" => {
                u.completion = count(&d["usage"], "output_tokens").unwrap_or(u.completion);
                if let Some(s) = d["delta"]["stop_reason"].as_str() {
                    stop = Some((s.to_string(), d["delta"]["stop_details"].clone()));
                }
                Ok(Said::Words)
            }
            "message_stop" => Ok(Said::End),
            "error" => {
                let msg = d["error"]["message"].as_str().unwrap_or("the API stopped the reply").to_string();
                Err(match d["error"]["type"].as_str() {
                    Some("overloaded_error" | "api_error") => ModelError::Http { status: 529, message: msg },
                    Some("rate_limit_error") => ModelError::RateLimited,
                    _ => ModelError::Http { status: 400, message: msg },
                })
            }
            // it thinks for minutes without a word on a hard step; these say it is still there
            "ping" => Ok(Said::Words),
            _ => Ok(Said::Nothing),
        }
    });
    if u.prompt + u.completion > 0 {
        out.usage = Some(u);
    }
    match r {
        Err(e) => return Err(Box::new((e, net::so_far(out)))),
        Ok(false) if stop.is_none() => {
            let e = ModelError::Network("the stream ended before the reply".into());
            return Err(Box::new((e, net::so_far(out))));
        }
        Ok(_) => {}
    }
    let (why, details) = stop.unwrap_or_default();
    match why.as_str() {
        "refusal" => {
            let said = details["explanation"].as_str().or(details["category"].as_str()).unwrap_or("it gave no reason");
            return Err(Box::new((ModelError::Declined(said.to_string()), None)));
        }
        "model_context_window_exceeded" if out.text.is_empty() => {
            return Err(Box::new((ModelError::TooLong("the conversation is past the model's context".into()), None)));
        }
        "max_tokens" | "model_context_window_exceeded" => out.finish = Some("length".into()),
        _ => out.finish = Some("stop".into()),
    }
    Ok(out)
}

impl ChatModel for Anthropic {
    fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        let send = || {
            let body = self.payload(req);
            let mut r = self.agent.post(&format!("{}/v1/messages", self.base))
                .header("x-api-key", &self.key)
                .header("anthropic-version", VERSION)
                .header("Content-Type", "application/json");
            if body.get("fallbacks").is_some() {
                r = r.header("anthropic-beta", FALLBACK_BETA);
            }
            r.send(&serde_json::to_vec(&body).unwrap_or_default()[..]).map_err(net::net_err)
        };
        let adapt = |status: u16, body: &str, sink: &mut dyn Sink| {
            if status != 400 {
                return false;
            }
            let (low, sent) = (body.to_lowercase(), self.payload(req));
            // an option this model doesn't take is left out from then on
            for (option, key, words) in [("fallbacks", "fallbacks", &["fallback", "anthropic-beta"][..]),
                                         ("effort", "output_config", &["effort", "output_config"]),
                                         ("thinking", "thinking", &["thinking"]),
                                         ("cache_control", "cache_control", &["cache_control"])] {
                if sent.get(key).is_some() && words.iter().any(|w| low.contains(w)) {
                    self.refused.lock().unwrap().insert((req.model.clone(), option));
                    sink.notice(Notice::OptionDropped(option));
                    return true;
                }
            }
            false
        };
        net::run(sink, &req.model, send, adapt, |resp, sink| read(resp, sink, self.stall))
    }

    fn list_models(&self) -> Result<Vec<String>, ModelError> {
        let resp = net::once_more(|| net::short(self.agent.get(&format!("{}/v1/models?limit=1000", self.base)))
            .header("x-api-key", &self.key).header("anthropic-version", VERSION).call())?;
        crate::openai::ids(resp, "data", "id")
    }

    fn base(&self) -> &str {
        &self.base
    }
}

/// The JSON of a whole (not streamed) reply.
pub(crate) fn whole(resp: Reply) -> Result<Value, ModelError> {
    let status = resp.status().as_u16();
    let mut body = String::new();
    let _ = resp.into_body().into_reader().take(16 << 20).read_to_string(&mut body);
    if status >= 400 {
        return Err(net::status_err(status, &body));
    }
    serde_json::from_str(&body).map_err(|e| ModelError::Network(format!("not the answer of a model API: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_each_model_is_asked_for() {
        assert_eq!(version("claude-opus-5-6"), (5, 6));
        assert_eq!(version("claude-opus-5"), (5, 0));
        assert_eq!(version("claude-haiku-4-5-20251001"), (4, 5));
        let c = Anthropic::new("https://api.anthropic.com/v1/", "k", Duration::from_secs(5), "silly");
        assert_eq!(c.base(), "https://api.anthropic.com");
        let msgs = vec![json!({"role": "system", "content": "be brief"}), json!({"role": "user", "content": [
            {"type": "text", "text": "what is this?"},
            {"type": "image_url", "image_url": {"url": "data:image/png;base64,QUJD"}}]})];
        let p = c.payload(&ChatRequest::new("claude-opus-5-6", msgs.clone()));
        assert_eq!(p["system"][0]["text"], "be brief");
        assert_eq!(p["system"][0]["cache_control"]["type"], "ephemeral");
        assert_eq!(p["messages"][0]["content"][0]["source"], json!({"type": "base64", "media_type": "image/png", "data": "QUJD"}));
        assert_eq!(p["messages"][0]["content"][1]["text"], "what is this?");
        assert_eq!((&p["thinking"]["type"], &p["output_config"]["effort"]), (&json!("adaptive"), &json!("medium")));
        assert_eq!(p["fallbacks"], "default");
        assert!(p.get("temperature").is_none(), "refused by every current model");
        // an older small model takes none of those
        let p = c.payload(&ChatRequest::new("claude-haiku-4-5", msgs));
        assert!(p.get("thinking").is_none() && p.get("output_config").is_none() && p.get("fallbacks").is_none());
    }
}
