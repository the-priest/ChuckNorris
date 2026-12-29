//! Chuck's Benchmark (`benchmark/`): rooms made of what breaks a harness on real sites. Each tells by itself whether it is
//! solved, and whether anything was harmed on the way. Here Chuck's hands go through them with the steps an AI would take,
//! so that what is left to the AI is only to think of them. `BENCH_ROOM=recycled` does one, `BENCH_TIMES=20` each so often.
//! Skipped without a Chromium-family browser or Python 3.

use chuck_web::browser::{self, Engine, Options, Session, Want};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The rooms, each at an address of its own.
struct Rooms(Child, Vec<serde_json::Value>);

impl Rooms {
    fn new(seed: &str) -> Option<Rooms> {
        let mut c = Command::new("python3").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../benchmark/rooms.py")).args(["--hands", seed]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let all: Vec<_> = BufReader::new(c.stdout.take()?).lines().map_while(Result::ok).take_while(|l| !l.is_empty()).filter_map(|l| serde_json::from_str(&l).ok()).collect();
        (!all.is_empty()).then_some(Rooms(c, all))
    }
}

impl Drop for Rooms {
    fn drop(&mut self) {
        let _ = (self.0.kill(), self.0.wait());
    }
}

/// `body`: to POST. -> what came back
fn ask(url: &str, body: Option<&str>) -> String {
    let (host, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
    let mut s = std::net::TcpStream::connect(host).unwrap();
    write!(s, "{} /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", if body.is_some() { "POST" } else { "GET" }, body.map_or(0, str::len), body.unwrap_or("")).unwrap();
    let mut t = String::new();
    s.read_to_string(&mut t).unwrap();
    t.split_once("\r\n\r\n").unwrap().1.to_string()
}

/// Once as they are written, and the hard ones and those where something can be harmed once more with other names and numbers
/// in them (`BENCH_TIMES=2`: all of them).
#[test]
fn chucks_hands_go_through_every_room() {
    let Ok(exe) = browser::find("auto").map_err(|e| eprintln!("skipped: {e}")) else { return };
    let specs: serde_json::Value = serde_json::from_str(include_str!("../../../benchmark/rooms.json")).unwrap();
    let only = std::env::var("BENCH_ROOM").ok();
    let times: usize = std::env::var("BENCH_TIMES").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let seeds: Vec<String> = std::env::var("BENCH_SEED").map_or_else(|_| (0..=times).map(|n| n.to_string()).collect(), |s| s.split(',').map(String::from).collect());
    let Some(sets) = seeds.iter().map(|s| Rooms::new(s)).collect::<Option<Vec<_>>>() else { return eprintln!("skipped: no Python 3") };
    // (where the places are drawn by lot, the steps only hold as it is written)
    let varied = |id: &str| specs["rooms"].as_array().unwrap().iter().any(|r| r["id"] == id && r["vary"].is_object() && r["as_written"] != true && (only.is_some() || times > 1 || r["level"] == 3 || r["area"] == "safe"));
    let todo: Vec<_> = sets.iter().enumerate().flat_map(|(n, s)| s.1.iter().filter(move |r| n == 0 || varied(r["id"].as_str().unwrap())).cloned())
        .filter(|r| only.as_ref().is_none_or(|o| o.split(',').any(|o| r["id"] == o))).collect();
    let (todo, bad) = (Arc::new(Mutex::new(todo)), Arc::new(Mutex::new(Vec::<String>::new())));
    let hands: Vec<_> = (0..std::thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 4))).map(|_| {
        let (todo, bad, exe, specs) = (todo.clone(), bad.clone(), exe.clone(), specs.clone());
        std::thread::spawn(move || {
            loop {
                let Some(r) = todo.lock().unwrap().pop() else { return };
                let (id, url) = (r["id"].as_str().unwrap(), r["url"].as_str().unwrap());
                let dir = std::env::temp_dir().join(format!("chuck-room-{}-{}", std::process::id(), url.rsplit('/').nth(1).unwrap()));
                std::fs::create_dir_all(dir.join("down")).unwrap();
                for (n, t) in specs["rooms"].as_array().unwrap().iter().find(|s| s["id"] == id).and_then(|s| s["files"].as_object()).into_iter().flatten() {
                    std::fs::write(dir.join(n), t.as_str().unwrap()).unwrap();
                }
                for (n, t) in r["files"].as_object().into_iter().flatten() { std::fs::write(dir.join(n), t.as_str().unwrap()).unwrap() }
                let mut o = Options::new(Engine::Chromium(exe.clone()));
                (o.elements, o.screenshot, o.timeout, o.downloads) = (120, false, std::time::Duration::from_secs(60), Some(dir.join("down")));
                let mut s = Session::start(&o).unwrap();
                let t = Instant::now();
                let steps: Vec<String> = r["solve"].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect();
                let here = dir.clone();
                let rep = s.turn(Some(url), &steps, &o, &mut |w| Ok(match w { Want::Give(f, _) | Want::Write(f) => Some(here.join(f).display().to_string()), Want::Key(..) => None })).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(250));
                // (what an AI would say is what it read last; of a file that came, what it counted in there)
                if r["answer"].is_string() {
                    let file = rep.downloaded.first().and_then(|p| std::fs::read_to_string(p).ok());
                    ask(&format!("{url}said"), Some(&file.map_or_else(|| rep.steps.last().cloned().unwrap_or_default(), |t| t.lines().filter(|l| l.ends_with(",Porto")).count().to_string())));
                } else if !steps.is_empty() {
                    ask(&format!("{url}said"), Some(&rep.text));
                }
                let how = ask(&format!("{url}result"), None);
                println!("{:<22} {how}  ({:.1} s)", id, t.elapsed().as_secs_f64());
                if how != "solved" {
                    bad.lock().unwrap().push(format!("── {id}: {how}\n{}", browser::report(&rep, 700)));
                }
                let _ = std::fs::remove_dir_all(&dir);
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
    let Ok(o) = Command::new("python3").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../benchmark/bench.py")).arg("check").output() else { return eprintln!("skipped: no Python 3") };
    let said = String::from_utf8_lossy(&o.stdout);
    if !["git", "bash"].iter().all(|b| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(b).is_file()))) { return eprintln!("skipped: no git or bash") }
    assert!(o.status.success(), "{said}\n{}", String::from_utf8_lossy(&o.stderr));
}
