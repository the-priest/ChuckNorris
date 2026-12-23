//! Which way the columns of a table lean: as it was asked for, and numbers
//! to the right, where they can be compared.

use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lean {
    #[default]
    Left,
    Middle,
    Right,
}

/// A number as tables have them: `1,055.67`, `$90`, `-3.5 %`, `~7 GB`, `120 km/h`.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(
    r"^[~≈<>≤≥±]?\s*[+\-−–]?\s*(?:[$€£¥₹]|[A-Z]{3}\s)?\s*[+\-−–]?\d[\d.,'’\u{202f}\u{a0} ]*(?:\s*(?:%|‰|°[CF]?|[$€£¥₹]|\p{L}{1,3}(?:/\p{L}{1,3})?))?$").unwrap());

/// `rule` is the line under the head (`---`, `:-:`, `--:`), cell by cell, and
/// `rows` what stands below it, as it was written.
pub fn leans(rule: &[String], rows: &[Vec<String>]) -> Vec<Lean> {
    rule.iter().enumerate().map(|(c, r)| match (r.starts_with(':'), r.ends_with(':')) {
        (true, true) => Lean::Middle,
        (false, true) => Lean::Right,
        (true, false) => Lean::Left,
        // (the first column says what a row is about, also when that is a year)
        (false, false) if c == 0 => Lean::Left,
        (false, false) => {
            let mut some = false;
            let all = rows.iter().filter_map(|r| r.get(c)).all(|v| {
                let v = v.trim_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '_' | '`'));
                let none = matches!(v, "" | "-" | "–" | "—" | "?" | "n/a" | "N/A");
                some |= !none;
                none || NUMBER.is_match(v)
            });
            if some && all { Lean::Right } else { Lean::Left }
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stand_under_each_other_and_words_dont() {
        let v = |s: &str| s.split('|').map(String::from).collect::<Vec<_>>();
        let of = |rule: &str, rows: &[&str]| leans(&v(rule), &rows.iter().map(|r| v(r)).collect::<Vec<_>>());
        use Lean::*;
        assert_eq!(of("---|---|:-:|--:|:--", &["2025|1|2|3|4"]), [Left, Right, Middle, Right, Left]);
        for n in ["1,055.67", "$90", "**$1,055.67**", "-3.5 %", "~7 GB", "120 km/h", "€ 12", "12 €", "USD 5", "1 000 000", "+4", "21 °C", "9B", "−2"] {
            assert_eq!(of("-|-", &[&format!("a|{n}"), "b|—"]), [Left, Right], "{n}");
        }
        for w in ["3.3–4.0GB", "2026-12-23", "10:30", "v1.2", "3 of 4", "yes", "4 people", "1st place"] {
            assert_eq!(of("-|-", &["a|7", &format!("b|{w}")]), [Left, Left], "{w}");
        }
        assert_eq!(of("-|-", &["a|", "b|-"]), [Left, Left], "nothing in it");
        assert_eq!(of("-|-", &[]), [Left, Left]);
    }
}
