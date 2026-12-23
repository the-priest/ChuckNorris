//! What a message that starts with a slash does.

use super::*;

const HELP: &str = "\
**Just say what you want.** These are shortcuts.\n\n\
- `/check [device]`: what's wrong with this computer (or a phone, another PC) and what's fine
- `/fix [device] [what's wrong]`: find the cause and repair it
- `/devices`: connect a phone or another PC
- `/access`: what Chuck may do without asking · `/model`: which AI thinks · `/connect`: your key
- `/continue [what to add]`: carry on a job that paused, exactly where it stopped
- `/undo`: put the project back to before the last job · `/diff`: every change it made
- `/remind <when>: <what>`: a reminder (in 20m, at 17:30, friday at 15:00, every day at 8:30, every second friday, on the 1st of every month)
- `/job <when>: <what>`: a job done by itself then (every day at 8: sort my Downloads)
- `/daemon <when>: <what>`: something to look at when it happens (every 2h, every hour from 9 to 17 on weekdays, when a service fails, when the battery is below 20%, \
when disk / is above 90%, when ~/src changes); it only looks, and reports to the Inbox
- `/doctor`: does everything Chuck needs work? · `/update` · `/restart`
- `/export`: this conversation as Markdown · `/cost`: what was spent · `/clear`: a new conversation
- `/snags`: what keeps getting in Chuck's way\n\n\
Ctrl+K finds any of these. Ctrl+M talks. Esc stops everything.";

pub(super) enum Slash {
    /// It isn't one: a message like any other.
    No,
    /// Done with here.
    Done,
    /// Work for Chuck, in these words.
    Job(String),
}

fn yes(b: bool) -> Slash {
    if b { Slash::Done } else { Slash::No }
}

pub(super) fn slash(st: &mut State, shared: &Shared, text: &str) -> Slash {
    let (cmd, arg) = text.split_once(char::is_whitespace).map_or((text, ""), |(c, a)| (c, a.trim()));
    let later = |f: fn(&Shared)| {
        let sh = shared.clone();
        crate::next(move || f(&sh));
        Slash::Done
    };
    match cmd {
        "/check" | "/health" => {
            check_device(st, shared, arg);
            Slash::Done
        }
        "/fix" => {
            // "/fix laptop the wifi drops": the first word is a device only if there is one of that name
            let (first, rest) = arg.split_once(char::is_whitespace).unwrap_or((arg, ""));
            let named = st.devices.iter().find(|d| d.name == first).cloned();
            let (dev, what) = match named { Some(d) => (d, rest.trim()), None => (chuck_device::Device::this(), arg) };
            let known = st.health.get(&dev.name).and_then(|r| r.request(&dev));
            Slash::Job(match (what.is_empty(), known) {
                (false, _) => dev.ask(&format!("Find out what is wrong and fix it: {what}")),
                (true, Some(r)) => r,
                (true, None) => dev.ask("Check its health, then fix what's wrong."),
            })
        }
        "/devices" | "/device" => later(|sh| settings_dialog(sh, "devices")),
        "/connect" | "/key" | "/setup" => later(|sh| settings_dialog(sh, "ai")),
        "/settings" => later(|sh| settings_dialog(sh, "ai")),
        "/access" => later(|sh| { let b = sh.borrow().ui.access_btn.clone(); b.popup(); }),
        "/model" | "/models" => later(|sh| { let b = sh.borrow().ui.model_btn.clone(); b.popup(); }),
        "/folder" | "/open" => later(|sh| { let b = sh.borrow().ui.scope_btn.clone(); b.popup(); }),
        "/remind" | "/daemon" | "/job" => {
            remind(st, shared, cmd, arg);
            Slash::Done
        }
        _ => yes(command(st, shared, cmd, arg)),
    }
}

/// What to know when the background service is off.
pub(super) fn only_open() -> &'static str {
    if chuck_daemon::always::is_on() { "" } else {
        "\n\nThis works while Chuck's window is open. To have it always, turn on Settings → Jobs → Keep working in the background."
    }
}

/// A reminder, something for a watcher to look at, or a job to do later.
fn remind(st: &mut State, shared: &Shared, cmd: &str, arg: &str) {
    let kind = match cmd { "/remind" => "remind", "/job" => "job", _ => "report" };
    let card = match chuck_daemon::split_spec(arg, chuck_daemon::now()) {
        Ok((when, what)) => {
            let folder = if kind == "remind" { String::new() } else { st.folder.display().to_string() };
            let d = st.daemons.add("", when, &what, &folder, kind, 150_000);
            let when = chuck_daemon::describe(d.when());
            let (title, say) = match kind {
                "remind" => ("REMINDER SET", format!("I'll remind you {when}: {what}")),
                "job" => ("JOB SCHEDULED", format!("I'll do it {when}: {what}\n\nNobody has to be here. What it did lands in the Inbox on \
                    the right, and what needs your yes is left for you.")),
                _ => ("WATCHER SET", format!("I'll look {when}: {what}\n\nIt costs nothing while it waits. When it wakes it only looks, \
                    and files a report in the Inbox on the right.")),
            };
            Entry::Card { kind: title.into(), class: "info-card".into(), text: format!("{say}{}", only_open()), opens: vec![] }
        }
        Err(e) => Entry::Card { kind: "Not set".into(), class: "gap-card".into(), text: format!("{e}\n\nFor example: \
            `{cmd} in 20m: check the oven`, `{cmd} every day at 9: check the disk`, `{cmd} when a service fails: find out why`."), opens: vec![] },
    };
    st.add(card);
    refresh_daemons(st, shared);
}

/// The rest of them. True: it was one.
fn command(st: &mut State, shared: &Shared, cmd: &str, arg: &str) -> bool {
    let card = |kind: &str, class: &str, text: String| Entry::Card { kind: kind.into(), class: class.into(), text, opens: vec![] };
    match cmd {
        "/help" | "/?" => st.add(card("Commands", "info-card", HELP.into())),
        "/clear" | "/new" => {
            let sh = shared.clone();
            crate::next(move || {
                // (the message that asked for it isn't part of what was said)
                let mut st = sh.borrow_mut();
                st.saved.entries.pop();
                st.new_chat(&sh);
            });
        }
        "/snags" => {
            // what keeps getting in Chuck's way, across every job: to be fixed
            let p = chuck_store::snags::default_path();
            let all = chuck_store::snags::read(&p, 5000);
            let text = if all.is_empty() {
                "No snags recorded yet. They're written down as Chuck works (Settings › About › Debug mode asks for more).".to_string()
            } else {
                let mut t = format!("{} snags recorded, most often first:\n\n", all.len());
                for (kind, n, last) in chuck_store::snags::summary(&all).into_iter().take(15) {
                    t.push_str(&format!("- **{kind}** ×{n}, last: {}\n", md::escape(&one_line(&last, 220))));
                }
                t.push_str(&format!("\nThe whole log: `{}`.", p.display()));
                t
            };
            st.add(card("Snags", "info-card", text));
        }
        "/cost" => {
            let spend = chuck_store::Spend::at(&chuck_store::Spend::default_path());
            let now = chuck_sandbox::now_secs();
            let s = Settings::load();
            let lim = |v: f64| if v > 0.0 { format!(" of {}", fmt_usd(v)) } else { String::new() };
            st.add(card("Spend", "info-card", format!("This window: {} tokens, {}\n\nToday: {}{}\nThis month: {}{}",
                fmt_tokens(st.tokens), fmt_usd(st.spent), fmt_usd(spend.today(now)), lim(s.num("budget_day_usd", 0.0, 0.0, 1e5)),
                fmt_usd(spend.month(now)), lim(s.num("budget_month_usd", 0.0, 0.0, 1e6)))));
        }
        "/export" => {
            let dir = if arg.is_empty() { st.folder.clone() }
                else { PathBuf::from(arg) };
            let path = dir.join(format!("chuck-chat-{}.md", chuck_store::ledger::local_stamp("%Y%m%d-%H%M")));
            let out = match std::fs::write(&path, chat::markdown(&st.saved)) {
                Ok(()) => card("Exported", "info-card", format!("The conversation is in `{}`.", path.display())),
                Err(e) => card("Not exported", "gap-card", format!("Couldn't write `{}`: {e}", path.display())),
            };
            st.add(out);
        }
        "/undo" | "/diff" => {
            let (Some(folder), Some(cp)) = (st.project(), st.saved.progress.checkpoint.clone()) else {
                st.add(card("Nothing to show", "gap-card", "The last job changed no project. (What it did to the computer itself \
                    is in the conversation, command by command: ask Chuck to put it back.)".into()));
                return true;
            };
            if cmd == "/undo" {
                if st.running.is_some() {
                    st.add(card("Not now", "gap-card", "A job is running: stop it first (Esc).".into()));
                    return true;
                }
                let sh = shared.clone();
                crate::next(move || rewind(&sh, &cp));
            } else {
                let diff = chuck_store::Shadow::new(&folder, &chuck_store::checkpoint::default_store())
                    .map(|s| s.diff_since(&cp, 60_000)).unwrap_or_else(|e| format!("(couldn't read the checkpoint: {e})"));
                st.add(card("Changes since the last job started", "info-card", if diff.trim().is_empty() {
                    "Nothing has changed.".into() } else { format!("```diff\n{}\n```", diff.trim_end()) }));
            }
        }
        "/doctor" => {
            st.add(card("Checking", "info-card", "Checking everything Chuck depends on…".into()));
            let (tx, rx) = channel();
            let (folder, mcp) = (Some(st.folder.clone()), st.mcp.clone());
            std::thread::Builder::new().name("doctor".into()).spawn(move || {
                let checks = chuck_runtime::doctor::run(folder.as_deref(), Some(&mcp));
                let bad = checks.iter().filter(|c| c.state != chuck_runtime::doctor::State::Ok).count();
                let _ = tx.send(Entry::Card { kind: if bad == 0 { "ALL GOOD".into() } else { format!("{bad} TO LOOK AT") },
                                              class: if bad == 0 { "done-card".into() } else { "gap-card".into() },
                                              text: chuck_runtime::doctor::report(&checks), opens: vec![] });
            }).ok();
            st.later.push(rx);
        }
        "/update" => {
            if st.any_running() || st.behind {
                st.add(card("Not now", "gap-card", "A job is running: update when it's done.".into()));
                return true;
            }
            st.add(card("Updating", "info-card", "Looking for a newer Chuck…".into()));
            let (tx, rx) = channel();
            let (ntx, nrx) = channel();
            std::thread::Builder::new().name("update".into()).spawn(move || {
                let done = |kind: &str, class: &str, text: String| Entry::Card { kind: kind.into(), class: class.into(), text, opens: vec![] };
                let e = match chuck_runtime::update::check() {
                    Err(e) => done("UPDATE", "gap-card", format!("Couldn't ask GitHub: {e}")),
                    Ok(chuck_runtime::update::Found::UpToDate(_)) => done("UP TO DATE", "done-card", "This is the newest Chuck.".into()),
                    Ok(_) => match chuck_runtime::update::run(&mut |l| { let _ = ntx.send(l.chars().take(140).collect()); }) {
                        Ok(()) => done("UPDATED", "done-card", "The newest Chuck is installed. Type `/restart` to open it \
                            (your conversation is saved).".into()),
                        Err(e) => done("UPDATE FAILED", "gap-card", format!("{e}\n\nNothing changed: this Chuck still works. \
                            The full installer is: `curl -fsSL https://raw.githubusercontent.com/{}/{}/install.sh | bash`",
                            chuck_runtime::update::REPO, chuck_runtime::update::BRANCH)),
                    },
                };
                let _ = tx.send(e);
            }).ok();
            st.later.push(rx);
            st.notice = Some(nrx);
        }
        "/restart" => {
            if st.any_running() || st.behind {
                st.add(card("Not now", "gap-card", "A job is running: stop it first (Esc).".into()));
                return true;
            }
            let exe = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin/chuck")).filter(|p| p.exists())
                .or_else(|| std::env::current_exe().ok());
            if let Some(exe) = exe {
                use std::os::unix::process::CommandExt;
                let mut c = std::process::Command::new(exe);
                // the new Chuck is not this one's: it must outlive the quit below
                c.env_remove(chuck_tools::SESSION_VAR);
                unsafe {
                    c.pre_exec(|| {
                        libc::setsid();
                        Ok(())
                    });
                }
                if c.spawn().is_ok() {
                    let w = st.ui.window.clone();
                    let sh = shared.clone();
                    crate::next(move || quit(&w, &sh));
                }
            }
        }
        _ => return false,
    }
    true
}
