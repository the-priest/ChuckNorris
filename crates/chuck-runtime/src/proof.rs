//! What the end of a check says about it. `pytest || true` and `make test; echo done` end well whatever the tests
//! say: the first is run without its excuse, the second keeps the exit status of what it was about.

use crate::exec::proves_nothing;
use std::ops::Range;

/// A statement of a command, with what stands before it.
type Part = (&'static str, Range<usize>);

/// The statements of a command one after the other, each with what stands before it (`;`, `&&`, `||`, `&`, or nothing).
/// A loop or a condition is one. None: it isn't clear where they end.
fn statements(cmd: &str) -> Option<Vec<Part>> {
    let b = cmd.as_bytes();
    let (mut all, mut quote, mut deep, mut from, mut before, mut i) = (Vec::new(), 0u8, 0i32, 0, "", 0);
    while i < b.len() {
        let c = b[i];
        let two = b.get(i + 1).copied().unwrap_or(0);
        let mut ends = None;
        match c {
            b'\\' if quote != b'\'' => i += 1,
            _ if quote != 0 => if c == quote { quote = 0 },
            b'\'' | b'"' | b'`' => quote = c,
            b'#' if i == 0 || b[i - 1].is_ascii_whitespace() || b[i - 1] == b';' => {
                while i + 1 < b.len() && b[i + 1] != b'\n' {
                    i += 1;
                }
            }
            // (what is handed over in the lines below isn't a command)
            b'<' if two == b'<' => {
                if b.get(i + 2) != Some(&b'<') {
                    return None;
                }
                i += 2;
            }
            b'(' => deep += 1,
            b')' => deep -= 1,
            _ if deep != 0 => {}
            b';' if two == b';' => i += 1,
            b';' | b'\n' => ends = Some((";", 1)),
            b'&' if two == b'&' => ends = Some(("&&", 2)),
            b'|' if two == b'|' => ends = Some(("||", 2)),
            // (`2>&1`, `&>`)
            b'&' if two != b'>' && (i == 0 || !matches!(b[i - 1], b'>' | b'<' | b'|')) => ends = Some(("&", 1)),
            _ => {}
        }
        if let Some((next, wide)) = ends {
            all.push((before, from..i));
            (before, from) = (next, i + wide);
            i += wide - 1;
        }
        i += 1;
    }
    if quote != 0 || deep != 0 {
        return None;
    }
    all.push((before, from..b.len()));
    // what a loop or a condition holds belongs to it
    let mut whole: Vec<Part> = Vec::new();
    let mut open = 0i32;
    for (sep, r) in all {
        let text = &cmd[r.clone()];
        if text.lines().all(|l| l.trim().is_empty() || l.trim_start().starts_with('#')) {
            continue;
        }
        let was = open;
        let mut words = text.split_whitespace();
        for w in words.by_ref() {
            match w {
                "if" | "for" | "while" | "until" | "case" | "{" => open += 1,
                "fi" | "done" | "esac" | "}" => open -= 1,
                "then" | "do" | "else" | "elif" | "!" | "time" => continue,
                _ => {}
            }
            break;
        }
        match whole.last_mut().filter(|_| was > 0) {
            Some(l) => l.1.end = r.end,
            None => whole.push((sep, r)),
        }
    }
    (open == 0).then_some(whole)
}

/// One statement that can't fail? (What it quotes isn't looked into.)
fn hollow(statement: &str) -> bool {
    static QUOTED: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let quoted = QUOTED.get_or_init(|| regex::Regex::new(r#"'[^']*'|"(?:[^"\\]|\\.)*""#).expect("valid regex"));
    proves_nothing(&quoted.replace_all(statement, "x"))
}

/// One that only tidies up after a check: the server it started is ended, its file is taken away.
fn tidies(statement: &str) -> bool {
    let mut w = statement.split_whitespace();
    match w.next() {
        // (`kill -0` asks whether it is still there)
        Some("kill") => w.next() != Some("-0"),
        Some("rm" | "rmdir" | "pkill" | "killall" | "wait" | "popd" | "deactivate" | "unset") => true,
        Some("docker" | "podman") => statement.split_whitespace().any(|w| matches!(w, "stop" | "rm" | "down" | "kill")),
        _ => false,
    }
}

/// Where the part of a command begins that says nothing about it and comes after what does: its statements, and the first of those.
fn after_it(cmd: &str, idle: impl Fn(&str) -> bool) -> Option<(Vec<Part>, usize)> {
    let all = statements(cmd)?;
    let at = all.iter().rposition(|(_, r)| !idle(cmd[r.clone()].trim()))? + 1;
    (at < all.len() && !all[at..].iter().any(|(sep, _)| *sep == "&")).then_some((all, at))
}

/// A check without what makes it say yes whatever happens (`|| true`, `|| echo failed`): (what it is then, what was taken out).
pub(crate) fn honest(cmd: &str) -> Option<(String, String)> {
    let (all, at) = after_it(cmd, hollow)?;
    let upto = all[at..].iter().position(|(sep, _)| *sep == ";").map_or(all.len(), |i| at + i);
    let excuse = at + all[at..upto].iter().position(|(sep, _)| *sep == "||")?;
    let end = all[excuse - 1].1.end;
    let out = &cmd[end..all[upto - 1].1.end];
    let rest = &cmd[all[upto - 1].1.end..];
    Some((format!("{}{rest}", cmd[..end].trim_end()).trim().to_string(), out.trim().to_string()))
}

/// The script of a check that says something or tidies up after it (`…; echo "exit $?"`, `…; kill $server`), ending as
/// the check itself did.
pub(crate) fn as_it_ended(cmd: &str) -> Option<String> {
    let (all, at) = after_it(cmd, |s| hollow(s) || tidies(s))?;
    let said = at + all[at..].iter().position(|(sep, _)| *sep == ";")?;
    let head = cmd[..all[said - 1].1.end].trim_end();
    // (`…; exit 0` ends it, too)
    let over = all[said..].iter().find(|(_, r)| cmd[r.clone()].trim_start().starts_with("exit")).map_or(cmd.len(), |(_, r)| r.start);
    Some(format!("{head}\nchuck_ended=$?\n(exit $chuck_ended)\n{}\nexit $chuck_ended", cmd[all[said].1.start..over].trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_without_its_excuse() {
        for (cmd, is, out) in [
            ("pytest -q || true", "pytest -q", "|| true"), ("make test 2>&1 || :", "make test 2>&1", "|| :"),
            ("pytest && echo PASS || echo FAIL", "pytest && echo PASS", "|| echo FAIL"),
            ("cd x && (make || true) && ./t || echo 'no; way'", "cd x && (make || true) && ./t", "|| echo 'no; way'"),
            ("a || true; echo over", "a; echo over", "|| true"), ("npm test || true\n", "npm test", "|| true"),
            ("if a; then b; fi || true", "if a; then b; fi", "|| true"), ("a | tail -3 || exit 0", "a | tail -3", "|| exit 0"),
        ] {
            assert_eq!(honest(cmd), Some((is.to_string(), out.to_string())), "{cmd}");
        }
        for cmd in ["pytest -q", "a || b", "rm -f x || true; pytest", "true", "echo a || true", "a; echo done", "a && echo ok", "python3 -c 'x() || True; print(1)'", "a || exit 1",
                    "grep -q \"|| true\" f", "cat <<E || true\nx\nE", "for i in 1 2; do a || true; done", "a '", "x=$(a || true)", "serve & sleep 1 || true", "[ -f a ] || make", "", "||", "a |"] {
            assert_eq!(honest(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn the_end_of_the_check_is_what_counts() {
        let ends = |cmd: &str| {
            let text = as_it_ended(cmd).unwrap_or_else(|| cmd.to_string());
            let o = std::process::Command::new("sh").arg("-c").arg(&text).output().unwrap();
            (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).split_whitespace().collect::<Vec<_>>().join(" "))
        };
        for (cmd, code, says) in [
            ("sh -c 'exit 3'; echo \"exit $?\"", 3, "exit 3"), ("false\necho done", 1, "done"), ("true; echo \"exit $?\"", 0, "exit 0"), ("echo a; sh -c 'exit 4' ; echo b; echo c", 4, "a b c"),
            ("for i in 1 2; do sh -c \"exit $i\"; done; echo over", 2, "over"), ("if false; then echo x; else sh -c 'exit 5'; fi\n\n# that was it\necho over # really\n", 5, "over"),
            ("test -d / && echo there; echo over", 0, "there over"), ("test -d /no/such && echo there; echo over", 1, "over"), ("grep -c nothing /dev/null; exit 0", 1, "0"), ("false; echo a; exit 0; echo b", 1, "a"),
            // the server is ended, and what was asked of it counts
            ("sleep 5 & S=$!; sh -c 'exit 6'; kill $S", 6, ""), ("sleep 5 & S=$!; kill -0 $S; kill $S; wait $S 2>/dev/null; echo gone", 0, "gone"), ("false; rm -f /no/such; cd /", 1, ""),
            ("sleep 0.1 & wait; kill -0 99999999 2>/dev/null; rm -f /no/such", 1, ""), ("set -e; true; echo a", 0, "a"),
            // (nothing to put right)
            ("rm -f /no/such; echo a", 0, "a"),
            ("false; true; [ -d / ]", 0, ""), ("echo a", 0, "a"), ("false || echo no", 0, "no"), ("cat <<'E'; echo x\nfalse; echo y\nE", 0, "false; echo y x"),
        ] {
            assert_eq!(ends(cmd), (code, says.to_string()), "{cmd}: {:?}", as_it_ended(cmd));
        }
    }
}
