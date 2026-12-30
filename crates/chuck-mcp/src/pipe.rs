//! A server that runs on this computer: a program that is spoken to on its input and output, a message a line.

use crate::{Ear, Spec};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A server that writes a line bigger than this is cut off, not trusted with memory.
pub const MAX_LINE: usize = 32 << 20;

pub struct Pipe {
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    stderr: Arc<Mutex<VecDeque<String>>>,
    guard: chuck_tools::Service,
}

/// `cmd` on PATH (or as a path).
pub fn which(cmd: &str) -> Option<PathBuf> {
    if cmd.contains('/') {
        let p = PathBuf::from(cmd);
        return p.is_file().then_some(p);
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(cmd)).find(|p| {
        use std::os::unix::fs::PermissionsExt;
        p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}

fn send(stdin: &Mutex<Option<ChildStdin>>, msg: &Value) -> Result<(), String> {
    let mut line = serde_json::to_vec(msg).map_err(|e| e.to_string())?;
    line.push(b'\n');
    let mut g = stdin.lock().unwrap_or_else(|e| e.into_inner());
    let w = g.as_mut().ok_or("the server is stopped")?;
    w.write_all(&line).and_then(|_| w.flush()).map_err(|e| format!("the server is gone ({e})"))
}

/// One line from the server, at most MAX_LINE bytes (the rest is skipped).
fn read_line(r: &mut impl BufRead, buf: &mut Vec<u8>) -> std::io::Result<bool> {
    buf.clear();
    let n = r.by_ref().take(MAX_LINE as u64).read_until(b'\n', buf)?;
    if n == 0 {
        return Ok(false);
    }
    if buf.last() != Some(&b'\n') && n == MAX_LINE {
        let mut sink = Vec::new();
        loop {
            sink.clear();
            let k = r.by_ref().take(1 << 20).read_until(b'\n', &mut sink)?;
            if k == 0 || sink.last() == Some(&b'\n') {
                break;
            }
        }
        buf.clear(); // too big to be a message we'd act on
    }
    Ok(true)
}

impl Pipe {
    pub fn start(name: &str, spec: &Spec, ear: Arc<Ear>) -> Result<Pipe, String> {
        let exe = which(&spec.command).ok_or_else(|| format!("there is no program {}{}", spec.command, match spec.command.as_str() {
            "npx" | "node" => " (install Node.js for it)",
            "uvx" | "uv" => " (install uv for it)",
            "docker" => " (install Docker for it)",
            _ => "",
        }))?;
        let (tx, rx) = channel();
        let stderr: Arc<Mutex<VecDeque<String>>> = Arc::default();
        let tail = stderr.clone();
        let (said, all_said) = channel::<()>(); // closed once its stderr has been read to the end
        let (args, env, cwd) = (spec.args.clone(), spec.env.clone(), spec.cwd.clone());
        // The process is started on a thread that lives exactly as long as it
        // (reading its stderr, then reaping it): the parent-death signal is tied
        // to the thread that started a process, not to the whole program.
        std::thread::Builder::new().name(format!("mcp-{name}")).spawn(move || {
            let mut c = Command::new(&exe);
            chuck_tools::tag(&mut c);
            c.args(&args).envs(&env).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            if let Some(d) = &cwd {
                c.current_dir(d);
            }
            // SAFETY: only calls that may be made between fork and exec
            unsafe {
                c.pre_exec(|| {
                    libc::setsid();
                    #[cfg(target_os = "linux")]
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                    Ok(())
                });
            }
            let mut child = match c.spawn() {
                Ok(ch) => ch,
                Err(e) => {
                    let _ = tx.send(Err(format!("couldn't start {}: {e}", exe.display())));
                    return;
                }
            };
            let err = child.stderr.take();
            let _ = tx.send(Ok((child.stdin.take(), child.stdout.take(), child.id() as i32)));
            if let Some(err) = err {
                for line in BufReader::new(err).lines() {
                    let Ok(line) = line else { break };
                    let line = line.trim_end().to_string();
                    if !line.is_empty() {
                        let mut t = tail.lock().unwrap_or_else(|e| e.into_inner());
                        t.push_back(line.chars().take(500).collect());
                        while t.len() > 20 {
                            t.pop_front();
                        }
                    }
                }
            }
            drop(said);
            let _ = child.wait();
        }).map_err(|e| e.to_string())?;
        let (stdin, stdout, pid) = rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "the server didn't start".to_string())??;
        let (Some(stdin), Some(stdout)) = (stdin, stdout) else { return Err("no pipes to the server".into()) };
        let stdin = Arc::new(Mutex::new(Some(stdin)));
        let (w, t) = (stdin.clone(), stderr.clone());
        std::thread::Builder::new().name(format!("mcp-read-{name}")).spawn(move || {
            let mut r = BufReader::new(stdout);
            let mut buf = Vec::new();
            while let Ok(true) = read_line(&mut r, &mut buf) {
                let Ok(msg) = serde_json::from_slice::<Value>(&buf) else { continue }; // a server logging to stdout
                if let Some(answer) = ear.hear(msg) {
                    let _ = send(&w, &answer);
                }
            }
            // its last words, which say why, can arrive after its output closed
            let _ = all_said.recv_timeout(Duration::from_millis(500));
            let why = t.lock().unwrap_or_else(|e| e.into_inner()).back().cloned();
            ear.gone(&format!("the server exited{}", why.map(|w| format!(": {w}")).unwrap_or_default()));
        }).map_err(|e| e.to_string())?;
        Ok(Pipe { stdin, stderr, guard: chuck_tools::Service::register(pid) })
    }

    pub fn send(&self, msg: &Value) -> Result<(), String> {
        send(&self.stdin, msg)
    }

    /// The last thing it wrote to stderr (why it failed, usually).
    pub fn last_words(&self) -> Option<String> {
        self.stderr.lock().unwrap_or_else(|e| e.into_inner()).back().cloned()
    }

    /// As the protocol asks, so that it can stop working on it.
    pub fn cancel(&self, id: u64, why: &str) {
        let _ = self.send(&json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id, "reason": why}}));
    }

    /// Close its stdin (the protocol's "please exit"), then end its group.
    pub fn stop(&self, ear: &Ear) {
        self.stdin.lock().unwrap_or_else(|e| e.into_inner()).take();
        for _ in 0..20 {
            if !ear.alive() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.guard.signal(libc::SIGTERM);
        std::thread::sleep(Duration::from_millis(50));
        self.guard.signal(libc::SIGKILL);
    }
}
