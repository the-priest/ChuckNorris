//! What a message that starts with a slash does.

use chuck_win::names::Real;
use super::*;
use chuck_core::escapes::{code, plain};
use chuck_runtime::account;
use chuck_sandbox::Access;

/// A command that only opens something here: nothing is said by it, so nothing of it stays in the conversation.
pub(super) fn opener(cmd: &str) -> Option<fn(&Shared)> {
    fn pop(b: gtk::MenuButton) { b.popup() }
    Some(match cmd {
        "/help" | "/?" => help::help,
        "/devices" | "/device" => |sh| settings_dialog(sh, "devices"),
        "/connect" | "/key" | "/setup" | "/settings" => |sh| settings_dialog(sh, "ai"),
        "/plan" => plan::turn,
        "/skills" | "/skill" => |sh| settings_dialog(sh, "skills"),
        "/access" => |sh| pop({ let st = sh.borrow(); st.ui.access_btn.clone() }),
        "/model" | "/models" => |sh| pop({ let st = sh.borrow(); st.ui.model_btn.clone() }),
        "/effort" | "/think" | "/thinking" => |sh| pop({ let st = sh.borrow(); st.ui.effort_btn.clone() }),
        "/personality" => |sh| settings_dialog(sh, "ai"),
        "/folder" | "/open" => |sh| pop({ let st = sh.borrow(); st.ui.scope_btn.clone() }),
        "/clear" | "/new" => |sh| sh.borrow_mut().new_chat(sh),
        "/rename" => side::ask_this_name,
        _ => return None,
    })
}

/// Those that say or do something in the conversation.
const REST: &[&str] = &["/stop", "/check", "/health", "/fix", "/remind", "/daemon", "/job", "/continue", "/snags", "/cost", "/rename", "/branch", "/export", "/undo", "/diff", "/doctor", "/bench", "/update", "/restart"];

/// Does it begin with one of Chuck's commands?
pub(super) fn known(text: &str) -> bool {
    let cmd = text.split_whitespace().next().unwrap_or("");
    opener(cmd).is_some() || REST.contains(&cmd)
}

/// Does it only show or set something? Then the job before it is still the last one, and what it changed can still be looked at
/// and taken back.
pub(super) fn only_shows(text: &str) -> bool {
    let cmd = text.split_whitespace().next().unwrap_or("");
    (known(text) || mistyped(text)) && !["/undo", "/fix", "/continue", "/plan", "/bench"].contains(&cmd)
}

/// `/halp`: meant as a command, and there is none of that name, nor a skill (`/etc` and
/// `/home/me/x.txt` are there, and something is asked about them).
pub(super) fn mistyped(text: &str) -> bool {
    let cmd = text.split_whitespace().next().unwrap_or("");
    cmd.len() > 1 && cmd.starts_with('/') && cmd[1..].chars().all(|c| c.is_ascii_alphabetic() || c == '-') && !Path::new(cmd).exists() && !skills::is_one(cmd)
}

pub(super) enum Slash {
    /// It isn't one: a message like any other.
    No,
    /// Done with here.
    Done,
    /// Work for Chuck, in these words.
    Job(String),
}

pub(super) fn slash(st: &mut State, shared: &Shared, text: &str) -> Slash {
    let (cmd, arg) = text.split_once(char::is_whitespace).map_or((text, ""), |(c, a)| (c, a.trim()));
    let later = |f: fn(&Shared)| {
        let sh = shared.clone();
        crate::next(move || f(&sh));
        Slash::Done
    };
    let card = |kind: &str, class: &str, text: String| Entry::Card { kind: kind.into(), class: class.into(), text, opens: vec![] };
    match cmd {
        "/folder" | "/open" if !arg.is_empty() => {
            let Some(to) = chuck_sandbox::resolve(arg, &st.folder).filter(|p| p.is_dir()).and_then(|p| p.real().ok()) else {
                st.add(card("No such folder", "gap-card", format!("There is no folder {}.", code(arg))));
                return Slash::Done;
            };
            let sh = shared.clone();
            crate::next(move || sh.borrow_mut().work_in(to, &sh));
            return Slash::Done;
        }
        "/access" if !arg.is_empty() => {
            let to = match arg.to_lowercase().replace([' ', '-', '_'], "").as_str() {
                "full" | "fullaccess" => Access::Full,
                "nolimits" => Access::NoLimits,
                "ask" | "asks" | "asksfirst" | "askfirst" => Access::Guarded,
                "look" | "lookonly" | "readonly" => Access::ReadOnly,
                _ => {
                    st.add(card("There is no such access", "gap-card", "Say `/access` and one of these: `full`, `ask`, `look`, `no-limits`. `/access` alone shows what each means.".into()));
                    return Slash::Done;
                }
            };
            let mut s = Settings::load();
            setup::set_access(&mut s, (!st.whole()).then_some(st.folder.as_path()), to);
            let kept = s.save();
            st.refresh_header();
            if let Err(e) = kept {
                st.add(card("It is as before", "gap-card", format!("What Chuck may do couldn't be changed: {e}.")));
                return Slash::Done;
            }
            let (_, name, what) = menus::ACCESS.iter().find(|a| a.0 == to).expect("each has a name");
            st.add(card(name, "info-card", format!("{what}.{}", if st.running.is_some() { " This counts from the next job on." } else { "" })));
            return Slash::Done;
        }
        "/effort" | "/think" | "/thinking" if !arg.is_empty() => {
            let c = match setup::Thinking::parse(arg) {
                Some(t) => {
                    st.set_effort(t);
                    card(&format!("Effort: {}", t.name()), "info-card",
                         format!("{}.{}", t.what(), if st.running.is_some() { " This counts from the next job on." } else { "" }))
                }
                None => card("No such effort", "gap-card", format!("There is no effort called {}: auto, off, low, medium, high or max.", code(arg))),
            };
            st.add(c);
            return Slash::Done;
        }
        "/personality" if !arg.is_empty() => {
            let c = match setup::character_of(arg) {
                Some(on) => {
                    let mut s = Settings::load();
                    s.set("conservative", on.into());
                    let (_, name, what) = setup::CHARACTERS.iter().find(|c| c.0 == on).expect("each has a name");
                    match s.save() {
                        Ok(()) => card(&format!("Personality: {name}"), "info-card", format!("{what}.{}", if st.running.is_some() { " This counts from the next job on." } else { "" })),
                        Err(e) => card("It is as before", "gap-card", format!("His personality couldn't be changed: {e}.")),
                    }
                }
                None => card("No such personality", "gap-card", format!("There is no personality called {}: conservative or off.", code(arg))),
            };
            st.add(c);
            return Slash::Done;
        }
        "/model" | "/models" if !arg.is_empty() => {
            let mut s = Settings::load();
            let have = st.ai.as_ref().and_then(|a| a.as_ref().ok()).map(|a| a.models.clone()).unwrap_or_default();
            let fits: Vec<&String> = have.iter().filter(|m| m.to_lowercase().contains(&arg.to_lowercase())).collect();
            let exact = have.iter().find(|m| m.eq_ignore_ascii_case(arg));
            let e = match (exact.or((fits.len() == 1).then(|| fits[0])), account::chosen(&s)) {
                (Some(m), Some(p)) => {
                    account::put(&mut s, p.id, "model", m);
                    let _ = s.save();
                    load_models(st);
                    card("Another AI", "info-card", format!("{} thinks from the next message on.", code(short(m))))
                }
                _ if have.is_empty() => card("Not connected", "gap-card", "Which models there are is known once Chuck is connected: `/connect`.".into()),
                _ if fits.is_empty() => card("No such model", "gap-card", format!("Your account has no model called {}. `/model` alone lists them.", code(arg))),
                _ => card("Which one?", "gap-card", format!("{}\n\nSay `/model` and enough of its name.", fits.iter().take(12).map(|m| format!("- {}", code(m))).collect::<Vec<_>>().join("\n"))),
            };
            st.add(e);
            return Slash::Done;
        }
        _ => {}
    }
    // (with a name behind it, it is one of those further down)
    if let Some(f) = opener(cmd).filter(|_| cmd != "/rename" || arg.is_empty()) {
        return later(f);
    }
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
        "/remind" | "/daemon" | "/job" => {
            remind(st, shared, cmd, arg);
            Slash::Done
        }
        _ if command(st, shared, cmd, arg) => Slash::Done,
        _ if mistyped(text) => {
            st.add(card("There is no such command", "gap-card", format!("`{cmd}` isn't one. `/help` shows them all, and Ctrl+K finds one by what it does.")));
            Slash::Done
        }
        _ => Slash::No,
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
        "/snags" => {
            // what keeps getting in Chuck's way, across every job: to be fixed
            let p = chuck_store::snags::default_path();
            let all = chuck_store::snags::read(&p, 5000);
            let text = if all.is_empty() {
                "No snags recorded yet. They're written down as Chuck works (Settings › About › Debug mode asks for more).".to_string()
            } else {
                let mut t = format!("{} snags recorded, most often first:\n\n", all.len());
                for (kind, n, last) in chuck_store::snags::summary(&all).into_iter().take(15) {
                    t.push_str(&format!("- **{kind}** ×{n}, last: {}\n", plain(&one_line(&last, 220))));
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
        "/rename" => {
            st.saved.name = chat::name_of(arg);
            st.save();
            refresh_chats(st, shared);
            let e = card("Renamed", "info-card", format!("This conversation is called “{}” now.", plain(&st.saved.name)));
            st.add(e);
        }
        "/branch" => {
            if st.saved.empty() {
                st.add(card("Nothing to go on from", "gap-card", "A second conversation begins with what was said in the first, and nothing was said here yet.".into()));
                return true;
            }
            let sh = shared.clone();
            crate::next(move || {
                let mut st = sh.borrow_mut();
                let at = st.saved.entries.len();
                st.branch(at, &sh);
            });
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
                let (tx, rx) = channel();
                std::thread::Builder::new().name("diff".into()).spawn(move || {
                    let diff = chuck_store::Shadow::new(&folder, &chuck_store::checkpoint::default_store()).and_then(|s| s.diff_since(&cp, 60_000));
                    let _ = tx.send(match diff {
                        Ok(d) if d.trim().is_empty() => card("Changes since the last job started", "info-card", "Nothing has changed.".into()),
                        Ok(d) => card("Changes since the last job started", "info-card", crate::code::told(d.trim_end())),
                        Err(e) => card("Couldn't compare", "gap-card", format!("What changed can't be told right now: {e}.")),
                    });
                }).ok();
                st.later.push(rx);
            }
        }
        "/stop" => st.say("step", "Nothing is at work here."),
        "/doctor" => {
            st.say("step", "A look at what Chuck needs. It changes nothing.");
            let (tx, rx) = channel();
            let (folder, mcp) = (Some(st.folder.clone()), st.mcp.clone());
            std::thread::Builder::new().name("doctor".into()).spawn(move || {
                let checks = chuck_runtime::doctor::run(folder.as_deref(), Some(&mcp));
                let _ = tx.send(Entry::Health { report: chuck_runtime::doctor::health(&checks) });
            }).ok();
            st.later.push(rx);
        }
        "/bench" => {
            if let Some(stop) = st.trying.as_ref().filter(|s| Arc::strong_count(s) > 1) {
                if arg.trim() == "stop" {
                    stop.store(true, Ordering::SeqCst);
                    st.say("step", "The AI's trial stops.");
                } else {
                    st.say("step", "The AI is being tried out already. `/bench stop` ends it.");
                }
                return true;
            }
            if arg.trim() == "stop" {
                st.say("step", "Nothing is being tried out.");
                return true;
            }
            bench(st);
        }
        "/update" => {
            if st.any_running() || st.behind {
                st.add(card("Not now", "gap-card", "A job is running: update when it's done.".into()));
                return true;
            }
            st.add(card("Updating", "info-card", "Looking for a newer Chuck…".into()));
            let (tx, rx) = channel();
            st.later.push(rx);
            fresh::bring(st, Some(tx));
        }
        "/restart" => {
            if st.any_running() || st.behind {
                st.add(card("Not now", "gap-card", "A job is running: stop it first (Esc).".into()));
                return true;
            }
            fresh::restart(shared);
        }
        _ => return false,
    }
    true
}

/// `/bench`: the AI does twelve small jobs; each is told as it ends, then all of them.
fn bench(st: &mut State) {
    use chuck_runtime::{bench, setup};
    st.say("step", format!("The AI does {} small jobs, each in a folder of its own: nothing of yours is touched. It costs a few cents, and takes a minute or some more. `/bench stop` ends it.", bench::many()));
    let stop = Arc::new(AtomicBool::new(false));
    st.trying = Some(stop.clone());
    // (one place for each that ends, and one for the card: what never comes is forgotten by itself)
    let (told, all): (Vec<_>, Vec<_>) = (0..=bench::many()).map(|_| channel()).unzip();
    st.later.extend(all);
    let scripted = st.opts.model.clone();
    std::thread::Builder::new().name("bench".into()).spawn(move || {
        let ready = match scripted {
            Some(m) => Ok((m, chuck_runtime::RuntimeConfig { models: chuck_core::Models::default(), ..Default::default() })),
            None => setup::from_settings(&Settings::load(), &std::env::temp_dir(), Some(bench::USD)).map(|s| (s.model, s.cfg)),
        };
        let _ = told[bench::many()].send(match ready.and_then(|(model, cfg)| {
            let ai = cfg.models.main.rsplit('/').next().unwrap_or_default().to_string();
            bench::run(model, &cfg, &ai, bench::USD, stop.clone(), &|n, d| {
                let (kind, how) = d.wrong.as_deref().map_or_else(|| ("step", "right".to_string()), |w| ("warn", format!("not right: {w}")));
                let _ = told[n - 1].send(Entry::Note { kind: kind.into(), text: format!("{n} of {} · {} · {how}", bench::many(), d.can) });
            })
        }) {
            Ok(b) => Entry::Health { report: b.health() },
            Err(e) => Entry::Card { kind: "The AI couldn't be asked".into(), class: "gap-card".into(), text: e, opens: vec![] },
        });
    }).ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_known() {
        let src = include_str!("slash.rs");
        let src = &src[..src.find("mod tests").unwrap()];
        // what the code answers to is on the list, and the other way round
        for line in src.lines().filter(|l| l.contains("=>") || l.trim_start().starts_with("\"/")) {
            for cmd in line.split("=>").next().unwrap().split('"').skip(1).step_by(2).filter(|w| w.starts_with('/')) {
                assert!(known(cmd) && known(&format!("{cmd} with more")), "{cmd}");
            }
        }
        for cmd in REST {
            assert!(src.matches(&format!("\"{cmd}\"")).count() > 1 || *cmd == "/continue", "{cmd}");
        }
        assert!(!known("/etc/fstab is broken") && !known("") && !known("check") && !known("/checks"));
        assert!(!mistyped("/debugging the login test fails") && !known("/debugging x"), "a skill is said to Chuck");
        assert!(mistyped("/halp") && mistyped("/halp me") && !mistyped("/etc") && !mistyped("/home/me/x.txt") && !mistyped("/") && !mistyped("/usr2/3 is wrong"));
    }
}
