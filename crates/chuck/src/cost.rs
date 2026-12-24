//! `chuck cost`: what was spent, day by day, and the limits nothing goes past.

use crate::look;
use chuck_model::pricing::fmt_usd;
use chuck_store::{ledger, Settings, Spend};

const DAYS: usize = 14;

/// A limit: what it is called, its setting, what it is before anyone sets it, and the most and least it can be.
type Limit = (&'static str, &'static str, &'static str, f64, (f64, f64));
const LIMITS: [Limit; 3] = [
    ("job", "One job", "fleet_job_usd", 2.0, (0.01, 1000.0)),
    ("day", "A day", "budget_day_usd", 0.0, (0.0, 100_000.0)),
    ("month", "A month", "budget_month_usd", 0.0, (0.0, 1_000_000.0)),
];

pub fn limit(name: &str) -> Option<&'static Limit> {
    LIMITS.iter().find(|l| l.0 == name.trim_start_matches('-'))
}

/// A bar of up to `wide` places, as long as `part` of the longest.
fn bar(part: f64, wide: usize) -> String {
    let eighths = (part.clamp(0.0, 1.0) * wide as f64 * 8.0).round() as usize;
    // (what cost anything at all is seen)
    let eighths = if part > 0.0 { eighths.max(1) } else { 0 };
    "█".repeat(eighths / 8) + ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"][eighths % 8]
}

fn drawn(days: &[(i64, f64)], wide: usize, st: &crate::term::Style) -> String {
    let most = days.iter().map(|d| d.1).fold(0.0, f64::max);
    days.iter().map(|(t, usd)| {
        let b = bar(if most > 0.0 { usd / most } else { 0.0 }, wide.saturating_sub(24).clamp(8, 40));
        format!("  {:<11} {:>8}  {}", ledger::day(*t), if *usd > 0.0 { fmt_usd(*usd) } else { "·".into() }, st.accent(&b)).trim_end().to_string()
    }).collect::<Vec<_>>().join("\n")
}

fn limits(s: &Settings) -> String {
    LIMITS.iter().map(|(_, name, key, def, (lo, hi))| {
        let v = s.num(key, *def, *lo, *hi);
        if v > 0.0 { format!("{} {}", name.to_lowercase(), fmt_usd(v)) } else { format!("none for {}", name.to_lowercase()) }
    }).collect::<Vec<_>>().join(", ")
}

/// `chuck cost [job|day|month AMOUNT|off]`
pub fn cmd(args: &[String]) -> Result<(), String> {
    const HOW: &str = "chuck cost shows what was spent; chuck cost day 2 stops at $2 a day (or month, or job); chuck cost day off";
    let mut s = Settings::load();
    let st = look::style();
    if let Some(which) = args.first() {
        let (_, name, key, _, (lo, hi)) = limit(which).ok_or(HOW)?;
        let to = args.get(1).map(|a| a.trim_start_matches('$').replace(',', ".")).ok_or(HOW)?;
        let v = match to.as_str() {
            "off" | "none" | "no" if *lo > 0.0 => return Err(format!("one job always has a limit (up to {}); it stops there, asks, and goes on when you say so", fmt_usd(*hi))),
            "off" | "none" | "no" => 0.0,
            n => n.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).ok_or(HOW)?,
        };
        if v > *hi || v < *lo {
            return Err(format!("that can be from {} to {}", fmt_usd(*lo), fmt_usd(*hi)));
        }
        s.set(key, v.into());
        s.save().map_err(|e| format!("it couldn't be saved: {e}"))?;
        look::say(&if v > 0.0 { format!("{name} may cost {} from now on. Chuck stops there and says so.", fmt_usd(v)) } else { format!("{name} has no limit now.") });
        return Ok(());
    }
    let spend = Spend::at(&Spend::default_path());
    let now = chuck_sandbox::now_secs();
    let days = spend.last(DAYS, now);
    if days.iter().all(|d| d.1 <= 0.0) {
        look::say(&format!("Nothing was spent in the last {DAYS} days."));
    } else {
        println!("{}\n", drawn(&days, look::wide(), &st));
    }
    look::say(&format!("Today {}, this month {}.", fmt_usd(spend.today(now)), fmt_usd(spend.month(now))));
    look::say(&st.dim(&format!("Limits: {}. chuck cost day 2 changes one, chuck cost day off takes it away.", limits(&s))));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars() {
        assert_eq!([0.0, 0.0001, 0.5, 0.52, 1.0, 7.0].map(|p| bar(p, 8)), ["", "▏", "████", "████▏", "████████", "████████"]);
        let t = 1_800_000_000;
        let l = drawn(&[(t - 86_400, 0.0), (t, 1.25)], 32, &crate::term::Style { color: false });
        let l: Vec<&str> = l.lines().collect();
        assert!(l[0].ends_with("Jan         ·") && l[1].ends_with("Jan     $1.25  ████████"), "{l:#?}");
    }
}
