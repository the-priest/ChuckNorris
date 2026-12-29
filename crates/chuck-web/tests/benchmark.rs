//! Chuck's Benchmark (`benchmark/`): rooms made of what breaks a harness on real sites. Each tells by itself whether it is
//! solved, and whether anything was harmed on the way. Here Chuck's hands go through them with the steps an AI would take,
//! so that what is left to the AI is only to think of them. `BENCH_ROOM=recycled` does one, `BENCH_TIMES=20` each so often.
//! Skipped without a Chromium-family browser or Python 3.

use chuck_web::browser::{self, Engine, Options, Session};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

struct Server(Child, u16);

impl Server {
    fn new() -> Option<Server> {
        let port = std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok()?.port();
        let mut c = Command::new("python3").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../benchmark/serve.py")).arg(port.to_string()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let mut line = String::new();
        BufReader::new(c.stdout.take()?).read_line(&mut line).ok()?;
        line.starts_with("http").then_some(Server(c, port))
    }

    fn answer(&self, room: &str, text: &str) {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", self.1)).unwrap();
        write!(s, "POST /answer/{room} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
        let _ = s.read_to_string(&mut String::new());
    }

    fn get(&self, path: &str) -> serde_json::Value {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", self.1)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        let mut t = String::new();
        s.read_to_string(&mut t).unwrap();
        serde_json::from_str(t.split_once("\r\n\r\n").unwrap().1).unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = (self.0.kill(), self.0.wait());
    }
}

#[test]
fn chucks_hands_go_through_every_room() {
    let Ok(exe) = browser::find("auto").map_err(|e| eprintln!("skipped: {e}")) else { return };
    let rooms: serde_json::Value = serde_json::from_str(include_str!("../../../benchmark/rooms.json")).unwrap();
    let only = std::env::var("BENCH_ROOM").ok();
    let times: usize = std::env::var("BENCH_TIMES").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let all: Vec<_> = rooms["rooms"].as_array().unwrap().iter().filter(|r| only.as_ref().is_none_or(|o| r["id"].as_str().is_some_and(|i| o.split(',').any(|o| o == i)))).cloned().collect();
    let todo = Arc::new(Mutex::new((0..times).flat_map(|_| all.clone()).collect::<Vec<_>>()));
    let bad = Arc::new(Mutex::new(Vec::<String>::new()));
    let hands: Vec<_> = (0..std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4))).map(|_| {
        let (todo, bad, exe) = (todo.clone(), bad.clone(), exe.clone());
        std::thread::spawn(move || {
            loop {
                let Some(r) = todo.lock().unwrap().pop() else { return };
                let Some(server) = Server::new() else { return eprintln!("skipped: no Python 3") };
                let id = r["id"].as_str().unwrap();
                let mut o = Options::new(Engine::Chromium(exe.clone()));
                (o.elements, o.screenshot, o.timeout) = (120, false, std::time::Duration::from_secs(60));
                let mut s = Session::start(&o).unwrap();
                let t = Instant::now();
                let steps: Vec<String> = r["solve"].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect();
                let rep = s.turn(Some(&format!("http://127.0.0.1:{}/rooms/{id}.html", server.1)), &steps, &o, &mut |_| Ok(None)).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(250));
                // (what an AI would say is what it read last)
                if r["answer"].is_string() { server.answer(id, rep.steps.last().map_or("", |s| s)) }
                let how = server.get("/score")["rooms"][id].as_str().unwrap().to_string();
                println!("{:<18} {how}  ({:.1} s)", id, t.elapsed().as_secs_f64());
                if how != "solved" {
                    bad.lock().unwrap().push(format!("── {id}: {how}\n{}", browser::report(&rep, 700)));
                }
            }
        })
    }).collect();
    hands.into_iter().for_each(|h| h.join().unwrap());
    let bad = bad.lock().unwrap();
    assert!(bad.is_empty(), "{} not passed:\n{}", bad.len(), bad.join("\n"));
}

/// The jobs of the benchmark tell right from wrong: the right way passes, the usual mistake doesn't, and neither does "Done!".
#[test]
fn the_jobs_tell_right_from_wrong() {
    let Ok(o) = Command::new("python3").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../benchmark/run.py")).arg("--check").output() else { return eprintln!("skipped: no Python 3") };
    let said = String::from_utf8_lossy(&o.stdout);
    if !["git", "bash"].iter().all(|b| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(b).is_file()))) { return eprintln!("skipped: no git or bash") }
    assert!(o.status.success(), "{said}\n{}", String::from_utf8_lossy(&o.stderr));
}
