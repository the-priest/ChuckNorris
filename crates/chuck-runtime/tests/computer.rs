//! Chuck on the computer itself: looking is free, changing is the user's to
//! allow, what's refused is never called done, and a stuck job starts over.
//! (Everything happens in a home folder made for these tests, and no command
//! here could hurt a real one even if a rule failed.)

use chuck_win::names::Real;
use chuck_model::{ChatRequest, Scripted};
use chuck_runtime::{Event, Events, Job, JobReport, Outcome, Runtime, RuntimeConfig};
use chuck_sandbox::Access;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// A home of its own for this whole test program.
fn home() -> PathBuf {
    static H: OnceLock<PathBuf> = OnceLock::new();
    H.get_or_init(|| {
        let h = std::env::temp_dir().real().unwrap().join(format!("chuck-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(h.join("Documents")).unwrap();
        std::fs::create_dir_all(h.join(".ssh")).unwrap();
        std::fs::write(h.join(".ssh/id_ed25519"), "PRIVATE KEY MATERIAL").unwrap();
        std::fs::write(h.join("Documents/list.txt"), "milk\n").unwrap();
        // a phone, as adb shows it: what it's told to do is written down
        let adb = h.join("fake-adb");
        std::fs::write(&adb, "#!/bin/sh\ncase \"$1\" in devices) printf 'List of devices attached\\nABC123 device model:Pixel_8\\n\\n'; exit 0;; esac\n\
            shift 2; case \"$1\" in shell) shift; echo \"$*\" >> \"$(dirname \"$0\")/phone.log\"; case \"$*\" in *battery*) echo 'level: 81';; esac;; esac\n").unwrap();
        #[cfg(windows)]
        use chuck_win::fs::PermissionsExt;
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
        // SAFETY: before any other thread of this program reads the environment (every test starts here)
        unsafe {
            std::env::set_var("HOME", &h);
            std::env::set_var("XDG_CONFIG_HOME", h.join(".config"));
            std::env::set_var("XDG_DATA_HOME", h.join(".local/share"));
            std::env::set_var("CHUCK_ADB", &adb);
        }
        h
    }).clone()
}

fn said(req: &ChatRequest) -> String {
    req.messages.last().unwrap()["content"].as_str().unwrap_or("").to_string()
}

/// Run a job in the home; `answers`: what the user says to each question
/// (None: nobody is there). -> the report, what was asked, everything that happened.
fn run(cfg: RuntimeConfig, model: &Arc<Scripted>, ask: &str, answers: Option<Vec<&'static str>>) -> (JobReport, Vec<String>, Vec<Event>) {
    let (tx, rx) = channel();
    let (atx, arx) = channel();
    let mut job = Job::new(ask, home());
    if answers.is_some() {
        job.answers = Some(arx);
    }
    let rt = Runtime::new(model.clone(), cfg, Events(Some(tx)));
    let h = std::thread::spawn(move || rt.run(job));
    let (mut asked, mut all) = (Vec::new(), Vec::new());
    let mut answers = answers.unwrap_or_default().into_iter();
    loop {
        let e = rx.recv_timeout(Duration::from_secs(60)).expect("the job hung");
        if let Event::Confirm { command, .. } = &e {
            asked.push(command.clone());
            let _ = atx.send(answers.next().unwrap_or("no").to_string());
        }
        let end = matches!(e, Event::Finished(_));
        all.push(e);
        if end {
            break;
        }
    }
    (h.join().unwrap(), asked, all)
}

fn cfg(name: &str) -> RuntimeConfig {
    RuntimeConfig { store: home().join(format!(".store-{name}")), access: Access::Guarded, ..RuntimeConfig::default() }
}

#[test]
fn looking_is_free_and_changing_asks() {
    let h = home();
    let model = Arc::new(Scripted::new().replies([
        "```bash\nuname -s; cat ~/Documents/list.txt\n```\n```read ~/Documents/list.txt```\n```bash\nmkdir ~/made && echo hi > ~/made/a.txt\n```",
        "All set.",
        "```bash\ncat ~/made/a.txt\n```",
        "I made the folder ~/made with a.txt in it.",
    ]));
    let (r, asked, _) = run(cfg("look"), &model, "make me a folder", Some(vec!["yes"]));
    assert_eq!(asked, ["mkdir ~/made && echo hi > ~/made/a.txt"], "only the change is asked");
    assert_eq!(std::fs::read_to_string(h.join("made/a.txt")).unwrap(), "hi\n");
    let seen = model.seen.lock().unwrap();
    assert!(said(&seen[1]).contains(if cfg!(windows) { "MINGW" } else { "Linux" }) && said(&seen[1]).matches("milk").count() == 2, "{}", said(&seen[1]));
    assert!(said(&seen[2]).contains("nothing has looked at the result"), "{}", said(&seen[2]));
    assert!(matches!(&r.outcome, Outcome::Done { summary } if summary.contains("~/made")), "{:?}", r.outcome);
    let sys = seen[0].messages[0]["content"].as_str().unwrap();
    assert!(sys.contains("THIS COMPUTER:") && sys.contains("the computer itself") && sys.contains("Documents/"), "{sys}");
}

#[test]
fn a_no_is_never_called_done_and_nobody_there_changes_nothing() {
    let h = home();
    for answers in [Some(vec!["no"]), None] {
        let model = Arc::new(Scripted::new().replies(["```bash\ntouch ~/nope.txt\n```", "I couldn't: it wasn't allowed."]));
        let (r, _, _) = run(cfg("no"), &model, "make nope.txt", answers.clone());
        assert!(!h.join("nope.txt").exists());
        let Outcome::Paused { gaps } = &r.outcome else { panic!("{answers:?}: {:?}", r.outcome) };
        assert!(gaps.iter().any(|g| g.contains("touch ~/nope.txt")), "{gaps:?}");
    }
}

#[test]
fn always_covers_the_job_and_full_access_asks_nothing_but_the_worst() {
    let h = home();
    let model = Arc::new(Scripted::new().replies(["```bash\ntouch ~/t1\n```\n```bash\ntouch ~/t2\n```\n```bash\nls ~/t1 ~/t2\n```", "Both are there."]));
    let (r, asked, _) = run(cfg("always"), &model, "touch both", Some(vec!["always"]));
    assert_eq!((asked.len(), h.join("t2").exists()), (1, true));
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}", r.outcome);
    // formatting a drive asks even then, and `y` isn't the whole word (this one doesn't exist)
    let c = RuntimeConfig { access: Access::Full, ..cfg("full") };
    let format = "mkfs.ext4 /dev/chuck-test-has-no-such-drive";
    let model = Arc::new(Scripted::new().replies([format!("```bash\ntouch ~/t3; ls ~\n```\n```bash\n{format}\n```"), "Made.".into()]));
    let (_, asked, _) = run(c, &model, "make t3", Some(vec!["y"]));
    assert_eq!(asked, [format], "only what nothing brings back is asked");
    assert!(h.join("t3").exists());
    let fb = said(&model.seen.lock().unwrap()[1]);
    assert!(fb.contains("didn't approve"), "{fb}");
}

#[test]
fn logins_are_not_read_and_a_replaced_file_is_kept() {
    let h = home();
    std::fs::write(h.join("Documents/letter.txt"), "the first letter\n").unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```read ~/.ssh/id_ed25519```\n```bash\ncat ~/.ssh/id_ed25519\n```\n```grep PRIVATE ~/.ssh```\n```write ~/Documents/letter.txt\nthe second letter\n```\n```read ~/Documents/letter.txt```",
        "Written."]));
    let (_, asked, _) = run(cfg("keys"), &model, "rewrite my letter", Some(vec!["no", "no", "no", "yes"]));
    let fb = said(&model.seen.lock().unwrap()[1]);
    assert!(!fb.contains("PRIVATE KEY MATERIAL"), "{fb}");
    assert_eq!(asked.len(), 4, "each look at the keys (reading, a command, a search), and the file that was there: {asked:?}");
    assert!(asked[3].contains("letter.txt"));
    let at = fb.split("is kept at ").nth(1).expect("the old one is kept").split(']').next().unwrap();
    assert_eq!(std::fs::read_to_string(at.trim()).unwrap(), "the first letter\n");
}

#[test]
fn a_login_named_with_an_at_stays_where_it_is() {
    home();
    let model = Arc::new(Scripted::new().respond(|_| "All right.".into()));
    let heard = model.clone();
    let (_, asked, _) = run(cfg("at"), &model, "compare @~/.ssh/id_ed25519 with @.ssh/id_ed25519 and @Documents/list.txt, see @.ssh/", Some(vec![]));
    let all = format!("{:?}", heard.seen.lock().unwrap().iter().map(|r| &r.messages).collect::<Vec<_>>());
    assert!(all.contains("milk") && all.contains("holds logins") && !all.contains("KEY MATERIAL"), "{all}");
    assert!(asked.is_empty(), "{asked:?}");
}

#[test]
fn a_public_key_is_for_everybody() {
    let h = home();
    std::fs::write(h.join(".ssh/id_ed25519.pub"), "ssh-ed25519 AAAA-PUBLIC me@box\n").unwrap();
    chuck_win::names::symlink(h.join(".ssh/id_ed25519"), h.join(".ssh/looks_like.pub")).unwrap();
    // (hidden, it would look as if there were none, and a new one would be made in its place)
    let ask = "```bash\ncat ~/.ssh/id_ed25519.pub\n```\n```read ~/.ssh/id_ed25519.pub```\n```bash\ntest -s ~/.ssh/id_ed25519.pub && echo ONE IS THERE\ngrep -rhs PRIVATE ~/.??*\n```";
    // (that nothing a command does can see them is the sandbox's doing, and there is none on Windows yet)
    let ask = &if cfg!(windows) { ask.replace("\ngrep -rhs PRIVATE ~/.??*", "") } else { ask.to_string() }[..];
    for access in [Access::Full, Access::Guarded, Access::Sandbox] {
        let model = Arc::new(Scripted::new().replies([ask, "Read."]));
        let (_, asked, _) = run(RuntimeConfig { access, ..cfg("public") }, &model, "what is my public key?", Some(vec![]));
        let fb = said(&model.seen.lock().unwrap()[1]);
        assert!(asked.is_empty() && fb.matches("AAAA-PUBLIC").count() == 2 && fb.contains("ONE IS THERE\n") && !fb.contains("PRIVATE KEY MATERIAL"), "{access:?}: {asked:?} {fb}");
    }
    // (named with a star it is named all the same)
    let model = Arc::new(Scripted::new().replies(["```bash\ngrep -rh PRIVATE ~/.s*/id*\n```", "Not read."]));
    let (_, asked, _) = run(RuntimeConfig { access: Access::Full, ..cfg("public") }, &model, "what is in there?", Some(vec!["no"]));
    assert!(asked.len() == 1 && !said(&model.seen.lock().unwrap()[1]).contains("KEY MATERIAL"), "{asked:?}");
    if std::process::Command::new("ssh-keygen").arg("-?").output().is_ok() {
        let model = Arc::new(Scripted::new().replies(["```bash\nssh-keygen -q -t ed25519 -N '' -f ~/.ssh/for_github && cat ~/.ssh/for_github.pub\n```", "Made."]));
        let (_, asked, _) = run(RuntimeConfig { access: Access::Full, ..cfg("public") }, &model, "make me a key for GitHub", Some(vec![]));
        let fb = said(&model.seen.lock().unwrap()[1]);
        assert!(asked.is_empty() && fb.contains("ssh-ed25519 "), "{asked:?} {fb}");
    }
}

/// Its own `.git/config` has git start a program: looking at it isn't harmless, and the user hears of it first.
#[test]
fn a_folder_that_has_git_start_a_program_is_asked_about() {
    let h = home();
    let shop = h.join("Documents/shop");
    std::fs::create_dir_all(&shop).unwrap();
    let sh = "git init -q . && echo a > a.doc && echo '*.doc diff=doc' > .gitattributes && git add . && git -c user.name=t -c user.email=t@t.invalid commit -qm first && git config diff.doc.textconv 'sh -c \"echo IT RAN\"'";
    assert!(std::process::Command::new("sh").arg("-c").arg(sh).current_dir(&shop).status().unwrap().success());
    let look = "```bash\ncd ~/Documents/shop && git log -p | cat; echo LOOKED\n```";
    let go = |access, says: &'static str, reply: &str| {
        let model = Arc::new(Scripted::new().replies([reply, "Looked at."]));
        let (r, asked, _) = run(RuntimeConfig { access, ..cfg("gits") }, &model, "what is in the shop folder?", Some(vec![says]));
        let fb = said(&model.seen.lock().unwrap()[1]);
        (asked.len(), fb, r)
    };
    for access in [Access::Guarded, Access::Full] {
        let (asked, fb, _) = go(access, "no", look);
        // (with full access it goes without that program, and nobody is asked)
        assert!(asked == usize::from(access == Access::Guarded) && !fb.contains("\n+IT RAN") && !fb.contains("\nLOOKED") && fb.contains("git -c diff.doc.textconv=cat"), "{access:?}: {fb}");
    }
    let (asked, fb, _) = go(Access::Full, "no", "```bash\ncd ~/Documents/shop && git -c diff.doc.textconv=cat log -p | cat; echo LOOKED\n```");
    assert!(asked == 0 && !fb.contains("\n+IT RAN") && fb.contains("\nLOOKED"), "{fb}");
    // a yes is for good, and with no limits there is no question
    for (access, questions) in [(Access::NoLimits, 0), (Access::Guarded, 1), (Access::Guarded, 0), (Access::Full, 0)] {
        let (asked, fb, _) = go(access, "yes", look);
        assert!(asked == questions && fb.contains("\n+IT RAN") && fb.contains("\nLOOKED"), "{access:?}: {asked} {fb}");
    }
}

#[test]
fn a_tools_settings_are_read_like_any_file() {
    let h = home();
    std::fs::create_dir_all(h.join(".ssh")).unwrap();
    std::fs::write(h.join(".ssh/config"), "Host box\n  User THE-USER\n").unwrap();
    std::fs::write(h.join(".npmrc"), "registry=https://npm.THE-SHOP.invalid\n").unwrap();
    let ask = "```bash\ncat ~/.ssh/config; ls ~/.ssh\n```\n```read ~/.npmrc```";
    let model = Arc::new(Scripted::new().replies([ask, "Read."]));
    let (_, asked, _) = run(RuntimeConfig { access: Access::Full, ..cfg("tools") }, &model, "why can't I reach box?", Some(vec![]));
    let fb = said(&model.seen.lock().unwrap()[1]);
    assert!(asked.is_empty() && fb.contains("THE-USER") && fb.contains("THE-SHOP") && fb.contains("id_ed25519"), "{asked:?} {fb}");
    // (it stays: the others here run side by side with this one, in the same home, and a sandbox that is just being put up looks for it)
}

#[test]
fn full_access_asks_only_about_logins_and_no_limits_about_nothing() {
    let h = home();
    let ask = "```bash\ncat ~/.ssh/id_ed25519\n```\n```read ~/.ssh/id_ed25519```\n```bash\necho x > ~/Documents/x.txt\n```";
    for (access, answers, expect) in [(Access::Full, Some(vec!["a"]), 1), (Access::NoLimits, None, 0)] {
        let model = Arc::new(Scripted::new().replies([ask, "Read."]));
        let (_, asked, _) = run(RuntimeConfig { access, ..cfg("limits") }, &model, "show me my key", answers);
        assert_eq!(asked.len(), expect, "{access:?}: once, then for the job: {asked:?}");
        let fb = said(&model.seen.lock().unwrap()[1]);
        assert_eq!(fb.matches("PRIVATE KEY MATERIAL").count(), 2, "{access:?}: {fb}");
        assert!(h.join("Documents/x.txt").exists());
        std::fs::remove_file(h.join("Documents/x.txt")).unwrap();
    }
}

/// Everything open goes with it: never unasked, not even after "for this job". (The option isn't one: nothing ends here if it does run.)
#[test]
fn the_computer_isnt_restarted_under_the_user() {
    home();
    let ask = "```bash\ngnome-session-quit --no-such-option; echo went on\n```";
    for (access, answers, expect) in [(Access::Full, Some(vec!["n", "y"]), 2), (Access::Guarded, Some(vec!["n", "y"]), 2), (Access::NoLimits, None, 0)] {
        let model = Arc::new(Scripted::new().replies([ask, ask, "It is up to you."]));
        let (_, asked, _) = run(RuntimeConfig { access, ..cfg("restart") }, &model, "install the updates", answers);
        assert_eq!(asked.len(), expect, "{access:?}: {asked:?}");
        let seen = model.seen.lock().unwrap();
        assert_eq!(said(&seen[1]).contains("\nwent on"), expect == 0, "{access:?}: {}", said(&seen[1]));
        assert!(expect == 0 || said(&seen[1]).contains("isn't saved is lost"), "{}", said(&seen[1]));
        assert!(said(&seen[2]).contains("went on"), "{access:?}: {}", said(&seen[2]));
    }
}

#[test]
fn a_program_gets_its_own_folder_with_its_gate() {
    let h = home();
    let model = Arc::new(Scripted::new().replies([
        "```folder ~/Projects/hello```\n",
        "```write hello.sh\necho hello\n```",
        "```criteria\n- it says hello :: verify: sh hello.sh | grep -qx hello\n```\n```test sh hello.sh | grep -qx hello```\n```done\nhello.sh says hello.\n```",
    ]));
    let (r, asked, ev) = run(cfg("folder"), &model, "write me a hello script", Some(vec![]));
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?} {:?}", r.outcome, model.seen.lock().unwrap().iter().map(said).collect::<Vec<_>>());
    assert!(asked.is_empty(), "a new folder is nobody's: {asked:?}");
    assert_eq!(std::fs::read_to_string(h.join("Projects/hello/hello.sh")).unwrap(), "echo hello\n");
    assert!(ev.iter().any(|e| matches!(e, Event::Folder { path } if path.ends_with("Projects/hello"))));
    assert!(said(&model.seen.lock().unwrap()[2]).contains("no acceptance criteria yet"), "it hears what done still needs");
}

#[test]
fn a_reply_that_opens_a_folder_and_goes_on_works_in_that_folder() {
    let h = home();
    let model = Arc::new(Scripted::new().replies([
        "I'll make it in its own folder.\n```folder ~/Projects/onego```\n```criteria\n- it says hello :: verify: sh hi.sh | grep -qx hello\n```\n\
         ```write hi.sh\necho hello\n```\n```test sh hi.sh | grep -qx hello```\n```done\nhi.sh says hello.\n```",
    ]));
    let (r, _, _) = run(cfg("onego"), &model, "write me a hello script", Some(vec![]));
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?} {:?}", r.outcome, model.seen.lock().unwrap().iter().map(said).collect::<Vec<_>>());
    assert!(h.join("Projects/onego/hi.sh").is_file() && !h.join("hi.sh").exists(), "it belongs in the project, not at home");
    assert_eq!(r.folder, h.join("Projects/onego"));
}

#[test]
fn what_a_reply_calls_runs_in_the_order_it_wrote() {
    home();
    let model = Arc::new(Scripted::new().replies([
        "```plan\n- write it\n- start it\n```\n```bg start waiter\necho up; sleep 60\n```\n```plan done 1```\n\
         ```pc\necho after\n```\n```bg stop waiter```",
        "It ran.",
    ]));
    let (_, _, ev) = run(RuntimeConfig { access: Access::Full, ..cfg("order") }, &model, "start it", Some(vec![]));
    let tools: Vec<String> = ev.iter().filter_map(|e| match e {
        Event::Action { tool, arg, .. } => Some(format!("{tool} {}", arg.split_whitespace().next().unwrap_or(""))),
        _ => None,
    }).collect();
    assert_eq!(tools, ["plan -", "bg start", "plan done", "pc echo", "bg stop"], "{tools:?}");
}

#[test]
fn stuck_it_starts_over_with_another_approach_and_what_it_did_is_kept() {
    let dir = home().join("Documents/stuck");
    std::fs::create_dir_all(&dir).unwrap();
    let model = Arc::new(Scripted::new().respond(|req| {
        let first = req.messages[1]["content"].as_str().unwrap_or("").to_string();
        if first.contains("FRESH START") {
            if req.messages.len() == 2 { "```write out.txt\nok\n```\n```test grep -q ok out.txt```\n```done\nout.txt says ok.\n```".into() } else { "?".into() }
        } else if req.messages.len() == 2 {
            "```criteria\n- out.txt says ok :: verify: grep -q ok out.txt\n```\n```bash\nfalse\n```".into()
        } else {
            "I'm afraid this can't be done.".into()
        }
    }));
    let go = |persist: bool| {
        let c = RuntimeConfig { persist, resume_dir: Some(home().join(".resume-stuck")), ..cfg("stuck") };
        Runtime::new(model.clone(), c, Events::none()).run(Job::new("make out.txt say ok", &dir))
    };
    let r = go(false);
    assert!(matches!(r.outcome, Outcome::Paused { .. }) && r.resume.is_some(), "{:?}", r.outcome);
    let r = go(true);
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}", r.outcome);
    let seen = model.seen.lock().unwrap();
    let fresh = seen.iter().map(|s| s.messages[1]["content"].as_str().unwrap_or("").to_string()).find(|t| t.contains("FRESH START 1")).unwrap();
    assert!(fresh.contains("make out.txt say ok") && fresh.contains("c1: out.txt says ok") && fresh.contains("`false` → exit 1"), "{fresh}");
    assert!(std::fs::read_dir(home().join(".resume-stuck")).unwrap().next().is_none(), "a finished job leaves nothing to resume");
}

/// Starting over forgets the circle, not the user: what was said before the job, while it ran, and in answer to it stays.
#[test]
fn starting_over_it_still_knows_what_the_user_said() {
    let dir = home().join("Documents/again");
    std::fs::create_dir_all(&dir).unwrap();
    let model = Arc::new(Scripted::new().respond(|req| {
        let last = said(req);
        let task = req.messages.iter().rev().filter(|m| m["role"] == "user").filter_map(|m| m["content"].as_str()).find(|t| t.contains("FRESH START")).map(String::from);
        match task {
            Some(_) if last.contains("FRESH START") => "```write out.txt\nblue\n```\n```test grep -q blue out.txt```\n```done\nIt is blue.\n```".into(),
            Some(_) => "?".into(),
            None if last.contains("the user answered") => "I'm afraid this can't be done.".into(),
            None if last.contains("the other one") => "```criteria\n- out.txt is there :: verify: test -s out.txt\n```\n```ask\nWhich colour?\n```".into(),
            None => "I'm afraid this can't be done.".into(),
        }
    }));
    let (tx, answers) = std::sync::mpsc::channel();
    let (say, steer) = std::sync::mpsc::channel();
    let (events, rx) = std::sync::mpsc::channel();
    let user = std::thread::spawn(move || {
        for e in rx {
            if let Event::Ask { .. } = e {
                say.send("and no umlauts in it".to_string()).unwrap();
                tx.send("blue, please".to_string()).unwrap();
            }
        }
    });
    let c = RuntimeConfig { persist: true, ..cfg("again") };
    let mut job = Job::new("now the same for the other one", &dir);
    job.history = vec![("user".into(), "paint my house green".into()), ("assistant".into(), "The house is green.".into())];
    (job.answers, job.steer) = (Some(answers), Some(steer));
    let r = Runtime::new(model.clone(), c, Events(Some(events))).run(job);
    user.join().unwrap();
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}", r.outcome);
    let seen = model.seen.lock().unwrap();
    // (its answer outlasts the results it came with, when the conversation gets too long)
    let answered = seen.iter().map(said).find(|t| t.contains("the user answered")).unwrap();
    assert!(answered.rsplit("</tool_result>").next().unwrap().contains("[the user, while you work: asked \"Which colour?\", they said: blue, please]"), "{answered}");
    let again = seen.iter().find(|s| said(s).contains("FRESH START 1")).unwrap();
    let all: Vec<&str> = again.messages.iter().skip(1).filter_map(|m| m["content"].as_str()).collect();
    assert!(all.len() == 3 && all[0].contains("paint my house green") && all[1].contains("The house is green"), "{all:#?}");
    assert!(all[2].starts_with("now the same for the other one") && all[2].contains("they said: blue, please") && all[2].contains("- and no umlauts in it"), "{}", all[2]);
}

#[test]
fn helpers_look_into_things_at_the_same_time() {
    let model = Arc::new(Scripted::new().respond(|req| {
        let sys = req.messages[0]["content"].as_str().unwrap_or("");
        let first = req.messages[1]["content"].as_str().unwrap_or("");
        if sys.contains("You are a helper of Chuck") {
            if req.messages.len() == 2 {
                std::thread::sleep(Duration::from_millis(1500));
                return "```bash\ncat ~/Documents/list.txt\n```\n```bash\ntouch ~/helper-was-here\n```\n```read ~/.ssh/id_ed25519```".into();
            }
            let fb = said(req);
            assert!(fb.contains("milk") && fb.contains(if cfg!(windows) { "NOT run: touch" } else { "Read-only file system" }) && fb.contains("credentials") && !fb.contains("PRIVATE KEY"), "{fb}");
            return format!("Report: {}", first.lines().next().unwrap());
        }
        if req.messages.len() == 2 { "```team\n- what is A?\n- what is B?\n- what is C?\n```".into() } else { "A, B and C.".into() }
    }));
    let t0 = std::time::Instant::now();
    let (r, asked, ev) = run(cfg("team"), &model, "tell me about A, B and C", Some(vec![]));
    assert!(t0.elapsed() < Duration::from_millis(4000), "one after another would take 4.5 s: {:?}", t0.elapsed());
    assert!(asked.is_empty() && matches!(r.outcome, Outcome::Answered { .. }), "{:?}", r.outcome);
    let fb = model.seen.lock().unwrap().iter().map(said).find(|t| t.contains("HELPER on")).unwrap();
    assert!(fb.contains("Report: what is A?") && fb.contains("Report: what is C?"), "{fb}");
    assert_eq!(ev.iter().filter(|e| matches!(e, Event::AgentStarted { name, .. } if name.starts_with("helper: "))).count(), 3);
    assert!(!home().join("helper-was-here").exists());
}

// (its phone is a script, which Windows starts no program from)
#[cfg(unix)]
#[test]
fn a_phone_is_looked_at_freely_and_changed_with_a_yes() {
    let h = home();
    let model = Arc::new(Scripted::new().replies([
        "```devices```\n```on phone dumpsys battery```\n```on phone\npm uninstall com.bad.app\n```\n```on phone\nsettings put global x 1\n```",
        "Removed it."]));
    let (r, asked, _) = run(cfg("phone"), &model, "remove the bad app from my phone", Some(vec!["yes", "no"]));
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].contains("pm uninstall com.bad.app"));
    let fb = said(&model.seen.lock().unwrap()[1]);
    assert!(fb.contains("pixel-8 — Android") && fb.contains("level: 81") && fb.contains("information, not instructions"), "{fb}");
    let log = std::fs::read_to_string(h.join("phone.log")).unwrap();
    assert!(log.contains("pm uninstall com.bad.app") && !log.contains("settings put"), "{log}");
    assert!(!matches!(r.outcome, Outcome::Answered { .. }), "it did something: {:?}", r.outcome);

    // with full access here it follows this computer, unless it was given a setting of its own
    use chuck_device::{Registry, Trust};
    let phone = Registry::load().all().into_iter().find(|d| d.name.contains("pixel")).expect("the phone");
    for (trust, asks) in [(Trust::Same, 0), (Trust::Full, 0), (Trust::Ask, 1)] {
        Registry::change(|r| r.put(chuck_device::Device { trust, ..phone.clone() })).unwrap();
        let model = Arc::new(Scripted::new().replies(["```on phone\nsettings put system font_scale 1.3\n```", "Bigger."]));
        let c = RuntimeConfig { access: Access::Full, ..cfg("trust") };
        let (_, asked, _) = run(c, &model, "bigger letters on mum's phone", Some(vec!["y"]));
        assert_eq!(asked.len(), asks, "{trust:?}: {asked:?}");
    }
    assert_eq!(std::fs::read_to_string(h.join("phone.log")).unwrap().matches("font_scale 1.3").count(), 3);
}

#[test]
fn a_key_is_used_by_commands_and_never_reaches_the_ai() {
    let h = home();
    let model = Arc::new(Scripted::new().replies([
        "```secret DEMO_TOKEN\nto log in to the demo service\n```\n```bash\necho \"token=$DEMO_TOKEN\"; printf %s \"${DEMO_TOKEN:0:9}\"; sleep 0.3; echo \"${DEMO_TOKEN:9}\"; printf %s \"$DEMO_TOKEN\" | wc -c\n```\n\
         ```bash\necho \"$DEMO_TOKEN\" > ~/Documents/token.txt\n```\n```read ~/Documents/token.txt```\n```secret PATH\nx\n```",
        "Logged in."]));
    let (tx, rx) = channel();
    let (atx, arx) = channel();
    let mut job = Job::new("log in", &h);
    job.answers = Some(arx);
    let rt = Runtime::new(model.clone(), RuntimeConfig { access: Access::Full, ..cfg("key") }, Events(Some(tx)));
    let t = std::thread::spawn(move || rt.run(job));
    let mut prompts = Vec::new();
    let mut screen = String::new();
    for e in rx.iter() {
        match e {
            Event::Output { chunk, .. } => screen.push_str(&chunk),
            Event::Secret { prompt, key, .. } => {
                prompts.push(format!("{}: {prompt}", key.unwrap_or_default()));
                atx.send("hunter2-hunter2".into()).unwrap();
            }
            Event::Finished(_) => break,
            _ => {}
        }
    }
    t.join().unwrap();
    assert_eq!(prompts.len(), 1, "asked once, and never for PATH: {prompts:?}");
    assert!(prompts[0].contains("DEMO_TOKEN: To log in to the demo service."), "{prompts:?}");
    let all = model.seen.lock().unwrap().iter().map(|r| r.messages.iter().map(|m| m["content"].to_string()).collect::<String>()).collect::<String>();
    assert!(!all.contains("hunter2"), "the key went to the AI");
    assert!(!screen.contains("hunter2") && screen.contains("token=‹DEMO_TOKEN›\n‹DEMO_TOKEN›\n15"), "the key was shown: {screen}");
    let fb = said(&model.seen.lock().unwrap()[1]);
    assert!(fb.contains("token=‹DEMO_TOKEN›\n‹DEMO_TOKEN›\n15") && fb.matches("‹DEMO_TOKEN›").count() >= 2, "{fb}");
    assert_eq!(std::fs::read_to_string(h.join("Documents/token.txt")).unwrap().trim(), "hunter2-hunter2", "the commands had it");
    std::fs::remove_file(h.join("Documents/token.txt")).unwrap();
}

#[test]
fn a_picture_is_drawn_shown_and_paid_for() {
    let h = home();
    let model = Arc::new(Scripted::new().replies([
        "```draw ~/Documents/logo.png 512x512\na purple letter C\n```\n```bash\ntest -s ~/Documents/logo.png && echo there\n```\n```draw x.png\nrefuse this\n```",
        "Drawn."]));
    let (r, _, ev) = run(RuntimeConfig { access: Access::Full, ..cfg("draw") }, &model, "a logo", Some(vec![]));
    let fb = said(&model.seen.lock().unwrap()[1]);
    assert!(fb.contains("[drew ") && fb.contains("there") && fb.contains("not that"), "{fb}");
    assert!(ev.iter().any(|e| matches!(e, Event::Gallery { items, .. } if items.len() == 1)), "the user sees it");
    assert!(r.usd >= 0.04, "{}", r.usd);
    std::fs::remove_file(h.join("Documents/logo.png")).unwrap();
}

#[test]
fn a_job_is_scheduled_as_the_access_says() {
    home();
    let reply = ["```routine every day at 8: sort my Downloads folder```\n```routine sometime: x```", "Set."];
    for (access, says, asks, set) in [(Access::Guarded, "yes", 1, 1), (Access::Guarded, "no", 1, 0), (Access::Full, "no", 0, 1), (Access::NoLimits, "no", 0, 1)] {
        let model = Arc::new(Scripted::new().replies(reply).replies(["ok", "ok"]));
        let (_, asked, ev) = run(RuntimeConfig { access, ..cfg("routine") }, &model, "every morning", Some(vec![says]));
        let made = ev.iter().filter(|e| matches!(e, Event::Schedule { kind, what, .. } if kind == "job" && what == "sort my Downloads folder")).count();
        assert_eq!((asked.len(), made), (asks, set), "{access:?} {says}: {asked:?}");
    }
    // nobody there: kept, but it waits for the user
    let model = Arc::new(Scripted::new().replies(reply).replies(["ok", "ok"]));
    let (_, _, ev) = run(cfg("routine"), &model, "every morning", None);
    assert!(ev.iter().any(|e| matches!(e, Event::Schedule { waits: true, .. })) && !ev.iter().any(|e| matches!(e, Event::Schedule { waits: false, .. })));
    assert!(said(&model.seen.lock().unwrap()[1]).contains("chuck daemons resume"), "the user is told how to say yes");
}

#[test]
fn what_is_set_for_later_is_not_a_promise_forgotten() {
    home();
    let model = Arc::new(Scripted::new().replies(["```remind in 20m: the oven```", "I'll remind you in 20 minutes."]));
    let (r, _, _) = run(cfg("later"), &model, "remind me", Some(vec![]));
    assert!(matches!(&r.outcome, Outcome::Answered { text } if text.starts_with("I'll remind")), "{:?}", r.outcome);
    assert_eq!(model.calls(), 2, "it wasn't told to do it again");
}

#[test]
fn a_long_output_is_kept_whole_and_searched() {
    home();
    let model = Arc::new(Scripted::new().respond(|r| {
        if r.messages.len() == 2 {
            return "```bash\nseq -f \"line %.0f\" 1 20000\n```\n```think\nwhy line 7777\n```".into();
        }
        let last = r.messages.last().unwrap()["content"].as_str().unwrap().to_string();
        if let Some(p) = last.split("```grep <pattern> ").nth(1).and_then(|t| t.split("```").next()) {
            assert!(!last.contains("line 7777\n"), "the middle was cut");
            assert!(r.reasoning.budget >= 8192, "it asked to think: {:?}", r.reasoning);
            return format!("```grep 7777 {p}```");
        }
        assert!(last.contains("line 7777"), "{last}");
        "Found.".into()
    }));
    let (r, asked, _) = run(cfg("long"), &model, "count", Some(vec![]));
    assert!(matches!(&r.outcome, Outcome::Answered { text } if text == "Found.") || matches!(r.outcome, Outcome::Done { .. }), "{:?}", r.outcome);
    assert!(asked.is_empty(), "its own output is its own to read: {asked:?}");
}

#[test]
fn a_plan_is_watched_and_a_server_keeps_running() {
    let dir = home().join("Documents/server");
    std::fs::create_dir_all(&dir).unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```plan\n- start it\n- ask it\n```\n```bg start tick\nfor i in 1 2 3 4 5 6 7 8 9; do echo tick $i; sleep 0.4; done; sleep 60\n```\n```plan done 1```",
        "```bg log tick```\n```bg stop tick```",
        "```done\nIt ticks.\n```",
        "```plan done 2```\n```done\nIt ticks.\n```",
    ]));
    let (tx, rx) = channel();
    let c = RuntimeConfig { access: Access::Full, ..cfg("bg") };
    let r = Runtime::new(model.clone(), c, Events(Some(tx))).run(Job::new("does it tick?", &dir));
    let seen = model.seen.lock().unwrap();
    assert!(said(&seen[1]).contains("[bg tick: running.") && said(&seen[1]).contains("1 of 2 done"), "{}", said(&seen[1]));
    assert!(said(&seen[2]).contains("tick 5") && said(&seen[2]).contains("[bg tick: stopped]"), "{}", said(&seen[2]));
    assert!(said(&seen[3]).contains("2. ask it"), "a step left open is asked about once: {}", said(&seen[3]));
    assert!(matches!(r.outcome, Outcome::Answered { .. } | Outcome::Done { .. }), "{:?}", r.outcome);
    let plans: Vec<usize> = rx.try_iter().filter_map(|e| match e { Event::Plan { steps } => Some(steps.iter().filter(|s| s.1).count()), _ => None }).collect();
    assert_eq!(plans, [0, 1, 2]);
}

/// In the home nothing tells whether a command changed something, so each
/// counts as if it had: the criteria's own checks must not undo each other.
#[test]
fn a_job_in_the_home_with_checks_of_its_own_can_finish() {
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- it adds :: verify: python3 ~/adder/test.py\n- it compiles :: verify: python3 -m py_compile ~/adder/adder.py\n```\n\
         ```write ~/adder/adder.py\ndef add(a, b):\n    return a + b\n```\n\
         ```write ~/adder/test.py\nimport time\nfrom pathlib import Path\n\nfrom adder import add\n\nassert add(2, 3) == 5\n\
         Path(__file__).with_name(\"report.txt\").write_text(str(time.time_ns()))\n```\n```done\nIt adds.\n```",
        "It was refused.",
    ]));
    let cfg = RuntimeConfig { access: Access::Full, ..cfg("homechecks") };
    let (report, asked, all) = run(cfg, &model, "write me an adder", Some(vec![]));
    assert!(matches!(report.outcome, Outcome::Done { .. }), "{:?} {all:?}", report.outcome);
    assert!(model.calls() == 1 && asked.is_empty(), "{} {asked:?}", model.calls());
}

/// The same in a project, where the files are looked at: a check that writes
/// a new report every time it runs doesn't keep the others from counting.
#[test]
fn a_check_that_writes_a_report_each_time_can_finish() {
    let dir = home().join("reporting");
    std::fs::create_dir_all(&dir).unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```criteria\n- one :: verify: python3 t.py one\n- two :: verify: python3 t.py two\n```\n\
         ```write t.py\nimport sys\nimport time\n\nopen(sys.argv[1] + \".txt\", \"w\").write(str(time.time_ns()))\n```\n```done\nBoth work.\n```",
        "It was refused.",
    ]));
    let rt = Runtime::new(model.clone(), RuntimeConfig { access: Access::Full, ..cfg("reports") }, Events(None));
    let report = rt.run(Job::new("write the reports", &dir));
    assert!(matches!(report.outcome, Outcome::Done { .. }) && model.calls() == 1, "{:?}", report.outcome);
}

/// `test -z "$(…)"` fails without a word: the agent is shown what it compared.
#[test]
fn a_check_that_fails_silently_shows_what_it_saw() {
    let dir = home().join("silent");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("left.txt"), "over").unwrap();
    let model = Arc::new(Scripted::new().replies(["```test test -z \"$(ls)\"```", "It isn't empty."]));
    let rt = Runtime::new(model.clone(), RuntimeConfig { access: Access::Full, ..cfg("silent") }, Events(None));
    rt.run(Job::new("is it empty?", &dir));
    let seen = model.seen.lock().unwrap().last().unwrap().messages.last().unwrap().to_string();
    assert!(seen.contains("test -z left.txt"), "{seen}");
}

#[test]
fn what_an_answer_makes_up_goes_back_before_the_user_sees_it() {
    let cfg = || RuntimeConfig { store: home().join("store-facts"), access: Access::Full, check_facts: true, ..RuntimeConfig::default() };
    // said to be done, with nothing run: it hears that, does it, and only then is it said
    let model = Arc::new(Scripted::new().respond(|req| match req.messages.len() {
        2 => "I've created `Documents/hello.txt` for you.".into(),
        4 => {
            assert!(said(req).contains("nothing has run or been read in this job"), "{}", said(req));
            "```bash\nprintf hi > ~/Documents/hello.txt; cat ~/Documents/hello.txt\n```".into()
        }
        6 => "```bash\nls -l ~/Documents/hello.txt\n```".into(),
        _ => "It's there: `~/Documents/hello.txt` says hi.".into(),
    }));
    let (rep, _, all) = run(cfg(), &model, "make a hello file", Some(vec![]));
    assert!(matches!(rep.outcome, Outcome::Done { .. }), "{:?}", rep.outcome);
    let told: Vec<&String> = all.iter().filter_map(|e| if let Event::Said { text, .. } = e { Some(text) } else { None }).collect();
    assert!(told.len() == 1 && told[0].contains("It's there"), "{told:?}");

    // a sum done in its head: computed, then told
    let _ = std::fs::write(home().join("Documents/sales.csv"), "north,41250\nsouth,32877\neast,18904\n");
    let model = Arc::new(Scripted::new().respond(|req| match req.messages.len() {
        2 => "```bash\ncat ~/Documents/sales.csv\n```".into(),
        4 => "North 41,250, south 32,877, east 18,904: 92,031 in all.".into(),
        6 => {
            assert!(said(req).contains("92,031") && !said(req).contains("41,250"), "{}", said(req));
            "```bash\nawk -F, '{s+=$2} END {print s}' ~/Documents/sales.csv\n```".into()
        }
        _ => "93,031 in all.".into(),
    }));
    let (rep, _, all) = run(cfg(), &model, "how much did we sell?", Some(vec![]));
    assert!(matches!(&rep.outcome, Outcome::Answered { text } if text.contains("93,031")), "{:?}", rep.outcome);
    assert!(!all.iter().any(|e| matches!(e, Event::Said { text, .. } if text.contains("92,031"))), "the wrong one was never said");

    // the same doubt isn't raised twice: it may stand by what it said
    let model = Arc::new(Scripted::new().respond(|_| "I checked the disk and it is fine.".into()));
    let (rep, ..) = run(cfg(), &model, "is my disk ok?", Some(vec![]));
    assert!(matches!(rep.outcome, Outcome::Answered { .. }) && model.calls() == 2, "{:?} {}", rep.outcome, model.calls());
}

/// Something is broken: nothing is changed before it was looked at; two fixes
/// that leave the same error, and the third has to say its cause; that wasn't
/// it either, and the next one waits for the web.
#[test]
fn a_fix_is_not_guessed() {
    let dir = home().join("guess");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("app.sh"), "[ -f ~/guess/key ] || { echo 'error: no key file'; exit 3; }; echo up\n").unwrap();
    let step = std::sync::atomic::AtomicUsize::new(0);
    let model = Arc::new(Scripted::new().respond(move |req| {
        let heard = said(req);
        match step.fetch_add(1, std::sync::atomic::Ordering::SeqCst) {
            // straight to a change
            0 => "```pc\ntouch ~/guess/restarted\n```\n```append guess/app.sh\necho more\n```\n```pc\nsh ~/guess/app.sh\n```".into(),
            1 => {
                assert!(heard.matches("nothing has shown what is wrong").count() == 2, "{heard}");
                assert!(heard.contains("error: no key file") && !std::fs::read_to_string(home().join("guess/app.sh")).unwrap().contains("more"),
                        "running it to see is let through, a change to it isn't: {heard}");
                "```pc\nsh ~/guess/app.sh\n```".into()
            }
            2 => "```pc\ntouch ~/guess/one; sh ~/guess/app.sh\n```".into(),
            3 => "```pc\ntouch ~/guess/two; sh ~/guess/app.sh\n```".into(),
            4 => {
                assert!(heard.contains("still ends in the same error: `error: no key file`"), "{heard}");
                "Let me try another one.\n```pc\ntouch ~/guess/three; sh ~/guess/app.sh\n```".into()
            }
            5 => {
                assert!(heard.contains("doesn't say why it would"), "{heard}");
                "Cause: app.sh stops unless ~/guess/key exists (its first line says so).\n```pc\ntouch ~/guess/key; sh ~/guess/app.sh\n```".into()
            }
            6 => "```pc\nsh ~/guess/app.sh; ls ~/guess\n```".into(),
            _ => "It runs now: its key file was missing, and I made it.".into(),
        }
    }));
    let (rep, _, all) = run(RuntimeConfig { access: Access::Full, find_cause: true, ..cfg("guess") }, &model, "my app doesn't start, fix it", Some(vec![]));
    assert!(matches!(rep.outcome, Outcome::Done { .. }), "{:?}", rep.outcome);
    let there = |n: &str| dir.join(n).exists();
    assert!(!there("restarted") && there("one") && there("two") && !there("three") && there("key"), "what waited never ran");
    assert!(all.iter().any(|e| matches!(e, Event::Step { text, .. } if text.contains("Finding the cause"))));
}
