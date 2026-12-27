//! Dimensions as TeX writes them, and the few conversions to em the
//! reader itself needs.

/// Leading spaces, a signed number and its unit. The value, and how many
/// bytes it took.
pub(super) fn dimension(s: &str) -> Option<(String, usize)> {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut n = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let digits = |at: usize| b.get(at..).map_or(0, |b| b.iter().take_while(|c| c.is_ascii_digit()).count());
    let whole = digits(n);
    n += whole;
    if matches!(b.get(n), Some(b'.' | b',')) {
        let part = digits(n + 1);
        if whole + part == 0 {
            return None;
        }
        n += 1 + part;
    } else if whole == 0 {
        return None;
    }
    let value = t[..n].replace(',', ".");
    let after = t[n..].trim_start();
    let unit = ["pt", "em", "ex", "mu", "px", "mm", "cm", "in", "pc"].into_iter().find(|u| after.starts_with(u))?;
    let used = s.len() - after.len() + 2;
    if unit == "mu" {
        let v: f64 = value.trim_start_matches('+').parse().ok()?;
        return Some((em(v / 18.), used));
    }
    Some((format!("{value}{unit}"), used))
}
pub(super) fn to_em(s: &str) -> f64 {
    let Some((v, _)) = dimension(s) else { return 0. };
    let (n, unit) = v.split_at(v.len() - 2);
    let n: f64 = n.trim_start_matches('+').parse().unwrap_or(1.);
    // Multiplied and divided in the order of the reference, which writes
    // the result with all its digits: three points are 0.3em.
    match unit {
        "ex" => n * 0.43,
        "pt" => n / 10.,
        "px" => n * 7.2 / 72.,
        "pc" => n * 1.2,
        "in" => n * 7.2,
        "cm" => n * 7.2 / 2.54,
        "mm" => n * 7.2 / 25.4,
        _ => n,
    }
}
/// At most three decimals, without a zero at the end.
pub(super) fn em(n: f64) -> String {
    if n.abs() < 0.0006 {
        return "0em".into();
    }
    let s = format!("{:.3}", super::super::drawing::fixed(n, 1000.));
    format!("{}em", s.trim_end_matches('0').trim_end_matches('.'))
}
