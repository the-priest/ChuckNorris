//! The functions a sheet uses beyond sums, and how a file has to spell the
//! newer ones: Excel shows `#NAME?` for an `XLOOKUP` that isn't kept as
//! `_xlfn.XLOOKUP`.

use crate::formula::{meets, num, order, text, Arg, Value};

/// Functions that came after the file format did.
const NEWER: &str = " ACOT ACOTH AGGREGATE ARABIC ARRAYTOTEXT BASE BETA.DIST BETA.INV BINOM.DIST BINOM.DIST.RANGE BINOM.INV BITAND BITLSHIFT BITOR BITRSHIFT BITXOR \
    BYCOL BYROW CEILING.MATH CEILING.PRECISE CHISQ.DIST CHISQ.DIST.RT CHISQ.INV CHISQ.INV.RT CHISQ.TEST CHOOSECOLS CHOOSEROWS COMBINA CONCAT CONFIDENCE.NORM CONFIDENCE.T COT COTH \
    COVARIANCE.P COVARIANCE.S CSC CSCH DAYS DECIMAL DROP ENCODEURL ERF.PRECISE ERFC.PRECISE EXPAND EXPON.DIST F.DIST F.DIST.RT F.INV F.INV.RT F.TEST FILTER FILTERXML FLOOR.MATH \
    FLOOR.PRECISE FORECAST.ETS FORECAST.LINEAR FORMULATEXT GAMMA GAMMA.DIST GAMMA.INV GAUSS GROUPBY HSTACK HYPGEOM.DIST IFNA IFS IMAGE ISFORMULA ISOMITTED ISOWEEKNUM LAMBDA LET \
    LOGNORM.DIST LOGNORM.INV MAKEARRAY MAP MAXIFS MINIFS MODE.MULT MODE.SNGL MUNIT NEGBINOM.DIST NORM.DIST NORM.INV NORM.S.DIST NORM.S.INV NUMBERVALUE PDURATION PERCENTILE.EXC \
    PERCENTILE.INC PERCENTOF PERCENTRANK.EXC PERCENTRANK.INC PERMUTATIONA PHI PIVOTBY POISSON.DIST QUARTILE.EXC QUARTILE.INC RANDARRAY RANK.AVG RANK.EQ REDUCE REGEXEXTRACT \
    REGEXREPLACE REGEXTEST RRI SCAN SEC SECH SEQUENCE SHEET SHEETS SKEW.P SORT SORTBY STDEV.P STDEV.S SWITCH T.DIST T.DIST.2T T.DIST.RT T.INV T.INV.2T T.TEST TAKE TEXTAFTER \
    TEXTBEFORE TEXTJOIN TEXTSPLIT TOCOL TOROW UNICHAR UNICODE UNIQUE VALUETOTEXT VAR.P VAR.S VSTACK WEBSERVICE WEIBULL.DIST WRAPCOLS WRAPROWS XLOOKUP XMATCH XOR Z.TEST ";

/// Those whose answer runs on into the cells beside and below.
const SPILL: &str = " BYCOL BYROW CHOOSECOLS CHOOSEROWS DROP EXPAND FILTER GROUPBY HSTACK MAKEARRAY MAP PIVOTBY RANDARRAY SCAN SEQUENCE SORT SORTBY TAKE TEXTSPLIT TOCOL TOROW UNIQUE \
    VSTACK WRAPCOLS WRAPROWS ";

/// A formula with each function's name (outside of texts) as `f` has it.
fn named(formula: &str, mut f: impl FnMut(&str) -> String) -> String {
    let (mut out, mut rest) = (String::new(), formula.trim_start_matches('='));
    while let Some(c) = rest.chars().next() {
        let n = if c == '"' || c == '\'' {
            rest[1..].find(c).map_or(rest.len(), |n| n + 2)
        } else {
            rest.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.'))).unwrap_or(rest.len())
        };
        let (word, then) = rest.split_at(if n == 0 { c.len_utf8() } else { n });
        out.push_str(&if then.starts_with('(') && word.starts_with(|c: char| c.is_alphabetic() || c == '_') { f(word) } else { word.to_string() });
        rest = then;
    }
    out
}

fn among(list: &str, word: &str) -> bool {
    list.contains(&format!(" {} ", word.to_uppercase()))
}

/// As the file keeps it.
pub fn stored(formula: &str) -> String {
    named(formula, |w| match w.to_uppercase().as_str() {
        n @ ("FILTER" | "SORT") => format!("_xlfn._xlws.{n}"),
        n if among(NEWER, n) => format!("_xlfn.{n}"),
        _ => w.to_string(),
    })
}

/// As one types it.
pub fn plain(formula: &str) -> String {
    named(formula, |w| w.trim_start_matches("_xlfn.").trim_start_matches("_xlws.").to_string())
}

/// Its answer may fill more than its own cell.
pub fn spills(formula: &str) -> bool {
    let mut any = false;
    // (inside a sum or a count it doesn't)
    let outer = formula.trim_start_matches('=').trim_start();
    named(&outer[..outer.find('(').map_or(0, |i| i + 1)], |w| {
        any |= among(SPILL, w);
        String::new()
    });
    any
}

fn month_end(y: i64, m: i64) -> f64 {
    crate::serial(y, m + 1, 1) - 1.0
}

/// A number as `TEXT` writes it; None for a form it doesn't know.
fn formed(v: f64, form: &str) -> Option<String> {
    let low = form.to_lowercase();
    if low.contains('y') || low.contains('d') || low.contains("mm") && !low.contains(['0', '#']) {
        if low.contains(['h', 's']) {
            return None;
        }
        const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        const DAYS: [&str; 7] = ["Saturday", "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday"];
        let (y, m, d) = crate::civil(v);
        let (month, day) = (MONTHS[(m - 1).clamp(0, 11) as usize], DAYS[crate::whole(v).rem_euclid(7) as usize]);
        let (mut out, mut rest) = (String::new(), form);
        while let Some(c) = rest.chars().next() {
            let n = rest.chars().take_while(|x| x.eq_ignore_ascii_case(&c)).count();
            let take = match (c.to_ascii_lowercase(), n) {
                ('y', 3..) => y.to_string(),
                ('y', _) => format!("{:02}", y % 100),
                ('m', 1) => m.to_string(),
                ('m', 2) => format!("{m:02}"),
                ('m', 3) => month[..3].into(),
                ('m', _) => month.into(),
                ('d', 1) => d.to_string(),
                ('d', 2) => format!("{d:02}"),
                ('d', 3) => day[..3].into(),
                ('d', _) => day.into(),
                ('"' | '\\', _) => String::new(),
                _ => c.to_string().repeat(n),
            };
            out.push_str(&take);
            rest = &rest[c.len_utf8() * n..];
        }
        return Some(out);
    }
    let first = form.split(';').next().unwrap_or("");
    let from = first.find(['0', '#'])?;
    let to = first.rfind(['0', '#'])? + 1;
    let (body, clean) = (&first[from..to], |s: &str| s.replace(['"', '\\'], ""));
    if !body.chars().all(|c| matches!(c, '0' | '#' | ',' | '.')) {
        return None;
    }
    let v = if first.contains('%') { v * 100.0 } else { v };
    let (whole, part) = body.split_once('.').unwrap_or((body, ""));
    let s = format!("{:.*}", part.len(), crate::formula::round(v.abs(), part.len() as f64, 'n'));
    let (a, b) = s.split_once('.').unwrap_or((&s, ""));
    let mut a = format!("{a:0>w$}", w = whole.matches('0').count());
    if whole.contains(',') {
        let n = a.len();
        a = a.chars().enumerate().flat_map(|(i, c)| ((n - i) % 3 == 0 && i > 0).then_some(',').into_iter().chain([c])).collect();
    }
    let keep = part.matches('0').count();
    let mut b = b.to_string();
    while b.len() > keep && b.ends_with('0') {
        b.pop();
    }
    let dot = if b.is_empty() { "" } else { "." };
    Some(format!("{}{}{a}{dot}{b}{}", if v < 0.0 { "-" } else { "" }, clean(&first[..from]), clean(&first[to..])))
}

/// What `name(args)` comes to; None for one it doesn't know.
pub(crate) fn call(name: &str, args: &[Arg]) -> Option<Value> {
    let list = |i: usize| args.get(i).map(Arg::all).unwrap_or_default();
    let one = |i: usize| list(i).into_iter().next().unwrap_or(Value::Empty);
    let has = |i: usize| args.get(i).is_some_and(|a| !matches!(a, Arg::One(Value::Empty)));
    let truth = |v: &Value| num(v).is_ok_and(|n| n != 0.0);
    let na = Value::Err("#N/A");
    // those that choose among their arguments: what isn't chosen may well be an error
    match name {
        "IFNA" => return Some(if one(0) == na { one(1) } else { one(0) }),
        "ISNA" => return Some(Value::Bool(one(0) == na)),
        "ISERR" => return Some(Value::Bool(matches!(one(0), Value::Err(e) if e != "#N/A"))),
        "ISNUMBER" => return Some(Value::Bool(matches!(one(0), Value::Num(_)))),
        "ISTEXT" => return Some(Value::Bool(matches!(one(0), Value::Text(_)))),
        "IFS" => {
            for i in (0..args.len()).step_by(2) {
                match one(i) {
                    e @ Value::Err(_) => return Some(e),
                    v if truth(&v) => return Some(one(i + 1)),
                    _ => {}
                }
            }
            return Some(na);
        }
        "SWITCH" => {
            let v = one(0);
            let hit = (1..args.len().saturating_sub(1)).step_by(2).find(|i| order(&v, &one(*i)).is_eq()).map(|i| one(i + 1));
            return Some(hit.unwrap_or_else(|| if args.len().is_multiple_of(2) { one(args.len() - 1) } else { na }));
        }
        "CHOOSE" => {
            let k = num(&one(0)).unwrap_or(0.0) as usize;
            return Some(if k == 0 || k >= args.len() { Value::Err("#VALUE!") } else { one(k) });
        }
        _ => {}
    }
    if let Some(e) = args.iter().flat_map(Arg::all).find(|v| matches!(v, Value::Err(_))) {
        return Some(e);
    }
    // a number is asked for and words stand there
    let mut wrong = false;
    let mut n = |i: usize, or: f64| if has(i) { num(&one(i)).unwrap_or_else(|_| { wrong = true; or }) } else { or };
    let numbers = |i: usize| -> Vec<f64> { list(i).iter().filter_map(|v| if let Value::Num(n) = v { Some(*n) } else { None }).collect() };
    let every = || -> Vec<f64> { (0..args.len()).flat_map(numbers).collect() };
    let word = |i: usize| text(&one(i));
    let spread = |v: &[f64], less: f64| {
        let m = v.iter().sum::<f64>() / v.len() as f64;
        let s = v.iter().map(|x| (x - m).powi(2)).sum::<f64>();
        (v.len() as f64 > less).then(|| s / (v.len() as f64 - less))
    };
    // the first of (range, want) pairs from `from` on: which places meet them all
    let places = |from: usize| -> Vec<usize> {
        let pairs: Vec<(Vec<Value>, Value)> = (from..args.len()).step_by(2).map(|i| (list(i), one(i + 1))).collect();
        (0..pairs.first().map_or(0, |p| p.0.len())).filter(|i| pairs.iter().all(|(v, w)| v.get(*i).is_some_and(|v| meets(v, w)))).collect()
    };
    let r = match name {
        "TODAY" => Value::Num(crate::here().floor()),
        "NOW" => Value::Num(crate::here()),
        "PI" => Value::Num(std::f64::consts::PI),
        "POWER" => Value::Num(n(0, 0.0).powf(n(1, 0.0))),
        "EXP" => Value::Num(n(0, 0.0).exp()),
        "SIGN" => { let v = n(0, 0.0); Value::Num(if v == 0.0 { 0.0 } else { v.signum() }) }
        "LN" | "LOG10" | "LOG" => {
            let (v, base) = (n(0, 0.0), match name { "LN" => std::f64::consts::E, "LOG10" => 10.0, _ => n(1, 10.0) });
            if v <= 0.0 { Value::Err("#NUM!") } else if name == "LOG10" || base == 10.0 { Value::Num(v.log10()) } else { Value::Num(v.ln() / base.ln()) }
        }
        "CEILING" | "FLOOR" | "MROUND" | "CEILING.MATH" | "FLOOR.MATH" => {
            let (v, step) = (n(0, 0.0), n(1, 1.0));
            if step == 0.0 {
                Value::Num(0.0)
            } else {
                let k = (v / step * 1e9).round() / 1e9;
                Value::Num(step * match &name[..1] { "C" => k.ceil(), "F" => k.floor(), _ => k.round() })
            }
        }
        "LARGE" | "SMALL" => {
            let (mut v, k) = (numbers(0), n(1, 1.0) as usize);
            v.sort_by(f64::total_cmp);
            if name == "LARGE" { v.reverse(); }
            k.checked_sub(1).and_then(|k| v.get(k)).map_or(Value::Err("#NUM!"), |v| Value::Num(*v))
        }
        "RANK" | "RANK.EQ" => {
            let (v, all, up) = (n(0, 0.0), numbers(1), n(2, 0.0) != 0.0);
            if all.contains(&v) { Value::Num(1.0 + all.iter().filter(|x| if up { **x < v } else { **x > v }).count() as f64) } else { na }
        }
        "STDEV" | "STDEV.S" | "VAR" | "VAR.S" | "STDEV.P" | "STDEVP" | "VAR.P" | "VARP" => {
            match spread(&every(), !name.ends_with('P') as u8 as f64) {
                Some(v) => Value::Num(if name.starts_with('S') { v.sqrt() } else { v }),
                None => Value::Err("#DIV/0!"),
            }
        }
        "PERCENTILE" | "PERCENTILE.INC" | "QUARTILE" | "QUARTILE.INC" => {
            let (mut v, k) = (numbers(0), n(1, 0.0) / if name.starts_with('Q') { 4.0 } else { 1.0 });
            v.sort_by(f64::total_cmp);
            if v.is_empty() || !(0.0..=1.0).contains(&k) {
                Value::Err("#NUM!")
            } else {
                let at = k * (v.len() - 1) as f64;
                let (a, b) = (v[at.floor() as usize], v[at.ceil() as usize]);
                Value::Num(a + (b - a) * at.fract())
            }
        }
        "AVERAGEIFS" | "MAXIFS" | "MINIFS" => {
            let from = list(0);
            let v: Vec<f64> = places(1).into_iter().filter_map(|i| if let Some(Value::Num(n)) = from.get(i) { Some(*n) } else { None }).collect();
            match name {
                "AVERAGEIFS" => if v.is_empty() { Value::Err("#DIV/0!") } else { Value::Num(v.iter().sum::<f64>() / v.len() as f64) },
                "MAXIFS" => Value::Num(v.into_iter().reduce(f64::max).unwrap_or(0.0)),
                _ => Value::Num(v.into_iter().reduce(f64::min).unwrap_or(0.0)),
            }
        }
        // (exact matches; the approximate kinds are left for the spreadsheet)
        "MATCH" | "XMATCH" => {
            let kind = n(2, if name == "MATCH" { 1.0 } else { 0.0 });
            let (want, v) = (one(0), list(1));
            if kind == 0.0 { v.iter().position(|x| same(x, &want)).map_or(na, |i| Value::Num(i as f64 + 1.0)) }
                else if kind == 1.0 && name == "MATCH" { v.iter().enumerate().take_while(|(_, x)| **x == Value::Empty || order(x, &want).is_le()).filter(|(_, x)| **x != Value::Empty).last().map_or(na, |(i, _)| Value::Num(i as f64 + 1.0)) }
                else { return None }
        }
        "XLOOKUP" => {
            if n(4, 0.0) != 0.0 || n(5, 1.0) != 1.0 {
                return None;
            }
            let (want, v, from) = (one(0), list(1), list(2));
            if from.len() != v.len() {
                return None;
            }
            v.iter().position(|x| same(x, &want)).map_or_else(|| if args.len() > 3 { one(3) } else { na }, |i| from[i].clone())
        }
        "INDEX" => {
            let Some(Arg::Many(v, w)) = args.first() else { return None };
            let (mut r, mut c) = (n(1, 0.0) as usize, n(2, 0.0) as usize);
            // (one row or one column: a single number counts along it)
            if args.len() == 2 && v.len() == *w { (r, c) = (1, r); }
            if c == 0 && *w == 1 { c = 1; }
            if r == 0 && v.len() == *w { r = 1; }
            if r == 0 || c == 0 { return None; }
            if c > *w || r > v.len() / w { Value::Err("#REF!") } else { v[(r - 1) * w + c - 1].clone() }
        }
        "HLOOKUP" if args.len() > 3 && !truth(&one(3)) => {
            let Some(Arg::Many(v, w)) = args.get(1) else { return None };
            let (want, row) = (one(0), n(2, 1.0) as usize);
            if row == 0 || row > v.len() / w { Value::Err("#REF!") }
                else { v[..*w].iter().position(|x| same(x, &want)).map_or(na, |i| v[(row - 1) * w + i].clone()) }
        }
        "TEXTJOIN" => {
            let (by, skip) = (word(0), truth(&one(1)));
            Value::Text((2..args.len()).flat_map(list).map(|v| text(&v)).filter(|t| !skip || !t.is_empty()).collect::<Vec<_>>().join(&by))
        }
        "MID" => { let (from, len) = (n(1, 1.0) as usize, n(2, 0.0) as usize); Value::Text(word(0).chars().skip(from.saturating_sub(1)).take(len).collect()) }
        "FIND" | "SEARCH" => {
            let low = |s: String| if name == "SEARCH" { s.to_lowercase() } else { s };
            let (what, t, skip) = (low(word(0)), low(word(1)), (n(2, 1.0) as usize).saturating_sub(1));
            if what.contains(['*', '?']) && name == "SEARCH" {
                return None;
            }
            let from: String = t.chars().skip(skip).collect();
            from.find(&what).map_or(Value::Err("#VALUE!"), |i| Value::Num((from[..i].chars().count() + skip + 1) as f64))
        }
        "SUBSTITUTE" => {
            let (t, old, new) = (word(0), word(1), word(2));
            if old.is_empty() { Value::Text(t) }
                else if has(3) {
                    let k = n(3, 1.0) as usize;
                    Value::Text(match t.match_indices(&old).nth(k.saturating_sub(1)) { Some((i, _)) => format!("{}{new}{}", &t[..i], &t[i + old.len()..]), None => t })
                } else { Value::Text(t.replace(&old, &new)) }
        }
        "PROPER" => {
            let mut up = true;
            Value::Text(word(0).chars().map(|c| {
                let r = if up { c.to_uppercase().collect::<String>() } else { c.to_lowercase().collect() };
                up = !c.is_alphabetic();
                r
            }).collect())
        }
        "REPT" => {
            let (t, k) = (word(0), n(1, 0.0));
            if k < 0.0 || k.floor() * t.encode_utf16().count() as f64 > 32767.0 { Value::Err("#VALUE!") } else { Value::Text(t.repeat(k as usize)) }
        }
        "EXACT" => Value::Bool(word(0) == word(1)),
        "VALUE" => word(0).trim().parse().map(Value::Num).ok()?,
        "TEXT" => match num(&one(0)) { Ok(v) => Value::Text(formed(v, &word(1))?), Err(_) => one(0) },
        "DAYS" => Value::Num(n(0, 0.0).floor() - n(1, 0.0).floor()),
        "EDATE" | "EOMONTH" => {
            let ((y, m, d), by) = (crate::civil(n(0, 0.0)), crate::whole(n(1, 0.0).trunc()));
            let last = month_end(y, m + by);
            Value::Num(if name == "EOMONTH" { last } else { last.min(crate::serial(y, m + by, d)) })
        }
        "DATEDIF" => {
            let (a, b) = (n(0, 0.0).floor(), n(1, 0.0).floor());
            let ((y, m, d), (y2, m2, d2)) = (crate::civil(a), crate::civil(b));
            let months = (y2 - y) * 12 + m2 - m - (d2 < d) as i64;
            match word(2).to_uppercase().as_str() {
                _ if b < a => Value::Err("#NUM!"),
                "D" => Value::Num(b - a),
                "M" => Value::Num(months as f64),
                "Y" => Value::Num((months / 12) as f64),
                "YM" => Value::Num((months % 12) as f64),
                _ => return None,
            }
        }
        "WEEKDAY" => {
            let day = (crate::whole(n(0, 0.0)) - 1).rem_euclid(7); // 0: Sunday
            match n(1, 1.0) as i64 { 1 => Value::Num(day as f64 + 1.0), 2 => Value::Num((day + 6).rem_euclid(7) as f64 + 1.0), 3 => Value::Num((day + 6).rem_euclid(7) as f64), _ => return None }
        }
        "ISOWEEKNUM" => {
            let v = n(0, 0.0).floor();
            // the week is that of its Thursday
            let thursday = v - (crate::whole(v) - 2).rem_euclid(7) as f64 + 3.0;
            Value::Num(((thursday - crate::serial(crate::civil(thursday).0, 1, 1)) / 7.0).floor() + 1.0)
        }
        "NETWORKDAYS" | "WORKDAY" => {
            let (a, b, off) = (n(0, 0.0).floor(), n(1, 0.0).floor(), numbers(2));
            let works = |d: f64| (crate::whole(d) - 2).rem_euclid(7) < 5 && !off.iter().any(|o| o.floor() == d);
            if b.abs() > 100_000.0 && name == "WORKDAY" || a.abs() > 1e7 || name == "NETWORKDAYS" && (b - a).abs() > 100_000.0 {
                return None;
            }
            if name == "NETWORKDAYS" {
                let (lo, hi) = (a.min(b) as i64, a.max(b) as i64);
                Value::Num((lo..=hi).filter(|d| works(*d as f64)).count() as f64 * if b < a { -1.0 } else { 1.0 })
            } else {
                let (mut d, mut left) = (a, b.abs());
                while left > 0.0 {
                    d += b.signum();
                    left -= works(d) as u8 as f64;
                }
                Value::Num(d)
            }
        }
        "PMT" | "FV" | "PV" => {
            let (rate, count, a, b, early) = (n(0, 0.0), n(1, 0.0), n(2, 0.0), n(3, 0.0), (n(4, 0.0) != 0.0) as u8 as f64);
            let grown = (1.0 + rate).powf(count);
            // what each unit paid per period adds up to by the end
            let paid = if rate == 0.0 { count } else { (grown - 1.0) / rate * (1.0 + rate * early) };
            let v = match name { "PMT" => -(a * grown + b) / paid, "FV" => -(b * grown + a * paid), _ => -(b + a * paid) / grown };
            if v.is_finite() { Value::Num(v) } else { Value::Err("#NUM!") }
        }
        "NPV" => { let rate = n(0, 0.0); Value::Num((1..args.len()).flat_map(numbers).enumerate().map(|(i, v)| v / (1.0 + rate).powi(i as i32 + 1)).sum()) }
        _ => return None,
    };
    Some(if wrong { Value::Err("#VALUE!") } else { r })
}

/// A cell that is what is looked for: a number isn't the text of it.
fn same(x: &Value, want: &Value) -> bool {
    *x != Value::Empty && order(x, want).is_eq()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_functions_are_kept_as_excel_wants_them() {
        let f = "=IFNA(XLOOKUP(A1,B:B,C:C),\"SORT(\")+SUM(D1:D2)+'IFS(x)'!A1";
        let s = stored(f);
        assert_eq!(s, "_xlfn.IFNA(_xlfn.XLOOKUP(A1,B:B,C:C),\"SORT(\")+SUM(D1:D2)+'IFS(x)'!A1");
        assert_eq!((plain(&s), stored("SORT(A1:A3)"), plain("_xlfn._xlws.SORT(A1:A3)")), (f[1..].to_string(), "_xlfn._xlws.SORT(A1:A3)".into(), "SORT(A1:A3)".into()));
        assert!(spills("=UNIQUE(A:A)") && !spills("=COUNTA(UNIQUE(A:A))") && !spills("=A1") && !spills("=XLOOKUP(1,A:A,B:B)"));
    }

    #[test]
    fn numbers_are_written_in_the_form_asked_for() {
        for (v, form, want) in [(1234.5, "#,##0.00", "1,234.50"), (0.256, "0%", "26%"), (0.256, "0.0%", "25.6%"), (7.0, "000", "007"), (-3.0, "€#,##0", "-€3"), (1234567.0, "#,##0", "1,234,567"),
            (2.5, "0.##", "2.5"), (46022.0, "yyyy-mm-dd", "2025-12-31"), (46022.0, "d mmm yyyy", "31 Dec 2025"), (46022.0, "dddd", "Wednesday"), (46022.0, "mmmm yy", "December 25"), (5.0, "0 \"pcs\"", "5 pcs")] {
            assert_eq!(formed(v, form).as_deref(), Some(want), "{form}");
        }
        assert_eq!(formed(1.0, "h:mm:ss"), None);
    }
}
