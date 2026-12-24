//! A model caught in a loop: the same line, the same thought or the same
//! command written again and again until its reply runs out of room. It is
//! noticed while it is being written, wherever in the reply it happens, so
//! nobody waits for it, pays for all of it, or is asked to run it.

/// Where it should be cut (after the first copy of what repeats), and what repeats.
#[derive(Clone, Debug, PartialEq)]
pub struct Circle {
    pub at: usize,
    pub unit: String,
}

impl Circle {
    /// What repeats, on one line, with nothing in it that reads as a block.
    pub fn shown(&self) -> String {
        let s = self.unit.replace('`', "").trim_matches(['&', ';', '|', ' ', '\n']).split_whitespace().collect::<Vec<_>>().join(" ");
        match s.is_empty() {
            true if self.unit.trim().is_empty() => "nothing but empty space".into(),
            true => self.unit.trim().replace('`', "'"),
            false => chuck_core::evidence::clip(&s, 200),
        }
    }
}

/// What a reply must repeat to be stuck. A short unit has to come back often
/// (a 22-row board literal is code, not a loop), a long one less so.
struct Measure {
    least: usize,
    /// (longest unit, how many times, how much of it in all)
    steps: [(usize, usize, usize); 3],
}

const WRITING: Measure = Measure { least: 2000, steps: [(16, 30, 2000), (64, 30, 2000), (1200, 8, 3000)] };
/// Thoughts: a map of nothing but zeros drawn, a line weighed ten times over, is still one.
const THINKING: Measure = Measure { least: 6000, steps: [(16, 60, 6000), (64, 60, 6000), (1200, 8, 8000)] };
/// Commands: nobody types the same one six times over.
const COMMANDS: Measure = Measure { least: 700, steps: [(16, 40, 1500), (64, 18, 800), (1200, 6, 600)] };

/// Text that has started repeating itself. None: it hasn't.
pub fn text(s: &str) -> Option<Circle> {
    circle(s, &WRITING)
}

/// The same for what it thinks.
pub fn thought(s: &str) -> Option<Circle> {
    circle(s, &THINKING)
}

/// The same for a reply: words and files by one measure, a shell block still
/// being written by a shorter one.
pub fn reply(s: &str) -> Option<Circle> {
    // (a shell block is never as long as that; a file may be far longer, and it is looked at every few words)
    let mut near = s.len().saturating_sub(200_000);
    while !s.is_char_boundary(near) {
        near += 1;
    }
    let (all, s) = (s, &s[near..]);
    let open = ["```bash", "```sh\n", "```pc"].iter().filter_map(|f| s.rfind(f)).max()
        .map(|at| at + s[at..].find('\n').unwrap_or(s.len() - at))
        .filter(|&at| !s[at..].contains("```") && !s[at..].contains("<<"));
    open.and_then(|from| circle(&s[from..], &COMMANDS).map(|c| Circle { at: near + from + c.at, ..c })).or_else(|| text(all))
}

/// The same for a function call's arguments, as far as they have come.
pub fn call(name: &str, args: &str) -> Option<Circle> {
    let file = ["write", "append", "edit", "patch"].iter().any(|w| name.contains(w)) || args.contains("<<");
    circle(args, if file { &WRITING } else { &COMMANDS })
}

fn circle(s: &str, m: &Measure) -> Option<Circle> {
    let n = s.len();
    if n < m.least {
        return None;
    }
    let base = n.saturating_sub(24_000);
    let b = &s.as_bytes()[base..];
    let len = b.len();
    // a unit up to a long one-liner (a `node -e "…"` check written again and again)
    for l in 1..=1200usize {
        let (_, times, span) = *m.steps.iter().find(|(most, ..)| l <= *most)?;
        if l * times.min(8) > len {
            break;
        }
        let unit = &b[len - l..];
        let mut k = 1;
        while (k + 1) * l <= len && &b[len - (k + 1) * l..len - k * l] == unit {
            k += 1;
        }
        if k >= times && k * l >= span {
            // where it really began: back through the whole of it, past the window looked at
            let full = s.as_bytes();
            let mut start = n - k * l;
            while start >= l && &full[start - l..start] == unit {
                start -= l;
            }
            let whole = |mut i: usize| {
                while i < n && !s.is_char_boundary(i) {
                    i += 1;
                }
                i
            };
            let at = whole(start + l);
            // (what repeats, from its own beginning rather than from wherever it was noticed)
            while start > 0 && full[start - 1] == full[start - 1 + l] {
                start -= 1;
            }
            let start = whole(start);
            // (between two lines when it can be: half a line would read as something it isn't)
            let at = s[whole(start + l).min(at)..at].rfind('\n').map_or(at, |i| whole(start + l) + i + 1);
            return Some(Circle { at, unit: s[start..whole(start + l)].to_string() });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_caught_in_a_loop_is_cut_and_code_is_not() {
        // the reply in a real job: one call, written thousands of times
        let good = "Let me read the hook section.\n```read index.html:760-800```\n";
        let mut looped = good.to_string();
        for _ in 0..400 {
            looped.push_str("```read index.html:70300000```\n");
        }
        let Circle { at, .. } = text(&looped).expect("a loop");
        assert!(looped[..at].starts_with(good) && looped[..at].matches("70300000").count() == 1, "{}", &looped[..at]);
        assert!(text(&"0".repeat(5000)).is_some());
        // nothing but empty lines, or a sign: said in words that mean something
        for (unit, said) in [("\n", "nothing but empty space"), (" \n", "nothing but empty space"), ("`", "'"), ("|", "|"), ("ab;", "ab")] {
            let c = text(&format!("Well.{}", unit.repeat(4000))).expect(unit);
            assert!(c.at < 12 && c.shown().trim_end_matches(';') == said, "{unit:?}: {c:?} {:?}", c.shown());
        }
        // a 22-row board literal and a long ordinary file are code
        let board = format!("const board = [\n{}];\n", "  [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],\n".repeat(22));
        assert!(text(&board).is_none());
        let code: String = (0..400).map(|i| format!("function f{i}(x) {{ return x + {i}; }}\n")).collect();
        assert!(text(&code).is_none());
    }

    #[test]
    fn a_command_that_goes_round_in_circles_is_caught_while_it_is_short() {
        // a user's own: one command, hundreds of `ls` of the same folder in it
        let unit = "ls -la ~/.local/share/launcher/../launcher/../launcher 2>/dev/null; echo ---; ";
        let start = r#"{"command": "cd \"/home/me/GOG Games/Cuphead\"; "#;
        let mut args = start.to_string();
        let caught = (1..=400).find(|_| {
            args.push_str(unit);
            call("bash", &args).is_some()
        });
        assert!(caught.is_some_and(|k| k <= 12), "{caught:?}");
        let c = call("bash", &args).unwrap();
        let at = c.at;
        assert_eq!(c.shown(), unit.trim_end_matches("; "));
        assert!(args[..at].matches("ls -la").count() == 1, "{}", &args[..at]);
        // written as a block, too
        let block = format!("Let me look.\n```bash\n{}", unit.repeat(12));
        assert!(reply(&block).is_some());
        // many different things, a file in a heredoc, a file being written: work
        let work: String = (0..60).map(|i| format!("mv 'IMG_{i:04}.jpg' '2026-05 trip {i}.jpg'; ")).collect();
        assert!(call("bash", &format!(r#"{{"command": "{work}"#)).is_none());
        let rows = "  [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],\\n".repeat(22);
        assert!(call("bash", &format!(r#"{{"command": "cat > board.js <<'E'\n{rows}"#)).is_none());
        assert!(call("write", &format!(r#"{{"path": "board.js", "content": "{rows}"#)).is_none());
        // a block that closed, and words after it, are judged as words
        assert!(reply(&format!("```bash\nls\n```\n{}", "- the same item\n".repeat(50))).is_none());
    }
}
