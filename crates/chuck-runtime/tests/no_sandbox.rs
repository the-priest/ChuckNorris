//! bubblewrap is installed and the system forbids it to work: Ubuntu 24.04, and
//! what is built on it, out of the box. Commands have to run all the same where
//! they may, be refused in plain words where they may not, and the user has to
//! hear why and what puts it right.

use chuck_model::Scripted;
use chuck_runtime::{setup, Events, Job, Outcome, Runtime, RuntimeConfig};
use chuck_sandbox::Access;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

#[test]
fn a_bubblewrap_that_is_forbidden_to_work_stops_nothing() {
    // (it is about bubblewrap. A Mac has a sandbox of its own, which nobody forbids it)
    if cfg!(target_os = "macos") { return }
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("chuck-nojail-{}", std::process::id()));
    let (bin, shop) = (dir.join("bin"), dir.join("shop"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&shop).unwrap();
    // as it says it there
    std::fs::write(bin.join("bwrap"), "#!/bin/sh\necho 'bwrap: setting up uid map: Permission denied' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(bin.join("bwrap"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("HOME", &dir);
    std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()));

    let ran = |access: Access| {
        let model = Arc::new(Scripted::new().replies(["```bash\necho made > a.txt; cat a.txt\n```", "Done."]));
        let rt = Runtime::new(model.clone(), RuntimeConfig { store: dir.join("store"), access, ..RuntimeConfig::default() }, Events::none());
        let report = rt.run(Job::new("what does a.txt say?", &shop));
        assert!(matches!(report.outcome, Outcome::Answered { .. } | Outcome::Done { .. }), "{:?}", report.outcome);
        let seen = model.seen.lock().unwrap();
        let told = seen[1].messages.iter().rev().find(|m| m["role"] == "user").unwrap()["content"].as_str().unwrap().to_string();
        assert!(!told.contains("uid map"), "bubblewrap was tried: {told}");
        told
    };
    // "ask outside the folder": it runs, as where bubblewrap isn't installed
    let told = ran(Access::Guarded);
    assert!(told.contains("exit 0") && shop.join("a.txt").exists(), "{told}");
    // a folder nothing may leave: it doesn't, and says what is wrong
    std::fs::remove_file(shop.join("a.txt")).unwrap();
    for access in [Access::Sandbox, Access::SandboxNet, Access::ReadOnly] {
        let told = ran(access);
        assert!(told.contains("not run") && told.contains("bubblewrap") && !told.contains("missing"), "{access:?}: {told}");
        assert!(!shop.join("a.txt").exists(), "{access:?}");
    }
    // and the user hears it as the job begins
    for (access, says) in [("guarded", "could reach further"), ("sandbox", "until then they are refused"), ("full", "")] {
        let mut s = chuck_store::Settings::default();
        s.set("siliconflow_api_key", "sk-x".into());
        s.set("access", access.into());
        let notes = setup::from_settings(&s, &shop, None).unwrap_or_else(|e| panic!("{e}")).notes.join("\n");
        assert!(notes.contains(says) && notes.contains("bubblewrap") == !says.is_empty() && !notes.contains("missing"), "{access}: {notes}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
