//! Models on this computer, through Ollama's own API: the one that can set
//! the context size (its OpenAI-style endpoint can't, and a prompt longer
//! than the default is cut without a word, tools and all).

use crate::net::{self, each_line, no_nul, Reply, Said, StreamErr};
use crate::pricing::Usage;
use crate::{ChatModel, ChatRequest, ModelError, Outcome, Sink};
use serde_json::{json, Value};
use std::time::Duration;

pub struct Ollama {
    base: String,
    key: String,
    agent: ureq::Agent,
    stall: Duration,
    /// Tokens of context asked for (memory it needs grows with it).
    ctx: u32,
}

impl Ollama {
    pub fn new(base: &str, key: &str, stall: Duration, ctx: u32) -> Ollama {
        let base = base.trim().trim_end_matches('/').trim_end_matches("/v1").to_string();
        Ollama { agent: net::agent(&base, stall), base, key: key.trim().to_string(), stall, ctx }
    }

    fn payload(&self, req: &ChatRequest) -> Value {
        let messages: Vec<Value> = req.messages.iter().map(|m| {
            let (text, pics) = net::parts(&m["content"]);
            let mut o = json!({"role": m["role"], "content": text});
            if !pics.is_empty() {
                o["images"] = pics.into_iter().map(|(_, data)| data).collect();
            }
            o
        }).collect();
        let mut p = json!({"model": req.model, "messages": messages, "stream": true, "options": {
            "num_ctx": self.ctx, "temperature": req.temperature,
            // half the context at most: the rest is for what it reads
            "num_predict": req.max_tokens.min(self.ctx / 2)}});
        if req.unstick {
            p["options"]["repeat_penalty"] = json!(1.2);
        }
        p
    }
}

fn read(resp: Reply, sink: &mut dyn Sink, stall: Duration) -> Result<Outcome, StreamErr> {
    let mut out = Outcome::default();
    let mut events = net::Events::default();
    let r = each_line(resp, sink, stall, |line, sink| {
        let Some(d) = events.add(line)? else { return Ok(Said::Nothing) };
        if let Some(e) = d["error"].as_str() {
            return Err(ModelError::Http { status: 400, message: e.to_string() });
        }
        if let Some(t) = d["message"]["thinking"].as_str().map(no_nul).filter(|t| !t.is_empty()) {
            sink.think(&t);
            out.reasoning.push_str(&t);
        }
        if let Some(t) = d["message"]["content"].as_str().map(no_nul).filter(|t| !t.is_empty()) {
            sink.delta(&t);
            out.text.push_str(&t);
        }
        if d["done"] == true {
            out.finish = Some(d["done_reason"].as_str().unwrap_or("stop").to_string());
            out.usage = Some(Usage { prompt: d["prompt_eval_count"].as_u64().unwrap_or(0),
                                     completion: d["eval_count"].as_u64().unwrap_or(0), ..Usage::default() });
            return Ok(Said::End);
        }
        Ok(Said::Words)
    });
    match r {
        Ok(true) => Ok(out),
        Ok(false) => Err(Box::new((ModelError::Network("the stream ended before the reply".into()),
                                   (!out.text.is_empty()).then_some(out)))),
        Err(e) => Err(Box::new((e, (!out.text.is_empty()).then_some(out)))),
    }
}

impl ChatModel for Ollama {
    fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        let send = || {
            let mut r = self.agent.post(&format!("{}/api/chat", self.base)).header("Content-Type", "application/json");
            if !self.key.is_empty() {
                r = r.header("Authorization", &format!("Bearer {}", self.key));
            }
            r.send(&serde_json::to_vec(&self.payload(req)).unwrap_or_default()[..]).map_err(net::net_err)
        };
        net::run(sink, &req.model, send, |_, _, _| false, |resp, sink| read(resp, sink, self.stall)).map_err(|e| match e {
            ModelError::Http { status: 404, .. } => ModelError::Http { status: 404, message:
                format!("Ollama doesn't have {} yet: run `ollama pull {}`", req.model, req.model) },
            e => e,
        })
    }

    fn list_models(&self) -> Result<Vec<String>, ModelError> {
        let resp = net::once_more(|| net::short(self.agent.get(&format!("{}/api/tags", self.base))).call())?;
        crate::openai::ids(resp, "models", "name")
    }

    fn base(&self) -> &str {
        &self.base
    }
}
