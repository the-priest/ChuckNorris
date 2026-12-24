//! The OpenAI-style client against a local fake server.

use chuck_model::{ChatModel, ChatRequest, Collect, ModelError, Notice, OpenAi, Reasoning};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seen = Arc<Mutex<Vec<Value>>>;

fn serve() -> (String, Seen) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for conn in l.incoming().flatten() {
            let s3 = s2.clone();
            std::thread::spawn(move || handle(conn, s3));
        }
    });
    (addr, seen)
}

fn handle(mut c: TcpStream, seen: Seen) {
    let mut r = BufReader::new(c.try_clone().unwrap());
    let mut len = 0usize;
    let mut first = String::new();
    r.read_line(&mut first).unwrap();
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).unwrap() == 0 || h == "\r\n" {
            break;
        }
        if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
            len = v.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).unwrap();
    if first.starts_with("GET /v1/models?type=image&sub_type=text-to-image") {
        let b = r#"{"data":[{"id":"Qwen/Qwen-Image-Edit"},{"id":"Tongyi-MAI/Z-Image-Turbo"},{"id":"black-forest-labs/FLUX.1-dev"}]}"#;
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len());
        return;
    }
    if first.starts_with("POST /v1/images/generations") {
        let v: Value = serde_json::from_slice(&body).unwrap();
        let b = if v["prompt"] == "as bytes" { r#"{"data":[{"b64_json":"iVBORw0KGgo="}]}"# } else { r#"{"images":[{"url":"https://x.org/a.png"}],"seed":1}"# };
        seen.lock().unwrap().push(v);
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len());
        return;
    }
    if first.starts_with("GET /v1/models") {
        let b = r#"{"data":[{"id":"deepseek-ai/DeepSeek-V4.1-Flash"},{"id":"zai-org/GLM-5.3-Flash"}]}"#;
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len());
        return;
    }
    let v: Value = serde_json::from_slice(&body).unwrap();
    let n = {
        let mut s = seen.lock().unwrap();
        s.push(v.clone());
        s.len()
    };
    let mode = v["messages"][0]["content"].as_str().unwrap_or("").to_string();
    let plain = |c: &mut TcpStream, status: &str, b: &str| {
        let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
    };
    match mode.as_str() {
        "nomoney" => return plain(&mut c, "403 Forbidden", r#"{"code":30001,"message":"Sorry, your account balance is insufficient","data":null}"#),
        "hiccup" if n == 1 => return plain(&mut c, "403 Forbidden", r#"{"code":30001,"message":"Sorry, your account balance is insufficient","data":null}"#),
        "notmine" => return plain(&mut c, "403 Forbidden", r#"{"code":30003,"message":"Model disabled.","data":null}"#),
        "gateway" => return plain(&mut c, "404 Not Found", "<!DOCTYPE html>\n<html><head><title>Not\n Found | nginx</title></head><body>…</body></html>"),
        "whole" => return plain(&mut c, "200 OK", r#"{"id":"1","choices":[{"index":0,"message":{"role":"assistant","content":"all at once"},"finish_reason":"stop"}],"usage":{"prompt_tokens":7,"completion_tokens":3}}"#),
        "filtered" => return plain(&mut c, "200 OK", "data: {\"choices\":[{\"delta\":{\"content\":\"\"},\"finish_reason\":\"content_filter\"}]}\n\ndata: [DONE]\n\n"),
        "torn" => {
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"caf\xc3 now\"}}]}\n\ndata: [DONE]\n\n");
            return;
        }
        "samecalls" => {
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
            for d in [json!([{"index": 0, "id": "a", "function": {"name": "bash", "arguments": "{\"command\":"}}]),
                      json!([{"index": 0, "id": "a", "function": {"name": "bash", "arguments": "\"ls\"}"}}]),
                      json!([{"index": 0, "id": "b", "function": {"name": "read", "arguments": "{\"path\":\"x\"}"}}])] {
                let _ = write!(c, "data: {}\n\n", json!({"choices": [{"delta": {"tool_calls": d}}]}));
            }
            let _ = write!(c, "data: [DONE]\n\n");
            return;
        }
        "badkey" => return plain(&mut c, "401 Unauthorized", r#"{"message":"invalid key"}"#),
        "picky" if v.get("thinking_budget").is_some() || v.get("enable_thinking").is_some() => {
            return plain(&mut c, "400 Bad Request", r#"{"message":"thinking_budget is not supported"}"#)
        }
        "nousage" if v.get("stream_options").is_some() => {
            return plain(&mut c, "400 Bad Request", r#"{"message":"unknown field stream_options"}"#)
        }
        "bigask" if v["max_tokens"].as_u64().unwrap_or(0) > 16384 => {
            return plain(&mut c, "400 Bad Request", r#"{"message":"max_tokens must be less than or equal to 16384"}"#)
        }
        "notools" if v.get("tools").is_some() => {
            return plain(&mut c, "400 Bad Request", r#"{"message":"tools is not supported for this model"}"#)
        }
        // every other shape in which a server hands out a call, or words
        m if m.starts_with("odd:") => {
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
            for d in serde_json::from_str::<Vec<Value>>(&m[4..]).unwrap() {
                let _ = write!(c, "data: {}\n\n", json!({"choices": [{"delta": d}]}));
            }
            let _ = write!(c, "data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"delta": {}, "finish_reason": "stop"}]}));
            return;
        }
        "calls" => {
            assert!(v.get("tools").is_some() && v["tool_choice"] == "auto");
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
            let pieces = [
                json!({"content": "Checking."}),
                json!({"tool_calls": [{"index": 0, "id": "a", "type": "function", "function": {"name": "bash", "arguments": ""}}]}),
                json!({"tool_calls": [{"index": 0, "function": {"arguments": "{\"command\": \"ls"}}]}),
                json!({"tool_calls": [{"index": 0, "function": {"arguments": " -la\"}"}}]}),
                json!({"tool_calls": [{"index": 1, "id": "b", "type": "function", "function": {"name": "read", "arguments": "{\"path\": \"a.rs\"}"}}]}),
            ];
            for d in pieces {
                let _ = write!(c, "data: {}\n\n", json!({"choices": [{"delta": d}]}));
            }
            let _ = write!(c, "data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]}));
            return;
        }
        "queued" if n % 2 == 1 => {
            // the connection stays busy, but with nothing to read: keep-alives and empty deltas
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n");
            for i in 0..50 {
                let line = if i % 2 == 0 { ": keep-alive\n\n".to_string() } else {
                    format!("data: {}\n\n", json!({"choices": [{"delta": {"role": "assistant", "content": ""}}]})) };
                if write!(c, "{line}").and_then(|_| c.flush()).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            return;
        }
        "stall" if n % 2 == 1 => {
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n");
            std::thread::sleep(Duration::from_secs(4)); // then nothing at all
            return;
        }
        _ => {}
    }
    let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
    let ev = |c: &mut TcpStream, d: Value| {
        let _ = write!(c, "data: {}\n\n", json!({"choices": [{"delta": d}]}));
        let _ = c.flush();
    };
    if let Some(much) = mode.strip_prefix("ponder:") {
        // (a megabyte of thoughts, and now and then a pause)
        for i in 0..much.parse::<u32>().unwrap() {
            ev(&mut c, json!({"reasoning_content": format!("{i}: and what follows from that is weighed here in its turn. ")}));
            if i % 4000 == 0 {
                std::thread::sleep(Duration::from_millis(300));
            }
        }
    }
    if mode == "lost its thread" {
        ev(&mut c, json!({"reasoning_content": "Something worth keeping. ".repeat(100)}));
        return;
    }
    if mode == "empty" {
        return; // headers, then the connection closes: no reply at all
    }
    if let Some(how) = mode.strip_prefix("ends:") {
        let piece = |t: &str, end: Value| format!("data: {}\n\n", json!({"choices": [{"index": 0, "delta": {"content": t}, "finish_reason": end}]}));
        let none = Value::Null;
        let rest = piece("/cache", none.clone());
        let done = format!("{}data: [DONE]\n\n", piece("", "stop".into()));
        let _ = c.write_all(match how {
            "hole" => format!("{}{}\n\n{done}", piece("rm -rf ~/old", none), &rest[..rest.len() / 2]),
            "torn" => format!("{}{}", piece("rm -rf ~/old", none), &rest[..rest.len() / 2]),
            "told" => format!("{}data: {}\n\n{done}", piece("rm -rf ~/old", none), json!({"code": 50505, "message": "Model service overloaded. Please try again later.", "data": null})),
            "null" => piece("rm -rf ~/old", "null".into()),
            "empty" => piece("rm -rf ~/old", "".into()),
            "lines" => {
                let whole = json!({"choices": [{"index": 0, "delta": {"content": "rm -rf ~/old/cache"}, "finish_reason": null}]});
                let lines: String = serde_json::to_string_pretty(&whole).unwrap().lines().map(|l| format!("data: {l}\n")).collect();
                format!("{lines}\n{done}")
            }
            // (it is over: what is damaged after that is only what it cost)
            "late" => format!("{}{rest}{}data: {{\"usage\": {{\"prom\n\ndata: [DONE]\n\n", piece("rm -rf ~/old", none), piece("", "stop".into())),
            why => format!("{}{}data: [DONE]\n\n", piece("rm -rf ~/old", none), piece("", why.into())),
        }.as_bytes());
        return;
    }
    if mode == "drop" {
        ev(&mut c, json!({"content": "half an ans"}));
        return; // connection closes mid-answer, no [DONE]
    }
    ev(&mut c, json!({"reasoning_content": "thinking briefly. "}));
    ev(&mut c, json!({"content": "the "}));
    ev(&mut c, json!({"content": "answer"}));
    let _ = write!(c, "data: {}\n\n", json!({"choices": [{"delta": {}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 100, "completion_tokens": 20, "prompt_cache_hit_tokens": 60}}));
    let _ = write!(c, "data: [DONE]\n\n");
}

fn client(base: &str, stall: u64) -> OpenAi {
    OpenAi::new(&format!("{base}/v1"), "k", Duration::from_secs(stall)).as_siliconflow()
}

fn ask(m: &OpenAi, mode: &str, reasoning: Reasoning) -> (Result<chuck_model::Outcome, ModelError>, Collect) {
    let mut req = ChatRequest::new("deepseek-ai/DeepSeek-V4.1-Flash-1017", vec![json!({"role": "user", "content": mode})]);
    req.reasoning = reasoning;
    let mut sink = Collect::default();
    let r = m.chat(&req, &mut sink);
    (r, sink)
}

#[test]
fn streams_reasoning_apart_from_the_answer_with_real_usage() {
    let (base, seen) = serve();
    let m = client(&base, 10);
    let (r, sink) = ask(&m, "hi", Reasoning { budget: 8192 });
    let out = r.unwrap();
    assert_eq!(out.text, "the answer");
    assert_eq!(sink.reasoning, "thinking briefly. ");
    assert_eq!(out.finish.as_deref(), Some("stop"));
    let u = out.usage.unwrap();
    assert_eq!((u.prompt, u.completion, u.cached), (100, 20, 60));
    let p = &seen.lock().unwrap()[0];
    assert_eq!(p["thinking_budget"], 32_768, "never cut off in the middle");
    assert_eq!(p["stream_options"]["include_usage"], true);
}

#[test]
fn reasoning_off_asks_for_the_answer_directly() {
    let (base, seen) = serve();
    let (r, _) = ask(&client(&base, 10), "hi", Reasoning { budget: 0 });
    assert_eq!(r.unwrap().text, "the answer");
    let p = &seen.lock().unwrap()[0];
    assert_eq!(p["enable_thinking"], false);
    assert!(p.get("thinking_budget").is_none());
}

#[test]
fn a_thought_may_be_as_long_as_it_likes() {
    // some 300,000 tokens of it, many times what any budget says, are heard to the end, and asked for once
    for budget in [2048, 32_768] {
        let (base, seen) = serve();
        let (r, sink) = ask(&client(&base, 10), "ponder:20000", Reasoning { budget });
        assert_eq!(r.unwrap().text, "the answer");
        assert!(sink.reasoning.len() > 1_100_000 && sink.reasoning.contains("19999: and what"), "{}", sink.reasoning.len());
        assert!(sink.notices.is_empty(), "{:?}", sink.notices);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }
    // the line broke in the middle of one: what there is of it comes back, marked as cut
    let (base, seen) = serve();
    let (r, _) = ask(&client(&base, 10), "lost its thread", Reasoning { budget: 8192 });
    let out = r.unwrap();
    assert!(out.broke() && out.text.is_empty() && out.reasoning.contains("worth keeping"), "{out:?}");
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn options_a_server_refuses_are_dropped_and_the_question_answered() {
    let (base, seen) = serve();
    let m = client(&base, 10);
    let (r, sink) = ask(&m, "picky", Reasoning::default());
    assert_eq!(r.unwrap().text, "the answer");
    assert!(sink.notices.contains(&Notice::OptionDropped("thinking")));
    let (r2, _) = ask(&m, "nousage", Reasoning::default());
    assert_eq!(r2.unwrap().text, "the answer");
    let s = seen.lock().unwrap();
    assert!(s.last().unwrap().get("stream_options").is_none());
}

#[test]
fn function_calls_come_back_whole_from_their_pieces() {
    let (base, _) = serve();
    let m = client(&base, 5);
    let mut req = ChatRequest::new("deepseek-ai/DeepSeek-V4-Flash", vec![json!({"role": "user", "content": "calls"})]);
    req.tools = Some(json!([{"type": "function", "function": {"name": "bash", "parameters": {"type": "object"}}}]));
    let out = m.chat(&req, &mut Collect::default()).unwrap();
    assert_eq!(out.text, "Checking.");
    assert_eq!(out.calls, vec![("bash".to_string(), "{\"command\": \"ls -la\"}".to_string()),
                               ("read".to_string(), "{\"path\": \"a.rs\"}".to_string())]);
}

#[test]
fn a_call_comes_through_in_whatever_shape_it_is_sent() {
    let (base, _) = serve();
    let m = client(&base, 5);
    let ls = ("bash".to_string(), json!({"command": "ls"}));
    for (n, pieces) in [
        // not asked for any, and there they are all the same: read by its server out of the text
        json!([{"tool_calls": [{"index": 0, "id": "a", "type": "function", "function": {"name": "bash", "arguments": "{\"command\": \"ls\"}"}}]}]),
        json!([{"tool_calls": [{"index": 0, "function": {"name": "bash", "arguments": {"command": "ls"}}}]}]),
        json!([{"tool_calls": [{"name": "bash", "arguments": {"command": "ls"}}]}]),
        json!([{"tool_calls": [{"id": "x", "name": "bash", "arguments": "{\"command\": \"ls\"}"}]}]),
        json!([{"function_call": {"name": "bash"}}, {"function_call": {"arguments": "{\"command\":"}}, {"function_call": {"arguments": " \"ls\"}"}}]),
        json!([{"content": null, "tool_calls": [{"function": {"name": "bash", "arguments": "{\"command\": "}}]}, {"content": "", "tool_calls": [{"function": {"name": "bash", "arguments": "\"ls\"}"}}]}]),
    ].iter().enumerate() {
        let (r, _) = ask(&m, &format!("odd:{pieces}"), Reasoning::default());
        let calls: Vec<(String, Value)> = r.unwrap().calls.into_iter().map(|(n, a)| (n, serde_json::from_str(&a).unwrap_or(Value::Null))).collect();
        assert_eq!(calls, std::slice::from_ref(&ls), "{n}: {pieces}");
    }
    // several in one reply that nothing tells apart: no number, no id. They were one call, "bashread", that could never run
    let two = [("bash".to_string(), json!({"command": "a {} b"})), ("bash".to_string(), json!({"command": "{c}"})), ("read".to_string(), json!({"path": "a.rs"}))];
    let f = |name: Option<&str>, args: &str| json!({"tool_calls": [match name { Some(n) => json!({"function": {"name": n, "arguments": args}}), None => json!({"function": {"arguments": args}}) }]});
    let (a, b, c) = (two[0].1.to_string(), two[1].1.to_string(), two[2].1.to_string());
    for (n, pieces) in [
        json!([f(Some("bash"), &a), f(Some("bash"), &b), f(Some("read"), &c)]),
        json!([f(Some("bash"), ""), f(None, &a[..14]), f(None, &a[14..]), f(Some("bash"), ""), f(None, &b[..5]), f(None, &b[5..]), f(Some("read"), ""), f(None, &c)]),
        // (the name with every piece, and the last one said twice)
        json!([f(Some("bash"), &a[..14]), f(Some("bash"), &a[14..]), f(Some("bash"), &b[..5]), f(Some("bash"), &b[5..]), f(Some("read"), &c[..3]), f(Some("read"), &c[3..]), f(Some("read"), &c), f(Some("read"), "")]),
    ].iter().enumerate() {
        let (r, _) = ask(&m, &format!("odd:{pieces}"), Reasoning::default());
        let calls: Vec<(String, Value)> = r.unwrap().calls.into_iter().map(|(n, a)| (n, serde_json::from_str(&a).unwrap_or(Value::Null))).collect();
        assert_eq!(calls, two, "{n}: {pieces}");
    }
    let (r, _) = ask(&m, &format!("odd:{}", json!([{"content": [{"type": "text", "text": "Hello"}]}, {"content": [{"type": "text", "text": " there"}, {"type": "image"}]}])), Reasoning::default());
    assert_eq!(r.unwrap().text, "Hello there");
}

#[test]
fn a_reply_ceiling_the_server_refuses_is_halved_and_remembered() {
    let (base, seen) = serve();
    let m = client(&base, 5);
    let mut req = ChatRequest::new("deepseek-ai/DeepSeek-V4-Flash", vec![json!({"role": "user", "content": "bigask"})]);
    req.max_tokens = 32768;
    assert_eq!(m.chat(&req, &mut Collect::default()).unwrap().text, "the answer");
    m.chat(&req, &mut Collect::default()).unwrap();
    let s = seen.lock().unwrap();
    assert_eq!(s.iter().map(|v| v["max_tokens"].as_u64().unwrap()).collect::<Vec<_>>(), vec![131_072, 16384, 16384]);
}

#[test]
fn a_server_that_refuses_tools_is_asked_without_them() {
    let (base, seen) = serve();
    let m = client(&base, 5);
    let mut req = ChatRequest::new("deepseek-ai/DeepSeek-V4-Flash", vec![json!({"role": "user", "content": "notools"})]);
    req.tools = Some(json!([{"type": "function", "function": {"name": "bash", "parameters": {"type": "object"}}}]));
    let mut sink = Collect::default();
    let out = m.chat(&req, &mut sink).unwrap();
    assert_eq!(out.text, "the answer");
    assert!(sink.notices.contains(&Notice::OptionDropped("tools")));
    // remembered: the next call goes without them straight away
    let before = seen.lock().unwrap().len();
    m.chat(&req, &mut Collect::default()).unwrap();
    let s = seen.lock().unwrap();
    assert_eq!(s.len(), before + 1);
    assert!(s.last().unwrap().get("tools").is_none());
}

#[test]
fn a_connection_kept_alive_without_a_word_is_retried_not_waited_on() {
    let (base, _) = serve();
    let t0 = Instant::now();
    let (r, sink) = ask(&client(&base, 1), "queued", Reasoning::default());
    assert_eq!(r.unwrap().text, "the answer");
    assert!(t0.elapsed() < Duration::from_secs(5), "{:?}", t0.elapsed());
    assert!(sink.notices.iter().any(|n| matches!(n, Notice::Retrying { why, .. } if why.contains("nothing to read"))),
            "{:?}", sink.notices);
}

#[test]
fn a_silent_connection_is_retried_not_waited_on() {
    let (base, _) = serve();
    let t0 = Instant::now();
    let (r, sink) = ask(&client(&base, 1), "stall", Reasoning::default());
    assert_eq!(r.unwrap().text, "the answer");
    assert!(t0.elapsed() < Duration::from_secs(4), "{:?}", t0.elapsed());
    assert!(sink.notices.iter().any(|n| matches!(n, Notice::Retrying { .. })));
}

#[test]
fn a_drop_mid_answer_keeps_the_text_as_a_cut_reply() {
    let (base, _) = serve();
    let (r, _) = ask(&client(&base, 10), "drop", Reasoning::default());
    let out = r.unwrap();
    assert_eq!(out.text, "half an ans");
    assert!(out.was_cut(), "half a reply is never passed off as whole: {:?}", out.finish);
}

/// A piece that arrives damaged, a service that gives up halfway in words of its own, one that says how it ended under
/// every piece, and an event over many lines.
#[test]
fn half_a_reply_is_known_for_one_however_it_ends() {
    let (base, _) = serve();
    let c = client(&base, 10);
    for mode in ["ends:hole", "ends:torn", "ends:insufficient_system_resource", "ends:abort", "ends:error", "ends:content_filter", "ends:told", "ends:null", "ends:empty"] {
        let out = ask(&c, mode, Reasoning::default()).0.unwrap_or_else(|e| panic!("{mode}: {e}"));
        assert_eq!(out.text, "rm -rf ~/old", "{mode}");
        assert!(out.was_cut() && out.broke(), "{mode}: {:?}", out.finish);
    }
    for mode in ["ends:lines", "ends:late"] {
        let out = ask(&c, mode, Reasoning::default()).0.unwrap_or_else(|e| panic!("{mode}: {e}"));
        assert_eq!((out.text.as_str(), out.was_cut()), ("rm -rf ~/old/cache", false), "{mode}");
    }
    let out = ask(&c, "ends:max_tokens", Reasoning::default()).0.unwrap();
    assert!(out.was_cut() && !out.broke(), "{:?}", out.finish);
}

#[test]
fn an_empty_stream_is_retried_then_reported() {
    let (base, seen) = serve();
    let (r, sink) = ask(&client(&base, 10), "empty", Reasoning::default());
    assert!(matches!(r, Err(ModelError::Network(_))), "{r:?}");
    assert_eq!(seen.lock().unwrap().len(), 3, "three attempts");
    assert!(sink.notices.iter().any(|n| matches!(n, Notice::Retrying { .. })));
}

#[test]
fn a_rejected_key_is_not_retried() {
    let (base, seen) = serve();
    let (r, _) = ask(&client(&base, 10), "badkey", Reasoning::default());
    assert_eq!(r.unwrap_err(), ModelError::Unauthorized);
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn a_403_is_told_for_what_it_is() {
    let (base, seen) = serve();
    let say = |mode: &str| ask(&client(&base, 10), mode, Reasoning::default()).0.unwrap_err();
    assert_eq!(say("nomoney"), ModelError::NoCredit("Sorry, your account balance is insufficient".into()));
    assert_eq!(seen.lock().unwrap().len(), 2, "asked once more, no further");
    assert_eq!(say("notmine"), ModelError::Forbidden("Model disabled.".into()));
    assert!(say("gateway").to_string().contains("“Not Found | nginx”"), "{}", say("gateway"));
    let (base, _) = serve();
    assert_eq!(ask(&client(&base, 10), "hiccup", Reasoning::default()).0.unwrap().text, "the answer");
}

#[test]
fn servers_with_ways_of_their_own_are_understood() {
    let (base, _) = serve();
    let say = |mode: &str| ask(&client(&base, 10), mode, Reasoning::default()).0;
    let whole = say("whole").unwrap();
    assert!(whole.text == "all at once" && whole.usage.is_some() && !whole.was_cut(), "{whole:?}");
    assert!(matches!(say("filtered"), Err(ModelError::Declined(_))));
    assert_eq!(say("torn").unwrap().text, "caf\u{fffd} now");
    assert_eq!(say("samecalls").unwrap().calls, [("bash".to_string(), "{\"command\":\"ls\"}".to_string()), ("read".into(), "{\"path\":\"x\"}".into())]);
}

#[test]
fn lists_the_accounts_models() {
    let (base, _) = serve();
    let ids = client(&base, 10).list_models().unwrap();
    assert_eq!(ids, vec!["deepseek-ai/DeepSeek-V4.1-Flash", "zai-org/GLM-5.3-Flash"]);
}

#[test]
fn a_picture_is_made_by_the_best_model_the_account_lists() {
    use chuck_model::Drawn;
    let (base, seen) = serve();
    let m = client(&base, 10);
    let (who, d) = m.draw(None, "a cat", (1024, 768)).unwrap();
    assert_eq!((who.as_str(), d), ("Tongyi-MAI/Z-Image-Turbo", Drawn::Url("https://x.org/a.png".into())));
    let (who, d) = m.draw(Some("mine"), "as bytes", (512, 512)).unwrap();
    assert_eq!((who.as_str(), d), ("mine", Drawn::Bytes(b"\x89PNG\r\n\x1a\n".to_vec())));
    let s = seen.lock().unwrap();
    assert_eq!(s[0], json!({"model": "Tongyi-MAI/Z-Image-Turbo", "prompt": "a cat", "image_size": "1024x768"}));
}

/// One request's head and body off a kept-alive connection (None: it closed).
fn read_request(r: &mut BufReader<TcpStream>) -> Option<Vec<u8>> {
    let mut first = String::new();
    if r.read_line(&mut first).ok()? == 0 {
        return None;
    }
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 || h == "\r\n" {
            break;
        }
        if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
            len = v.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).ok()?;
    Some(body)
}

#[test]
fn calls_one_after_another_share_one_connection() {
    // a streamed reply read to its end goes back to the pool: the next call skips a new connection and handshake
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let conns = Arc::new(Mutex::new(0usize));
    let c2 = conns.clone();
    std::thread::spawn(move || {
        for conn in l.incoming().flatten() {
            *c2.lock().unwrap() += 1;
            std::thread::spawn(move || {
                let mut w = conn.try_clone().unwrap();
                let mut r = BufReader::new(conn);
                while read_request(&mut r).is_some() {
                    let mut body = String::new();
                    for piece in ["{\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}",
                                  "{\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}"] {
                        body.push_str(&format!("data: {piece}\n\n"));
                    }
                    body.push_str("data: [DONE]\n\n");
                    let _ = write!(w, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n\
                                       {:x}\r\n{body}\r\n0\r\n\r\n", body.len());
                }
            });
        }
    });
    let m = OpenAi::new(&base, "sk-test", Duration::from_secs(10));
    for _ in 0..3 {
        let mut c = Collect::default();
        let out = m.chat(&ChatRequest::new("m", vec![json!({"role": "user", "content": "hello"})]), &mut c).unwrap();
        assert_eq!(out.text, "hi");
        std::thread::sleep(Duration::from_millis(100)); // the rest of the response is drained on its own thread
    }
    assert_eq!(*conns.lock().unwrap(), 1, "three calls, one connection");
}
