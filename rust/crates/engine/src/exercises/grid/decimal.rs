//! Unsigned base-ten digits in print order. Keep trailing fractional zeros
//! and the authored decimal mark. Arithmetic is deliberately bounded.
use super::{Error, Result, Settings};
type Digits = Vec<u8>;
fn trim(mut v: Digits) -> Digits {
    if let Some(i) = v.iter().position(|&n| n != 0) {
        v.drain(..i);
        v
    } else {
        vec![0]
    }
}
fn number(s: &str) -> Option<(Digits, usize)> {
    let (a, b) = s.split_once([',', '.']).unwrap_or((s, ""));
    if a.is_empty() || (b.is_empty() && a != s) || !a.bytes().chain(b.bytes()).all(|n| n.is_ascii_digit()) {
        return None;
    }
    Some((trim(a.bytes().chain(b.bytes()).map(|n| n - b'0').collect()), b.len()))
}
fn print(v: &[u8], places: usize, sep: char) -> String {
    let count = v.len().max(places + 1);
    let mut out = String::new();
    for i in 0..count {
        if i == count - places {
            out.push(sep);
        }
        let n = if i < count - v.len() { 0 } else { v[i - (count - v.len())] };
        out.push(char::from(b'0' + n));
    }
    out
}
fn add(a: &[u8], b: &[u8], sub: bool) -> Digits {
    let len = a.len().max(b.len());
    let mut v = vec![0; len + 1];
    let mut carry = 0i16;
    for i in 0..len {
        let get = |s: &[u8]| s.len().checked_sub(i + 1).map_or(0, |j| i16::from(s[j]));
        let n = carry + get(a) + if sub { -get(b) } else { get(b) };
        v[len - i] = n.rem_euclid(10) as u8;
        carry = n.div_euclid(10);
    }
    v[0] = carry as u8;
    trim(v)
}
fn product(a: &[u8], b: &[u8]) -> Digits {
    let mut v = vec![0; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate().rev() {
        let mut carry = 0;
        for (j, &y) in b.iter().enumerate().rev() {
            let n = v[i + j + 1] + x * y + carry;
            v[i + j + 1] = n % 10;
            carry = n / 10;
        }
        v[i] = carry;
    }
    trim(v)
}
fn less(a: &[u8], b: &[u8]) -> bool {
    a.len() < b.len() || a.len() == b.len() && a < b
}
fn division(a: &[u8], b: &[u8], places: usize) -> (Digits, Digits, usize) {
    let mut r = vec![0];
    let mut q = Vec::new();
    let mut f = places;
    for &d in a.iter().chain([0, 0].iter().take(if places > 0 { 2 } else { 0 })) {
        if q.len() >= a.len() {
            if r == [0] {
                break;
            }
            f += 1;
        }
        r.push(d);
        r = trim(r);
        let mut n = 0;
        while !less(&r, b) {
            r = add(&r, b, true);
            n += 1;
        }
        q.push(n);
    }
    (trim(q), r, f)
}
pub(super) struct Operation {
    pub a: String,
    pub b: String,
    pub sign: char,
    pub result: String,
    pub remainder: String,
    pub partial: Vec<(String, usize)>,
}
impl Operation {
    pub fn parse(raw: &str, s: &Settings<'_>) -> Result<Option<Self>> {
        let body = raw.trim();
        let ascii: String = body
            .strip_suffix('=')
            .unwrap_or(body)
            .trim()
            .chars()
            .map(|c| match c {
                '٠'..='٩' => char::from(b'0' + (c as u32 - 0x660) as u8),
                '۰'..='۹' => char::from(b'0' + (c as u32 - 0x6f0) as u8),
                '٫' => ',',
                _ => c,
            })
            .collect();
        let Some((at, op)) = ascii.char_indices().find(|(_, c)| "+-−×xX*·⋅÷:/".contains(*c)) else {
            return Ok(None);
        };
        let sign = match op {
            '-' => '−',
            'x' | 'X' | '*' => '×',
            '⋅' => '·',
            '/' => '÷',
            other => other,
        };
        let a = ascii[..at].trim();
        let b = ascii[at + op.len_utf8()..].trim();
        if a.len().saturating_add(b.len()) > 512 {
            return Err(Error::Limit("exercise arithmetic digits"));
        }
        let (Some((mut x, fx)), Some((mut y, fy))) = (number(a), number(b)) else {
            return Ok(None);
        };
        let sep = if raw.contains('٫') {
            '٫'
        } else if ascii.contains(',') {
            ','
        } else {
            '.'
        };
        let local = |v: &str| {
            let base = if raw.contains(|c| ('٠'..='٩').contains(&c)) {
                Some(0x660)
            } else if raw.contains(|c| ('۰'..='۹').contains(&c)) {
                Some(0x6f0)
            } else {
                None
            };
            let text = v.replace(',', &sep.to_string());
            if let Some(offset) = base {
                text.chars().map(|c| c.to_digit(10).and_then(|d| char::from_u32(offset + d)).unwrap_or(c)).collect()
            } else {
                s.local(&text)
            }
        };
        let mut remainder = String::new();
        let mut partial = vec![];
        let result = match sign {
            '+' | '−' => {
                let f = fx.max(fy);
                x.resize(x.len() + f - fx, 0);
                y.resize(y.len() + f - fy, 0);
                x = trim(x);
                y = trim(y);
                if sign == '−' && less(&x, &y) {
                    format!("-{}", print(&add(&y, &x, true), f, sep))
                } else {
                    print(&add(&x, &y, sign == '−'), f, sep)
                }
            }
            ':' | '÷' => {
                if y == [0] || fy != 0 {
                    return Ok(None);
                }
                let (q, r, f) = division(&x, &y, fx);
                if r != [0] {
                    remainder = local(&print(&r, f, sep));
                }
                print(&q, f, sep)
            }
            _ => {
                if s.style["arithmetic"]["partialProducts"] != false {
                    for (shift, d) in y.iter().rev().enumerate().filter(|(_, n)| **n != 0) {
                        partial.push((local(&print(&product(&x, &[*d]), 0, sep)), shift));
                    }
                    if partial.len() < 2 {
                        partial.clear();
                    }
                }
                print(&product(&x, &y), fx + fy, sep)
            }
        };
        Ok(Some(Self { a: local(a), b: local(b), sign, result: local(&result), remainder, partial }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decimal_operations_match_integer_arithmetic() {
        let digits = |n: usize| number(&n.to_string()).unwrap().0;
        for a in 0usize..220 {
            for b in 1usize..33 {
                let (x, y) = (digits(a), digits(b));
                assert_eq!(add(&x, &y, false), digits(a + b));
                if a >= b {
                    assert_eq!(add(&x, &y, true), digits(a - b));
                }
                assert_eq!(product(&x, &y), digits(a * b));
                assert_eq!(division(&x, &y, 0), (digits(a / b), digits(a % b), 0));
            }
        }
        assert_eq!(print(&division(&[1, 2, 5], &[4], 1).0, 3, ','), "3,125");
    }
}
