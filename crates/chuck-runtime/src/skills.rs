//! Skills: how-tos the agent worked out (or the user wrote), kept as plain
//! files in ~/.config/chucknorris/skills and offered in every job.

use std::path::{Path, PathBuf};

const MAX: usize = 12_000;

pub fn dir() -> PathBuf {
    chuck_store::settings::config_dir().join("skills")
}

fn valid(n: &str) -> bool {
    !n.is_empty() && n.len() <= 48 && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !n.starts_with('-')
}

/// Every skill there is: (name, what it's for).
pub fn list(dir: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().strip_suffix(".md")?.to_string();
        let text = std::fs::read_to_string(e.path()).ok()?;
        let about = text.lines().map(|l| l.trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or("").chars().take(120).collect();
        valid(&name).then_some((name, about))
    }).collect();
    v.sort();
    v
}

/// The list for the prompt ("" when there are none).
pub fn index() -> String {
    let l = list(&dir());
    if l.is_empty() {
        return String::new();
    }
    format!("SKILLS you have (```skill <name>``` reads one; do it before work it fits):\n{}",
            l.iter().take(40).map(|(n, a)| format!("- {n}: {a}")).collect::<Vec<_>>().join("\n"))
}

/// ```skill <name>``` or ```skill save <name>``` + steps. -> (ok, what the agent hears)
pub fn tool(dir: &Path, arg: &str, body: &str) -> (bool, String) {
    let w: Vec<&str> = arg.split_whitespace().collect();
    let bad = |n: &str| (false, format!("[skill: `{n}` isn't a name: lower-case letters, digits and dashes]"));
    match w[..] {
        ["save", name] => {
            if !valid(name) {
                return bad(name);
            }
            if body.trim().is_empty() || body.len() > MAX {
                return (false, format!("[skill: write the steps in the block (at most {MAX} characters), its first line saying what it's for]"));
            }
            let p = dir.join(format!("{name}.md"));
            match std::fs::create_dir_all(dir).and_then(|()| chuck_store::write_private(&p, body.trim().as_bytes())) {
                Ok(()) => (true, format!("[skill {name} saved: {}]", p.display())),
                Err(e) => (false, format!("[skill {name} not saved: {e}]")),
            }
        }
        [name] if valid(name) => match std::fs::read_to_string(dir.join(format!("{name}.md"))) {
            Ok(t) => (true, format!("SKILL {name}:\n{}", chuck_core::evidence::clip(&t, MAX))),
            Err(_) => (false, format!("[no skill called {name}. There are: {}]", list(dir).into_iter().map(|(n, _)| n).collect::<Vec<_>>().join(", "))),
        },
        [name] => bad(name),
        _ => (false, "[skill: ```skill <name>``` reads one, ```skill save <name>``` + the steps keeps one]".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skill_is_kept_found_and_never_escapes_its_folder() {
        let d = std::env::temp_dir().join(format!("chuck-skills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(tool(&d, "save fix-wifi", "# When Wi-Fi drops\n1. look at the log").0);
        assert_eq!(list(&d), vec![("fix-wifi".into(), "When Wi-Fi drops".into())]);
        assert!(tool(&d, "fix-wifi", "").1.contains("look at the log"));
        for bad in ["save ../x", "../../etc/passwd", "save A", "nope", "save x y z", ""] {
            assert!(!tool(&d, bad, "text").0, "{bad}");
        }
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
