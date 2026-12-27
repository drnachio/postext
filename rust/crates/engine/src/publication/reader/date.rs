//! The date of a book in the form that the metadata of an EPUB takes.
use super::super::metadata::is_day;

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
/// Words that can follow a time.
const AFTER: [&str; 15] =
    ["t", "z", "am", "pm", "ut", "utc", "gmt", "est", "edt", "cst", "cdt", "mst", "mdt", "pst", "pdt"];

/// A date of ISO 8601 as it is, with its time if it has the zone. Other dates
/// are read with the rules of 1.x, those of `Date.parse`, for the day that
/// they name: 1.x wrote the day before east of Greenwich. None when it cannot
/// be read, and then the book declares no date.
pub(super) fn w3c(value: &str) -> Option<String> {
    let value = value.trim();
    // A date in Chinese or Japanese says what each number is. 1.x keeps no
    // more than its year.
    if value.contains('年') {
        return named(value);
    }
    // A number that is no year of four digits, as the 0 of `date: 0000`,
    // names no date.
    let number = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    if exact(value) { Some(value.to_owned()) } else { free(value).filter(|_| !number) }
}

/// The first year of four digits before 年, with the month and the day that
/// follow it at once. Other numbers, as those of a printing, are not of it.
fn named(mut value: &str) -> Option<String> {
    let (mut date, mut rest) = loop {
        let (before, after) = value.split_once('年')?;
        let before = before.trim_end();
        let year = &before[before.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
        if exact(year) {
            break (year.to_owned(), after);
        }
        value = after;
    };
    for units in [&['月'][..], &['日', '号', '號']] {
        let text = rest.trim_start();
        let (n, after) = text.split_at(text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len()));
        let Some(after) = after.trim_start().strip_prefix(units) else { break };
        let longer = format!("{date}-{n:0>2}");
        if n.is_empty() || !exact(&longer) {
            break;
        }
        (date, rest) = (longer, after);
    }
    Some(date)
}

fn number(s: &str) -> Option<usize> {
    s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse().ok())?
}

/// `YYYY`, `YYYY-MM`, `YYYY-MM-DD` or that with `Thh:mm[:ss[.s]]` and a zone.
fn exact(s: &str) -> bool {
    let (date, time) = s.split_once('T').map_or((s, None), |(d, t)| (d, Some(t)));
    let mut parts = date.split('-');
    let mut next = |long: usize| parts.next().map(|p| number(p).filter(|_| p.len() == long));
    let (year, month, day) = (next(4), next(2), next(2));
    let whole = matches!(day, Some(Some(_)));
    let of = |part: Option<Option<usize>>| part.unwrap_or(Some(1));
    let (Some(year), Some(month), Some(day)) = (of(year), of(month), of(day)) else { return false };
    if parts.next().is_some() || !is_day(year, month, day) {
        return false;
    }
    let Some(time) = time else { return true };
    let clock = |s: &str| {
        let ok = |s: &str, most| s.len() == 2 && number(s).is_some_and(|n| n < most);
        s.split_once(':').is_some_and(|(h, m)| ok(h, 24) && ok(m, 60))
    };
    let Some(zone) = time.find(['Z', '+', '-']) else { return false };
    let (time, zone) = time.split_at(zone);
    let Some((minutes, rest)) = time.split_at_checked(5) else { return false };
    let seconds = rest.strip_prefix(':').map(|s| s.split_once('.').unwrap_or((s, "0")));
    whole
        && (zone == "Z" || clock(&zone[1..]))
        && clock(minutes)
        && (rest.is_empty()
            || seconds.is_some_and(|(s, part)| {
                s.len() == 2 && number(s).is_some_and(|n| n < 60) && !part.is_empty() && number(part).is_some()
            }))
}

/// Words before the first number say nothing, except for a month in English.
/// After it, a word that is not known leaves the date unread.
fn free(value: &str) -> Option<String> {
    let mut numbers = vec![];
    let mut month = None;
    let mut timed = false;
    let mut rest = value;
    while let Some(c) = rest.chars().next() {
        let run = |own: fn(char) -> bool| rest.find(|c| !own(c)).unwrap_or(rest.len());
        if c.is_ascii_digit() {
            let (n, after) = rest.split_at(run(|c| c.is_ascii_digit()));
            if after.starts_with(':') {
                rest = after.trim_start_matches(|c: char| c.is_ascii_digit() || ":.".contains(c));
                timed = true;
                continue;
            }
            // The year 0044 is not 44, which is short for 1944 or 2044.
            numbers.push(n.parse::<usize>().ok().filter(|&v| n.len() < 3 || v > 99)?);
            timed = false;
            rest = after;
        } else if c >= 'A' {
            let (word, after) = rest.split_at(run(|c| c >= 'A'));
            let word = word.to_lowercase();
            let named = MONTHS.iter().position(|m| word.starts_with(m));
            if named.is_some() {
                month = named;
            } else if !numbers.is_empty() && !AFTER.contains(&&*word) {
                return None;
            }
            rest = after;
        } else if timed && matches!(c, '+' | '-') {
            // The zone, as +0200 or +02:00.
            rest = rest[1..].trim_start_matches(|c: char| c.is_ascii_digit() || c == ':');
        } else {
            // What is in brackets is a comment.
            let skip = if c == '(' { rest.find(')')? + 1 } else { c.len_utf8() };
            rest = &rest[skip..];
        }
    }
    let day = |n: usize| (1..=31).contains(&n);
    let (year, month, day) = match (month, &numbers[..]) {
        (Some(m), &[year]) if !day(year) => (year, m + 1, 1),
        (Some(m), &[a, b]) => (if day(a) { b } else { a }, m + 1, if day(a) { a } else { b }),
        (None, &[year]) if !day(year) => (year, 1, 1),
        (None, &[year, m]) if !day(year) => (year, m, 1),
        (None, &[a, b, c]) => {
            if day(a) {
                (c, a, b)
            } else {
                (a, b, c)
            }
        }
        _ => return None,
    };
    let year = match year {
        0..=49 => year + 2000,
        50..=99 => year + 1900,
        _ => year,
    };
    is_day(year, month, day).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::w3c;

    #[test]
    fn a_book_declares_a_date_that_programs_read() {
        for same in ["1605", "2026-10", "2026-10-14", "2026-10-14T09:30Z", "2026-10-14T09:30:05.25+02:00"] {
            assert_eq!(w3c(same).as_deref(), Some(same));
        }
        for (written, date) in [
            (" 2026-10-14 ", "2026-10-14"),
            ("Wednesday 14 October 2026", "2026-10-14"),
            ("October 14, 2026", "2026-10-14"),
            ("Wed, 14 Oct 2026 23:30:00 GMT", "2026-10-14"),
            ("Wed Oct 14 2026 23:30:00 GMT+0200 (CEST)", "2026-10-14"),
            ("23:30 14 October 2026", "2026-10-14"),
            ("23:30 2026-10-14", "2026-10-14"),
            ("2026-10-14 23:30:00.5 +02:00", "2026-10-14"),
            ("2026-10-14T09:30", "2026-10-14"),
            ("2026/3/5", "2026-03-05"),
            ("3/5/2026", "2026-03-05"),
            ("March 2026", "2026-03-01"),
            ("2026年10月14日（水）", "2026-10-14"),
            ("2026年3月", "2026-03"),
            ("2026 年 10 月 14 日", "2026-10-14"),
            ("2025年度版 第2刷", "2025"),
            ("昭和55年（1980年）3月", "1980"),
            ("2026年13月1日", "2026"),
            ("14 octobre 2026 (revu)", "2026-10-14"),
        ] {
            assert_eq!(w3c(written).as_deref(), Some(date), "{written}");
        }
        for none in [
            "",
            "الخميس ١ أكتوبر ٢٠٢٦",
            "令和8年10月14日",
            "1 de octubre de 2026",
            "14/10/2026",
            "2026-02-30",
            "0000",
            "soon",
            "12",
            "44",
            "044",
        ] {
            assert_eq!(w3c(none), None, "{none}");
        }
    }
}
