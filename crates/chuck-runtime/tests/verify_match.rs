//! The gate counts a criterion verified when its check really passed after
//! the last change: its verify command (a redundant `cd <folder> &&` aside),
//! or a run the agent linked to it with `for cN` — and a piped test can't
//! hide a failure.

use chuck_win::names::Real;
use chuck_model::Scripted;
use chuck_runtime::{Events, Job, Runtime, RuntimeConfig};
use std::sync::Arc;

#[test]
fn equivalent_and_linked_runs_count_failures_in_pipes_dont() {
    let dir = std::env::temp_dir().join(format!("chuck-vmatch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.real().unwrap();
    let r = dir.display().to_string();
    let model = Arc::new(Scripted::new().replies([
        format!("```criteria\n- a :: verify: cd \"{r}\" && test -f a.txt\n- b :: verify: test -f b.txt\n```\n\
                 ```write a.txt\nA\n```\n```write b.txt\nB\n```"),
        // a's verify without the cd; b checked another way, linked explicitly
        "```bash\ntest -f a.txt\n```\n```test grep -q B b.txt for c2```".into(),
        // a failure piped through tail still fails
        "```test false | tail -1```".into(),
        "Checked.".into(),
    ]));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join(".s"), ..RuntimeConfig::default() }, Events::none());
    let rep = rt.run(Job::new("make a and b", &dir));
    let seen = model.seen.lock().unwrap();
    let after2 = seen[2].messages.last().unwrap()["content"].as_str().unwrap().to_string();
    assert!(!after2.contains("c1's verification") && !after2.contains("c2's verification"), "{after2}");
    let after3 = seen[3].messages.last().unwrap()["content"].as_str().unwrap().to_string();
    assert!(after3.contains("TEST `false | tail -1` → exit 1"), "{after3}");
    drop(seen);
    assert_eq!(rep.gate.criteria[0].verify.as_deref(), Some("test -f a.txt"), "kept without the folder cd");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A check with an excuse behind it (`|| true`, `; echo done`) is run without it, and one that can't fail isn't one.
#[test]
fn a_check_can_not_be_talked_into_passing() {
    let dir = std::env::temp_dir().join(format!("chuck-vexcuse-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.real().unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- Shop::new has a name :: verify: grep -q name shop.rs || true\n- it is there :: verify: echo ok\n```\n```write shop.rs\nstruct Shop;\n```",
        "```bash\ngrep -q name shop.rs || true\n```",
        "```test\ngrep -c name shop.rs || echo none\n```",
        "```test\ngrep -c name shop.rs; echo \"exit $?\"\n```",
        "```bash\ngrep -c nothing shop.rs || true\n```",
        "```write shop.rs\nstruct Shop { name: String }\n```\n```test\ngrep -c name shop.rs; echo over\n```",
        "Checked.",
    ].map(String::from)));
    let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join(".s"), ..RuntimeConfig::default() }, Events::none());
    let rep = rt.run(Job::new("make a shop with a name", &dir));
    let seen = model.seen.lock().unwrap();
    let told = |i: usize| seen[i].messages.last().unwrap()["content"].as_str().unwrap().to_string();
    assert_eq!(rep.gate.criteria.iter().map(|c| (c.text.as_str(), c.verify.as_deref())).collect::<Vec<_>>(),
               [("Shop::new has a name", Some("grep -q name shop.rs")), ("it is there", None)]);
    assert!(told(1).contains("with `|| true` after it") && told(1).contains("`echo ok` can't fail"), "{}", told(1));
    assert!(told(2).contains("→ exit 1") && told(2).contains("a check, so it ran as `grep -q name shop.rs`"), "{}", told(2));
    assert!(told(3).contains("TEST `grep -c name shop.rs` → exit 1") && !told(3).contains("\nnone"), "{}", told(3));
    assert!(told(4).contains("→ exit 1") && told(4).contains("\nexit 1"), "it still says what it says: {}", told(4));
    assert!(told(5).contains("RAN `grep -c nothing shop.rs || true` → exit 0"), "what isn't a check runs as it is written: {}", told(5));
    assert!(told(6).contains("→ exit 0") && told(6).contains("\nover"), "{}", told(6));
    drop(seen);
    let _ = std::fs::remove_dir_all(&dir);
}
