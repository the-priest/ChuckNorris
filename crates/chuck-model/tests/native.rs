//! Claude's and Ollama's own APIs, against a local stand-in: what is sent,
//! how a stream is read, and what a refusal of an option or a request does.

use chuck_model::{Anthropic, OpenAi, ChatModel, ChatRequest, ModelError, Notice, Ollama, Outcome, Sink};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Seen = Arc<Mutex<Vec<(String, Vec<String>, Value)>>>;

/// Answers the n-th request with the n-th of `replies` (status, body).
fn serve(replies: Vec<(u16, String)>) -> (String, Seen) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let seen: Seen = Arc::default();
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for ((status, reply), c) in replies.into_iter().zip(l.incoming().flatten()) {
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut line = String::new();
            let _ = r.read_line(&mut line);
            let (mut heads, mut len) = (Vec::new(), 0);
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
                let h = h.trim().to_lowercase();
                if let Some(n) = h.strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap_or(0);
                }
                heads.push(h);
            }
            let mut body = vec![0; len];
            let _ = r.read_exact(&mut body);
            s2.lock().unwrap().push((line.split_whitespace().nth(1).unwrap_or("").into(), heads,
                                     serde_json::from_slice(&body).unwrap_or(Value::Null)));
            let mut c = c;
            let _ = write!(c, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
        }
    });
    (base, seen)
}

fn sse(events: &[Value]) -> String {
    events.iter().map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap())).collect()
}

fn claude_says(text: &str, stop: &str) -> String {
    sse(&[json!({"type": "message_start", "message": {"model": "claude-opus-5-6", "usage": {"input_tokens": 10,
                 "cache_read_input_tokens": 80, "cache_creation_input_tokens": 5, "output_tokens": 1}}}),
          json!({"type": "ping"}),
          json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}}),
          json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "hm. "}}),
          json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "x"}}),
          json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": text}}),
          json!({"type": "message_delta", "delta": {"stop_reason": stop, "stop_details": if stop == "refusal" {
                 json!({"category": "cyber", "explanation": "looks harmful"}) } else { Value::Null }},
                 "usage": {"output_tokens": 42}}),
          json!({"type": "message_stop"})])
}

#[derive(Default)]
struct Got {
    text: String,
    thought: String,
    dropped: Vec<&'static str>,
}

impl Sink for Got {
    fn delta(&mut self, t: &str) {
        self.text.push_str(t);
    }
    fn think(&mut self, t: &str) {
        self.thought.push_str(t);
    }
    fn notice(&mut self, n: Notice) {
        if let Notice::OptionDropped(o) = n {
            self.dropped.push(o);
        }
    }
}

fn ask(m: &dyn ChatModel, model: &str) -> (Result<Outcome, ModelError>, Got) {
    let mut got = Got::default();
    let r = m.chat(&ChatRequest::new(model, vec![json!({"role": "system", "content": "be brief"}),
                                                 json!({"role": "user", "content": "hello"})]), &mut got);
    (r, got)
}

fn claude(base: &str) -> Anthropic {
    Anthropic::new(base, "sk-ant-x", Duration::from_secs(5), "medium")
}

#[test]
fn claude_streams_and_its_cache_is_counted() {
    let (base, seen) = serve(vec![(200, claude_says("hi there", "end_turn"))]);
    let (r, got) = ask(&claude(&base), "claude-opus-5-6");
    let out = r.unwrap();
    assert_eq!((out.text.as_str(), out.finish.as_deref()), ("hi there", Some("stop")));
    assert_eq!((got.text.as_str(), got.thought.as_str()), ("hi there", "hm. "));
    let u = out.usage.unwrap();
    assert_eq!((u.prompt, u.cached, u.written, u.completion), (95, 80, 5, 42));
    let (path, heads, _) = &seen.lock().unwrap()[0];
    assert_eq!(path, "/v1/messages");
    assert!(heads.contains(&"x-api-key: sk-ant-x".to_string()) && heads.iter().any(|h| h.starts_with("anthropic-version:")));
    assert!(!heads.iter().any(|h| h.starts_with("authorization:")));
}

#[test]
fn an_option_claude_refuses_is_left_out_from_then_on() {
    let no = json!({"type": "error", "error": {"type": "invalid_request_error", "message": "effort is not supported"}}).to_string();
    let (base, seen) = serve(vec![(400, no), (200, claude_says("ok", "end_turn")), (200, claude_says("ok", "end_turn"))]);
    let c = claude(&base);
    let (r, got) = ask(&c, "claude-opus-5-6");
    assert_eq!((r.unwrap().text.as_str(), got.dropped), ("ok", vec!["effort"]));
    ask(&c, "claude-opus-5-6").0.unwrap();
    let s = seen.lock().unwrap();
    assert!(s[0].2.get("output_config").is_some() && s[1].2.get("output_config").is_none() && s[2].2.get("output_config").is_none());
}

#[test]
fn a_declined_a_cut_and_a_broken_reply_are_told_apart() {
    let (base, _) = serve(vec![(200, claude_says("half", "refusal")), (200, claude_says("long", "max_tokens")),
        (200, sse(&[json!({"type": "error", "error": {"type": "invalid_request_error", "message": "bad"}})])),
        (400, json!({"error": {"message": "Your credit balance is too low"}}).to_string()),
        (400, json!({"error": {"message": "Your credit balance is too low"}}).to_string()),
        (400, json!({"error": {"message": "prompt is too long: 1200000 tokens"}}).to_string())]);
    let c = claude(&base);
    assert_eq!(ask(&c, "claude-opus-5-6").0.unwrap_err(), ModelError::Declined("looks harmful".into()));
    assert!(ask(&c, "claude-opus-5-6").0.unwrap().was_cut());
    assert!(matches!(ask(&c, "claude-opus-5-6").0.unwrap_err(), ModelError::Http { status: 400, .. }));
    assert!(matches!(ask(&c, "claude-opus-5-6").0.unwrap_err(), ModelError::NoCredit(_)));
    assert!(matches!(ask(&c, "claude-opus-5-6").0.unwrap_err(), ModelError::TooLong(_)));
}

#[test]
fn ollama_gets_a_real_context_and_says_what_is_missing() {
    let (base, seen) = serve(vec![
        (200, ["hel", "lo"].iter().map(|t| json!({"message": {"content": t}, "done": false}).to_string() + "\n").collect::<String>()
            + &json!({"message": {"content": ""}, "done": true, "done_reason": "stop", "prompt_eval_count": 7, "eval_count": 2}).to_string() + "\n"),
        (404, json!({"error": "model not found"}).to_string()),
        (200, json!({"models": [{"name": "qwen3:8b"}, {"name": "gpt-oss:20b"}]}).to_string())]);
    let m = Ollama::new(&format!("{base}/v1"), "", Duration::from_secs(5), 32_768);
    let (r, got) = ask(&m, "qwen3:8b");
    let out = r.unwrap();
    assert_eq!((out.text.as_str(), got.text.as_str(), out.usage.unwrap().prompt), ("hello", "hello", 7));
    let first = seen.lock().unwrap()[0].clone();
    assert_eq!((first.0.as_str(), &first.2["options"]["num_ctx"]), ("/api/chat", &json!(32_768)));
    assert!(ask(&m, "nope").0.unwrap_err().to_string().contains("ollama pull nope"));
    assert_eq!(m.list_models().unwrap(), vec!["gpt-oss:20b", "qwen3:8b"]);
}

/// A server at home says how much it holds, each kind in its own way.
#[test]
fn a_server_nearby_is_asked_how_much_it_holds() {
    let ask = |replies: &[(u16, &str)]| {
        let (base, _) = serve(replies.iter().map(|(c, b)| (*c, b.to_string())).collect());
        OpenAi::new(&format!("{base}/v1"), "", Duration::from_secs(5)).window("m")
    };
    assert_eq!(ask(&[(200, r#"{"data":[{"id":"other","max_model_len":4096},{"id":"m","max_model_len":262144}]}"#)]), Some(262_144), "vLLM");
    let plain = r#"{"data":[{"id":"m"}]}"#;
    assert_eq!(ask(&[(200, plain), (200, r#"{"data":[{"id":"m","max_context_length":131072,"loaded_context_length":16384}]}"#)]), Some(16_384), "LM Studio");
    assert_eq!(ask(&[(200, plain), (404, ""), (200, r#"{"default_generation_settings":{"n_ctx":65536}}"#)]), Some(65_536), "llama.cpp");
    assert_eq!(ask(&[(200, plain), (404, ""), (404, "")]), None);
}
