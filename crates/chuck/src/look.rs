//! What a command prints: lines as wide as the terminal, broken between
//! words, columns that stand under each other. Into a file or another program
//! every line goes whole and plain.

use crate::edit::width;
use crate::md::fold;
use crate::term::Style;
use std::io::IsTerminal;
use std::path::Path;

pub fn style() -> Style {
    Style { color: std::io::stdout().is_terminal() && colours() }
}

/// A terminal here can show colours, and is wanted to.
pub fn colours() -> bool {
    let set = |v: &str| std::env::var_os(v).filter(|v| !v.is_empty());
    set("NO_COLOR").is_none() && set("TERM").is_none_or(|t| t != "dumb")
}

/// How wide a line may be. (Longer ones than this are hard to follow, however wide the window.)
pub fn wide() -> usize {
    if std::io::stdout().is_terminal() { crate::tty::size().0.clamp(24, 120) } else { usize::MAX }
}

/// A folder as it is called at home.
pub fn tilde(p: &Path) -> String {
    match std::env::var_os("HOME").and_then(|h| p.strip_prefix(h).ok().map(Path::to_path_buf)) {
        Some(r) if r.as_os_str().is_empty() => "~".into(),
        Some(r) => format!("~/{}", r.display()),
        None => p.display().to_string(),
    }
}

/// A folder in a command that can be copied.
pub fn typed(p: &Path) -> String {
    let (t, plain) = (tilde(p), |c: char| c.is_alphanumeric() || "/._-+~".contains(c));
    if t.chars().all(plain) { t } else { format!("'{}'", p.display().to_string().replace('\'', "'\\''")) }
}

/// A diff, on the screen: which file, where in it, what went and what came. Into a file or another program it goes as it is, for
/// `git apply`.
pub fn say_diff(d: &str) {
    use std::io::Write;
    let text = if std::io::stdout().is_terminal() { told(d, &style()) } else { d.to_string() };
    // (whoever reads it may have seen enough: `| head`)
    let _ = std::io::stdout().write_all(text.as_bytes());
}

fn told(d: &str, st: &Style) -> String {
    // (what a file holds steers no terminal)
    let tame = |l: &str| l.replace('\t', "    ").chars().map(|c| match c {
        '\u{7f}'..='\u{9f}' => '\u{2421}',
        c if c.is_control() => char::from_u32(0x2400 + c as u32).unwrap_or(' '),
        c => c,
    }).collect::<String>();
    let mut out = String::new();
    let (mut name, mut is) = (String::new(), "");
    let mut inside = false;
    let head = |out: &mut String, name: &mut String, is: &str| if !name.is_empty() {
        out.push_str(&format!("{}{}\n", st.bold(&tame(&std::mem::take(name))), if is.is_empty() { String::new() } else { st.dim(is) }));
    };
    for l in d.lines() {
        if let Some(both) = l.strip_prefix("diff --git ") {
            head(&mut out, &mut name, is);
            if !out.is_empty() {
                out.push('\n');
            }
            // (both names are the same)
            let half = both.get(both.len() / 2 + 1..).unwrap_or(both).trim_matches('"');
            (name, is, inside) = (half.strip_prefix("b/").unwrap_or(half).to_string(), "", false);
            continue;
        }
        if let Some(at) = l.strip_prefix("@@ ") {
            head(&mut out, &mut name, is);
            inside = true;
            // (a whole file: no need to say where in it)
            if matches!(is, "  new" | "  deleted") {
                continue;
            }
            let from = at.split(" +").nth(1).map_or("", |t| t.split([',', ' ']).next().unwrap_or(""));
            let near = at.split_once(" @@").map_or("", |t| t.1.trim());
            out.push_str(&format!("{}\n", st.dim(&tame(&format!("  line {from}{}{near}", if near.is_empty() { "" } else { " · " })))));
            continue;
        }
        if !inside {
            is = match l {
                l if l.starts_with("new file") => "  new",
                l if l.starts_with("deleted file") => "  deleted",
                l if l.starts_with("new mode") => "  other rights",
                l if l.starts_with("Binary files") => match is { "  new" => "  new, not text", "  deleted" => "  deleted, not text", _ => "  not text" },
                _ => is,
            };
            continue;
        }
        let l = tame(l);
        out.push_str(&match l.chars().next() {
            Some('+') => st.good(&l),
            Some('-') => st.bad(&l),
            Some('\\') => st.dim("  (no new line at its end)"),
            _ => l,
        });
        out.push('\n');
    }
    head(&mut out, &mut name, is);
    out
}

pub fn say(text: &str) {
    println!("{}", fold(text, wide()));
}

/// `left`, and what is said about it from column `at` on, also when it takes more lines.
pub fn row(left: &str, right: &str, at: usize, wide: usize) -> String {
    if right.is_empty() {
        return left.to_string();
    }
    // (a narrow terminal has no room for two columns: it stands under it)
    let narrow = wide.saturating_sub(at) < 28;
    let at = if narrow { left.len() - left.trim_start_matches(' ').len() + 4 } else { at };
    let mut o = left.to_string();
    for (i, l) in fold(right, wide.saturating_sub(at).max(12)).lines().enumerate() {
        let has = if i == 0 && !narrow { width(left) } else { usize::MAX };
        if has < at {
            o.push_str(&" ".repeat(at - has));
        } else {
            o.push('\n');
            o.push_str(&" ".repeat(at));
        }
        o.push_str(l);
    }
    o
}

/// Rows whose second column begins where the longest of the first ends (one
/// that is much longer than the others has a line to itself).
pub fn rows(all: &[(String, String)], wide: usize) -> String {
    let at = all.iter().map(|r| width(&r.0)).filter(|n| *n <= 34).max().unwrap_or(0) + 2;
    all.iter().map(|(l, r)| row(l, r, at, wide)).collect::<Vec<_>>().join("\n")
}

/// A page of help. As it is written: `HEADING (a remark)`, and rows of a
/// command, two spaces or more, and what it is for.
pub fn help(text: &str, at: usize, wide: usize, st: &Style) -> String {
    text.lines().map(|l| {
        let bare = l.trim_start_matches(' ');
        let ahead = l.len() - bare.len();
        if ahead == 0 {
            let (head, remark) = bare.split_once(" (").map_or((bare, String::new()), |(h, r)| (h, format!(" ({r}")));
            let heading = !head.is_empty() && head.chars().all(|c| c.is_uppercase() || matches!(c, ' ' | ','));
            return if heading { format!("{}{}", st.bold(head), st.dim(&remark)) } else { fold(l, wide) };
        }
        let Some((what, about)) = bare.split_once("  ") else { return if bare.starts_with("chuck ") { format!("{}{}", " ".repeat(ahead), named(bare, st)) } else { fold(l, wide) } };
        row(&format!("{}{}", " ".repeat(ahead), named(what, st)), about.trim_start(), at, wide)
    }).collect::<Vec<_>>().join("\n")
}

/// A command as it is typed: its own words stand out from what you put in.
fn named(what: &str, st: &Style) -> String {
    let own: usize = what.split_inclusive(' ').take_while(|w| w.trim_end_matches([' ', ',']).chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '/'))).map(str::len).sum();
    let (own, rest) = what.split_at(own);
    let gap = own.len() - own.trim_end().len();
    format!("{}{}{rest}", st.accent(own.trim_end()), " ".repeat(gap))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_stand_under_each_other_at_any_width() {
        let r = |l: &str, r: &str| (l.to_string(), r.to_string());
        let t = [r("Disk", "nearly full, 2 GB of 512 GB are free"), r("Memory", "fine"), r("a name that is much longer than all of the others", "fine too")];
        assert_eq!(rows(&t, usize::MAX), "Disk    nearly full, 2 GB of 512 GB are free\nMemory  fine\na name that is much longer than all of the others\n        fine too");
        assert_eq!(rows(&t[..2], 38), "Disk    nearly full, 2 GB of 512 GB\n        are free\nMemory  fine");
        assert_eq!(rows(&t[..2], 26), "Disk\n    nearly full, 2 GB of\n    512 GB are free\nMemory\n    fine");
        // painted, it stands where it stood
        let st = Style { color: true };
        assert_eq!(width(rows(&[(st.good("Disk"), "x".into()), r("Memory", "y")], 80).lines().next().unwrap()), "Disk    x".len());
    }

    #[test]
    fn a_folder_in_a_command() {
        let home = std::env::var("HOME").unwrap();
        assert_eq!((typed(&Path::new(&home).join("code/shop")), typed(Path::new(&home))), ("~/code/shop".into(), "~".into()));
        assert_eq!(typed(Path::new("/mnt/My Disk/it's")), r"'/mnt/My Disk/it'\''s'");
    }

    #[test]
    fn a_page_of_help() {
        let page = "Two words about it.\n\nJOBS (here)\n  chuck run [options] \"what\"\n    -v, --verbose   show it all\n  chuck ask WORDS   an answer; nothing is changed";
        let plain = help(page, 22, 60, &Style { color: false });
        assert_eq!(plain, "Two words about it.\n\nJOBS (here)\n  chuck run [options] \"what\"\n    -v, --verbose     show it all\n  chuck ask WORDS     an answer; nothing is changed");
        let st = Style { color: true };
        let painted = help(page, 22, 60, &st);
        assert!(painted.contains(&format!("  {} WORDS", st.accent("chuck ask"))) && painted.contains(&st.accent("-v, --verbose")) && painted.contains(&st.bold("JOBS")), "{painted}");
        for (a, b) in plain.lines().zip(painted.lines()) {
            assert_eq!(width(a), width(b));
        }
        assert!(help(page, 22, 30, &st).lines().all(|l| width(l) <= 30));
    }

    #[test]
    fn a_diff_as_a_person_reads_it() {
        let d = "diff --git a/src/a b.rs b/src/a b.rs\nindex 1..2 100644\n--- a/src/a b.rs\n+++ b/src/a b.rs\n@@ -1,2 +12,3 @@ fn main() {\n one\n--- a/two\n+\ttwo \u{1b}[31mred\n\\ No newline at end of file\n\
                 diff --git a/new.txt b/new.txt\nnew file mode 100644\nindex 0..1\n--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+hi\n\
                 diff --git a/x.png b/x.png\ndeleted file mode 100644\nindex 1..0\nBinary files a/x.png and /dev/null differ\n\
                 diff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\n";
        assert_eq!(told(d, &Style { color: false }), "src/a b.rs\n  line 12 · fn main() {\n one\n--- a/two\n+    two ␛[31mred\n  (no new line at its end)\n\nnew.txt  new\n+hi\n\n\
                   x.png  deleted, not text\n\nrun.sh  other rights\n");
        assert!(told(d, &Style { color: true }).contains("\x1b[38;5;203m--- a/two\x1b[0m"));
        assert_eq!(told("", &Style { color: true }), "");
    }
}
