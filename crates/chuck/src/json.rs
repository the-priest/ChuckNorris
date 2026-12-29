//! `chuck run --json`: what he thinks, says, does and gets back, one line of JSON each, for a program that reads along. The last
//! line is the result.

use chuck_runtime::{Event, Outcome};
use serde_json::{json, Value};

/// So much of what a command printed goes into one line.
const MOST: usize = 20_000;

#[derive(Default)]
pub struct Lines {
    printed: String,
    diff: String,
    tokens: u64,
    usd: f64,
}

fn short(t: &str) -> String {
    let n = t.chars().count();
    if n <= MOST { return t.to_string() }
    let (a, b): (String, String) = (t.chars().take(MOST * 2 / 3).collect(), t.chars().skip(n - MOST / 3).collect());
    format!("{a}\n… {} more characters …\n{b}", n - MOST)
}

impl Lines {
    pub fn of(&mut self, e: &Event) -> Vec<Value> {
        match e {
            Event::Thinking { text, done: true, secs, .. } if !text.trim().is_empty() => vec![json!({"type": "thinking", "text": text, "secs": secs})],
            Event::Said { text, .. } if !text.trim().is_empty() => vec![json!({"type": "message", "role": "assistant", "content": text})],
            Event::Output { chunk, .. } => { self.printed.push_str(chunk); vec![] }
            Event::Changed { diff, .. } => { self.diff.push_str(diff); vec![] }
            Event::Action { tool, arg, ok, summary, .. } => {
                let got = [summary.trim(), std::mem::take(&mut self.diff).trim(), std::mem::take(&mut self.printed).trim()].iter()
                    .filter(|t| !t.is_empty()).map(|t| t.to_string()).collect::<Vec<_>>().join("\n");
                vec![json!({"type": "tool_use", "name": tool, "input": arg}), json!({"type": "tool_result", "name": tool, "ok": ok, "content": short(&got)})]
            }
            Event::Browsed { url, title, steps, errors, shot, look, .. } => {
                let mut l = vec![format!("{title} ({url})")];
                l.extend(steps.iter().cloned());
                l.extend(errors.iter().map(|e| format!("error: {e}")));
                l.extend(look.clone());
                vec![json!({"type": "tool_result", "name": "browse", "ok": true, "content": short(&l.join("\n")), "picture": shot})]
            }
            Event::Plan { steps } => vec![json!({"type": "plan", "steps": steps.iter().map(|(t, done)| json!({"text": t, "done": done})).collect::<Vec<_>>()})],
            Event::Notice { text, .. } | Event::Step { text, .. } => vec![json!({"type": "notice", "text": text})],
            Event::Ask { question, options, .. } => vec![json!({"type": "question", "text": question, "options": options.iter().map(|o| o.label.clone()).collect::<Vec<_>>()})],
            Event::Confirm { command, why, .. } => vec![json!({"type": "question", "text": why, "command": command})],
            Event::Usage { tokens, usd, .. } => { self.tokens += tokens; self.usd += usd; vec![] }
            _ => vec![],
        }
    }

    /// The last line.
    pub fn end(&self, o: &Outcome) -> Value {
        let (status, text) = match o {
            Outcome::Done { summary } => ("done", summary.clone()),
            Outcome::Answered { text } => ("answered", text.clone()),
            Outcome::Paused { gaps } => ("paused", format!("Not finished. Still missing: {}", gaps.join("; "))),
            Outcome::Failed { error } => ("failed", error.clone()),
        };
        json!({"type": "result", "status": status, "result": text.trim(), "tokens": self.tokens, "usd": self.usd})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_comes_with_what_it_printed_and_the_last_line_is_the_result() {
        let mut l = Lines::default();
        let id = chuck_core::AgentId(1);
        assert!(l.of(&Event::Output { id, chunk: "one\n".into() }).is_empty());
        let v = l.of(&Event::Action { id, tool: "bash".into(), arg: "echo one".into(), ok: true, summary: "exit 0".into() });
        assert_eq!((v[0]["type"].as_str(), v[0]["input"].as_str(), v[1]["content"].as_str()), (Some("tool_use"), Some("echo one"), Some("exit 0\none")));
        let v = l.of(&Event::Action { id, tool: "read".into(), arg: "a".into(), ok: false, summary: "not there".into() });
        assert_eq!((v[1]["ok"].as_bool(), v[1]["content"].as_str()), (Some(false), Some("not there")), "what the one before printed isn't its");
        assert!(l.of(&Event::Thinking { id, secs: 2, text: "hm".into(), done: false }).is_empty());
        let e = l.end(&Outcome::Answered { text: " 42\n".into() });
        assert_eq!((e["type"].as_str(), e["result"].as_str(), e["status"].as_str()), (Some("result"), Some("42"), Some("answered")));
        assert!(short(&"x".repeat(MOST * 2)).len() < MOST + 100);
    }
}
