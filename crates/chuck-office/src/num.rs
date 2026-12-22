//! Numbers as people write them: 1,234.50 · €12 · 45% · 1.234,50

#[derive(Clone, Debug, PartialEq)]
pub struct Num {
    pub value: f64,
    pub decimals: usize,
    /// Written with its thousands apart.
    pub grouped: bool,
    pub percent: bool,
    /// The money it is in, and whether that stands before it.
    pub money: Option<(String, bool)>,
}

const MONEY: &[&str] = &["€", "$", "£", "¥", "₹", "₽", "₴", "₺", "₩", "₪", "₫", "zł", "Kč", "kr", "CHF", "USD", "EUR", "GBP", "US$", "A$", "C$", "R$", "RSD", "BAM", "KM", "din"];

/// `comma`: the decimal sign is a comma.
pub fn parse(s: &str, comma: bool) -> Option<Num> {
    let mut t = s.trim().replace(['\u{a0}', '\u{202f}', '−'], " ").replace("- ", "-").trim().to_string();
    if s.trim().starts_with('−') {
        t = format!("-{}", t.trim());
    }
    let mut neg = false;
    if t.starts_with('(') && t.ends_with(')') {
        neg = true;
        t = t[1..t.len() - 1].trim().to_string();
    }
    let (mut money, mut percent) = (None, false);
    let sign = |t: &mut String, neg: &mut bool| {
        if let Some(r) = t.strip_prefix('-') {
            *neg = !*neg;
            *t = r.trim_start().to_string();
        } else if let Some(r) = t.strip_prefix('+') {
            *t = r.trim_start().to_string();
        }
    };
    sign(&mut t, &mut neg);
    let mut by_len: Vec<&&str> = MONEY.iter().collect();
    by_len.sort_by_key(|m| std::cmp::Reverse(m.len()));
    for m in &by_len {
        if let Some(r) = t.strip_prefix(**m) {
            money = Some((m.to_string(), true));
            t = r.trim_start().to_string();
            break;
        }
        if let Some(r) = t.strip_suffix(**m).filter(|r| r.ends_with(|c: char| c.is_ascii_digit() || c == ' ')) {
            money = Some((m.to_string(), false));
            t = r.trim_end().to_string();
            break;
        }
    }
    if let Some(r) = t.strip_suffix('%') {
        percent = true;
        t = r.trim_end().to_string();
    }
    sign(&mut t, &mut neg);
    let (dec, grp) = if comma { (',', '.') } else { ('.', ',') };
    let (whole, frac) = match t.split_once(dec) { Some((w, f)) => (w, f), None => (t.as_str(), "") };
    if !frac.chars().all(|c| c.is_ascii_digit()) || whole.is_empty() && frac.is_empty() || t.ends_with(dec) {
        return None;
    }
    let mut grouped = false;
    for g in [grp, ' ', '\''] {
        if whole.contains(g) {
            let p: Vec<&str> = whole.split(g).collect();
            if p[0].is_empty() || p[0].len() > 3 || p[1..].iter().any(|x| x.len() != 3) {
                return None;
            }
            grouped = true;
        }
    }
    let digits: String = whole.chars().filter(|c| !matches!(c, ' ' | '\'') && *c != grp).collect();
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // a code, a phone number, an account: not a quantity
    if money.is_none() && !percent && frac.is_empty() && (digits.len() > 1 && digits.starts_with('0') || digits.len() > 15 || s.trim().starts_with('+')) {
        return None;
    }
    let mut value: f64 = format!("{}.{}", if digits.is_empty() { "0" } else { &digits }, if frac.is_empty() { "0" } else { frac }).parse().ok()?;
    if percent {
        value /= 100.0;
    }
    Some(Num { value: if neg { -value } else { value }, decimals: frac.len(), grouped, percent, money })
}

/// The shortest way to write it that reads back the same.
pub fn show(v: f64) -> String {
    let r = (v * 1e10).round() / 1e10;
    let v = if (v - r).abs() < 1e-9 * v.abs().max(1.0) { r } else { v };
    if v == 0.0 { "0".into() } else { format!("{v}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_as_people_write_them() {
        let v = |s: &str| parse(s, false).map(|n| n.value);
        assert_eq!((v("1,234.50"), v("-3"), v("(20)"), v("45%"), v("€12.50"), v("12.50 €"), v("-$5"), v("$-5")),
                   (Some(1234.5), Some(-3.0), Some(-20.0), Some(0.45), Some(12.5), Some(12.5), Some(-5.0), Some(-5.0)));
        assert_eq!((v("1 234 567"), v("−7"), v(".5")), (Some(1234567.0), Some(-7.0), Some(0.5)));
        for not in ["007", "+381641234567", "1234567890123456", "12.", "1,23", "3 apples", "", "-", "€", "1.2.3", "2026-10-02", "1/2", "12:30", "NaN", "inf", "1e5"] {
            assert_eq!(v(not), None, "{not}");
        }
        let c = |s: &str| parse(s, true).map(|n| n.value);
        assert_eq!((c("84,20"), c("1.234,5"), c("1.5")), (Some(84.2), Some(1234.5), None));
        let n = parse("€1,234.50", false).unwrap();
        assert_eq!((n.decimals, n.grouped, n.money), (2, true, Some(("€".into(), true))));
        assert_eq!((show(0.1 + 0.2), show(1234.0), show(-0.0)), ("0.3".into(), "1234".into(), "0".into()));
    }
}
