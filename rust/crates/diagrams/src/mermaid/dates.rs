//! Dates and lengths of Gantt tasks: a date format as moment.js writes it,
//! durations and the days without work. A date is an instant of UTC in
//! milliseconds, so a chart is the same anywhere.
use crate::{
    model::Excludes,
    pattern::re,
    text::{is_space, number, trim},
};

const MINUTE: f64 = 60_000.;
const HOUR: f64 = 60. * MINUTE;
const DAY: f64 = 24. * HOUR;
/// No calendar goes further from 1970, in milliseconds.
const FURTHEST: f64 = 8.64e15;
/// Letters of a text that may still be a date.
const LONGEST: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Year,
    ShortYear,
    Month,
    Day,
    Hour,
    /// Of twelve, told by a morning or an afternoon.
    HalfHour,
    Minute,
    Second,
    Milli,
    /// Seconds since 1970.
    Epoch,
    EpochMilli,
}

/// Tokens of digits with the fewest and the most they take, longest first.
const TOKENS: [(&str, usize, usize, Unit); 17] = [
    ("YYYY", 4, 4, Unit::Year),
    ("YY", 2, 2, Unit::ShortYear),
    ("MM", 2, 2, Unit::Month),
    ("M", 1, 2, Unit::Month),
    ("DD", 2, 2, Unit::Day),
    ("D", 1, 2, Unit::Day),
    ("HH", 2, 2, Unit::Hour),
    ("H", 1, 2, Unit::Hour),
    ("hh", 2, 2, Unit::HalfHour),
    ("h", 1, 2, Unit::HalfHour),
    ("mm", 2, 2, Unit::Minute),
    ("m", 1, 2, Unit::Minute),
    ("ss", 2, 2, Unit::Second),
    ("s", 1, 2, Unit::Second),
    ("SSS", 3, 3, Unit::Milli),
    ("X", 1, usize::MAX, Unit::Epoch),
    ("x", 1, usize::MAX, Unit::EpochMilli),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Piece {
    Digits(usize, usize, Unit),
    /// `am` or `pm`.
    Half,
    Sign(char),
}

impl Piece {
    /// How many signs the piece may take at the start of `text`, both ends in.
    fn takes(self, text: &[char]) -> Option<(usize, usize)> {
        match self {
            Self::Digits(least, most, _) => {
                let digits = text.iter().take(most).take_while(|c| c.is_ascii_digit()).count();
                (digits >= least).then_some((least, digits))
            }
            Self::Half => matches!(text, ['a' | 'A' | 'p' | 'P', 'm' | 'M', ..]).then_some((2, 2)),
            Self::Sign(c) => (text.first() == Some(&c)).then_some((1, 1)),
        }
    }
}

/// How a source writes its dates.
pub(super) struct DateFormat(Vec<Piece>);

impl DateFormat {
    pub fn new(format: &str) -> Self {
        let mut pieces = Vec::new();
        let mut rest = format;
        while let Some(c) = rest.chars().next() {
            let token = TOKENS.iter().find(|t| rest.starts_with(t.0));
            let (piece, taken) = match (token, c) {
                (Some(&(word, least, most, unit)), _) => (Piece::Digits(least, most, unit), word.len()),
                (None, 'a' | 'A') => (Piece::Half, 1),
                _ => (Piece::Sign(c), c.len_utf8()),
            };
            pieces.push(piece);
            rest = &rest[taken..];
        }
        Self(pieces)
    }

    /// The signs that each piece takes: as many as it can while the rest
    /// still fits.
    fn cut<'t>(&self, mut text: &'t [char]) -> Option<Vec<&'t [char]>> {
        if self.0.len() > text.len() || text.len() > LONGEST {
            return None;
        }
        let whole = text.len();
        // `fits[i][at]`: the pieces from `i` on read the text from `at` on.
        let mut fits = vec![vec![false; whole + 1]; self.0.len() + 1];
        fits[self.0.len()][whole] = true;
        for (i, piece) in self.0.iter().enumerate().rev() {
            for at in 0..whole {
                let taken = piece.takes(&text[at..]);
                fits[i][at] = taken.is_some_and(|(least, most)| (least..=most).any(|n| fits[i + 1][at + n]));
            }
        }
        let mut out = Vec::with_capacity(self.0.len());
        for (piece, after) in self.0.iter().zip(&fits[1..]) {
            let at = whole - text.len();
            let (least, most) = piece.takes(text)?;
            let (own, rest) = text.split_at((least..=most).rev().find(|n| after[at + n])?);
            out.push(own);
            text = rest;
        }
        text.is_empty().then_some(out)
    }

    /// The instant that `text` names, in this format or as an ISO date.
    pub fn read(&self, text: &str) -> Option<f64> {
        let text = trim(text);
        let signs: Vec<char> = text.chars().take(LONGEST + 1).collect();
        let Some(parts) = self.cut(&signs) else { return iso(text) };
        let (mut year, mut month, mut day, mut epoch, mut afternoon) = (1970, 0, 1, None, false);
        let [mut hour, mut minute, mut second, mut milli] = [0.; 4];
        for (piece, part) in self.0.iter().zip(parts) {
            let n = part.iter().filter_map(|c| c.to_digit(10)).fold(0., |n, d| n * 10. + f64::from(d));
            match piece {
                Piece::Digits(_, _, unit) => match unit {
                    Unit::Year => year = full_year(n as i64),
                    Unit::ShortYear => year = 2000 + n as i64,
                    Unit::Month => month = n as i64 - 1,
                    Unit::Day => day = n as i64,
                    Unit::Hour => hour = n,
                    Unit::HalfHour => hour = n % 12.,
                    Unit::Minute => minute = n,
                    Unit::Second => second = n,
                    Unit::Milli => milli = n,
                    Unit::Epoch => epoch = Some(n * 1000.),
                    Unit::EpochMilli => epoch = Some(n),
                },
                Piece::Half => afternoon = matches!(part, ['p' | 'P', ..]),
                Piece::Sign(_) => {}
            }
        }
        if afternoon {
            hour += 12.;
        }
        in_calendar(
            epoch
                .unwrap_or_else(|| midnight(year, month, day) + hour * HOUR + minute * MINUTE + second * 1000. + milli),
        )
    }
}

fn in_calendar(t: f64) -> Option<f64> {
    (t.abs() <= FURTHEST).then_some(t)
}

/// Years under 100 are those of the twentieth century.
fn full_year(year: i64) -> i64 {
    if (0..100).contains(&year) { 1900 + year } else { year }
}

/// The start of a day. The month counts from 0 and may leave its year, as
/// the day may leave its month.
fn midnight(year: i64, month: i64, day: i64) -> f64 {
    // The year starts in March, so the leap day is its last.
    let months = year * 12 + month - 2;
    let (year, month) = (months.div_euclid(12), months.rem_euclid(12));
    let days = 365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    (days + (153 * month + 2) / 5 + day - 1 - 719_468) as f64 * DAY
}

/// The year, the month from 0 and the day of the month of a day since 1970.
fn civil(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let year = year + era * 400;
    let day = day - (153 * month + 2) / 5 + 1;
    if month < 10 { (year, month + 2, day) } else { (year + 1, month - 10, day) }
}

/// An ISO date with or without a time, read whatever the format says.
fn iso(text: &str) -> Option<f64> {
    let m = re!(r"^(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d)(?::(\d\d)(?:\.(\d+))?)?)?Z?$").find(text)?;
    let n = |i: usize| m.at(i).parse::<i64>().unwrap_or(0);
    let (hour, minute, second) = (n(4), n(5), n(6));
    let milli = number(&format!("{:0<3.3}", m.at(7)))?;
    let of_a_day = hour < 24 || hour == 24 && minute == 0 && second == 0 && milli == 0.;
    if !(1..=12).contains(&n(2)) || !(1..=31).contains(&n(3)) || !of_a_day || minute > 59 || second > 59 {
        return None;
    }
    let seconds = (hour * 60 + minute) * 60 + second;
    Some(midnight(n(1), n(2) - 1, n(3)) + seconds as f64 * 1000. + milli)
}

/// Whether `format` holds a time of day.
pub(super) fn has_time(format: &str) -> bool {
    format.contains(['H', 'h', 'm', 's'])
}

/// When a task of some length ends. Days and weeks count working days.
pub(super) fn end_after(start: f64, length: &str, excludes: &Excludes) -> Option<f64> {
    let m = re!(r"^(\d+(?:\.\d+)?)\s*(ms|s|m|h|d|w|M|y)$").find(trim(length))?;
    let n = number(m.at(1))?;
    in_calendar(match m.at(2) {
        "ms" => start + n,
        "s" => start + n * 1000.,
        "m" => start + n * MINUTE,
        "h" => start + n * HOUR,
        "d" => add_working_days(start, n, excludes),
        "w" => add_working_days(start, n * 7., excludes),
        unit => {
            let months = (if unit == "M" { n } else { n * 12. }).trunc();
            if months * 28. * DAY > 2. * FURTHEST {
                return None;
            }
            let start = start.trunc();
            let day = (start / DAY).floor();
            let time = ((start - day * DAY) / MINUTE).floor() * MINUTE;
            let (year, month, day) = civil(day as i64);
            midnight(full_year(year), month + months as i64, day) + time
        }
    })
}

/// Whether nobody works on the day that holds `t`.
fn is_excluded(t: f64, excludes: &Excludes) -> bool {
    let day = (t / DAY).floor();
    // 1970 began on a Thursday.
    let weekday = (day + 4.).rem_euclid(7.) as u8;
    excludes.weekdays.contains(&weekday) || excludes.dates.contains(&(day * DAY))
}

/// `days` of work from `start`: every day without work on the way adds one.
fn add_working_days(start: f64, days: f64, excludes: &Excludes) -> f64 {
    let none = excludes.weekdays.is_empty() && excludes.dates.is_empty();
    if none || excludes.weekdays.len() >= 7 {
        return start + days * DAY;
    }
    let (mut t, mut left) = (start, days);
    for _ in 0..20_000 {
        if left <= 1e-9 {
            break;
        }
        let step = left.min(1.);
        if !is_excluded(t, excludes) {
            left -= step;
        }
        t += step * DAY;
    }
    t
}

/// Read `weekends, 2024-01-15 sunday` into `excludes` and return what is
/// no day. A weekend starts on Friday or on Saturday.
pub(super) fn read_excludes<'t>(
    list: &'t str,
    format: &DateFormat,
    from_friday: bool,
    excludes: &mut Excludes,
) -> Vec<&'t str> {
    let mut unread = Vec::new();
    for item in list.split(|c| c == ',' || is_space(c)).filter(|s| !s.is_empty()) {
        let weekdays: &[u8] = match item.to_lowercase().as_str() {
            "weekends" if from_friday => &[5, 6],
            "weekends" => &[6, 0],
            "sunday" => &[0],
            "monday" => &[1],
            "tuesday" => &[2],
            "wednesday" => &[3],
            "thursday" => &[4],
            "friday" => &[5],
            "saturday" => &[6],
            _ => {
                match format.read(item) {
                    Some(t) => excludes.dates.push((t / DAY).floor() * DAY),
                    None => unread.push(item),
                }
                continue;
            }
        };
        for day in weekdays {
            if !excludes.weekdays.contains(day) {
                excludes.weekdays.push(*day);
            }
        }
    }
    unread
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_dates_agree() {
        for days in (-800_000..3_000_000).step_by(37) {
            let (year, month, day) = civil(days);
            assert_eq!(midnight(year, month, day), days as f64 * DAY);
        }
        assert_eq!(civil(19_782), (2024, 1, 29));
    }

    #[test]
    fn a_format_gives_back_what_the_rest_needs() {
        let read = |format: &str, text: &str| DateFormat::new(format).read(text);
        assert_eq!(read("xH", "12345"), Some(1234.));
        assert_eq!(read("YYYYMD", "2024111"), read("YYYY-MM-DD", "2024-11-01"));
        // Fifteen of the seventy-five pieces take a second digit.
        assert_eq!(read(&"DhMms".repeat(15), &"1".repeat(90)), Some(HOUR + MINUTE + 1000.));
        assert_eq!(read(&"DhMms".repeat(15), &format!("{}!", "1".repeat(89))), None);
        assert_eq!(read("x", &"9".repeat(90)), None);
    }
}
