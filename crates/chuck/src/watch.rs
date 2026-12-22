//! `chuck watch`: reminders, watchers and scheduled jobs with no window
//! open. `on` starts it at every login, `off` ends that.

use crate::tty::fail;
use chuck_daemon::{always, Daemon, Inbox, Registry};
use chuck_runtime::daemon::{filed, DaemonReport, DaemonRun};
use chuck_runtime::{setup, Events, Runtime};
use chuck_store::{Settings, Spend};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

pub fn cmd(arg: Option<&str>) -> i32 {
    match arg {
        None => run(),
        Some("on") => {
            match always::on() {
                Ok(how) => println!("On: {how}. Reminders, watchers and scheduled jobs now run with the window closed."),
                Err(e) => fail(&format!("couldn't turn it on: {e}")),
            }
            match chuck_runtime::account::account(&Settings::load()) {
                Ok(a) => if let Some(v) = a.from_env {
                    println!("Your AI key comes from {v}, which only this terminal has: save it with `chuck key`, or only reminders will work.");
                },
                Err(_) => println!("Reminders work already. For watchers and jobs, connect an AI first: chuck setup"),
            }
            0
        }
        Some("off") => {
            always::off().unwrap_or_else(|e| fail(&e));
            println!("Off: they run only while the Chuck window is open.");
            0
        }
        Some("status") => {
            println!("{}{}", if always::is_on() { "on, from every login" } else { "off (`chuck watch on` turns it on)" },
                     always::running().map(|p| format!("; running now ({p})")).unwrap_or_default());
            0
        }
        Some(_) => fail("chuck watch [on | off | status]"),
    }
}

type Ended = (Daemon, String, DaemonReport);

fn run() -> i32 {
    let Some(_only) = always::Turn::watcher() else { fail("it's running already (`chuck watch status`)") };
    crate::job::watch_signals();
    println!("Watching: reminders, watchers and scheduled jobs run while this does (Ctrl-C ends it; `chuck watch on` starts it at every login).");
    let every = std::env::var("CHUCK_WATCH_SECONDS").ok().and_then(|n| n.parse().ok()).filter(|n| (1..=600).contains(n)).unwrap_or(20);
    let (tx, rx) = channel::<Ended>();
    let mut live: Vec<i64> = Vec::new();
    loop {
        // the window has them while it's open
        let due = always::Turn::take().map(|_turn| look(&live)).unwrap_or_default();
        for (d, why) in due {
            if d.kind() == "remind" {
                Inbox::load(&Inbox::default_path(), 200).file(&d, &chuck_daemon::describe(d.when()), d.brief().trim(), serde_json::json!({"status": 0}), false);
                tell("Reminder", d.brief().trim());
            } else {
                live.push(d.id());
                wake(d, why, tx.clone());
            }
        }
        reports(&rx, &mut live, Duration::from_secs(every));
    }
}

/// What is due now, marked as fired.
fn look(live: &[i64]) -> Vec<(Daemon, String)> {
    let s = Settings::load();
    if s.map.get("daemons_paused").and_then(|v| v.as_bool()) == Some(true) {
        return Vec::new();
    }
    let broke = Spend::at(&Spend::default_path()).over(s.num("budget_day_usd", 0.0, 0.0, 1e5), s.num("budget_month_usd", 0.0, 0.0, 1e6)).is_some();
    let mut reg = Registry::load(&Registry::default_path());
    let looks = chuck_daemon::look(reg.specs(live, broke));
    reg.seen(looks).into_iter().filter_map(|(id, why)| reg.fired(id).map(|d| (d, why))).collect()
}

/// An agent for it, on its own thread.
fn wake(d: Daemon, why: String, tx: Sender<Ended>) {
    std::thread::spawn(move || {
        let s = Settings::load();
        let run = DaemonRun::of(&d, &why, &s);
        let r = match setup::from_settings(&s, &run.folder, None) {
            Ok(mut x) => {
                let mcp = Arc::new(chuck_mcp::Manager::new(chuck_mcp::config_path()));
                if run.acts && mcp.configured() {
                    mcp.set_roots(vec![run.folder.clone()]);
                    mcp.start_all();
                    x.cfg.mcp = Some(mcp.clone());
                }
                let r = Runtime::new(x.model, x.cfg, Events::none()).daemon(run);
                mcp.stop_all();
                r
            }
            Err(e) => DaemonReport { status: 1, report: format!("(couldn't start: {e})"), tokens: 0, usd: 0.0 },
        };
        let _ = tx.send((d, why, r));
    });
}

/// File what comes in, until `wait` has passed.
fn reports(rx: &Receiver<Ended>, live: &mut Vec<i64>, wait: Duration) {
    let end = std::time::Instant::now() + wait;
    loop {
        match rx.recv_timeout(end.saturating_duration_since(std::time::Instant::now())) {
            Ok((d, why, r)) => {
                live.retain(|i| *i != d.id());
                if let Some(head) = filed(&mut Inbox::load(&Inbox::default_path(), 200), &d, &why, &r) {
                    tell(&format!("Chuck: {}", d.name()), &head);
                }
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn tell(title: &str, body: &str) {
    println!("{title}: {body}");
    always::notify(title, body);
}
