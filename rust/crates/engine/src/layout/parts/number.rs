//! Read the author's spelling for numeric design placeholders. The
//! original label is retained even when a conversion is unavailable.
use crate::Part;

fn digit(c: char) -> Option<i64> {
    Some(match c {
        '〇' | '零' | '○' => 0,
        '一' | '壹' | '壱' => 1,
        '二' | '贰' | '貳' | '弐' | '两' | '兩' => 2,
        '三' | '叁' | '參' | '参' => 3,
        '四' | '肆' => 4,
        '五' | '伍' => 5,
        '六' | '陆' | '陸' => 6,
        '七' | '柒' => 7,
        '八' | '捌' => 8,
        '九' | '玖' => 9,
        _ => return None,
    })
}

fn group(s: &str) -> Option<i64> {
    let (mut value, mut last, mut pending) = (0, 10000, None);
    for c in s.chars() {
        if let Some(d) = digit(c) {
            if d != 0 && pending.is_some_and(|n| n != 0) {
                return None;
            }
            pending = Some(d);
            continue;
        }
        let m = match c {
            '十' | '拾' => 10,
            '百' | '佰' => 100,
            '千' | '仟' | '阡' => 1000,
            _ => return None,
        };
        if m >= last {
            return None;
        }
        value += pending.take().unwrap_or(1) * m;
        last = m;
    }
    Some(value + pending.unwrap_or(0))
}

const GROUPS: &[(&[char], i64)] =
    &[(&['兆'], 1_000_000_000_000), (&['亿', '億'], 100_000_000), (&['万', '萬'], 10_000)];

// Recursion is bounded by the three group sizes, even on invalid input.
fn chinese(s: &str, groups: &[(&[char], i64)]) -> Option<i64> {
    let Some((&(markers, unit), rest)) = groups.split_first() else { return group(s) };
    let Some((head, tail)) = s.split_once(markers) else { return chinese(s, rest) };
    let high = if head.is_empty() { 1 } else { chinese(head, rest)? };
    high.checked_mul(unit)?.checked_add(chinese(tail, rest)?)
}

fn parse(raw: &str) -> Option<i64> {
    let normalized: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            _ => c,
        })
        .collect();
    let raw = normalized.as_str();
    let s = raw.strip_prefix(['第', '卷', '巻']).unwrap_or(raw).trim_start();
    let s = s
        .strip_suffix(['卷', '巻', '部', '篇', '编', '編', '册', '冊', '章', '回', '节', '節', '集'])
        .unwrap_or(s)
        .trim_end();
    if s.is_empty() {
        return None;
    }
    if s.bytes().all(|c| c.is_ascii_digit()) {
        return s.parse().ok();
    }
    if raw.is_ascii() {
        let upper = raw.to_ascii_uppercase();
        let (prefix, rest) = if let Some(r) = upper.strip_prefix("MMMM") { (4000, r) } else { (0, &*upper) };
        if prefix != 0 && rest.is_empty() {
            return Some(prefix);
        }
        let (n, kind) = super::super::folios::ordered(rest)?;
        return (kind == "upper-roman" && (prefix == 0 || n < 1000)).then_some(prefix + n);
    }
    if s.chars().all(|c| !matches!(c, '两' | '兩') && digit(c).is_some()) {
        return s.chars().try_fold(0i64, |n, c| n.checked_mul(10)?.checked_add(digit(c)?));
    }
    chinese(s, GROUPS)
}

impl Part {
    /// Value of a decimal, Roman, Chinese or Japanese part label. Returns
    /// none for arbitrary titles and numbers beyond the exchange range.
    pub fn numeric_value(&self) -> Option<i64> {
        parse(&self.number).filter(|n| (0..=9_007_199_254_740_991).contains(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_part_numbers() {
        for (s, n) in [
            ("٢١", 21),
            ("Ⅴ", -1),
            ("mCmX", 1910),
            ("MMMM", 4000),
            ("MMMMCM", 4900),
            ("０５", 5),
            ("۵", 5),
            ("第十二部", 12),
            ("第三巻", 3),
            ("卷三", 3),
            ("一万零一十", 10010),
            ("一二〇", 120),
            ("壹佰贰拾", 120),
            ("百一", 101),
            ("壱萬弐阡", 12000),
            ("一亿二千万", 120000000),
            ("第 ３ 章", 3),
            ("零", 0),
        ] {
            assert_eq!(parse(s), (n >= 0).then_some(n), "{s}");
        }
        for s in ["", "Part A", "章", "IVI", "1b", "十百", "零一二十", "一兆兆", "五五十", "MMMMM", "第iv部"]
        {
            assert_eq!(parse(s), None, "{s}");
        }
    }
}
