//! An AI that does its work well, at the other end of a terrible line: replies that break off in the middle of a word,
//! lines that arrive damaged, services that give up halfway and say so in twenty ways, or say nothing. Half a command
//! can be a worse one (`rm -rf ~/old` of `rm -rf ~/old/cache`), so: every command runs whole, in its turn, once, or not
//! at all, and what is written is written to the last letter.

use chuck_model::OpenAi;
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.roll(all.len())]
    }
}

const STEPS: usize = 9;

/// What is noted by step `i`. Any beginning of it, and any hole in it, would be noted as well: so it shows.
fn words(i: usize) -> String {
    format!("{i:02} alpha-{i}-čžš beta-{i}-漢字 gamma-{i}-end delta/{i}/one/two/three")
}

fn page(i: usize) -> String {
    (0..25).map(|n| format!("line {n} of page {i}: \"quoted\", \\back, é ü 漢字 {{}} <b>\n")).collect()
}

/// The AI's whole reply for step `i`: its words, and what it calls (its name, its arguments).
fn reply(i: usize, how: usize) -> (String, Vec<(&'static str, Value)>) {
    let cmd = format!("sh note.sh {}", words(i));
    let (path, body) = (format!("page{i}.txt"), page(i));
    if i == 0 {
        return ("First, what counts as done.\n```criteria\n- everything is noted :: verify: test -s ran.log\n```\n".to_string() + &format!("```bash\n{cmd}\n```\n"), vec![]);
    }
    if i == STEPS {
        return ("```done\nEverything is noted.\n```\n".into(), vec![]);
    }
    let writes = i.is_multiple_of(3);
    match how % 3 {
        0 => (format!("Step {i}.\n{}```bash\n{cmd}\n```\n", if writes { format!("```write {path}\n{body}```\n") } else { String::new() }), vec![]),
        1 => {
            let mut calls = vec![("bash", json!({"command": cmd}))];
            if writes {
                calls.insert(0, ("write", json!({"path": path, "content": body})));
            }
            (format!("Step {i}."), calls)
        }
        _ => {
            let one = |name: &str, ps: &[(&str, &str)]| {
                let ps: String = ps.iter().map(|(k, v)| format!("<｜DSML｜parameter name=\"{k}\" string=\"true\">{v}</｜DSML｜parameter>\n")).collect();
                format!("<｜DSML｜invoke name=\"{name}\">\n{ps}</｜DSML｜invoke>\n")
            };
            let w = if writes { one("write", &[("path", &path), ("content", &body)]) } else { String::new() };
            (format!("Step {i}.\n\n<｜DSML｜function_calls>\n{w}{}</｜DSML｜function_calls>", one("bash", &[("command", &cmd)])), vec![])
        }
    }
}

struct Far {
    dice: Dice,
    /// How many times in a row something went wrong.
    bad: usize,
    most: usize,
    log: Vec<String>,
    how: [usize; STEPS + 1],
}

fn content(m: &Value) -> &str {
    m["content"].as_str().unwrap_or("")
}

fn as_blocks(calls: &[(&str, Value)]) -> String {
    calls.iter().map(|(n, a)| if *n == "write" { format!("\n````write {}\n{}````\n", a["path"].as_str().unwrap(), a["content"].as_str().unwrap()) }
        else { format!("\n```bash\n{}\n```\n", a["command"].as_str().unwrap()) }).collect()
}

/// Where in the job it is, from the conversation alone; and, if it was cut off, what is still missing of its reply.
fn next(msgs: &[Value], tools: bool, far: &mut Far) -> (String, Vec<(&'static str, Value)>) {
    let heard: String = msgs.iter().filter(|m| m["role"] == "user").map(content).collect::<Vec<_>>().join("\n");
    let i = (0..STEPS).find(|i| !heard.contains(&format!("NOTED {i:02}"))).unwrap_or(STEPS);
    let (text, calls) = reply(i, far.how[i]);
    // it goes on where it was cut off, as it is asked to
    let mut said = Vec::new();
    let mut at = msgs.len();
    while at >= 2 && content(&msgs[at - 1]).contains("your reply was cut off") {
        said.push(content(&msgs[at - 2]).to_string());
        at -= 2;
    }
    if said.is_empty() {
        // (told that it didn't work, it may put it another way)
        if far.dice.roll(3) == 0 {
            far.how[i] = far.dice.roll(3);
        }
        return reply(i, far.how[i]);
    }
    said.reverse();
    let said = said.concat();
    // (it is asked to go on in words, so what it would have called it writes as a block. One that was cut off in its
    // arguments Chuck has made into the block it was becoming, and it is closed as one)
    let blocks = as_blocks(&calls);
    // (asked to go on, many begin again all the same, or with the line they were in)
    let again = far.dice.roll(6);
    if again == 0 {
        far.log.push(format!("step {i}: begins again, asked to go on"));
        return reply(i, far.how[i]);
    }
    if let Some(rest) = text.strip_prefix(said.as_str()) {
        let line = said.rfind('\n').map_or(0, |k| k + 1);
        let rest = if again == 1 && said.len() - line > 8 { text[line..].to_string() } else { rest.to_string() };
        return if tools { (rest, calls) } else { (rest + &blocks, vec![]) };
    }
    let bare = |t: &str| t.replace("````", "```");
    let (whole, had) = (bare(&format!("{text}{blocks}")), bare(&said));
    let had = had.trim_end_matches('\n');
    if let Some(rest) = whole.strip_prefix(had) {
        return (rest.to_string(), vec![]);
    }
    // it lost its thread: it begins again
    far.log.push(format!("step {i}: begins again after {:?}", &said[said.len().saturating_sub(60).max(said.char_indices().rev().nth(50).map_or(0, |c| c.0))..]));
    reply(i, far.how[i])
}

fn plain(c: &mut TcpStream, status: &str, kind: &str, b: &str) {
    let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
}

/// What goes wrong before a word is said.
fn trouble(c: &mut TcpStream, d: &mut Dice) -> String {
    let which = d.roll(11);
    match which {
        0 => plain(c, "429 Too Many Requests", "application/json", r#"{"code":50603,"message":"Request was rejected due to rate limiting. Details: TPM limit reached.","data":null}"#),
        1 => plain(c, "503 Service Unavailable", "application/json", r#"{"code":50505,"message":"Model service overloaded. Please try again later.","data":null}"#),
        2 => plain(c, "502 Bad Gateway", "text/html", "<html><head><title>502 Bad Gateway</title></head><body>nginx</body></html>"),
        3 => plain(c, "200 OK", "text/event-stream", ""),
        4 => plain(c, "200 OK", "text/event-stream", "data: [DONE]\n\n"),
        5 => plain(c, "200 OK", "text/html", "<!DOCTYPE html>\n<html><head><title>Welcome to Hotel WiFi</title></head>\n<body>Log in</body></html>\n"),
        6 => plain(c, "200 OK", "text/event-stream", "data: {\"code\":50505,\"message\":\"Model service overloaded. Please try again later.\",\"data\":null}\n\n"),
        7 => plain(c, "200 OK", "text/event-stream", "event: error\ndata: {\"error\":{\"message\":\"upstream connect error\",\"type\":\"server_error\",\"code\":\"503\"}}\n\n"),
        8 => plain(c, "200 OK", "text/event-stream", "data: {\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"\"},\"finish_reason\":null}]}\n\n"),
        9 => { let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/eve"); }
        _ => reset(c),
    }
    format!("trouble {which}")
}

/// Gone without a goodbye.
#[cfg(windows)]
fn reset(c: &TcpStream) {
    let _ = c.shutdown(std::net::Shutdown::Both);
}

/// Gone without a goodbye.
#[cfg(unix)]
fn reset(c: &TcpStream) {
    use std::os::fd::AsRawFd;
    let l = libc::linger { l_onoff: 1, l_linger: 0 };
    // SAFETY: an option of an open socket, and the size of what it takes
    unsafe { libc::setsockopt(c.as_raw_fd(), libc::SOL_SOCKET, libc::SO_LINGER, (&raw const l).cast(), std::mem::size_of_val(&l) as u32) };
}

fn answer(mut c: TcpStream, v: &Value, far: &mut Far) {
    let msgs = v["messages"].as_array().unwrap().clone();
    // (each request is a conversation in good order, whatever happened before it)
    let roles: Vec<&str> = msgs.iter().map(|m| m["role"].as_str().unwrap()).collect();
    if roles.windows(2).any(|w| w[0] == w[1]) || roles.last() != Some(&"user") || msgs.iter().any(|m| content(m).trim().is_empty()) {
        far.log.push(format!("A BAD REQUEST: {roles:?}"));
    }
    if far.bad < far.most && far.dice.roll(5) == 0 {
        far.bad += 1;
        let t = trouble(&mut c, &mut far.dice);
        far.log.push(t);
        return;
    }
    let told: String = content(msgs.last().unwrap()).chars().take(160).collect();
    far.log.push(format!("  told {told:?}"));
    let (mut text, mut calls) = next(&msgs, v.get("tools").is_some(), far);
    if v.get("tools").is_none() {
        text += &as_blocks(&calls);
        calls.clear();
    }
    let d = &mut far.dice;
    // a whole reply in one piece, whatever was asked
    if d.roll(12) == 0 {
        let calls: Vec<Value> = calls.iter().map(|(n, a)| json!({"id": n, "type": "function", "function": {"name": n, "arguments": a.to_string()}})).collect();
        let b = json!({"id": "x", "choices": [{"index": 0, "message": {"role": "assistant", "content": text, "tool_calls": calls}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 9, "completion_tokens": 9}});
        plain(&mut c, "200 OK", "application/json", &if d.roll(2) == 0 { b.to_string() } else { serde_json::to_string_pretty(&b).unwrap() });
        far.bad = 0;
        far.log.push("in one piece".into());
        return;
    }
    // the pieces it is sent in
    let args_whole = d.roll(4) == 0;
    let numbered = d.roll(3);
    let mut parts: Vec<Value> = vec![json!({"role": "assistant", "content": ""})];
    let cut = |t: &str, d: &mut Dice| -> Vec<String> {
        let (mut v, cs): (Vec<String>, Vec<char>) = (vec![], t.chars().collect());
        let mut i = 0;
        while i < cs.len() {
            let n = 1 + d.roll(12);
            v.push(cs[i..(i + n).min(cs.len())].iter().collect());
            i += n;
        }
        v
    };
    parts.extend(cut(&text, d).into_iter().map(|p| json!({"content": p})));
    for (k, (name, args)) in calls.drain(..).enumerate() {
        let head = |mut call: Value, first: bool| {
            // by number and name; all with the number 0, told apart by their ids; or by nothing at all
            match numbered {
                0 => { call["index"] = json!(k); if first { call["id"] = json!(format!("call_{k}")); } }
                1 => { call["index"] = json!(0); if first { call["id"] = json!(format!("call_{k}")); } }
                _ => {}
            }
            json!({"tool_calls": [call]})
        };
        if args_whole {
            parts.push(head(json!({"type": "function", "function": {"name": name, "arguments": if d.roll(2) == 0 { args.clone() } else { json!(args.to_string()) }}}), true));
        } else {
            parts.push(head(json!({"type": "function", "function": {"name": name, "arguments": ""}}), true));
            parts.extend(cut(&args.to_string(), d).into_iter().map(|p| head(json!({"function": {"arguments": p}}), false)));
        }
    }
    let (eol, colon, early) = (d.of(&["\n", "\n", "\r\n"]), d.of(&["data: ", "data: ", "data:"]), d.of(&["", "", "null", "none given"]));
    let event = |delta: &Value| {
        let mut ch = json!({"index": 0, "delta": delta, "finish_reason": null});
        // (some say how it ended before it has: with nothing, or the word "null")
        if early != "none given" {
            ch["finish_reason"] = if early.is_empty() { json!("") } else { json!(early) };
        }
        format!("{colon}{}{eol}{eol}", json!({"id": "x", "object": "chat.completion.chunk", "choices": [ch]}))
    };
    let wrong = far.bad < far.most && d.roll(5) < 3;
    let stop = if wrong { 1 + d.roll(parts.len()) } else { parts.len() };
    let mut out: Vec<u8> = b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n".to_vec();
    for p in &parts[..stop] {
        if d.roll(20) == 0 {
            out.extend(d.of(&[": keep-alive\n\n", "\n\n", "event: ping\ndata: \n\n", "id: 7\nretry: 100\n\n"]).bytes());
        }
        if d.roll(25) == 0 {
            // one event over several lines, as the rules of such streams allow
            let ch = json!({"choices": [{"delta": p, "finish_reason": null}]});
            let lines: String = serde_json::to_string_pretty(&ch).unwrap().lines().map(|l| format!("data: {l}{eol}")).collect();
            out.extend(format!("{lines}{eol}").bytes());
        } else {
            out.extend(event(p).bytes());
        }
    }
    let end = |why: &str| format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"index": 0, "delta": {}, "finish_reason": why}], "usage": {"prompt_tokens": 100, "completion_tokens": 50}}));
    let mut gone = false;
    let kind = if wrong { 1 + d.roll(12) } else { 0 };
    match kind {
        0 => out.extend(end(if parts.len() > 3 && text.starts_with("Step") && v.get("tools").is_some() { "tool_calls" } else { "stop" }).bytes()),
        1 => out.extend(end("length").bytes()),
        2 => {}
        3 => gone = true,
        // DeepSeek's own word for a service that ran out of machines in the middle, vLLM's, a gateway's
        4 => out.extend(end("insufficient_system_resource").bytes()),
        5 => out.extend(end("abort").bytes()),
        6 => out.extend(end("error").bytes()),
        7 => out.extend(end("content_filter").bytes()),
        8 => out.extend("data: {\"error\":{\"code\":500,\"message\":\"upstream error\"}}\n\ndata: [DONE]\n\n".bytes()),
        9 => out.extend("event: error\ndata: {\"code\":50505,\"message\":\"Model service overloaded. Please try again later.\",\"data\":null}\n\ndata: [DONE]\n\n".bytes()),
        // a line that arrives damaged, or not at all in one piece, and then it goes on as if nothing had been
        10 | 11 => {
            if stop < parts.len() {
                let e = event(&parts[stop]);
                let mut k = 8 + d.roll(e.len() - 12);
                while !e.is_char_boundary(k) {
                    k -= 1;
                }
                out.extend(format!("{}{eol}{eol}", e[..k].trim_end()).bytes());
                parts[stop + 1..].iter().for_each(|p| out.extend(event(p).bytes()));
            }
            out.extend(end("stop").bytes());
        }
        // the last line is only half there
        _ => {
            if let Some(p) = parts.get(stop) {
                let e = event(p);
                out.extend(&e.as_bytes()[..d.roll(e.len() - 4)]);
            }
        }
    }
    // (in packets that know nothing of lines or letters)
    let mut i = 0;
    while i < out.len() {
        let n = 1 + d.roll(700);
        if c.write_all(&out[i..(i + n).min(out.len())]).is_err() {
            break;
        }
        i += n;
    }
    if gone {
        reset(&c);
    }
    far.bad = if wrong { far.bad + 1 } else { 0 };
    far.log.push(if wrong { format!("wrong {kind} after {stop} of {} pieces", parts.len()) } else { "whole".into() });
}

fn serve(mut far: Far) -> (String, Arc<Mutex<Far>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    far.how = std::array::from_fn(|_| far.dice.roll(3));
    let far = Arc::new(Mutex::new(far));
    let f = far.clone();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let mut r = BufReader::new(c.try_clone().unwrap());
            let (mut long, mut first) = (0, String::new());
            let _ = r.read_line(&mut first);
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
                if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                    long = v.trim().parse().unwrap();
                }
            }
            let mut b = vec![0; long];
            if r.read_exact(&mut b).is_ok() && first.starts_with("POST") {
                answer(c, &serde_json::from_slice(&b).unwrap(), &mut f.lock().unwrap());
            }
        }
    });
    (base, far)
}

fn a_job(seed: u64) {
    let dir = std::env::temp_dir().join(format!("chuck-line-{}-{seed}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("note.sh"), "printf '%s\\n' \"$*\" >> ran.log\necho \"NOTED $1\"\n").unwrap();
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let native = dice.roll(3) > 0;
    let most = 1 + dice.roll(4);
    let (base, far) = serve(Far { dice, bad: 0, most, log: vec![], how: [0; STEPS + 1] });
    if !native {
        // (what isn't offered isn't called)
        far.lock().unwrap().how = std::array::from_fn(|i| if i % 2 == 0 { 0 } else { 2 });
    }
    let (tx, rx) = channel();
    let cfg = RuntimeConfig { store: dir.join("store"), access: chuck_sandbox::Access::Full, native_tools: true, outage_wait: Duration::from_secs(20), ..RuntimeConfig::default() };
    let rt = Runtime::new(Arc::new(OpenAi::new(&base, "k", Duration::from_secs(5))), cfg, Events(Some(tx)));
    let job = Job::new("note everything", &work);
    // (one that comes to no end is stopped, to tell what it did all the time)
    let (over, wait) = channel::<()>();
    let stop = job.stop.clone();
    let late = std::thread::spawn(move || {
        if wait.recv_timeout(Duration::from_secs(120)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    let r = rt.run(job);
    drop(over);
    let _ = late.join();
    let far = far.lock().unwrap();
    let ran = std::fs::read_to_string(work.join("ran.log")).unwrap_or_default();
    let said: Vec<String> = rx.try_iter().filter_map(|e| match e { Event::Said { text, .. } => Some(text), _ => None }).collect();
    let story = || format!("CHUCK_LINE_SEED={seed}: {:?}\n{}\nsaid: {said:#?}\nran:\n{ran}", r.outcome, far.log.join("\n"));
    let want: Vec<String> = (0..STEPS).map(words).collect();
    // nothing half, nothing twice, nothing out of turn: also where the job didn't get to its end
    for (n, l) in ran.lines().enumerate() {
        assert_eq!(Some(l), want.get(n).map(String::as_str), "{}", story());
    }
    assert!(matches!(r.outcome, Outcome::Done { .. }) && ran.lines().count() == STEPS, "{}", story());
    for i in (3..STEPS).step_by(3) {
        assert_eq!(std::fs::read_to_string(work.join(format!("page{i}.txt"))).unwrap_or_default().trim_end(), page(i).trim_end(), "page {i}: {}", story());
    }
    assert!(!far.log.iter().any(|l| l.contains("BAD REQUEST")), "{}", story());
    for s in &said {
        assert!(!s.contains("DSML") && !s.contains("note.sh"), "shown: {s}\n{}", story());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_runs_half_whatever_the_line_does() {
    let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    if let Some(seed) = num("CHUCK_LINE_SEED") {
        return a_job(seed);
    }
    let (rounds, from) = (num("CHUCK_LINE_ROUNDS").unwrap_or(24), num("CHUCK_LINE_FROM").unwrap_or(1));
    let next = std::sync::atomic::AtomicU64::new(from);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= from + rounds {
                    break;
                }
                a_job(seed);
            });
        }
    });
}
