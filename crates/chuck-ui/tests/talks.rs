//! The real window with three conversations in one folder: one works on
//! while another waits for an answer and a third is had. Nothing said or
//! done in one ends up in another. Needs a display (`xvfb-run`); without
//! one it says so and passes.

use chuck_model::Scripted;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-talks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("readme.txt"), "demo\n").unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let model = Scripted::new().respond(|r| {
        let all = r.messages.iter().filter(|m| m["role"] != "system").map(|m| m["content"].to_string()).collect::<String>();
        let turns = r.messages.iter().filter(|m| m["role"] == "assistant").count();
        match (["job alpha", "job beta", "job gamma"].iter().position(|j| all.contains(j)), turns) {
            (Some(0), 0) => "Alpha it is.\n```criteria\n- a.txt is there :: verify: test -s a.txt\n```\n```bash\nsleep 2; echo alpha-made > a.txt\n```".into(),
            (Some(0), _) => "```test test -s a.txt```\n```done\nAlpha is finished: a.txt is there.\n```".into(),
            (Some(1), 0) => "```ask\nBeta wants to know: which colour?\n- red\n- blue\n```".into(),
            (Some(1), _) => format!("Beta heard {}.", if all.contains("blue please") { "blue" } else { "nothing" }),
            // it leaves something running, which is still there while alpha is on the screen
            (_, 0) => "```bg start web\necho up on http://127.0.0.1:9/; while :; do date +%s%N > ~/tick.new; mv ~/tick.new ~/tick; sleep 0.1; done\n```".into(),
            _ => format!("Gamma says hello{}", if all.contains("stays up after this job") { "." } else { ", and was told something else" }),
        }
    });
    let then = [(700, "new"), (900, "say job beta: paint it"), (1900, "new"), (2100, "say job gamma: say hello"), (3000, "open beta"),
                (3010, "till which colour"), (3300, "say blue please"), (4000, "idle"), (4500, "open alpha")].map(|(ms, s)| (ms, s.to_string())).to_vec();
    let code = chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj.clone()), send: Some("job alpha: make a.txt".into()),
                                                 shot: Some((home.join("end.png"), 6500)), width: 1280, height: 860, open: Some(vec!["gate".into()]),
                                                 then, ..Default::default() });
    let chats: Vec<Value> = std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .map(|e| serde_json::from_slice(&std::fs::read(e.path()).unwrap()).unwrap()).collect();
    let of = |job: &str| -> String {
        let mut all = chats.iter().filter(|c| c["entries"][0]["text"].as_str().is_some_and(|t| t.contains(job)));
        let c = all.next().unwrap_or_else(|| panic!("no conversation for {job}: {chats:#?}"));
        assert!(all.next().is_none(), "{job} twice");
        c["entries"].to_string()
    };
    let (a, b, c) = (of("job alpha"), of("job beta"), of("job gamma"));
    assert_eq!((code, chats.len()), (0, 3), "{chats:#?}");
    assert!(a.contains("Alpha is finished") && !a.contains("eta") && !a.contains("amma"), "{a}");
    assert!(b.contains("which colour") && b.contains("Beta heard blue") && !b.contains("lpha") && !b.contains("amma"), "{b}");
    assert!(c.contains("Gamma says hello") && !c.contains("lpha") && !c.contains("Beta"), "{c}");
    assert!(Path::new(&proj).join("a.txt").exists());
    let ids: std::collections::HashSet<_> = chats.iter().map(|c| c["id"].as_str().unwrap().to_string()).collect();
    assert!(ids.len() == 3 && !ids.contains(""), "{ids:?}");
    // gamma was done two seconds before the end; what it started went on until the window closed, and no longer
    let tick = || std::fs::read_to_string(home.join("tick")).unwrap_or_default();
    let last: u128 = tick().trim().parse().expect("it ran");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(now - last < 1_500_000_000 && tick().trim() == last.to_string(), "{} ms before the end", (now - last) / 1_000_000);
    let left = std::fs::read_dir(home.join(".local/share/chucknorris/resume")).map(|d| d.count()).unwrap_or(0);
    assert_eq!(left, 0, "nothing is left to carry on");
    if let Some(keep) = std::env::var_os("CHUCK_TALKS_SHOT") {
        let _ = std::fs::copy(home.join("end.png"), keep);
    }
    let _ = std::fs::remove_dir_all(home);
    println!("three conversations at once: ok");
}
