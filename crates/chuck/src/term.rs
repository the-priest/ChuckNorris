//! Chuck in a terminal: what it says, what it does, the
//! gate, and an honest ending (done, or INCOMPLETE with what's missing).

use chuck_core::{AgentId, Role};
use chuck_device::health::{Level, Report};
use chuck_model::{fmt_tokens, fmt_usd};
use chuck_runtime::{Event, Outcome};
use std::collections::HashMap;
use std::io::Write;

pub struct Style {
    pub color: bool,
}

impl Style {
    fn paint(&self, code: &str, s: &str) -> String {
        if self.color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
    }
    pub fn dim(&self, s: &str) -> String {
        self.paint("38;5;245", s)
    }
    pub fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }
    pub fn good(&self, s: &str) -> String {
        self.paint("38;5;42", s)
    }
    pub fn bad(&self, s: &str) -> String {
        self.paint("38;5;203", s)
    }
    pub fn accent(&self, s: &str) -> String {
        self.paint("38;5;179", s)
    }
    pub fn warn(&self, s: &str) -> String {
        self.paint("38;5;208", s)
    }
}

pub struct View {
    pub st: Style,
    pub verbose: bool,
    names: HashMap<AgentId, (String, Role)>,
    /// The last words of the one that leads.
    pub said: String,
    /// What is printed already of what it is saying: whole lines.
    begun: String,
    /// Markdown made readable, in a terminal (into a file it goes as it is).
    md: Option<crate::md::Md>,
    tokens: u64,
    usd: f64,
    prompt: u64,
    cached: u64,
    last_gate: Option<(String, usize)>,
    out: Box<dyn Write>,
}

/// What comes in `text` after `begun` (spaces and line ends don't count).
/// None: it doesn't begin so.
fn after<'a>(text: &'a str, begun: &str) -> Option<&'a str> {
    let mut it = text.char_indices().filter(|(_, c)| !c.is_whitespace());
    let mut end = 0;
    for c in begun.chars().filter(|c| !c.is_whitespace()) {
        let (i, d) = it.next()?;
        if c != d {
            return None;
        }
        end = i + d.len_utf8();
    }
    let rest = &text[end..];
    // (an empty line between paragraphs stays one)
    Some(if end == 0 { rest } else { rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n')).unwrap_or(rest) })
}

fn one_line(s: &str, n: usize) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= n { flat } else { format!("{}…", flat.chars().take(n - 1).collect::<String>()) }
}

/// What goes on at this moment, from what is heard of it.
#[derive(Default)]
pub struct Now {
    runs: Vec<(AgentId, String)>,
    writes: bool,
}

impl Now {
    /// -> what to say of it from now on (None: nothing goes on), and whether that has just begun.
    pub fn heard(&mut self, e: &Event) -> Option<(Option<String>, bool)> {
        let wrote = std::mem::replace(&mut self.writes, matches!(e, Event::Typing { .. } | Event::Writing { done: false, .. }));
        match e {
            // (what it wrote doesn't count: it is at the next thing)
            Event::Typing { text, .. } if text.is_empty() && self.runs.is_empty() => self.writes = false,
            Event::Running { id, tool, cmd } => {
                let (does, what, _) = chuck_runtime::words::doing(tool, cmd);
                self.runs.retain(|r| r.0 != *id);
                self.runs.push((*id, format!("{does} {}", one_line(&what, 200))));
            }
            Event::Action { id, .. } => self.runs.retain(|r| r.0 != *id),
            Event::Writing { path, lines, done: false, .. } if self.runs.is_empty() => {
                return Some((Some(format!("Writing {path} · {lines} line{}", if *lines == 1 { "" } else { "s" })), !wrote));
            }
            Event::Thinking { text, done: false, .. } if self.runs.is_empty() => {
                let t = chuck_runtime::words::newest(text);
                return Some((Some(if t.is_empty() { "Thinking".into() } else { format!("Thinking · {t}") }), false));
            }
            Event::Typing { .. } if self.runs.is_empty() && !wrote => return Some((Some("Writing".into()), true)),
            Event::Said { .. } if self.runs.is_empty() => {}
            Event::Finished(_) => return Some((None, true)),
            _ => {
                self.writes = wrote;
                return None;
            }
        }
        Some((Some(self.runs.last().map_or("Thinking".into(), |r| r.1.clone())), true))
    }

    /// The one that is said is this one's.
    pub fn shows(&self, id: AgentId) -> bool {
        self.runs.last().is_some_and(|r| r.0 == id)
    }
}

impl View {
    pub fn new(color: bool, verbose: bool, out: Box<dyn Write>) -> View {
        View { st: Style { color }, verbose, names: HashMap::new(), said: String::new(), begun: String::new(), md: None, tokens: 0, usd: 0.0, prompt: 0, cached: 0, last_gate: None, out }
    }

    pub fn header(&mut self, text: &str) {
        let line = format!("{} {}", self.st.accent(&self.st.bold("chuck")), self.st.dim(text));
        self.line(if self.st.color { crate::md::fold(&line, crate::tty::size().0.max(24)) } else { line });
    }

    fn who(&self, id: AgentId) -> String {
        self.names.get(&id).map(|(n, _)| n.clone()).unwrap_or_else(|| format!("#{id}"))
    }

    fn is_lead(&self, id: AgentId) -> bool {
        self.names.get(&id).is_some_and(|(n, r)| *r == Role::Lead && (n == "lead" || n == "chuck"))
    }

    /// Words of Chuck's, as this terminal shows them. `more`: they go on.
    fn told(&mut self, text: &str, more: bool) -> Option<String> {
        if !self.st.color {
            return Some(text.to_string());
        }
        let m = self.md.get_or_insert_with(|| crate::md::Md::new(crate::tty::size().0.clamp(24, 110)));
        let mut s = m.lines(text);
        let empty = s.is_empty() && !text.trim().is_empty();
        if !more {
            if let Some(t) = self.md.take().and_then(|mut m| m.end()) {
                s = if empty { t } else { format!("{s}\n{t}") };
                return Some(s);
            }
        }
        (!empty).then_some(s)
    }

    fn line(&mut self, s: String) {
        let s = if self.st.color { crate::md::fold(&s, crate::tty::size().0.max(24)) } else { s };
        let _ = writeln!(self.out, "{s}");
        let _ = self.out.flush();
    }

    pub fn show(&mut self, e: &Event) {
        let st = &self.st;
        let text = match e {
            Event::AgentStarted { id, role, name, model, task } => {
                self.names.insert(*id, (name.clone(), *role));
                if name == "lead" || name == "chuck" {
                    return;
                }
                let doing = match task {
                    Some(t) => format!(" on {t}"),
                    None if name == "critic" => " reviewing the whole result".into(),
                    None => String::new(),
                };
                st.dim(&format!("  + {name} ({}){doing}", short_model(model)))
            }
            // line by line, as they are finished; the rest comes with Said
            Event::Typing { id, text } => {
                let Some(n) = text.rfind('\n').filter(|_| self.is_lead(*id)) else { return };
                let lines = text[..n].trim();
                let Some(new) = after(lines, &self.begun).filter(|t| !t.trim().is_empty()) else { return };
                let (first, new) = (self.begun.is_empty(), new.to_string());
                if first {
                    self.md = None;
                }
                self.begun = lines.to_string();
                let Some(s) = self.told(&new, true) else {
                    if first { self.line(String::new()); }
                    return;
                };
                if first { format!("\n{s}") } else { s }
            }
            Event::Said { id, text } => {
                if self.is_lead(*id) {
                    self.said = text.trim().to_string();
                    let begun = std::mem::take(&mut self.begun);
                    match after(text.trim(), &begun) {
                        Some("") if !begun.is_empty() => match self.md.take().and_then(|mut m| m.end()) {
                            Some(t) => t,
                            None => return,
                        },
                        Some(rest) if !begun.is_empty() => self.told(rest, false).unwrap_or_default(),
                        _ => {
                            self.md = None;
                            format!("\n{}", self.told(text.trim(), false).unwrap_or_default())
                        }
                    }
                } else if self.verbose {
                    let who = self.who(*id);
                    st.dim(&format!("  {who} │ {}", one_line(text, 140)))
                } else {
                    return;
                }
            }
            // (said by its Schedule event)
            Event::Action { tool, ok: true, .. } if matches!(tool.as_str(), "remind" | "daemon" | "routine") => return,
            Event::Action { id, tool, arg, ok, summary } => {
                let _ = id;
                let d = chuck_runtime::words::did(tool, arg, *ok, summary);
                let mark = if *ok { st.good("✓") } else if d.held() { st.dim("·") } else { st.bad("✗") };
                format!("  {mark} {} {}{}", d.verb, st.dim(&one_line(&d.what, 90)), match (ok, d.result.as_str()) {
                    (true, "") => String::new(),
                    (true, r) => format!(" {}", st.dim(&if r.starts_with(['+', '−', '-']) { r.to_string() } else { format!("· {r}") })),
                    (false, "") if d.held() => String::new(),
                    (false, r) if d.held() => format!(" {}", st.dim(&format!("· {r}"))),
                    (false, r) => format!(" {}", st.bad(if r.is_empty() { "didn't work" } else { r })),
                })
            }
            // (what the AI is told about its own step; what matters of it is said to the user by the step or a notice)
            // (what it means to end with: said when that is true)
            Event::Closing { .. } => return,
            Event::Snag { .. } if !self.verbose => return,
            Event::Snag { who, kind, text, .. } => st.dim(&format!("  ⚠ {who} · {kind}: {}", one_line(text, 140))),
            Event::Gallery { query, items } => {
                let mut s = format!("  {} {query}", st.accent(&format!("◉ {} picture{}", items.len(), if items.len() == 1 { "" } else { "s" })));
                for p in items {
                    s.push_str(&format!("\n      {} {}", p.path.display(), st.dim(&format!("({})", p.page))));
                }
                s
            }
            Event::Videos { query, items } => {
                let mut s = format!("  {} {query}", st.accent(&format!("◉ {} videos", items.len())));
                for v in items {
                    s.push_str(&format!("\n      {}{} {}", v.title, v.length.as_ref().map(|l| format!(" ({l})")).unwrap_or_default(),
                                        st.dim(&v.url)));
                }
                s
            }
            Event::Browsed { url, errors, failed, steps, shot, look, .. } => {
                // (that it was opened is said by its step: here is what went wrong, and the picture)
                let _ = (url, look);
                let mut lines: Vec<String> = errors.iter().take(5).map(|e| st.bad(&one_line(e, 140))).collect();
                lines.extend(steps.iter().filter(|s| s.contains(": FAILED")).take(3).map(|s| st.bad(&one_line(&s.replacen(": FAILED", "", 1), 140))));
                lines.extend(failed.iter().take(3).map(|e| st.bad(&format!("didn't load: {}", one_line(e, 120)))));
                lines.extend(shot.iter().map(|p| st.dim(&format!("picture: {}", p.display()))));
                if lines.is_empty() {
                    return;
                }
                lines.iter().map(|l| format!("      {l}")).collect::<Vec<_>>().join("\n")
            }
            Event::Output { chunk, .. } => {
                if !self.verbose {
                    return;
                }
                st.dim(chunk.trim_end())
            }
            Event::Gate { id, task: None, phase, unmet } => {
                // (what the next step sees to anyway)
                if !self.is_lead(*id) || !self.verbose {
                    return;
                }
                let key = (phase.clone(), unmet.len());
                if self.last_gate.as_ref() == Some(&key) {
                    return;
                }
                self.last_gate = Some(key);
                let st = &self.st;
                // (before there's anything to check, there's nothing to say)
                if unmet.is_empty() || unmet.iter().any(|u| u.starts_with("no acceptance criteria")) {
                    return;
                }
                let open = chuck_runtime::words::still_open(unmet);
                if open.is_empty() {
                    return;
                }
                st.dim(&format!("  still open: {}{}", one_line(&open[0], 110), if open.len() > 1 { format!(" (and {} more)", open.len() - 1) } else { String::new() }))
            }
            Event::Running { id, cmd, .. } => {
                if !self.verbose {
                    return;
                }
                let _ = id;
                st.dim(&format!("  ⏵ {}", one_line(cmd, 100)))
            }
            // (what there is to say about a short one is what comes after it)
            Event::Thinking { id, secs, done: true, .. } if *secs >= 10 && self.is_lead(*id) => st.dim(&format!("  · thought for {}", chuck_runtime::words::span(*secs))),
            Event::Gate { .. } | Event::Board { .. } | Event::Thinking { .. }
            | Event::Writing { .. } | Event::Changed { .. } => return,
            Event::Folder { path } => st.dim(&format!("  ▸ working in {}", path.display())),
            Event::Plan { steps } => {
                let done = steps.iter().filter(|s| s.1).count();
                // the whole plan when it's made, then only what comes next
                let next = steps.iter().position(|s| !s.1);
                match next {
                    Some(n) if done > 0 => st.dim(&format!("  ☑ {done} of {} done · next: {}", steps.len(), one_line(&steps[n].0, 90))),
                    None if steps.len() == 1 => st.dim("  ☑ done"),
                    None => st.dim(&format!("  ☑ all {} steps done", steps.len())),
                    _ => format!("  {}\n{}", st.accent("the plan"), steps.iter().enumerate()
                        .map(|(i, (t, _))| format!("    {}. {t}", i + 1)).collect::<Vec<_>>().join("\n")),
                }
            }
            Event::Health { report } => format!("\n{}", health(report, st)),
            Event::Secret { prompt, key: Some(k), .. } => format!("\n{} {}\n  {}", st.bold(&format!("🔑 {k} needed:")), prompt.trim(),
                st.dim("paste it here: it isn't shown (empty: go on without it)")),
            Event::Secret { prompt, .. } => format!("\n{} {}\n  {}", st.bold("🔒 Password needed:"), prompt.trim(),
                st.dim("typed here it goes to that program only: not shown, not kept, never sent to the AI (empty: don't)")),
            Event::Notice { text, .. } => st.warn(&format!("  ! {text}")),
            Event::Step { text, .. } => st.dim(&format!("  › {text}")),
            Event::Ask { question, options, .. } => {
                let mut s = format!("\n{} {}", st.bold("? Chuck asks:"), question.trim());
                for (i, o) in options.iter().enumerate() {
                    let pick = if o.recommended { st.good(" (recommended)") } else { String::new() };
                    s.push_str(&format!("\n  {} {}{}", st.bold(&format!("{}.", i + 1)), o.label, pick));
                    if !o.why.is_empty() {
                        s.push_str(&format!("\n     {}", st.dim(&o.why)));
                    }
                }
                if !options.is_empty() {
                    s.push_str(&format!("\n  {}", st.dim("type a number, or your own answer")));
                }
                s
            }
            Event::Confirm { command, why, outside, critical, .. } => {
                let mut s = format!("\n{} {}\n  {}\n  {}", if *critical { st.bad(&st.bold(if why.contains("it runs a program") { "! This runs something unchecked." } else { "! This can't be undone." })) } else { st.warn(&st.bold("?")) },
                                    st.bold(if *critical { "Chuck wants to run:" } else { "OK to do this?" }),
                                    command.trim().replace('\n', "\n  "), st.dim(why));
                if !outside.is_empty() {
                    s.push_str(&format!("\n  {}", st.dim(&format!("it reaches: {}", outside.join(", ")))));
                }
                s
            }
            Event::Usage { tokens, usd, prompt, cached, .. } => {
                self.tokens += tokens;
                self.usd += usd;
                self.prompt += prompt;
                self.cached += cached;
                return;
            }
            Event::AgentEnded { id, status } => {
                if self.is_lead(*id) || !self.verbose {
                    return;
                }
                let who = self.who(*id);
                st.dim(&format!("  − {who} {status}"))
            }
            Event::Schedule { kind, when, what, waits } => format!("{} {}: {}", st.bold(match kind.as_str() { _ if *waits => "◎ job kept, paused,", "remind" => "⏰ reminder set,",
                "job" => "◎ job scheduled,", _ => "◎ watcher set," }), chuck_daemon::describe(when), one_line(what, 160)),
            Event::Finished(o) => self.ending(o),
        };
        self.line(text);
    }

    fn ending(&self, o: &Outcome) -> String {
        let st = &self.st;
        let cache = if self.prompt > 0 && self.cached > 0 {
            format!(" · {:.0}% of the prompt from cache", 100.0 * self.cached as f64 / self.prompt as f64)
        } else {
            String::new()
        };
        let head = |mark: String, what: &str| format!("\n{mark} {}", st.bold(what));
        let spend = st.dim(&format!("{} tokens · {}{cache}", fmt_tokens(self.tokens), fmt_usd(self.usd)));
        match o {
            // (the last thing it said was the summary: once is enough)
            Outcome::Done { summary } if summary.trim() == self.said => format!("{}  {spend}", head(st.good("✓"), "Done")),
            Outcome::Done { summary } => format!("{}  {spend}\n{}", head(st.good("✓"), "Done"), if st.color { crate::md::whole(summary.trim(), crate::tty::size().0.clamp(24, 110)) } else { summary.trim().to_string() }),
            Outcome::Answered { .. } => format!("\n{spend}"),
            Outcome::Paused { gaps } => {
                let why = gaps.first().map_or("it stopped", |g| g.trim_start_matches("stopped by the kernel: "));
                let mut s = format!("{}  {spend}\n{}", head(st.warn("!"), "Not finished"), why);
                let open = chuck_runtime::words::still_open(gaps.get(1..).unwrap_or(&[]));
                if !open.is_empty() {
                    s.push_str("\nStill to do:");
                }
                for g in open {
                    s.push_str(&format!("\n  - {g}"));
                }
                s
            }
            Outcome::Failed { error } => format!("{}  {error}", head(st.bad("✗"), "Failed")),
        }
    }
}

/// A health check for reading: what's wrong first, each with what to do.
pub fn health(r: &Report, st: &Style) -> String {
    let wide = crate::look::wide();
    let name = if r.device == chuck_device::THIS { "This computer" } else { &r.device };
    let title = format!("{}  {}", st.bold(name), st.dim(&r.what));
    let mut out = vec![crate::md::fold(&title, wide), crate::md::fold(&r.verdict(), wide), String::new()];
    let at = r.findings.iter().map(|f| crate::edit::width(&f.title)).filter(|n| *n <= 32).max().unwrap_or(0) + 4;
    for f in &r.findings {
        let mark = match f.level {
            Level::Bad => st.bad("✗"),
            Level::Warn => st.warn("!"),
            Level::Good => st.good("✓"),
            Level::Info => st.dim("·"),
        };
        // (what is wrong is read, what is fine is glanced at)
        let detail = if f.level <= Level::Warn { f.detail.clone() } else { f.detail.lines().map(|l| st.dim(l)).collect::<Vec<_>>().join("\n") };
        out.push(crate::look::row(&format!("{mark} {}", f.title), &detail, at, wide));
        if !f.fix.is_empty() && f.level <= Level::Warn {
            out.push(crate::look::row("", &st.accent(&format!("→ {}", f.fix)), at, wide));
        }
    }
    out.join("\n")
}

pub fn short_model(m: &str) -> &str {
    m.rsplit('/').next().unwrap_or(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_on_now() {
        let mut n = Now::default();
        let run = |id: u32, cmd: &str| Event::Running { id: AgentId(id), tool: "bash".into(), cmd: cmd.into() };
        let did = |id: u32| Event::Action { id: AgentId(id), tool: "bash".into(), arg: String::new(), ok: true, summary: String::new() };
        let said = |w: &str| Some((Some(w.to_string()), true));
        assert_eq!(n.heard(&run(1, "cd x && make")), said("Running make"));
        assert_eq!(n.heard(&run(2, "ls")), said("Running ls"));
        assert!(n.shows(AgentId(2)) && !n.shows(AgentId(1)));
        assert_eq!(n.heard(&did(2)), said("Running make"), "the other one still runs");
        assert_eq!(n.heard(&did(1)), said("Thinking"));
        // (its words arrive piece by piece: it writes since the first of them)
        let words = |t: &str| Event::Typing { id: AgentId(1), text: t.into() };
        assert_eq!(n.heard(&words("I")), said("Writing"));
        assert_eq!(n.heard(&words("I will")), None);
        assert_eq!(n.heard(&words("")), said("Thinking"), "that didn't count");
        assert_eq!(n.heard(&words("So")), said("Writing"));
        let file = |lines| Event::Writing { id: AgentId(1), path: "a.py".into(), lines, tail: String::new(), done: false };
        assert_eq!(n.heard(&file(1)), Some((Some("Writing a.py · 1 line".into()), false)));
        assert_eq!(n.heard(&file(2)), Some((Some("Writing a.py · 2 lines".into()), false)));
        assert_eq!(n.heard(&Event::Finished(Outcome::Answered { text: String::new() })), Some((None, true)));
    }
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Buf(Arc<Mutex<Vec<u8>>>);
    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn renders_the_story_and_an_honest_ending() {
        let buf = Buf::default();
        let mut v = View::new(false, false, Box::new(buf.clone()));
        let lead = AgentId(1);
        v.show(&Event::AgentStarted { id: lead, role: Role::Lead, name: "lead".into(), model: "m".into(), task: None });
        v.show(&Event::Said { id: lead, text: "On it.".into() });
        v.show(&Event::Action { id: lead, tool: "write".into(), arg: "a.rs".into(), ok: true, summary: "created a.rs (+3 −0)".into() });
        v.show(&Event::Usage { id: lead, tokens: 1500, usd: 0.001, prompt: 1200, cached: 600 });
        v.show(&Event::Finished(Outcome::Paused { gaps: vec!["this job's budget ran out".into(), "c1 has no evidence: it opens".into()] }));
        let s = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        assert!(s.contains("On it."));
        assert!(s.contains("✓ Wrote a.rs +3"), "{s}");
        assert!(s.contains("Not finished") && s.contains("this job's budget ran out"), "{s}");
        assert!(s.contains("- it opens: not there yet"), "{s}");
        assert!(!s.contains('\x1b'));
    }

    #[test]
    fn a_long_answer_is_read_as_it_is_written() {
        let told = |typing: &[&str], said: &str| {
            let buf = Buf::default();
            let mut v = View::new(false, false, Box::new(buf.clone()));
            let lead = AgentId(1);
            v.show(&Event::AgentStarted { id: lead, role: Role::Lead, name: "lead".into(), model: "m".into(), task: None });
            let before = buf.0.lock().unwrap().len();
            typing.iter().for_each(|t| v.show(&Event::Typing { id: lead, text: t.to_string() }));
            let live = buf.0.lock().unwrap()[before..].to_vec();
            v.show(&Event::Said { id: lead, text: said.into() });
            assert_eq!(v.said, said.trim());
            let all = buf.0.lock().unwrap()[before..].to_vec();
            (String::from_utf8(live).unwrap(), String::from_utf8(all).unwrap())
        };
        let whole = "One.\n\n- a\n- b\n\nTwo, the end.";
        let once = told(&[], whole).1;
        assert_eq!(once, format!("\n{whole}\n"));
        // whole lines as they come, and in the end the same as if it had come at once
        let steps: Vec<&str> = (0..=whole.len()).map(|n| &whole[..n]).collect();
        assert_eq!(told(&steps, whole), ("\nOne.\n\n- a\n- b\n".into(), once.clone()));
        assert_eq!(told(&["One.\n\n- a\n- b\n\nTw"], whole).1, once);
        assert_eq!(told(&["One.\n", "One.\n"], "One.").1, "\nOne.\n");
        // begun again (the line broke): what it says in the end is what counts
        assert_eq!(told(&["Won.\nx", "One"], whole).1, format!("\nWon.\n\n{whole}\n"));
        assert_eq!(told(&["One.\n\n- a\nx", "", "One.\n\n- a\n- b\nx"], whole).1, once);
    }

    #[test]
    fn a_question_lists_its_options_numbered_with_the_pick_marked() {
        let buf = Buf::default();
        let mut v = View::new(false, false, Box::new(buf.clone()));
        let c = |l: &str, w: &str, r| chuck_runtime::Choice { label: l.into(), why: w.into(), recommended: r };
        v.show(&Event::Ask { id: AgentId(1), question: "Which stack?".into(),
                             options: vec![c("Rust", "fastest", true), c("Python", "", false)] });
        let s = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        assert!(s.contains("? Chuck asks: Which stack?"), "{s}");
        assert!(s.contains("1. Rust (recommended)") && s.contains("fastest") && s.contains("2. Python"), "{s}");
        assert!(s.contains("type a number"), "{s}");
    }

    #[test]
    fn an_answer_a_plan_and_a_question_read_well() {
        let buf = Buf::default();
        let mut v = View::new(false, false, Box::new(buf.clone()));
        let c = AgentId(1);
        v.show(&Event::AgentStarted { id: c, role: Role::Lead, name: "chuck".into(), model: "m".into(), task: None });
        v.show(&Event::Action { id: c, tool: "search".into(), arg: "rg smart case".into(), ok: true, summary: "5 results".into() });
        let plan = |a, b| Event::Plan { steps: vec![("find it".into(), a), ("fix it".into(), b)] };
        v.show(&plan(false, false));
        v.show(&plan(true, false));
        v.show(&Event::Confirm { id: c, command: "sudo pacman -Syu".into(), why: "it changes the computer".into(), outside: vec![],
                                 critical: false, always: "pacman".into() });
        v.show(&Event::Said { id: c, text: "Use `rg -S`.".into() });
        v.show(&Event::Finished(Outcome::Answered { text: "Use `rg -S`.".into() }));
        let s = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        assert!(!s.contains("+ chuck"), "{s}");
        assert!(s.contains("✓ Searched the web for rg smart case · 5 results"), "{s}");
        assert!(s.contains("1. find it\n    2. fix it") && s.contains("1 of 2 done · next: fix it"), "{s}");
        assert!(s.contains("? OK to do this?\n  sudo pacman -Syu\n  it changes the computer"), "{s}");
        assert!(s.contains("\nUse `rg -S`."));
    }
}
