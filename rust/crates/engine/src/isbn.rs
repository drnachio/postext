//! The numbers of books, as they are written and as they are checked.

/// Why an ISBN cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsbnError {
    /// It has characters other than digits, hyphens and spaces.
    Characters,
    /// It has neither 10 nor 13 digits.
    Length,
    /// Its 13 digits do not start with 978 or 979.
    Prefix,
    /// Its check digit is another one.
    Checksum,
}

impl IsbnError {
    /// The name in the reports of 1.x.
    pub fn name(self) -> &'static str {
        match self {
            Self::Characters => "chars",
            Self::Length => "length",
            Self::Prefix => "prefix",
            Self::Checksum => "checksum",
        }
    }
}

pub(crate) fn bare(raw: &str) -> &str {
    let text = raw.trim();
    let Some(rest) = text.get(..4).filter(|s| s.eq_ignore_ascii_case("isbn")).map(|_| &text[4..]) else { return text };
    let rest = rest.strip_prefix("-10").or_else(|| rest.strip_prefix("-13")).unwrap_or(rest);
    rest.strip_prefix(':').unwrap_or(rest).trim_start()
}

fn hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{2010}'..='\u{2015}')
}

fn check_digit(digits: &[u8]) -> u8 {
    let sum: u32 = digits[..12].iter().enumerate().map(|(i, d)| u32::from(*d) * if i % 2 == 0 { 1 } else { 3 }).sum();
    ((10 - sum % 10) % 10) as u8
}

/// The thirteen digits of an ISBN as it is written, with or without
/// hyphens. An ISBN of ten digits is converted.
///
/// ```
/// use postext_engine::cover::{isbn13, IsbnError};
/// assert_eq!(isbn13("ISBN 0-306-40615-2").as_deref(), Ok("9780306406157"));
/// assert_eq!(isbn13("978-0-306-40615-8"), Err(IsbnError::Checksum));
/// ```
pub fn isbn13(raw: &str) -> Result<String, IsbnError> {
    let text: String = bare(raw).chars().filter(|c| !c.is_whitespace() && !hyphen(*c)).collect();
    let digit = |c: char| c.to_digit(10).map(|d| d as u8);
    if text.is_ascii() && text.len() == 10 && text[..9].bytes().all(|c| c.is_ascii_digit()) {
        let last = text.chars().last().and_then(|c| if matches!(c, 'x' | 'X') { Some(10) } else { digit(c) });
        if let Some(last) = last {
            let mut digits: Vec<u8> = text[..9].chars().filter_map(digit).collect();
            let sum: u32 = digits.iter().zip((2..=10_u32).rev()).map(|(d, by)| u32::from(*d) * by).sum();
            if !(sum + u32::from(last)).is_multiple_of(11) {
                return Err(IsbnError::Checksum);
            }
            digits.splice(..0, [9, 7, 8]);
            digits.push(0);
            digits[12] = check_digit(&digits);
            return Ok(digits.iter().map(|d| char::from(b'0' + d)).collect());
        }
    }
    if !text.chars().all(|c| c.is_ascii_digit() || matches!(c, 'x' | 'X')) {
        return Err(IsbnError::Characters);
    }
    let digits: Vec<u8> = text.chars().filter_map(digit).collect();
    if digits.len() != 13 || text.len() != 13 {
        return Err(IsbnError::Length);
    }
    if !text.starts_with("978") && !text.starts_with("979") {
        return Err(IsbnError::Prefix);
    }
    if check_digit(&digits) == digits[12] { Ok(text) } else { Err(IsbnError::Checksum) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isbns_are_read_as_written() {
        assert_eq!(isbn13("ISBN-13: 978-0-306-40615-7").unwrap(), "9780306406157");
        assert_eq!(isbn13("080442957X").unwrap(), "9780804429573");
        for (text, error) in [
            ("978-0-306-40615-a", IsbnError::Characters),
            ("978", IsbnError::Length),
            ("9770306406157", IsbnError::Prefix),
            ("0306406153", IsbnError::Checksum),
            ("", IsbnError::Length),
            ("١٢٣", IsbnError::Characters),
        ] {
            assert_eq!(isbn13(text), Err(error), "{text}");
        }
    }
}
