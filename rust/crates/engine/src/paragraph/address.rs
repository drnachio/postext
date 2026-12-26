//! Bare break opportunities in unmodified URL and DOI tokens.
//! The destination of a Markdown link is always a separate source field.
use super::Input;

pub(crate) fn address(word: &str) -> bool {
    if word.contains('\u{ad}') {
        return address(&word.replace('\u{ad}', ""));
    }
    if word.len() < 5 {
        return false;
    }
    if let Some(tail) = word.strip_prefix("10.") {
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        return digits >= 4 && tail.as_bytes().get(digits) == Some(&b'/') && tail.len() > digits + 1;
    }
    ["https://", "http://", "ftp://", "www."].iter().any(|prefix| {
        word.len() > prefix.len() && word.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
    })
}

pub(super) fn joint(input: &[u16], next: char) -> bool {
    let n = input.len();
    if n < 4 {
        return false;
    }
    let prev = input[n - 1];
    let slash = u16::from(b'/');
    let punct = ".?#&=_~%-";
    if prev == slash {
        return next != '/' && input[n - 2] != slash;
    }
    punct.contains(next) && !char::from_u32(u32::from(prev)).is_some_and(|c| punct.contains(c))
}

impl Input {
    /// An address can continue in the next line from here.
    pub(super) fn address_joint(&self, at: usize) -> bool {
        self.inside_address(at) && self.breaks.binary_search_by_key(&(at as u32), |b| b.at).is_ok()
    }

    pub(super) fn inside_address(&self, at: usize) -> bool {
        let i = self.addresses.partition_point(|r| r.end <= at);
        self.addresses.get(i).is_some_and(|r| r.start <= at)
    }
}
