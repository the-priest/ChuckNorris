//! Every service that speaks the OpenAI chat API, streamed: SiliconFlow,
//! OpenAI, Gemini, OpenRouter, DeepSeek, Groq, Mistral, xAI, LM Studio, or
//! any address of your own. They differ in small ways, so an option one
//! refuses is left out from then on instead of failing the job.

use crate::net::{self, each_line, no_nul, Reply, Said, StreamErr};
use crate::pricing::Usage;
use crate::{ChatModel, ChatRequest, Drawn, ModelError, Notice, Outcome, Sink};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) fn host(base: &str) -> String {
    base.split("://").nth(1).unwrap_or(base).split(['/', ':']).next().unwrap_or("").to_lowercase()
}

/// Is this a SiliconFlow endpoint (international or China site)?
pub fn is_siliconflow(base: &str) -> bool {
    let h = host(base);
    ["siliconflow.com", "siliconflow.cn"].iter().any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

/// How a service is told whether, and how much, to think.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Dial {
    /// `enable_thinking`, `thinking_budget`.
    SiliconFlow,
    /// `thinking: {type}`, `reasoning_effort` (low, high, max).
    DeepSeek,
    /// `reasoning: {enabled | max_tokens}`.
    OpenRouter,
    /// A server of one's own (vLLM, SGLang, llama.cpp): what the model's chat template reads.
    Template,
    /// It can't be told, or needs no telling.
    None,
}

pub struct OpenAi {
    base: String,
    key: String,
    agent: ureq::Agent,
    /// It switches thinking on and off as SiliconFlow does.
    siliconflow: bool,
    no_stream_opts: AtomicBool,
    no_think_opts: Mutex<HashSet<String>>,
    /// Models whose server refused `tools`: asked without them since.
    no_tools: Mutex<HashSet<String>>,
    /// Models that choose their own temperature.
    no_temp: Mutex<HashSet<String>>,
    /// Models that take no penalty on repeating.
    no_penalty: Mutex<HashSet<String>>,
    /// Models whose reply limit is called `max_completion_tokens`.
    new_max: Mutex<HashSet<String>>,
    /// The most `max_tokens` a model's server took, once it refused more.
    max_cap: Mutex<std::collections::HashMap<String, u32>>,
    /// The longest a reply may go without a word before it is tried again.
    stall: Duration,
}

impl OpenAi {
    /// A client for `base` with `key` (empty: none is sent). `stall` is the
    /// longest silence allowed between bytes before the call is retried.
    pub fn new(base: &str, key: &str, stall: Duration) -> OpenAi {
        let base = base.trim().trim_end_matches('/').to_string();
        let stall = stall.max(Duration::from_secs(1));
        OpenAi {
            agent: net::agent(&base, stall), siliconflow: is_siliconflow(&base), base, key: key.trim().to_string(),
            no_stream_opts: AtomicBool::new(false), no_think_opts: Mutex::default(), no_tools: Mutex::default(),
            no_temp: Mutex::default(), no_penalty: Mutex::default(), new_max: Mutex::default(), max_cap: Mutex::default(), stall,
        }
    }

    /// Speak to it as to SiliconFlow, whatever its address (a stand-in for it).
    pub fn as_siliconflow(mut self) -> OpenAi {
        self.siliconflow = true;
        self
    }

    fn get(&self, url: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
        let r = net::short(self.agent.get(url));
        if self.key.is_empty() { r } else { r.header("Authorization", &format!("Bearer {}", self.key)) }
    }

    fn dial(&self, model: &str) -> Dial {
        let h = host(&self.base);
        let on = |d: &str| h == d || h.ends_with(&format!(".{d}"));
        if self.siliconflow {
            Dial::SiliconFlow
        } else if on("deepseek.com") {
            Dial::DeepSeek
        } else if on("openrouter.ai") {
            Dial::OpenRouter
        } else if ["openai.com", "googleapis.com", "groq.com", "mistral.ai", "x.ai", "anthropic.com"].iter().any(|d| on(d)) {
            Dial::None
        } else if ["deepseek", "qwen", "glm", "kimi", "minimax"].iter().any(|m| model.to_lowercase().contains(m)) {
            Dial::Template
        } else {
            Dial::None
        }
    }

    fn payload(&self, req: &ChatRequest, think_on: bool) -> Value {
        let has = |set: &Mutex<HashSet<String>>| set.lock().unwrap().contains(&req.model);
        let max = req.max_tokens.clamp(256, 32768)
            .min(self.max_cap.lock().unwrap().get(&req.model).copied().unwrap_or(u32::MAX));
        // OpenAI's own current models call the reply's limit by its new name and take no temperature
        let openai = host(&self.base) == "api.openai.com";
        let mut p = json!({"model": req.model, "messages": req.messages, "stream": true});
        p[if openai || has(&self.new_max) { "max_completion_tokens" } else { "max_tokens" }] = json!(max);
        if !openai && !has(&self.no_temp) {
            p["temperature"] = json!(req.temperature.clamp(0.0, 1.5));
        }
        if req.unstick && !has(&self.no_penalty) {
            p["frequency_penalty"] = json!(0.4);
        }
        if !self.no_stream_opts.load(Ordering::Relaxed) {
            p["stream_options"] = json!({"include_usage": true});
        }
        if let Some(t) = req.tools.as_ref().filter(|_| !has(&self.no_tools)) {
            p["tools"] = t.clone();
            p["tool_choice"] = json!("auto");
        }
        if !has(&self.no_think_opts) {
            let budget = if think_on { req.reasoning.budget } else { 0 };
            match self.dial(&req.model) {
                Dial::SiliconFlow if budget == 0 => p["enable_thinking"] = json!(false),
                Dial::SiliconFlow => p["thinking_budget"] = json!(budget.max(128)),
                Dial::DeepSeek if budget == 0 => p["thinking"] = json!({"type": "disabled"}),
                Dial::DeepSeek => {
                    p["thinking"] = json!({"type": "enabled"});
                    p["reasoning_effort"] = json!(match budget { 0..=2048 => "low", 2049..=8192 => "high", _ => "max" });
                }
                Dial::OpenRouter if budget == 0 => p["reasoning"] = json!({"enabled": false}),
                Dial::OpenRouter => p["reasoning"] = json!({"max_tokens": budget.max(1024)}),
                // (templates read one name or the other, and take both when they agree)
                Dial::Template => p["chat_template_kwargs"] = json!({"thinking": budget > 0, "enable_thinking": budget > 0}),
                Dial::None => {}
            }
        }
        // DeepSeek runs at the settings it was trained and measured with, thinking or not: cooler, it tends to go
        // round in circles (the same line, or the same command, hundreds of times)
        if p.get("temperature").is_some() && req.model.to_lowercase().contains("deepseek") {
            (p["temperature"], p["top_p"]) = (json!(1.0), json!(0.95));
        }
        p
    }

    fn post(&self, payload: &Value) -> Result<Reply, ModelError> {
        let body = serde_json::to_vec(payload).unwrap_or_default();
        let mut r = self.agent.post(&format!("{}/chat/completions", self.base)).header("Content-Type", "application/json");
        if !self.key.is_empty() {
            r = r.header("Authorization", &format!("Bearer {}", self.key));
        }
        r.send(&body[..]).map_err(net::net_err)
    }

    /// Read a refusal (HTTP 400/422) for what the server didn't like, and
    /// leave that out from now on. False: nothing here can change it.
    fn adapt(&self, sent: &Value, model: &str, low: &str, sink: &mut dyn Sink) -> bool {
        let model = model.to_string();
        let mut drop = |set: &Mutex<HashSet<String>>, name: &'static str| {
            set.lock().unwrap().insert(model.clone());
            sink.notice(Notice::OptionDropped(name));
            true
        };
        if sent.get("max_tokens").is_some() && low.contains("max_completion_tokens") {
            self.new_max.lock().unwrap().insert(model.clone());
            return true;
        }
        if sent.get("temperature").is_some() && low.contains("temperature") {
            return drop(&self.no_temp, "temperature");
        }
        if sent.get("frequency_penalty").is_some() && low.contains("penalty") {
            return drop(&self.no_penalty, "frequency_penalty");
        }
        if sent.get("stream_options").is_some() && (low.contains("stream_options") || low.contains("include_usage")) {
            self.no_stream_opts.store(true, Ordering::Relaxed);
            sink.notice(Notice::OptionDropped("stream_options"));
            return true;
        }
        // too long a reply asked for (or past the context with it): half as much, remembered
        let asked = sent.get("max_tokens").or(sent.get("max_completion_tokens")).and_then(Value::as_u64).unwrap_or(0) as u32;
        if asked > 4096 && (["max_tokens", "max_new_tokens", "max_completion_tokens"].iter().any(|w| low.contains(w))
            || net::too_long(low))
        {
            self.max_cap.lock().unwrap().insert(model.clone(), asked / 2);
            sink.notice(Notice::Retrying { attempt: 0, why: format!("the API takes fewer than {asked} reply tokens: \
                asking for {}", asked / 2) });
            return true;
        }
        if sent.get("tools").is_some() && (low.contains("tool") || low.contains("function")) {
            return drop(&self.no_tools, "tools");
        }
        if ["thinking_budget", "enable_thinking", "thinking", "reasoning", "chat_template_kwargs"].iter().any(|k| sent.get(k).is_some())
            && ["thinking", "reasoning", "chat_template"].iter().any(|w| low.contains(w))
        {
            return drop(&self.no_think_opts, "thinking");
        }
        false
    }
}

impl ChatModel for OpenAi {
    fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        // a model that thinks past its clock or budget is asked once more, with thinking off (where that
        // can be asked for; elsewhere its thinking is waited out)
        for think_on in [true, false] {
            let sent = std::cell::RefCell::new(Value::Null);
            let cut = std::cell::Cell::new(None);
            let r = net::run(sink, &req.model,
                || {
                    *sent.borrow_mut() = self.payload(req, think_on);
                    self.post(&sent.borrow())
                },
                |status, body, sink| matches!(status, 400 | 422)
                    && self.adapt(&sent.borrow(), &req.model, &body.to_lowercase(), sink),
                |resp, sink| stream(resp, req, sink, think_on && self.dial(&req.model) != Dial::None, self.stall, &cut));
            match cut.get() {
                Some(secs) if think_on => sink.notice(Notice::ThinkCut { secs }),
                _ => return r,
            }
        }
        unreachable!("the second pass always returns")
    }

    fn list_models(&self) -> Result<Vec<String>, ModelError> {
        // SiliconFlow lists pictures' and voices' models too, unless asked for chat only
        let q = if self.siliconflow { "?type=text&sub_type=chat" } else { "" };
        // OpenRouter shows its list to anyone: whether the key is good is another question
        if host(&self.base) == "openrouter.ai" {
            let r = net::once_more(|| self.get(&format!("{}/key", self.base)).call())?;
            if r.status().as_u16() == 401 {
                return Err(ModelError::Unauthorized);
            }
        }
        ids(net::once_more(|| self.get(&format!("{}/models{q}", self.base)).call())?, "data", "id")
    }

    fn draw(&self, model: Option<&str>, prompt: &str, (w, h): (u32, u32)) -> Result<(String, Drawn), ModelError> {
        let model = match model {
            Some(m) => m.to_string(),
            None => {
                let q = if self.siliconflow { "?type=image&sub_type=text-to-image" } else { "" };
                painter(&ids(net::once_more(|| self.get(&format!("{}/models{q}", self.base)).call())?, "data", "id")?)
                    .ok_or_else(|| ModelError::Declined("this AI service lists no model that makes pictures".into()))?
            }
        };
        let mut p = json!({"model": model, "prompt": prompt});
        p[if self.siliconflow { "image_size" } else { "size" }] = json!(format!("{w}x{h}"));
        let body = serde_json::to_vec(&p).unwrap_or_default();
        let v = crate::anthropic::whole(net::once_more(|| {
            let r = self.agent.post(&format!("{}/images/generations", self.base)).header("Content-Type", "application/json");
            let r = if self.key.is_empty() { r } else { r.header("Authorization", &format!("Bearer {}", self.key)) };
            r.send(&body[..])
        })?)?;
        // SiliconFlow: {"images": [{"url"}]}; OpenAI: {"data": [{"url" | "b64_json"}]}
        let first = [&v["images"][0], &v["data"][0]].into_iter().find(|x| x.is_object());
        let drawn = first.and_then(|x| x["url"].as_str().map(|u| Drawn::Url(u.to_string())).or_else(|| {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.decode(x["b64_json"].as_str()?).ok().map(Drawn::Bytes)
        }));
        drawn.map(|d| (model, d)).ok_or_else(|| ModelError::Declined("the service answered without a picture".into()))
    }

    fn window(&self, model: &str) -> Option<u32> {
        // (a server this near says it at once, or doesn't know the question)
        let ask = |url: String| self.get(&url).config().timeout_global(Some(Duration::from_secs(2))).build().call().ok().filter(|r| r.status().is_success()).and_then(|r| crate::anthropic::whole(r).ok());
        let list = ask(format!("{}/models", self.base))?;
        // vLLM and SGLang say it in the list
        if let Some(n) = list["data"].as_array().and_then(|a| a.iter().find(|m| m["id"] == model)).and_then(held) {
            return Some(n);
        }
        let root = self.base.trim_end_matches('/').trim_end_matches("/v1");
        // LM Studio in a list of its own, llama.cpp among its settings
        ask(format!("{root}/api/v0/models")).and_then(|v| v["data"].as_array().and_then(|a| a.iter().find(|m| m["id"] == model)).and_then(held))
            .or_else(|| ask(format!("{root}/props")).and_then(|v| held(&v["default_generation_settings"])))
    }

    fn base(&self) -> &str {
        &self.base
    }
}

fn held(m: &serde_json::Value) -> Option<u32> {
    ["max_model_len", "loaded_context_length", "n_ctx", "context_length", "context_window"].iter().find_map(|k| m[*k].as_u64()).filter(|n| *n >= 2048).map(|n| n as u32)
}

/// Who draws: the best of the text-to-image models an account lists, the
/// quick and cheap ones that follow a description well first.
fn painter(ids: &[String]) -> Option<String> {
    const BEST: &[&str] = &["z-image", "qwen-image", "gpt-image", "flux.2", "flux.1-schnell", "flux", "imagen", "kolors", "stable-diffusion", "dall-e"];
    let draws = |m: &&String| {
        let l = m.to_lowercase();
        // those that change a picture you give them aren't it
        !["edit", "kontext", "fill", "inpaint", "redux", "canny", "depth"].iter().any(|w| l.contains(w))
    };
    BEST.iter().find_map(|b| ids.iter().filter(draws).find(|m| m.to_lowercase().contains(b))).cloned()
}

/// The model ids in a list reply: `{"<list>": [{"<field>": id}]}`.
pub(crate) fn ids(resp: Reply, list: &str, field: &str) -> Result<Vec<String>, ModelError> {
    let v = crate::anthropic::whole(resp)?;
    let mut ids: Vec<String> = v[list].as_array().map(|a| a.iter().filter_map(|m| m[field].as_str())
        // Gemini's come as `models/<id>`
        .map(|i| i.strip_prefix("models/").unwrap_or(i).to_string()).collect()).unwrap_or_default();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// Is this function call whole, so that a piece with this name and these arguments belongs to the next one?
fn begins_another((name, args): &(String, String), its_name: &str, more: &str) -> bool {
    args.trim_end().ends_with('}') && (more.trim_start().starts_with('{') || !its_name.is_empty() && its_name != name)
        && serde_json::from_str::<Value>(args).is_ok_and(|v| v.is_object())
}

/// Read one reply. `cut`: set to the seconds it thought when it was stopped
/// for thinking too long (then the error means nothing).
fn stream(resp: Reply, req: &ChatRequest, sink: &mut dyn Sink, may_cut: bool, stall: Duration,
          cut: &std::cell::Cell<Option<u64>>) -> Result<Outcome, StreamErr>
{
    // each call's name and arguments, and the (index, id) its pieces come under
    let mut calls: Vec<(String, String)> = Vec::new();
    let mut under: Vec<(usize, String)> = Vec::new();
    let mut out = Outcome::default();
    let mut think_t0: Option<Instant> = None;
    let (mut finished, mut broken, mut events) = (false, None, net::Events::default());
    let r = each_line(resp, sink, stall, |line, sink| {
        // (some servers answer whole, whatever was asked)
        let data = match line.strip_prefix("data:") {
            Some(d) => d.trim(),
            None if line.starts_with('{') || events.open() && ![":", "event:", "id:", "retry:"].iter().any(|f| line.starts_with(f)) => line,
            None => return Ok(Said::Nothing),
        };
        if data == "[DONE]" {
            finished |= !events.open();
            return Ok(Said::End);
        }
        // (how it ended is known: what comes after that is only what it cost)
        let d = match events.add(data) {
            Ok(Some(d)) => d,
            Err(e) if !finished => return Err(e),
            _ => return Ok(Said::Nothing),
        };
        // a gateway's trouble with the model behind it
        if let Some(e) = net::told_midway(&d) {
            return if finished { Ok(Said::End) } else { Err(e) };
        }
        if let Some(u) = Usage::from_chunk(&d) {
            out.usage = Some(u);
        }
        let Some(ch) = d.get("choices").and_then(|c| c.get(0)) else { return Ok(Said::Nothing) };
        if let Some(f) = ch["finish_reason"].as_str() {
            match net::ended(f) {
                net::Ended::No => {}
                net::Ended::Whole => (out.finish, finished) = (Some(f.to_string()), true),
                net::Ended::Limit => (out.finish, finished) = (Some("length".into()), true),
                net::Ended::Broken => (out.finish, finished, broken) = (Some("broken".into()), true, Some(f.to_string())),
            }
        }
        let delta = if ch["delta"].is_object() { &ch["delta"] } else { &ch["message"] };
        // bytes that carry no words (keep-alive lines while the server queues the request, empty
        // deltas) don't count as an answer: past `stall` without one word, the call is tried again
        let mut said = Said::Nothing;
        if let Some(r) = delta["reasoning_content"].as_str().or(delta["reasoning"].as_str()).map(no_nul).filter(|r| !r.is_empty()) {
            said = Said::Words;
            sink.think(&r);
            out.reasoning.push_str(&r);
            if out.text.is_empty() && may_cut {
                let secs = think_t0.get_or_insert_with(Instant::now).elapsed().as_secs();
                let rb = &req.reasoning;
                if (rb.max_think_secs > 0 && secs >= rb.max_think_secs as u64)
                    || (rb.budget > 0 && out.reasoning.len() > rb.budget as usize * 6)
                {
                    cut.set(Some(secs));
                    return Err(ModelError::Stopped);
                }
            }
        }
        // (some send the words as parts: `[{"type": "text", "text": "…"}]`)
        let words = match &delta["content"] {
            Value::String(s) => Some(no_nul(s)),
            Value::Array(v) => Some(no_nul(&v.iter().filter_map(|p| p["text"].as_str().or(p.as_str())).collect::<String>())),
            _ => None,
        };
        if let Some(c) = words.filter(|c| !c.is_empty()) {
            said = Said::Words;
            sink.delta(&c);
            out.text.push_str(&c);
        }
        // function calls arrive in pieces, by index: the name once, the arguments a bit at a time
        // (the oldest way has one `function_call`, and no list)
        let one = delta["function_call"].is_object().then(|| json!({"index": 0, "function": delta["function_call"]}));
        for (k, tc) in delta["tool_calls"].as_array().into_iter().flatten().chain(&one).enumerate() {
            let index = tc["index"].as_u64().map_or(k, |i| i as usize);
            let id = tc["id"].as_str().unwrap_or("");
            // (and some say the name again with every piece, or hand the arguments over as they are, not as text)
            let f = if tc["function"].is_object() { &tc["function"] } else { tc };
            let name = f["name"].as_str().unwrap_or("");
            let whole = f["arguments"].is_object().then(|| f["arguments"].to_string());
            let args = f["arguments"].as_str().or(whole.as_deref()).unwrap_or("");
            // (some give every call the index 0, and tell them apart by their ids only)
            let i = match under.iter().rposition(|(n, of)| *n == index && (id.is_empty() || of.is_empty() || of == id)) {
                // (and some give them neither: where one is whole and another name or more arguments come, the next begins)
                Some(i) if calls.len() < 256 && begins_another(&calls[i], name, args) => {
                    if calls[i].1.trim() == args.trim() && [&calls[i].0, ""].contains(&name) {
                        continue; // the same one, said twice
                    }
                    calls.push((if name.is_empty() { calls[i].0.clone() } else { String::new() }, String::new()));
                    under.push((index, id.to_string()));
                    calls.len() - 1
                }
                Some(i) => i,
                None if calls.len() >= 256 => continue,
                None => {
                    calls.push((String::new(), String::new()));
                    under.push((index, id.to_string()));
                    calls.len() - 1
                }
            };
            if name != calls[i].0 {
                calls[i].0.push_str(name);
            }
            if !args.is_empty() {
                calls[i].1.push_str(args);
                sink.call(i, &calls[i].0, args);
            }
            said = Said::Words;
        }
        Ok(said)
    });
    out.calls = calls.into_iter().filter(|(n, _)| !n.trim().is_empty()).collect();
    if let Err(e) = r {
        return Err(Box::new((e, (!out.text.is_empty() || !out.calls.is_empty()).then_some(out))));
    }
    if let Some(why) = broken.filter(|_| out.text.trim().is_empty() && out.calls.is_empty()) {
        return Err(Box::new((if ["filter", "safety", "recitation", "blocked", "prohibited"].iter().any(|w| why.to_ascii_lowercase().contains(w)) {
            ModelError::Declined("the service's own filter stopped the reply".into())
        } else {
            ModelError::Network(format!("the service broke the reply off ({why})"))
        }, None)));
    }
    if !finished {
        // the connection ended mid-reply: never pass half a reply off as whole (nor the last call, which may be half)
        if out.text.is_empty() && out.calls.is_empty() {
            return Err(Box::new((ModelError::Network("the stream ended before the reply".into()), None)));
        }
        out.finish = Some("broken".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siliconflow_by_its_address_only() {
        assert!(is_siliconflow("https://api.siliconflow.com/v1"));
        assert!(is_siliconflow("https://api.siliconflow.cn/v1"));
        assert!(!is_siliconflow("https://api.openai.com/v1"));
        assert!(!is_siliconflow("https://siliconflow.com.evil.io/v1"));
    }

    #[test]
    fn each_service_gets_the_options_it_knows() {
        let req = ChatRequest::new("m", vec![json!({"role": "user", "content": "hi"})]);
        let ask = |base: &str| OpenAi::new(base, "k", Duration::from_secs(5)).payload(&req, true);
        let p = ask("https://api.openai.com/v1");
        assert!(p.get("max_completion_tokens").is_some() && p.get("max_tokens").is_none() && p.get("temperature").is_none());
        let p = ask("https://api.groq.com/openai/v1/");
        assert!(p.get("max_tokens").is_some() && p.get("temperature").is_some());
        assert!(p.get("enable_thinking").is_none() && p.get("thinking_budget").is_none(), "only SiliconFlow's: {p}");
        assert!(ask("https://api.siliconflow.com/v1").get("thinking_budget").is_some());
    }

    #[test]
    fn thinking_is_switched_the_way_each_service_does_it() {
        let ask = |base: &str, model: &str, budget: u32, on: bool| {
            let mut req = ChatRequest::new(model, vec![json!({"role": "user", "content": "hi"})]);
            req.reasoning.budget = budget;
            OpenAi::new(base, "k", Duration::from_secs(5)).payload(&req, on)
        };
        let v41 = "deepseek-ai/DeepSeek-V4.1-Flash-1017";
        let p = ask("https://api.siliconflow.com/v1", v41, 0, true);
        assert!(p["enable_thinking"] == json!(false) && p["temperature"] == json!(1.0), "{p}");
        let p = ask("https://api.siliconflow.com/v1", v41, 4096, true);
        assert!(p["thinking_budget"] == json!(4096) && p["temperature"] == json!(1.0) && p["top_p"] == json!(0.95), "{p}");
        // stopped for thinking too long: asked again without
        assert_eq!(ask("https://api.siliconflow.com/v1", v41, 4096, false)["enable_thinking"], json!(false));
        assert_eq!(ask("https://api.deepseek.com/v1", "deepseek-flash", 0, true)["thinking"], json!({"type": "disabled"}));
        let p = ask("https://api.deepseek.com/v1", "deepseek-flash", 6144, true);
        assert!(p["thinking"]["type"] == json!("enabled") && p["reasoning_effort"] == json!("high"), "{p}");
        assert_eq!(ask("https://openrouter.ai/api/v1", "deepseek/deepseek-v4.1-flash", 0, true)["reasoning"], json!({"enabled": false}));
        assert_eq!(ask("http://192.168.1.4:8000/v1", v41, 0, true)["chat_template_kwargs"], json!({"thinking": false, "enable_thinking": false}));
        let p = ask("http://192.168.1.4:8000/v1", "llama-4", 0, true);
        assert!(["thinking", "reasoning", "chat_template_kwargs", "enable_thinking"].iter().all(|k| p.get(k).is_none()), "{p}");
    }
}
