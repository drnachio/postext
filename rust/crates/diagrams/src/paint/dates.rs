//! Ticks of an axis of time: round steps from hours to years chosen to fit
//! their labels, which the language of the book or an `axisFormat` writes.
//! Every date is one of UTC.
use crate::{
    locale::{Date, civil, date},
    pattern::re,
};

const HOUR: f64 = 3_600_000.;
pub(super) const DAY: f64 = 24. * HOUR;
/// The last instant that a date can hold.
const LAST: f64 = 1e8 * DAY;
/// Ticks on one axis at most.
const MOST: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unit {
    Hour,
    Day,
    Week,
    Month,
    Year,
}
use Unit::*;

/// A number of units from one tick to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Step(pub Unit, pub i64);

/// Steps to choose from, the finest first.
#[rustfmt::skip]
const STEPS: [Step; 15] = [
    Step(Hour, 1), Step(Hour, 3), Step(Hour, 6), Step(Hour, 12),
    Step(Day, 1), Step(Day, 2), Step(Week, 1), Step(Week, 2),
    Step(Month, 1), Step(Month, 3), Step(Month, 6),
    Step(Year, 1), Step(Year, 2), Step(Year, 5), Step(Year, 10),
];

/// The first instant of a month, which may lie outside its year. The years
/// from 0 to 99 stand for those of the twentieth century.
fn first_of(year: i64, month: i64) -> f64 {
    let year = if (0..100).contains(&year) { year + 1900 } else { year } + month.div_euclid(12);
    // January and February end the year before, which began in March.
    let month = month.rem_euclid(12);
    let (year, month) = if month < 2 { (year - 1, month + 10) } else { (year, month - 2) };
    let of_era = year.rem_euclid(400);
    let of_year = (153 * month + 2) / 5;
    let days = year.div_euclid(400) * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    days as f64 * DAY
}

impl Step {
    /// A `tickInterval`: `1day`, `2week`, `1month`.
    pub fn read(text: Option<&str>) -> Option<Self> {
        let m = re!(r"^\s*(\d+)\s*(minute|hour|day|week|month|year)s?\s*$", "i").find(text?)?;
        let unit = match m.at(2).to_ascii_lowercase().as_str() {
            "minute" => return Some(Self(Hour, 1)),
            "hour" => Hour,
            "day" => Day,
            "week" => Week,
            "month" => Month,
            _ => Year,
        };
        // No axis is long enough for a second tick of the longest step.
        Some(Self(unit, m.at(1).parse().unwrap_or(i64::MAX).clamp(1, 1_000_000_000)))
    }

    /// Its length, more or less.
    fn length(self) -> f64 {
        let days = match self.0 {
            Hour => return self.1 as f64 * HOUR,
            Day => 1.,
            Week => 7.,
            Month => 30.,
            Year => 365.,
        };
        self.1 as f64 * (days * DAY)
    }

    /// The ticks from `lo` to `hi`.
    pub fn ticks(self, lo: f64, hi: f64) -> Vec<f64> {
        let Self(unit, n) = self;
        if matches!(unit, Month | Year) {
            let day = civil(lo);
            let (year, month, by) = match unit {
                Year => (day.year - day.year % n, 0, n * 12),
                _ => (day.year, day.month as i64 - day.month as i64 % n, n),
            };
            // The first of them may come before `lo`.
            let all = (0..=MOST as i64).map(|i| first_of(year, month + i * by));
            return all.take_while(|t| *t <= hi).filter(|t| *t >= lo).take(MOST).collect();
        }
        let size = if unit == Hour { n as f64 * HOUR } else { self.length() };
        let mut at = (lo / size).ceil() * size;
        if unit == Week {
            // Weeks start on Monday.
            let day = (lo / DAY).ceil() * DAY;
            at = day + ((8 - civil(day).weekday) % 7) as f64 * DAY;
        }
        let mut out = Vec::new();
        while at <= hi && out.len() < MOST {
            out.push(at);
            at += size;
        }
        out
    }

    /// The finest step whose labels, `label` wide at most, fit `width`.
    pub fn fitting(lo: f64, hi: f64, width: f64, label: impl Fn(Self) -> f64, gap: f64, has_time: bool) -> Self {
        let span = (hi - lo).max(HOUR);
        let fits = |s: &Self| {
            let count = span / s.length();
            count <= 60. && count * (label(*s) + gap) <= width
        };
        let mut all = STEPS.into_iter().filter(|s| has_time || s.0 != Hour);
        all.find(fits).unwrap_or(STEPS[STEPS.len() - 1])
    }

    /// The label of a tick. Months tell their year in January and on the
    /// first tick.
    pub fn label(self, at: f64, language: &str, first: bool) -> String {
        let what = match self.0 {
            Hour => Date::Clock,
            Day | Week => Date::DayMonth,
            Month if first || civil(at).month == 0 => Date::MonthYear,
            Month => Date::Month,
            Year => Date::Year,
        };
        date(at, language, what)
    }
}

/// The week of the year, which starts on Monday and belongs to the year of
/// its Thursday.
fn iso_week(at: f64) -> i64 {
    let day = (at / DAY).floor() * DAY;
    let thursday = day + (3. - ((civil(day).weekday + 6) % 7) as f64) * DAY;
    ((thursday - first_of(civil(thursday).year, 0)) / (7. * DAY)).floor() as i64 + 1
}

/// A date as an `axisFormat` writes it, with the names of the language.
pub(super) fn strftime(at: f64, format: &str, language: &str) -> String {
    let at = at.clamp(-LAST, LAST);
    let day = civil(at);
    let seconds = ((at - (at / DAY).floor() * DAY) / 1000.).floor() as i64;
    let hour = seconds / 3600;
    re!(r"%([-_0]?)([a-zA-Z%])").replace(format, |m| {
        let two = |n: i64| if m.at(1) == "-" { n.to_string() } else { format!("{n:02}") };
        match m.at(2) {
            "Y" => day.year.to_string(),
            "y" => format!("{:02}", day.year % 100),
            "m" => two(day.month as i64 + 1),
            "d" => two(day.day),
            "e" => day.day.to_string(),
            "H" => two(hour),
            "I" => two((hour + 11) % 12 + 1),
            "M" => two(seconds / 60 % 60),
            "S" => two(seconds % 60),
            "p" => if hour < 12 { "AM" } else { "PM" }.into(),
            "b" => date(at, language, Date::Month),
            "B" => date(at, language, Date::LongMonth),
            "a" => date(at, language, Date::Weekday),
            "A" => date(at, language, Date::LongWeekday),
            "j" => format!("{:03}", ((at - first_of(day.year, 0)) / DAY).floor() as i64 + 1),
            "V" | "W" | "U" => two(iso_week(at)),
            "%" => "%".into(),
            _ => String::new(),
        }
    })
}
