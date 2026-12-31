//! Fifty thousand lines in one go: one file far longer than any reply can be, or a whole code base in one. Its AI does
//! its work well, but a reply ends where its service lets it end, in the middle of a word, and the line breaks now and
//! then. What is on the disk at the end is what it wrote, to the last letter, and it takes seconds, not minutes.

use chuck_model::OpenAi;
use chuck_runtime::{resume, Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Code as it looks: no line twice, some with what could end a block or a string.
fn code(name: &str, lines: usize) -> String {
    let mut out = format!("// {name}: made in one go\n'use strict';\n\n");
    let mut n = 3;
    let mut f = 0;
    while n + 9 <= lines {
        out += &format!("/** Turns item {f} of {name} into its place on the board. */\nexport function place{f}(x, y = {f}) {{\n  const at = (x * {} + y) % {};\n  if (at > {}) {{\n    \
            throw new RangeError(`{name} ${{at}} is off the board: \"{f}\" \\u00e9 é 漢字 \\\\ {f}`);\n  }}\n  return {{ at, id: {f}, note: '```{f}```' }};\n}}\n\n",
            f * 7 + 3, f * 13 + 11, f * 5 + 2);
        n += 9;
        f += 1;
    }
    while n < lines {
        out += &format!("export const LEFT_{n} = {n};\n");
        n += 1;
    }
    out
}

struct Far {
    files: Vec<(String, String)>,
    /// The longest reply the service gives, in letters.
    most: usize,
    /// How it calls: a block, a function, or DeepSeek's own marks in the text.
    how: usize,
    /// It breaks off every so many replies.
    breaks: usize,
    asked: usize,
    longest: usize,
    log: Vec<String>,
}

fn content(m: &Value) -> &str {
    m["content"].as_str().unwrap_or("")
}

impl Far {
    /// The rest of the work from `at` in file `i` on, as text; `inside`: it is in the middle of a block already.
    fn rest(&self, i: usize, at: usize, inside: bool) -> String {
        let mut out = String::new();
        for (k, (path, text)) in self.files.iter().enumerate().skip(i) {
            let from = if k == i { at } else { 0 };
            let marks = self.how == 2 && !inside;
            if !(inside && k == i) {
                let tag = if from > 0 { "append" } else { "write" };
                out += &if marks { format!("<｜DSML｜function_calls>\n<｜DSML｜invoke name=\"{tag}\">\n<｜DSML｜parameter name=\"path\" string=\"true\">{path}</｜DSML｜parameter>\n<｜DSML｜parameter name=\"content\" string=\"true\">") }
                    else { format!("````{tag} {path}\n") };
            }
            out += &text[from..];
            out += if marks { "</｜DSML｜parameter>\n</｜DSML｜invoke>\n</｜DSML｜function_calls>\n" } else { "````\n" };
        }
        out
    }

    /// Where it is, from what it is told: words, and a function it calls.
    fn next(&mut self, msgs: &[Value], tools: bool) -> (String, Option<String>) {
        let told = content(msgs.last().unwrap());
        self.log.push(told.chars().take(260).collect());
        if told.contains("This conversation has outgrown your context") {
            return ("NOTES: all of the files are to be written in one go, each to its last line, and sh check.sh says whether all is there.".into(), None);
        }
        if let Some((_, note)) = told.split_once("YOUR REPLY REACHED ITS LENGTH LIMIT in the middle of ") {
            let (path, rest) = note.split_once(". Everything").unwrap();
            let last = rest.split_once("the last of them are\n").unwrap().1.split_once("\nThe file isn't finished").unwrap().0;
            let i = self.files.iter().position(|f| f.0 == path).unwrap();
            let at = self.files[i].1.find(last).unwrap() + last.len() + 1;
            // (some say the last lines again, and some call it a write)
            let at = if self.asked.is_multiple_of(2) { at - last.len() - 1 } else { at };
            let mut out = self.rest(i, at, false);
            if self.asked.is_multiple_of(3) {
                out = out.replacen("````append", "````write", 1);
            }
            return (out, None);
        }
        if told.contains("continue EXACTLY where it stopped") {
            let said = content(&msgs[msgs.len() - 2]);
            let (path, from) = said.rfind("write ").or(said.rfind("append ")).map(|k| { let l = said[k..].lines().next().unwrap(); (l.split(' ').nth(1).unwrap(), k + l.len() + 1) })
                .filter(|(p, _)| self.files.iter().any(|f| f.0 == *p)).unwrap_or_else(|| {
                    let k = said.rfind("name=\"path\" string=\"true\">").unwrap() + "name=\"path\" string=\"true\">".len();
                    let p = said[k..].split('<').next().unwrap();
                    (p, said.rfind("name=\"content\" string=\"true\">").unwrap() + "name=\"content\" string=\"true\">".len())
                });
            let i = self.files.iter().position(|f| f.0 == path).unwrap();
            // where its own words end in that file
            let had = &said[from..];
            let mut tail = had.len().saturating_sub(300);
            while !had.is_char_boundary(tail) {
                tail += 1;
            }
            let at = self.files[i].1.find(&had[tail..]).unwrap() + had[tail..].len();
            let mut out = self.rest(i, at, true);
            if self.how == 2 && said[..from].trim_end().ends_with("\"true\">") {
                let end = self.files[i].1.len() - at;
                out = format!("{}</｜DSML｜parameter>\n</｜DSML｜invoke>\n</｜DSML｜function_calls>\n{}", &out[..end], if i + 1 < self.files.len() { self.rest(i + 1, 0, false) } else { String::new() });
            }
            return (out, None);
        }
        let begun = msgs.iter().any(|m| m["role"] == "assistant");
        let heard: String = msgs.iter().filter(|m| m["role"] == "user").map(content).collect();
        if !begun {
            let first = "All of it, in one go.\n```criteria\n- it is all there :: verify: sh check.sh\n```\n";
            if self.how == 1 && tools {
                // (one file, called as a function)
                return (first.into(), Some(format!("{{\"path\": {}, \"content\": {}}}", json!(self.files[0].0), json!(self.files[0].1))));
            }
            return (format!("{first}{}", self.rest(0, 0, false)), None);
        }
        if heard.contains("ALL THERE") { ("```done\nIt is all there.\n```".into(), None) } else { ("```test sh check.sh for c1```".into(), None) }
    }
}

fn answer(mut c: TcpStream, v: &Value, far: &mut Far) {
    far.asked += 1;
    let msgs = v["messages"].as_array().unwrap();
    far.longest = far.longest.max(msgs.iter().map(|m| content(m).len()).sum());
    let (text, call) = far.next(msgs, v.get("tools").is_some());
    let room = far.most.min(v["max_tokens"].as_u64().unwrap() as usize * 4);
    let broken = far.breaks > 0 && far.asked.is_multiple_of(far.breaks);
    let mut out = String::from("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
    let mut left = room;
    let mut send = |what: &str, left: &mut usize, wrap: &dyn Fn(&str) -> Value| {
        let cs: Vec<char> = what.chars().collect();
        for piece in cs.chunks(37) {
            if *left == 0 {
                return false;
            }
            let p: String = piece.iter().take(*left).collect();
            *left -= p.chars().count();
            out += &format!("data: {}\n\n", json!({"choices": [{"index": 0, "delta": wrap(&p), "finish_reason": null}]}));
        }
        true
    };
    let mut whole = send(&text, &mut left, &|p| json!({"content": p}));
    if let Some(args) = &call {
        whole = whole && send(args, &mut left, &|p| json!({"tool_calls": [{"index": 0, "id": "call_0", "type": "function", "function": {"name": "write", "arguments": p}}]}));
    }
    if broken {
        let mut k = out.len() * 2 / 3;
        while !out.is_char_boundary(k) {
            k -= 1;
        }
        out.truncate(k);
    } else {
        let why = if !whole { "length" } else if call.is_some() { "tool_calls" } else { "stop" };
        out += &format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"index": 0, "delta": {}, "finish_reason": why}], "usage": {"prompt_tokens": 1000, "completion_tokens": (room - left) / 4}}));
    }
    far.log.push(format!("   -> {} letters, {}", room - left, if broken { "broken off" } else if whole { "whole" } else { "cut" }));
    let _ = c.write_all(out.as_bytes());
}

fn serve(far: Far) -> (String, Arc<Mutex<Far>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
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

/// The job, start to end; what it leaves is what was written, to the letter.
fn written(name: &str, files: Vec<(String, String)>, most: usize, how: usize, breaks: usize) {
    let dir = std::env::temp_dir().join(format!("chuck-huge-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let lines: usize = files.iter().map(|f| f.1.lines().count()).sum();
    std::fs::write(work.join("check.sh"), format!("n=$(find . -name '*.js' -exec cat {{}} + | wc -l | tr -d ' ')\n[ \"$n\" = {lines} ] && echo ALL THERE || {{ echo \"only $n of {lines}\"; exit 1; }}\n")).unwrap();
    let (base, far) = serve(Far { files: files.clone(), most, how, breaks, asked: 0, longest: 0, log: vec![] });
    let (tx, rx) = channel();
    let cfg = RuntimeConfig { store: dir.join("store"), access: chuck_sandbox::Access::Full, native_tools: true, outage_wait: Duration::from_secs(20), ..RuntimeConfig::default() };
    let rt = Runtime::new(Arc::new(OpenAi::new(&base, "k", Duration::from_secs(20))), cfg, Events(Some(tx)));
    // (its own work, not the clock's: others may be busy on the same computer)
    let own = || {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
        Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
    };
    let t0 = own();
    let r = rt.run(Job::new("write all of it in one go", &work));
    let took = own() - t0;
    let far = far.lock().unwrap();
    let story = || format!("{name}: {:?} after {took:?}, asked {}, at most {} letters sent\n{}", r.outcome, far.asked, far.longest, far.log.join("\n"));
    println!("{name}: {lines} lines, {} KB in {took:?}, {} replies, at most {} KB sent at once", files.iter().map(|f| f.1.len()).sum::<usize>() >> 10, far.asked, far.longest >> 10);
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{}", story());
    for (path, text) in &files {
        let got = std::fs::read_to_string(work.join(path)).unwrap_or_default();
        if got.trim_end() != text.trim_end() {
            let n = got.lines().zip(text.lines()).position(|(a, b)| a != b);
            let at = n.unwrap_or(0);
            panic!("{path}: {} of {} lines, the first wrong one {n:?}: {:?} is not {:?}\n{}", got.lines().count(), text.lines().count(), got.lines().nth(at), text.lines().nth(at), story());
        }
    }
    // (nobody has to look at half a file as if it were a mistake)
    let bad: Vec<String> = rx.try_iter().filter_map(|e| match e { Event::Snag { kind, text, .. } if kind == "reply cut" => Some(text), _ => None }).collect();
    assert!(bad.is_empty(), "{bad:?}\n{}", story());
    // (nor is a file that is written on and on a reason to write notes to itself)
    assert!(!far.log.iter().any(|l| l.contains("outgrown")), "{}", story());
    // (what grows with the square of it takes many minutes; the rented Macs are half as quick as what this was measured on)
    assert!(took < Duration::from_secs(if cfg!(target_os = "macos") { 100 } else { 40 }), "{}", story());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_file_of_fifty_thousand_lines_as_a_block() {
    written("a block", vec![("game.js".into(), code("game", 50_000))], 130_000, 0, 0);
}

#[test]
fn one_file_of_fifty_thousand_lines_as_a_function_call() {
    written("a function", vec![("src/game.js".into(), code("game", 50_000))], 400_000, 1, 0);
}

#[test]
fn one_file_of_twenty_thousand_lines_in_marks_of_its_own() {
    written("own marks", vec![("game.js".into(), code("game", 20_000))], 130_000, 2, 0);
}

#[test]
fn a_whole_code_base_in_one_reply() {
    let files = (0..400).map(|i| (format!("src/part{}/mod{i}.js", i / 20), code(&format!("mod{i}"), 60 + (i * 37) % 150))).collect();
    written("a code base", files, 130_000, 0, 0);
}

#[test]
fn a_service_with_little_room_and_a_bad_line() {
    written("little room", vec![("game.js".into(), code("game", 12_000)), ("more.js".into(), code("more", 3_000))], 32_000, 0, 4);
}

/// It is stopped in the middle of the file, and carried on later by another Chuck: from the very next line on.
#[test]
fn stopped_in_the_middle_of_a_file_and_carried_on() {
    let dir = std::env::temp_dir().join(format!("chuck-huge-{}-stopped", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let text = code("game", 9_000);
    std::fs::write(work.join("check.sh"), "[ $(cat game.js | wc -l) = 9000 ] && echo ALL THERE\n").unwrap();
    let (base, far) = serve(Far { files: vec![("game.js".into(), text.clone())], most: 130_000, how: 0, breaks: 0, asked: 0, longest: 0, log: vec![] });
    let cfg = |steps| RuntimeConfig { store: dir.join("store"), resume_dir: Some(dir.join("resume")), access: chuck_sandbox::Access::Full, lead_steps: steps, ..RuntimeConfig::default() };
    let go = |steps, job| Runtime::new(Arc::new(OpenAi::new(&base, "k", Duration::from_secs(20))), cfg(steps), Events::none()).run(job);
    let r = go(2, Job::new("write all of it in one go", &work));
    let Outcome::Paused { gaps } = &r.outcome else { panic!("{:?}\n{}", r.outcome, far.lock().unwrap().log.join("\n")) };
    assert_eq!(chuck_runtime::words::still_open(gaps).iter().filter(|g| *g == "game.js is still being written").count(), 1, "{gaps:?}");
    let saved = resume::load_in(&dir.join("resume"), &work, "").expect("kept on disk");
    assert_eq!(saved.gate.half.as_deref(), Some("game.js"));
    let mut job = Job::new("", &work);
    job.resume = Some(saved);
    let r = go(40, job);
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}\n{}", r.outcome, far.lock().unwrap().log.join("\n"));
    assert!(std::fs::read_to_string(work.join("game.js")).unwrap().trim_end() == text.trim_end());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Half a file is no finished job, whatever its AI says of it: only when it insists that the file ends there.
#[test]
fn half_a_file_is_not_done() {
    let dir = std::env::temp_dir().join(format!("chuck-huge-{}-half", std::process::id()));
    for insists in [false, true] {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("work")).unwrap();
        let begun = Mutex::new(0);
        let long = || (0..9_000).map(|i| format!("{i}: what I noted that day\n")).collect::<String>();
        let model = chuck_model::Scripted::new().respond(move |_| {
            let mut n = begun.lock().unwrap();
            *n += 1;
            match *n {
                1 => format!("```write notes.txt\n{}one\ntwo\nthr@cut", long()),
                3 if !insists => "```append notes.txt\nthree\nfour\n```\n```done\nAll four lines are written.\n```".into(),
                _ => "```done\nThe notes are written.\n```".into(),
            }
        });
        let model = Arc::new(model);
        let cfg = RuntimeConfig { store: dir.join("store"), access: chuck_sandbox::Access::Full, ..RuntimeConfig::default() };
        let r = Runtime::new(model.clone(), cfg, Events::none()).run(Job::new("write my notes down", dir.join("work")));
        assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}", r.outcome);
        let seen = model.seen.lock().unwrap();
        let told: Vec<&str> = seen.iter().map(|r| content(r.messages.last().unwrap())).collect();
        assert!(told.iter().any(|t| t.contains("done REFUSED: notes.txt is only half written")), "{told:#?}");
        let there = std::fs::read_to_string(dir.join("work/notes.txt")).unwrap();
        assert!(there.trim_end() == format!("{}{}", long(), if insists { "one\ntwo" } else { "one\ntwo\nthree\nfour" }), "{:?}\n{told:#?}", &there[there.len() - 40..]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
