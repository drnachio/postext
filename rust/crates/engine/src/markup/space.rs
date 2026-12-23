//! Interpret authored spacing once for both physical and reading flow.
use std::borrow::Cow;

/// The three digit sets accepted in numeric directive attributes.
pub(crate) fn digit(value: char) -> Option<u32> {
    let zero = match value {
        '0'..='9' => '0',
        '٠'..='٩' => '٠',
        '۰'..='۹' => '۰',
        _ => return None,
    };
    Some(value as u32 - zero as u32)
}

fn number(raw: &str) -> Option<f64> {
    let s = raw.trim_matches(|c: char| c == '\u{feff}' || c != '\u{85}' && c.is_whitespace());
    let ascii: Cow<'_, str> = if s.is_ascii() {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.chars().map(|c| digit(c).map_or(c, |d| char::from(b'0' + d as u8))).collect())
    };
    // Number() accepts an unsigned hexadecimal, octal or binary literal.
    // Any overflowing integer is already beyond the allowed line count.
    let radix = match ascii.as_bytes() {
        [b'0', b'x' | b'X', ..] => 16,
        [b'0', b'o' | b'O', ..] => 8,
        [b'0', b'b' | b'B', ..] => 2,
        _ => return ascii.parse().ok(),
    };
    let digits = &ascii[2..];
    if digits.starts_with('+') {
        return None;
    }
    u32::from_str_radix(digits, radix).ok().map(f64::from)
}

/// Keep fractional lines. An invalid or absent value uses one line.
pub(crate) fn lines(raw: Option<&str>) -> f64 {
    raw.and_then(number).filter(|&n| n > 0. && n <= 20.).unwrap_or(1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_fractional_and_localized_lines() {
        for (raw, expected) in [
            ("  +2e0 ", 2.),
            ("١.٥", 1.5),
            ("۰.۵", 0.5),
            (".25", 0.25),
            ("0b11", 3.),
            ("0X14", 20.),
            ("0o17", 15.),
            ("\u{feff}2.", 2.),
        ] {
            assert_eq!(lines(Some(raw)), expected, "{raw}");
        }
        for raw in ["", "0", "-1", "1e999", "20.0001", "NaN", "0x+2", "0X", "0O89", "1.2.3", "７", "٤٫٥", "४"] {
            assert_eq!(lines(Some(raw)), 1., "{raw}");
        }
        assert_eq!(lines(None), 1.);
    }
}
