//! Jobs from a terminal: one (`chuck run`), or a conversation (`chuck chat`).

use crate::{look, term};
use crate::tty::{echo, fail, give_back, is_tty, within, Above, Keys};
use chuck_runtime::programs::Programs;
use chuck_runtime::{plan, resume, setup, Event, Events, Job, Outcome, Runtime};
use chuck_sandbox::Access;
use chuck_store::Settings;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

static INTERRUPTS: AtomicU32 = AtomicU32::new(0);
/// The terminal went away, or the computer is shutting down.
static ENDING: AtomicBool = AtomicBool::new(false);
/// The job Ctrl-C stops. (None: it ends the program.)
static RUNNING: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// A request was sent, and what comes of it hasn't begun, or is no job: a Ctrl-C is meant for that, however long it takes.
static SOON: AtomicBool = AtomicBool::new(false);

/// Return was pressed on a request: a Ctrl-C from now on means what comes of it.
pub fn soon() {
    SOON.store(true, Ordering::SeqCst);
}

/// It was no job, and is over: the next request is waited for. (A Ctrl-C it didn't hear isn't meant for the chat.)
pub fn over() {
    if SOON.swap(false, Ordering::SeqCst) {
        let _ = INTERRUPTS.compare_exchange(1, 0, Ordering::SeqCst, Ordering::SeqCst);
    }
}

/// Only counts (a signal handler must not lock or allocate): the watcher
/// stops the job on the first, ends every command and exits on the second;
/// a third exits at once, whatever state things are in.
extern "C" fn on_signal(sig: libc::c_int) {
    if sig != libc::SIGINT {
        ENDING.store(true, Ordering::SeqCst);
    }
    if INTERRUPTS.fetch_add(1, Ordering::SeqCst) >= 2 {
        give_back();
        unsafe { libc::_exit(130) };
    }
}

/// Ctrl-C, a closed terminal, a logout: the job stops and every command it
/// started ends.
pub fn watch_signals() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        unsafe {
            for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
                libc::signal(sig, on_signal as *const () as libc::sighandler_t);
            }
        }
        std::thread::spawn(chuck_tools::end_leftovers);
        let mut unheard = 0;
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(100));
            // (looked at together: the Ctrl-C that stopped a job must not end the chat after it)
            let running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
            let n = INTERRUPTS.load(Ordering::SeqCst);
            if n == 0 {
                unheard = 0;
                continue;
            }
            let stop = running.clone();
            drop(running);
            if stop.is_none() && n == 1 && SOON.load(Ordering::SeqCst) && !ENDING.load(Ordering::SeqCst) {
                // (the job sees it when it begins)
                unheard += 1;
                if unheard == 15 {
                    eprintln!("(it stops as soon as it can. Once more, and Chuck ends)");
                }
                continue;
            }
            match stop {
                Some(stop) if n == 1 => stop.store(true, Ordering::SeqCst),
                _ => {
                    chuck_tools::close();
                    crate::tty::clear_up();
                    echo(true);
                    eprintln!();
                    crate::out::end(130);
                }
            }
        });
    });
}

#[derive(Debug)]
pub struct RunArgs {
    pub dir: PathBuf,
    pub max_usd: Option<f64>,
    pub verbose: bool,
    /// Each step as a line of JSON (`--json`).
    pub json: bool,
    /// This job's access, whatever the folder's is (`--full`, `--no-limits`, `--ask`, `--look`).
    pub access: Option<Access>,
    /// How hard it thinks this time (`--effort max`).
    pub effort: Option<setup::Thinking>,
    /// Only say how it would be done, and wait for a yes (`--plan`).
    pub plan: bool,
    pub images: Vec<PathBuf>,
    pub task: String,
}

pub fn parse_run(args: &[String], allow_empty: bool) -> Result<RunArgs, String> {
    let mut a = RunArgs { dir: PathBuf::from("."), max_usd: None, verbose: false, json: false, access: None, effort: None, plan: false, images: Vec::new(), task: String::new() };
    let mut words = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-C" | "--dir" => {
                i += 1;
                a.dir = PathBuf::from(args.get(i).ok_or("-C needs a folder")?);
            }
            "--max-usd" => {
                i += 1;
                let v: f64 = args.get(i).and_then(|v| v.parse().ok()).filter(|v: &f64| v.is_finite() && *v > 0.0)
                    .ok_or("--max-usd needs a positive number")?;
                a.max_usd = Some(v);
            }
            w if w == "--effort" || w.starts_with("--effort=") => {
                let v = match w.split_once('=') {
                    Some((_, v)) => v.to_string(),
                    None => {
                        i += 1;
                        args.get(i).cloned().unwrap_or_default()
                    }
                };
                a.effort = Some(setup::Thinking::parse(&v).ok_or("--effort and one of these: auto, off, low, medium, high, max")?);
            }
            "-i" | "--image" => {
                i += 1;
                let p = PathBuf::from(args.get(i).ok_or("--image needs a picture")?);
                a.images.push(p.canonicalize().map_err(|e| format!("{}: {e}", p.display()))?);
            }
            "-v" | "--verbose" => a.verbose = true,
            "--json" => a.json = true,
            "-y" | "--full" => a.access = Some(Access::Full),
            "--no-limits" => a.access = Some(Access::NoLimits),
            "--ask" => a.access = Some(Access::Guarded),
            "--plan" => a.plan = true,
            "--look" => a.access = Some(Access::ReadOnly),
            "--" => {
                words.extend(args[i + 1..].iter().cloned());
                break;
            }
            w if w.starts_with('-') && w.len() > 1 => return Err(format!("unknown option {w} (chuck run --help says which there are; words that start with a dash go in quotes or after --)")),
            w => words.push(w.to_string()),
        }
        i += 1;
    }
    a.task = words.join(" ").trim().to_string();
    if a.task.is_empty() && !allow_empty {
        return Err("say what to do, in quotes: chuck \"find out why my wifi keeps dropping\"".into());
    }
    Ok(a)
}

/// What stays between the jobs of a conversation.
struct Session {
    folder: PathBuf,
    max_usd: Option<f64>,
    verbose: bool,
    json: bool,
    access: Option<Access>,
    effort: Option<setup::Thinking>,
    /// What is asked is planned first, and done when the user says yes.
    plan_first: bool,
    /// What was asked for, and the plan for it that waits for a yes.
    plan: Option<(String, String)>,
    history: Vec<(String, String)>,
    /// Said to a job in the moment it ended well: what to do next.
    unheard: Option<String>,
    keys: Option<Keys>,
    mcp: Arc<chuck_mcp::Manager>,
    mcp_started: bool,
    lsp: Arc<chuck_code::Manager>,
    chat: bool,
    /// Ctrl-C stopped the last job.
    stopped: bool,
    /// The last job paused: "keep going" means it.
    paused: Option<resume::Resume>,
    /// What undoes the last job: the project it worked in, and its checkpoint.
    undo: Option<(PathBuf, String)>,
    /// When this conversation began: the name it is kept under.
    begun: String,
    /// What its jobs left running (a server).
    programs: Programs,
    /// Which AI works where, and how far it may go: said when it changes.
    told: String,
}

fn now() -> String {
    // (two begun in the same second are still two)
    format!("{}-{}", chuck_store::ledger::local_stamp("%Y%m%d-%H%M%S"), std::process::id())
}

impl Session {
    fn new(a: &RunArgs, chat: bool) -> Session {
        let s = Settings::load();
        watch_signals();
        let folder = a.dir.canonicalize().unwrap_or_else(|e| fail(&format!("{}: {e}", a.dir.display())));
        let keys = std::io::stdin().is_terminal().then(|| Keys::start(&folder, chat));
        Session { folder, max_usd: a.max_usd, verbose: a.verbose, json: a.json, access: a.access, effort: a.effort, plan_first: a.plan, plan: None, history: Vec::new(), unheard: None, keys,
                  mcp: Arc::new(chuck_mcp::Manager::new(chuck_mcp::config_path())), mcp_started: false,
                  lsp: Arc::new(setup::lsp(&s)), chat, stopped: false, paused: None, undo: None, begun: now(), told: String::new(),
                  // somebody at the terminal: a server it starts is there for them to open
                  programs: if chat || is_tty() && std::io::stdout().is_terminal() { Programs::kept() } else { Programs::default() } }
    }

    /// One job, start to end. -> the exit status it means. Err: it couldn't start.
    fn job(&mut self, ask: &str, images: Vec<PathBuf>, resume: Option<resume::Resume>) -> Result<i32, String> {
        let running = |stop: Option<Arc<AtomicBool>>| {
            let mut r = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
            *r = stop;
            INTERRUPTS.swap(0, Ordering::SeqCst) > 0
        };
        // (Ctrl-C ends it from its first moment on, and the chat never)
        let stop = Arc::new(AtomicBool::new(false));
        let early = running(Some(stop.clone())); // (pressed right after Return)
        stop.store(early, Ordering::SeqCst);
        SOON.store(false, Ordering::SeqCst);
        let end = self.work(ask, images, resume, stop);
        self.stopped = running(None) || early;
        end
    }

    fn work(&mut self, ask: &str, images: Vec<PathBuf>, resume: Option<resume::Resume>, stop: Arc<AtomicBool>) -> Result<i32, String> {
        let mut s = Settings::load();
        if let Some(e) = self.effort {
            setup::set_thinking(&mut s, e); // (for this job: nothing is saved)
        }
        let setup::Setup { model, mut cfg, usd, notes } = setup::from_settings(&s, &self.folder, self.max_usd)?;
        for n in notes {
            eprintln!("chuck: {n}");
        }
        if let Some(a) = self.access {
            cfg.access = a;
        }
        // MCP servers, if any are set up: started once, ended with the session
        if !self.mcp_started && self.mcp.configured() {
            use chuck_mcp::State as S;
            self.mcp_started = true;
            self.mcp.set_roots(vec![self.folder.clone()]);
            self.mcp.ready(Duration::from_secs(30));
            for st in self.mcp.status().iter().filter(|st| !matches!(st.state, S::Running | S::Off)) {
                let why = match st.state {
                    S::Starting => "it is still starting".to_string(),
                    S::SignIn => format!("{} (chuck mcp login {})", st.detail, st.name),
                    _ => st.detail.clone(),
                };
                eprintln!("chuck: the tool server {} isn't there: {why}", st.name);
            }
        }
        cfg.mcp = Some(self.mcp.clone());
        cfg.lsp = Some(self.lsp.clone());
        let place = if chuck_sandbox::whole_computer(&self.folder) { "this computer".to_string() } else { look::tilde(&self.folder) };
        let main = cfg.models.main.clone();
        let header = format!("{} · {place} ({}) · up to {}", term::short_model(&cfg.models.main), cfg.access.label(), chuck_model::fmt_usd(usd));

        let (tx, rx) = channel();
        let rt = Runtime::new(model, cfg, Events(Some(tx)));
        let mut job = Job::new(ask, &self.folder);
        job.stop = stop;
        // (yes to the plan that was just made: that is the job)
        let yes = self.plan.as_ref().filter(|_| resume.is_none() && images.is_empty() && plan::approved(ask)).map(|(of, plan)| plan::go(of, plan, ask));
        if let Some(go) = yes {
            (job.ask, self.plan, self.plan_first) = (go, None, false);
        }
        let plans = resume.as_ref().map_or(self.plan_first, |r| r.planning);
        job.planning = plans && resume.is_none();
        let of = match &self.plan {
            Some((of, _)) if job.planning => format!("{of}\n\n{ask}"),
            _ => resume.as_ref().map_or(ask, |r| &r.ask).to_string(),
        };
        job.images = images;
        job.programs = self.programs.clone();
        job.history = if resume.is_some() { Vec::new() } else { self.history.clone() };
        if let Some(r) = resume {
            eprintln!("chuck: carrying on \"{}\" ({} so far, paused: {})", chuck_core::evidence::clip(&r.ask, 80),
                      chuck_model::fmt_usd(r.spent_usd), r.why);
            job.resume = Some(r);
        }
        if let Some(k) = &self.keys {
            let (atx, arx) = channel();
            let (stx, srx) = channel();
            job.answers = Some(arx);
            job.steer = Some(srx);
            k.job(atx, stx);
        }
        let worker = std::thread::spawn(move || rt.run(job));

        // (its output goes to a file or another program: that gets the answer, and whoever watches sees the steps)
        let plain = !self.chat && (self.json || !std::io::stdout().is_terminal());
        let color = look::style().color;
        // (what is printed goes above the line being typed)
        let out: Box<dyn Write> = match &self.keys {
            Some(k) => Box::new(Above::new(k.clone())),
            None => Box::new(crate::out::To(if plain { 2 } else { 1 })),
        };
        let mut view = term::View::new(color, self.verbose, out);
        // (in a chat: when it isn't what it was)
        if self.told != header {
            view.header(&header);
            self.told = header;
        }
        let mut daemons: Option<chuck_daemon::Registry> = None;
        let tell = |t: &str| match &self.keys {
            Some(k) => k.print(t),
            None if plain => eprintln!("{t}"),
            None => println!("{t}"),
        };
        let mut now = term::Now::default();
        let mut lines = crate::json::Lines::default();
        // (kept after each step: should the program be killed, `chuck continue` knows how far it was)
        let mut live = chuck_runtime::front::Live::default();
        let so_far = |live: &chuck_runtime::front::Live| {
            let mut all = self.history.clone();
            all.extend([("user".to_string(), of.clone()), ("lead".into(), live.cut_short())]);
            resume::keep_talk(&self.folder, &all);
        };
        so_far(&live);
        if let Some(k) = &self.keys {
            k.now(Some("Thinking"), true);
        }
        for e in rx.iter() {
            live.hears(&e);
            if matches!(e, Event::Action { .. } | Event::Running { .. }) {
                so_far(&live);
            }
            if let Some(k) = &self.keys {
                match (now.heard(&e), &e) {
                    (Some((what, fresh)), _) => k.now(what.as_deref(), fresh),
                    (None, Event::Output { id, chunk }) if now.shows(*id) => k.printed(chunk),
                    _ => {}
                }
            }
            if let (Some(k), Event::Said { .. } | Event::Action { .. } | Event::Finished(_)) = (&self.keys, &e) {
                k.goes_on();
            }
            if self.json {
                lines.of(&e).iter().for_each(|l| println!("{l}"));
            } else {
                view.show(&e);
            }
            match (&e, &self.keys) {
                (Event::Ask { question, options, .. }, Some(k)) => {
                    k.about(question, options);
                    k.ask(&view.st.bold(">"), false);
                }
                (Event::Secret { .. }, Some(k)) => k.ask(&view.st.bold(">"), true),
                (Event::Confirm { critical, always, .. }, Some(k)) => k.ask(&view.st.bold(&if *critical {
                    "type yes to run it, anything else to refuse >".to_string()
                } else if always.is_empty() { "y: yes · n: no >".into() } else { format!("y: yes, once · a: yes, for this job ({always}) · n: no >") }), false),
                (Event::Schedule { kind, when, what, waits }, _) => {
                    // kept for the window or `chuck watch`, which run them
                    let reg = daemons.get_or_insert_with(|| chuck_daemon::Registry::load(&chuck_daemon::Registry::default_path()));
                    let f = if kind == "remind" { String::new() } else { self.folder.display().to_string() };
                    let d = reg.add("", when.clone(), what, &f, kind, 150_000);
                    if *waits {
                        reg.enable(d.id(), false);
                        tell(&format!("  it would run by itself, so it waits for your yes:  chuck daemons resume {}", d.id()));
                    } else if !chuck_daemon::always::is_on() {
                        tell(&format!("  {}", view.st.dim("runs while the Chuck window is open; `chuck watch on` runs it always")));
                    }
                }
                (Event::Finished(_), _) => break,
                _ => {}
            }
        }
        let report = worker.join();
        let report = report.map_err(|_| "the job crashed (chuck doctor shows where the log is)".to_string())?;
        if let Some(k) = &self.keys {
            k.over();
        }
        // (a chat's programs and what they started stay, as in the window; the rest ends with the session)
        if !self.chat && self.programs.running().is_empty() {
            chuck_tools::kill_all();
        }
        if self.json {
            println!("{}", lines.end(&report.outcome));
        } else if plain {
            // the answer, and nothing but the answer
            match &report.outcome {
                Outcome::Done { summary: t } | Outcome::Answered { text: t } => println!("{}", t.trim()),
                Outcome::Paused { gaps } => println!("Not finished. Still missing: {}", gaps.join("; ")),
                Outcome::Failed { error } => eprintln!("it failed: {error}"),
            }
        }
        let hint = |t: String| if plain { eprintln!("{t}") } else { println!("{}", view.st.dim(&t)) };
        if !plain && (report.checkpoint.is_some() || report.resume.is_some()) {
            println!();
        }
        // (a question in between doesn't take away the way back from the job before it)
        if let Some(cp) = report.checkpoint.clone() {
            let folder = &report.folder;
            hint(if self.chat { "/diff shows every change, /undo puts it all back".into() } else {
                format!("See what changed:  chuck diff -C {0}\nPut it back as it was:  chuck rewind -C {0} {1}", look::typed(folder), &cp[..10]) });
            self.undo = Some((folder.clone(), cp));
        }
        self.plan = match &report.outcome {
            Outcome::Answered { text } if plans && plan::is_one(text) => Some((of, text.clone())),
            // (an answer in between leaves the plan as it is)
            _ if plans => self.plan.take(),
            _ => None,
        };
        if self.plan.is_some() && self.chat {
            hint("Nothing has been changed yet. \"do it\" carries the plan out; or say what should be different".into());
        }
        self.paused = report.resume.clone();
        if self.paused.is_some() {
            hint(if self.chat { "\"keep going\" carries on where it stopped".into() } else {
                format!("Carry on where it stopped:  chuck continue -C {}", look::typed(&self.folder)) });
        }
        let (code, said) = match &report.outcome {
            Outcome::Done { summary } => (0, summary.clone()),
            Outcome::Answered { text } => (0, text.clone()),
            Outcome::Paused { gaps } => (2, format!("(not finished; still missing: {})", gaps.join("; "))),
            Outcome::Failed { error } => (1, format!("(it failed: {error})")),
        };
        // (stopped in the middle of its words: it knows later what it had said)
        let said = if code == 0 || view.said.is_empty() { said } else { format!("{}\n\n{said}", view.said) };
        // (and what was said to it meanwhile)
        let told = self.keys.as_ref().map(|k| k.told(report.unheard.as_deref().unwrap_or(""))).unwrap_or_default().join("\n");
        let asked = [ask, &told].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
        if !asked.is_empty() {
            self.history.push(("user".into(), asked));
        }
        self.history.push(("lead".into(), said));
        self.unheard = report.unheard.clone().filter(|_| code == 0);
        if let (Some(t), Some(k), true) = (&report.unheard, &self.keys, code != 0) {
            k.back(t);
        }
        // found again by the window's Recent, and by Chuck itself (```recall```)
        let turns: Vec<(bool, String)> = self.history.iter().map(|(who, t)| (who == "user", t.clone())).collect();
        chuck_store::chats::keep(&chuck_store::ledger::data_dir(), &self.folder, &self.begun, &turns, &main);
        if let Some(why) = chuck_store::whole::trouble() {
            eprintln!("(this conversation couldn't be saved: {why})");
        }
        Ok(code)
    }

    fn end(&self) {
        self.mcp.stop_all();
        self.lsp.stop_all();
        chuck_tools::close();
        echo(true);
    }
}

/// Connected to a model, or (someone is there) connected now.
fn connected() {
    if let Err(e) = chuck_runtime::account::account(&Settings::load()) {
        if !is_tty() || !crate::connect::setup_cmd(None) {
            fail(&e);
        }
        eprintln!();
    }
}

/// `chuck run`, `chuck continue ["what comes next"]`.
pub fn run_cmd(args: &[String], cont: bool) -> i32 {
    let a = parse_run(args, cont).unwrap_or_else(|e| fail(&e));
    run(a, cont)
}

pub fn run(a: RunArgs, cont: bool) -> i32 {
    connected();
    let mut se = Session::new(&a, false);
    // (one that stopped goes on where it stopped; one that ended is a conversation, and what is said now belongs to it)
    let resume = if cont { resume::load(&se.folder) } else { None };
    if cont && resume.is_none() {
        se.history = resume::talk(&se.folder);
        if se.history.is_empty() || a.task.is_empty() && a.images.is_empty() {
            fail(&match se.history.is_empty() {
                true => format!("nothing was done yet in {}: there is nothing to carry on", se.folder.display()),
                false => "the last job here is finished. Say what comes next: chuck continue \"and now make it blue\"".into(),
            });
        }
    }
    let mut code = se.job(&a.task, a.images, resume).unwrap_or_else(|e| fail(&e));
    // a plan waits for its yes here, if somebody is there to say it
    let st = term::Style { color: std::io::stderr().is_terminal() && look::colours() };
    while let (Some(_), Some(keys), None) = (&se.plan, se.keys.clone(), &se.unheard) {
        eprintln!("\nNothing has been changed yet. Do it? Say yes, or what should be different. (no: it stays a plan)");
        let Some(said) = keys.request(&format!("{} ", st.accent(&st.bold("›")))).filter(|t| !matches!(t.trim().to_lowercase().as_str(), "no" | "n" | "/quit" | "/q" | "/exit")) else { break };
        code = se.job(&said, Vec::new(), None).unwrap_or_else(|e| fail(&e));
    }
    while let Some(more) = se.unheard.take() {
        eprintln!("\n› {more}");
        code = se.job(&more, Vec::new(), None).unwrap_or_else(|e| fail(&e));
    }
    resume::keep_talk(&se.folder, &se.history);
    // a server it started for you is up until you've had enough of it
    let up = se.programs.running();
    if !up.is_empty() && se.keys.is_some() {
        for (name, p) in &up {
            println!("\n{name} is running{}", p.address().map(|a| format!(": {a}")).unwrap_or_default());
        }
        println!("Ctrl-C ends {}", if up.len() == 1 { "it" } else { "them" });
        INTERRUPTS.store(0, Ordering::SeqCst);
        while INTERRUPTS.load(Ordering::SeqCst) == 0 && !ENDING.load(Ordering::SeqCst) && !se.programs.running().is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
    se.end();
    if se.stopped { 130 } else { code }
}

/// `chuck bench`: the AI that is set up does twelve small jobs, and what came of each is looked up.
pub fn bench(args: &[String]) -> i32 {
    use chuck_runtime::bench;
    let usd = match args {
        [] => bench::USD,
        [f, n] if f == "--max-usd" => n.trim_start_matches('$').parse::<f64>().ok().filter(|n| *n > 0.0).unwrap_or_else(|| fail("--max-usd needs an amount, like 0.50")),
        _ => fail("chuck bench [--max-usd N]"),
    };
    connected();
    let setup::Setup { model, cfg, notes, .. } = setup::from_settings(&Settings::load(), &std::env::temp_dir(), Some(usd)).unwrap_or_else(|e| fail(&e));
    for n in notes {
        eprintln!("chuck: {n}");
    }
    let st = look::style();
    let ai = cfg.models.main.clone();
    println!("{}", crate::md::fold(&format!("{} does {} small jobs, each in a folder of its own. Nothing of yours is touched. It may cost {} at the most.", st.bold(term::short_model(&ai)), bench::many(), chuck_model::fmt_usd(usd)), look::wide()));
    println!();
    let stop = Arc::new(AtomicBool::new(false));
    watch_signals();
    *RUNNING.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop.clone());
    let one = Mutex::new(());
    // (how far it is: a line of its own below, only where it can be taken away again)
    let far = |n: usize| if is_tty() && std::io::stdout().is_terminal() {
        print!("{}", st.dim(&format!("  {n} of {} done · Ctrl-C stops it", bench::many())));
        let _ = std::io::stdout().flush();
    };
    let clear = || if is_tty() && std::io::stdout().is_terminal() { print!("\r\x1b[K") };
    far(0);
    let r = bench::run(model, &cfg, &ai, usd, stop, &|n, d| {
        let _one = one.lock();
        clear();
        match &d.wrong {
            None => println!("{}", look::row(&format!("{} {}", st.good("✓"), d.can), &st.dim(&d.cost()), 42, look::wide())),
            Some(w) => println!("{}", look::row(&format!("{} {}", st.bad("✗"), d.can), &format!("{w}\n{}", st.dim(&d.cost())), 42, look::wide())),
        }
        far(n);
    });
    clear();
    *RUNNING.lock().unwrap_or_else(|e| e.into_inner()) = None;
    chuck_tools::close();
    let b = r.unwrap_or_else(|e| fail(&format!("{} couldn't be asked: {}", term::short_model(&ai), e.strip_prefix("it failed: ").unwrap_or(&e))));
    println!("\n{} {}", st.bold(&b.verdict()), st.dim(&b.cost()));
    if let Some(p) = &b.record {
        println!("Everything that was said, word for word:\n  {}", look::typed(p));
    }
    if b.stopped { 130 } else { i32::from(b.right() < b.did.len()) }
}

const CHAT_HELP: &str = "\
Just say what you want. While Chuck works, type to tell it more; Ctrl-C or /stop ends the job. A paste is one message, however long.

  /check [device]          what is wrong with a machine, and what is fine
  /fix [device] [what]     check it, then fix it
  /devices                 the machines Chuck can reach
  /cd DIR                  work in another folder (/cd ~ is the whole computer)
  /access full|no-limits|ask|look    what Chuck may do in this chat without asking
  /model [name]            the models on your account, or choose one
  /plan [what]             plan it first: how it would be done, and nothing is changed until you say yes
  /effort [level]          how hard the AI thinks in this chat: auto, off, low, medium, high, max
  /personality [conservative|off]    whether Chuck has views of his own when you ask for them
  /cost                    what was spent, day by day; /cost day 2 stops at $2 a day
  /diff                    what the last job that changed a project changed in it
  /undo                    put every file back as it was before the last job that changed one
  /skills [name]           the how-tos Chuck has, or what one says
  /NAME [what]             start one of them: /debugging the login test fails
  /new                     forget this conversation
  /quit                    leave (or Ctrl-D: while Chuck works, after the job)

  Alt-Enter                a new line
  ↑ ↓                      what you asked before
  @src/main.rs             a file or folder it reads at once; @src/main.rs:10-40 for some lines
  Tab                      finishes a command, a file's name, or any part of one after an @";

/// `chuck chat`: one request after another, each knowing the ones before.
pub fn chat_cmd(args: &[String]) -> i32 {
    chat_about(args, None)
}

/// The same, with something typed already.
pub fn chat_about(args: &[String], typed: Option<String>) -> i32 {
    let mut a = parse_run(args, true).unwrap_or_else(|e| fail(&e));
    connected();
    let mut se = Session::new(&a, true);
    let st = term::Style { color: std::io::stderr().is_terminal() && look::colours() };
    let Some(keys) = se.keys.clone() else { fail("chuck chat needs a terminal; `chuck run \"…\"` doesn't") };
    eprintln!("{}", crate::md::fold(&format!("{} {}", st.accent(&st.bold("chuck")), st.dim("tell me what to do · /help · Ctrl-D to leave")), crate::tty::size().0.max(24)));
    // (there is no window that says it: what the last look found, and the next look for the next time)
    #[cfg(target_os = "macos")]
    {
        if let Some(b) = chuck_runtime::update::waiting() {
            eprintln!("{}", st.dim(&crate::md::fold(&format!("{} is out: `chuck update` puts it in", b.name()), crate::tty::size().0.max(24))));
        }
        if chuck_runtime::update::due() {
            std::thread::spawn(chuck_runtime::update::look);
        }
    }
    let mut first = Some(std::mem::take(&mut a.task)).filter(|t| !t.is_empty());
    let mut images = a.images;
    if let Some(r) = resume::load(&se.folder) {
        eprintln!("{}", st.dim(&crate::md::fold(&format!("a job here wasn't finished: \"{}\". Say \"keep going\" to carry it on",
                                                         chuck_core::evidence::clip(&r.ask, 90)), crate::tty::size().0.max(24))));
        se.paused = Some(r);
    }
    if let Some(t) = typed {
        keys.back(&t);
    }
    loop {
        if ENDING.load(Ordering::SeqCst) {
            break;
        }
        let text = match first.take().or_else(|| {
            let t = se.unheard.take()?;
            eprintln!("\n{} {t}", st.accent(&st.bold("›")));
            Some(t)
        }) {
            Some(t) => t,
            None => match keys.request(&format!("{} ", st.accent(&st.bold("›")))) {
                Some(t) => t,
                None => break,
            },
        };
        if text.is_empty() {
            continue;
        }
        let (word, rest) = text.split_once(char::is_whitespace).map_or((text.as_str(), ""), |(a, b)| (a, b.trim()));
        let list = |t: &str| t.split_whitespace().map(String::from).collect::<Vec<_>>();
        let ask = match word {
            "/quit" | "/exit" | "/q" => break,
            "/stop" => {
                eprintln!("Nothing is running.");
                continue;
            }
            "/help" | "/?" => {
                eprintln!("{}", crate::look::help(CHAT_HELP, 27, crate::tty::size().0.clamp(24, 120), &st));
                continue;
            }
            "/new" | "/clear" => {
                se.history.clear();
                let up = std::mem::replace(&mut se.programs, Programs::kept()).running();
                (se.paused, se.plan, se.begun) = (None, None, now());
                eprintln!("A new conversation{}.", up.iter().enumerate().map(|(i, (n, _))| format!("{}{n}", if i == 0 { "; stopped " } else { ", " })).collect::<String>());
                continue;
            }
            "/check" => {
                within(|| crate::devices::check_cmd(&list(rest)));
                continue;
            }
            "/devices" => {
                within(|| crate::devices::devices_cmd(&list(rest)));
                continue;
            }
            "/model" | "/models" => {
                within(|| crate::connect::models_cmd((!rest.is_empty()).then_some(rest)));
                continue;
            }
            "/effort" | "/think" | "/thinking" => {
                match setup::Thinking::parse(rest) {
                    Some(e) => {
                        se.effort = Some(e);
                        eprintln!("From now on: {}. {}.", e.name(), e.what());
                    }
                    None => { within(|| crate::connect::effort_list(se.effort)); }
                }
                continue;
            }
            "/personality" => {
                if let Some(Err(e)) = within(|| crate::connect::personality_cmd((!rest.is_empty()).then_some(rest))) {
                    eprintln!("chuck: {e}");
                }
                continue;
            }
            "/cost" => {
                if let Some(Err(e)) = within(|| crate::cost::cmd(&list(rest))) {
                    eprintln!("chuck: {e}");
                }
                continue;
            }
            "/access" => {
                match rest {
                    "ask" => se.access = Some(Access::Guarded),
                    "full" => se.access = Some(Access::Full),
                    "no-limits" | "nolimits" => se.access = Some(Access::NoLimits),
                    "look" => se.access = Some(Access::ReadOnly),
                    _ => eprintln!("/access and one of these: full, no-limits, ask, look"),
                }
                if let Some(a) = se.access {
                    eprintln!("From now on: {}.", a.label());
                }
                continue;
            }
            "/cd" => {
                let p = chuck_sandbox::resolve(if rest.is_empty() { "~" } else { rest }, &se.folder).filter(|p| p.is_dir());
                match p.and_then(|p| p.canonicalize().ok()) {
                    Some(p) => {
                        eprintln!("Now in {}.", look::tilde(&p));
                        se.paused = resume::load(&p);
                        se.mcp.set_roots(vec![p.clone()]);
                        keys.works_in(&p);
                        se.folder = p;
                    }
                    None => eprintln!("There is no folder {rest}."),
                }
                continue;
            }
            "/diff" => {
                match &se.undo {
                    Some((folder, cp)) => match chuck_store::Shadow::new(folder, &chuck_store::checkpoint::default_store()).and_then(|sh| sh.diff_since(cp, 2_000_000)) {
                        Ok(d) if d.trim().is_empty() => eprintln!("Nothing is different from before it."),
                        Ok(d) => look::say_diff(&d),
                        Err(e) => eprintln!("chuck: {}", chuck_runtime::words::unnumbered(&e.to_string())),
                    },
                    None => eprintln!("There is nothing to show: no job in this chat has changed a project."),
                }
                continue;
            }
            "/undo" => {
                match se.undo.take() {
                    Some((folder, cp)) => {
                        rewind(&folder, &cp);
                    }
                    None => eprintln!("There is nothing to undo: no job in this chat has changed a project."),
                }
                continue;
            }
            "/plan" => {
                se.plan_first = !rest.is_empty() || !se.plan_first;
                if rest.is_empty() {
                    eprintln!("{}", if se.plan_first { "From now on Chuck plans first, and changes nothing until you say yes. /plan again ends that." } else { "From now on things are done at once." });
                    continue;
                }
                rest.to_string()
            }
            "/continue" => "keep going".to_string(),
            "/fix" => match within(|| crate::devices::fix_task(&list(rest))).flatten() {
                Some(t) => t,
                None => continue,
            },
            "/skills" => {
                within(|| crate::skills::cmd(&list(rest)));
                continue;
            }
            // (a skill's own name starts it: the job knows what it means)
            w if chuck_runtime::skills::Shelf::open(Some(&se.folder)).called(w).is_some() => text.clone(),
            w if w.starts_with('/') && !w[1..].contains('/') && w.len() > 1 => {
                eprintln!("There is no {w}: /help lists what there is.");
                continue;
            }
            _ => text.clone(),
        };
        let resume = if se.plan.is_none() && resume::go_on(&ask) { se.paused.take() } else { None };
        let ask = if resume.is_some() { String::new() } else { ask };
        if let Err(e) = se.job(&ask, std::mem::take(&mut images), resume) {
            keys.over();
            eprintln!("chuck: {}", chuck_runtime::words::unnumbered(&e.to_string()));
        }
    }
    se.end();
    0
}

fn rewind(folder: &Path, sha: &str) {
    match chuck_store::Shadow::new(folder, &chuck_store::checkpoint::default_store()).and_then(|sh| Ok((sh.restore(sha)?, sh.lost_said(sha)))) {
        Ok(((undo, changed), lost)) => {
            eprintln!("{} put back. To undo that:  chuck rewind -C {} {}", match changed.len() { 1 => "1 file".to_string(), n => format!("{n} files") }, look::typed(folder), &undo[..10]);
            if let Some(l) = lost {
                eprintln!("{}", l.replace('`', ""));
            }
        }
        Err(e) => eprintln!("chuck: {}", chuck_runtime::words::unnumbered(&e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn run_arguments() {
        let a = parse_run(&v(&["-C", "/tmp/p", "--max-usd", "0.5", "--full", "fix", "the", "test"]), false).unwrap();
        assert_eq!(a.dir, PathBuf::from("/tmp/p"));
        assert_eq!((a.max_usd, a.access), (Some(0.5), Some(Access::Full)));
        let deep = |l: &[&str]| parse_run(&v(l), false).map(|a| a.effort.map(setup::Thinking::name));
        assert_eq!(deep(&["--effort", "mid", "x"]).unwrap(), Some("Medium"));
        assert_eq!(deep(&["--effort=MAX", "x"]).unwrap(), Some("Max"));
        assert_eq!((deep(&["x"]).unwrap(), deep(&["--effort", "off", "x"]).unwrap()), (None, Some("Off")));
        let plan = |l: &[&str]| parse_run(&v(l), false).map(|a| (a.plan, a.task)).unwrap();
        assert_eq!((plan(&["--plan", "add a login"]), plan(&["x", "--", "--plan"])), ((true, "add a login".into()), (false, "x --plan".into())));
        assert!(deep(&["--effort", "banana", "x"]).is_err() && deep(&["--effort"]).is_err());
        assert_eq!(a.task, "fix the test");
        assert!(parse_run(&v(&["--max-usd", "-1", "x"]), false).is_err());
        assert!(parse_run(&v(&["--bogus", "x"]), false).is_err());
        assert!(parse_run(&v(&["--image", "/no/such.png", "x"]), false).is_err());
        assert!(parse_run(&v(&[]), false).is_err());
        assert_eq!(parse_run(&v(&["--", "-v", "means", "verbose"]), false).unwrap().task, "-v means verbose");
    }
}
