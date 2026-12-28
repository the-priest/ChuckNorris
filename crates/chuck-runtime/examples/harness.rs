//! What Chuck's AI hears when it tries a program out, without an AI: each block of a file of replies (parted by `=====`) is
//! done, and what came of it is printed. `cargo run -p chuck-runtime --example harness -- <folder> <replies.txt>`

use chuck_model::Scripted;
use chuck_runtime::{Events, Job, Runtime, RuntimeConfig};
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [folder, replies] = &a[..] else { return eprintln!("harness <folder> <replies.txt>") };
    let base = std::env::temp_dir().join(format!("chuck-harness-{}", std::process::id()));
    let mut all: Vec<String> = std::fs::read_to_string(replies).expect("the replies").split("\n=====\n").map(String::from).collect();
    all.push("That is all.".into());
    let model = Arc::new(Scripted::new().replies(all));
    let cfg = RuntimeConfig { store: base.join("store"), data: base.join("data"), ..RuntimeConfig::default() };
    Runtime::new(model.clone(), cfg, Events::none()).run(Job::new("Play the game and tell me what is wrong with it", folder));
    for r in model.seen.lock().unwrap().iter().skip(1) {
        let last = r.messages.iter().rev().find(|m| m["role"] == "user").and_then(|m| m["content"].as_str().map(String::from)
            .or_else(|| Some(m["content"].as_array()?.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n")))).unwrap_or_default();
        println!("────────\n{last}");
    }
    if let Some(keep) = std::env::var_os("HARNESS_SHOTS") {
        let _ = std::process::Command::new("cp").arg("-r").arg(base.join("store/shots")).arg(keep).status();
    }
    let _ = std::fs::remove_dir_all(&base);
}
