//! Dates and ranges of dates, in the order and with the signs of the
//! language or of the style.
use super::evaluate::Eval;
use super::{Node, Processor, Rich, Value, list, mark, s, scalar};

const PARTS: [&str; 3] = ["year", "month", "day"];

pub(super) fn year(v: &Value) -> String {
    let y = scalar(&v["date-parts"][0][0]);
    if !y.is_empty() {
        return y;
    }
    let literal = s(&v["literal"]);
    if !literal.is_empty() {
        return literal.into();
    }
    if v.is_object() { s(&v["raw"]).into() } else { scalar(v) }
}

/// One end of a date: the year, the month and the day.
#[derive(Clone, Copy, Default, PartialEq)]
struct Day([Option<i64>; 3]);
impl Day {
    fn read(v: &Value) -> Self {
        let mut out = Self::default();
        for (part, given) in out.0.iter_mut().zip(list(v)) {
            *part = given.as_i64().or_else(|| s(given).parse().ok()).filter(|n| *n != 0);
        }
        out
    }
    /// "2020", "2020-03" or "2020-03-07".
    fn written(raw: &str) -> Option<Self> {
        let mut out = Self::default();
        let (sign, raw) = raw.strip_prefix('-').map_or((1, raw), |rest| (-1, rest));
        for (i, part) in raw.splitn(3, '-').enumerate() {
            let lengths = if i == 0 { 4..=4 } else { 1..=2 };
            if !lengths.contains(&part.len()) || !part.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            out.0[i] = part.parse().ok();
        }
        out.0[0] = out.0[0].map(|y| y * sign);
        Some(out)
    }
}
/// The ends that a date gives. The second one is empty in an open range.
fn ends(v: &Value) -> Vec<Day> {
    let parts = list(&v["date-parts"]);
    if !parts.is_empty() {
        return parts.iter().take(2).map(Day::read).collect();
    }
    let raw = s(&v["raw"]);
    let ends = raw.splitn(2, '/').map(Day::written).collect::<Option<Vec<_>>>();
    let sides = || {
        let (from, to) = raw.split_once('/')?;
        match (&loose(from)?[..], &loose(to)?[..]) {
            (&[from], &[to]) => Some(vec![from, to]),
            _ => None,
        }
    };
    ends.or_else(|| loose(raw)).or_else(sides).unwrap_or_default()
}
/// A date in words or in another order, "3 March 2004", "Mar 2004",
/// "3/5/2004" (the month first), "2001–2003", "c. 1999" or "2004?".
fn loose(raw: &str) -> Option<Vec<Day>> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    // The hour of a time stamp says nothing here.
    if let Some(day) = raw.split_once('T').and_then(|(day, _)| Day::written(day)) {
        return Some(vec![day]);
    }
    let mut year = Vec::<i64>::new();
    let mut month = None;
    let mut small = Vec::<i64>::new();
    let signs = |c: char| c.is_whitespace() || "-–/.,?[]".contains(c);
    for word in raw.split(signs).filter(|w| !w.is_empty()) {
        let digits = word.bytes().all(|c| c.is_ascii_digit());
        match word.len() {
            4 if digits => year.push(word.parse().ok()?),
            1..=2 if digits => small.push(word.parse().ok()?),
            _ => {
                let word = word.to_lowercase();
                let known = |names: &[&str]| names.iter().position(|name| word.starts_with(name));
                if let Some(season) = known(&["spr", "sum", "aut", "win"]).or(known(&["fall"]).map(|_| 2)) {
                    month = Some(13 + season as i64);
                } else if let Some(at) = known(&MONTHS) {
                    month = Some(1 + at as i64);
                } else if !matches!(&*word, "c" | "ca" | "circa") {
                    return None;
                }
            }
        }
    }
    let day = |parts| Day(parts);
    match (&year[..], month, &small[..]) {
        (&[from, to], None, []) => Some(vec![day([Some(from), None, None]), day([Some(to), None, None])]),
        (&[year], _, []) => Some(vec![day([Some(year), month, None])]),
        (&[year], Some(_), &[d]) => Some(vec![day([Some(year), month, Some(d)])]),
        // The dots of "05.03.2004" do not say which one is the month.
        (&[year], Some(_), &[from, to]) => Some([from, to].map(|d| day([Some(year), month, Some(d)])).into()),
        (&[year], None, &[d, m]) if raw.contains('/') && d > 12 => Some(vec![day([Some(year), Some(m), Some(d)])]),
        (&[year], None, &[m, d]) if raw.contains('/') => Some(vec![day([Some(year), Some(m), Some(d)])]),
        _ => None,
    }
}
/// A number that sorts dates, also those before the common era.
pub(super) fn order(v: &Value, shown: impl Fn(usize) -> bool) -> String {
    let ends = ends(v);
    if ends.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for i in 0..2 {
        let mut day = ends.get(i).copied().unwrap_or_default().0;
        day.iter_mut().enumerate().filter(|(kind, _)| !shown(*kind)).for_each(|(_, part)| *part = None);
        let [year, month, day] = day.map(|part| part.unwrap_or(0));
        let month = if month > 12 { 0 } else { month };
        out += &format!(
            "{:05}{month:02}{day:02}",
            if year < 0 { year } else { year.saturating_add(10_000) }.rem_euclid(10_000)
                + if year < 0 { 0 } else { 10_000 }
        );
    }
    out
}

fn part(p: &Processor, kind: usize, form: &str, v: i64) -> String {
    let text = !form.starts_with("numeric");
    match (kind, form) {
        (0, "short") => format!("{:02}", v.unsigned_abs() % 100),
        (0, _) => v.unsigned_abs().to_string(),
        (1, _) if text && (1..=12).contains(&v) => p.term(&format!("month-{v:02}"), form, false).into(),
        (1, _) if v > 12 => {
            if text {
                p.term(&format!("season-{:02}", (v - 13) % 4 + 1), form, false).into()
            } else {
                String::new()
            }
        }
        (_, "numeric-leading-zeros") => format!("{v:02}"),
        (2, "ordinal") if v > 0 && (!p.option("limit-day-ordinals-to-day-1") || v == 1) => {
            p.ordinal(v as usize, false, "day")
        }
        _ => v.to_string(),
    }
}
/// The word that says on which side of the common era a year is.
fn era(year: Option<i64>) -> Option<&'static str> {
    match year? {
        ..0 => Some("bc"),
        0..1000 => Some("ad"),
        _ => None,
    }
}
struct Field<'a> {
    kind: usize,
    text: Rich,
    prefix: &'a str,
    suffix: &'a str,
    /// A word that goes after the sign of the year.
    after: &'a str,
}

impl Eval<'_> {
    pub(super) fn date(&mut self, n: &Node) -> Rich {
        let var = n.get("variable");
        let value = &self.data[var];
        let fmt = self.p.date_format(n.get("form")).unwrap_or(n);
        let localized = fmt.has("form");
        let shown = match n.get("date-parts") {
            "year" => 1,
            "year-month" => 2,
            _ => 3,
        };
        // The parts in the order in which they are set, each with its own
        // settings and with those of the language.
        let nodes = fmt
            .elements("date-part")
            .filter_map(|node| {
                let kind = PARTS.iter().position(|name| *name == node.get("name")).filter(|kind| *kind < shown)?;
                let own = n.elements("date-part").find(|x| x.get("name") == PARTS[kind]).unwrap_or(node);
                Some((kind, node, own))
            })
            .collect::<Vec<_>>();
        let set = |node: &Node, own: &Node, text: String| {
            let mut text = Rich::text(if own.is("strip-periods") { text.replace('.', "") } else { text });
            text.format(own);
            let attr = |key: &str| own.attr(key).unwrap_or_else(|| node.get(key)).to_owned();
            (text, attr("prefix"), attr("suffix"))
        };
        if self.sorting {
            let shown = |kind: usize| nodes.iter().any(|(part, ..)| *part == kind);
            // The month of a date that has only a year is nothing to sort by.
            let says = ends(value).iter().any(|day| (0..3).any(|kind| shown(kind) && day.0[kind].is_some()));
            return if says { Rich::text(order(value, shown)) } else { Rich::default() };
        }
        let ends = ends(value);
        let suffix = if var == "issued"
            && !self.p.style.explicit_year_suffix
            && nodes.iter().any(|(kind, ..)| *kind == 0)
            && !std::mem::replace(&mut self.dated, true)
        {
            self.suffix
        } else {
            ""
        };
        if self.letter && !suffix.is_empty() {
            return Rich::text(suffix);
        }
        let Some(&first) = ends.first() else {
            // What an author wrote for a date stands in the place of its year.
            let literal = mark::read(self.p, &year(value));
            let Some((_, node, own)) = nodes.iter().find(|(kind, ..)| *kind == 0) else {
                return Rich::default();
            };
            let (mut out, prefix, after) = set(node, own, literal);
            out.join(Rich::text(suffix));
            let after = if after.trim().is_empty() { "" } else { &after };
            out.wrap(&mark::affix(self.p, &prefix), &mark::affix(self.p, after));
            return out;
        };
        let second = ends.get(1).copied();
        let open = second.is_some_and(|day| day == Day::default());
        // The largest part in which the ends differ. The parts above it are
        // set once.
        let level = second
            .filter(|_| !open)
            .and_then(|day| (0..shown).find(|&i| first.0[i] != day.0[i] && nodes.iter().any(|(kind, ..)| *kind == i)));
        let season = &value["season"];
        let field = |day: Day, kind: usize, own: &Node, node: &Node| -> Option<String> {
            let form = own.attr("form").unwrap_or_else(|| node.get("form"));
            if kind == 1 && day.0[1].is_none() && !season.is_null() {
                let number = season.as_i64().or_else(|| s(season).parse().ok());
                return Some(match number {
                    Some(n @ 1..=4) => self.p.term(&format!("season-{n:02}"), "", false).into(),
                    _ => scalar(season),
                });
            }
            day.0[kind].map(|v| part(self.p, kind, form, v))
        };
        let differs = |kind: usize| level.is_some_and(|level| kind >= level);
        let last = nodes.iter().rposition(|(kind, ..)| differs(*kind)).unwrap_or(0);
        // One word for the era of both years.
        let eras = (era(first.0[0]), second.filter(|_| level == Some(0)).map(|day| era(day.0[0])));
        let mut sides = [Vec::<Field<'_>>::new(), Vec::new()];
        let mut sep = "–";
        let texts = nodes
            .iter()
            .map(|(_, node, own)| {
                let attr = |key: &str| own.attr(key).unwrap_or_else(|| node.get(key));
                (attr("prefix"), attr("suffix"))
            })
            .collect::<Vec<_>>();
        for (side, day) in [Some(first), second.filter(|_| level.is_some())].into_iter().enumerate() {
            let Some(day) = day else { continue };
            for (i, (kind, node, own)) in nodes.iter().enumerate() {
                let after = level.is_some() && !differs(*kind) && i > last;
                if side == 0 && after || side == 1 && !after && !differs(*kind) {
                    continue;
                }
                let Some(mut text) = field(day, *kind, own, node) else {
                    continue;
                };
                let mut after_sign = "";
                if *kind == 0 {
                    let word = if side == 1 { eras.1.flatten() } else { eras.0 };
                    if let Some(word) = word
                        && !(side == 0 && eras.1 == Some(Some(word)))
                    {
                        // Chinese and Japanese write it after the sign of the year.
                        let word = self.p.term(word, "", false);
                        if !texts[i].1.trim().is_empty() { after_sign = word } else { text += word }
                    }
                }
                if side == 0 && (level.is_none() || differs(*kind)) {
                    sep = own.attr("range-delimiter").or_else(|| node.attr("range-delimiter")).unwrap_or("–");
                }
                if text.is_empty() && level.is_none() {
                    continue;
                }
                let (prefix, suffix) = texts[i];
                sides[side].push(Field {
                    kind: *kind,
                    text: set(node, own, text).0,
                    prefix,
                    suffix,
                    after: after_sign,
                });
            }
        }
        // The letter that tells two works of a year apart goes with its last year.
        let range = level.is_some() || open;
        let year_side = sides[1].iter().any(|f| f.kind == 0) as usize;
        if !open && let Some(field) = sides[year_side].iter_mut().find(|f| f.kind == 0) {
            field.text.join(Rich::text(suffix));
        }
        if range && let Some(field) = sides[0].last_mut() {
            field.suffix = "";
        }
        if let Some(field) = sides[1].first_mut() {
            field.prefix = "";
        }
        if sides[0].is_empty() {
            return Rich::default();
        }
        let count = sides[0].len() + sides[1].len();
        let mut index = 0;
        let mut out = Rich::default();
        for (side, fields) in sides.into_iter().enumerate() {
            if side == 1 && range {
                out.join(Rich::text(sep));
            }
            let mut run = Rich::default();
            for Field { kind, mut text, prefix, suffix, after } in fields {
                let (mut left, mut right) = (prefix, suffix);
                let edge = |c: char| c.is_whitespace() || "/,.-".contains(c);
                if index == 0 && localized {
                    left = left.trim_start_matches(edge);
                }
                index += 1;
                if index == count && localized && (kind != 0 || right.chars().all(char::is_whitespace)) {
                    right = if right.chars().all(edge) { "" } else { right.trim_end() };
                }
                text.wrap(&mark::affix(self.p, left), &mark::affix(self.p, right));
                text.join(Rich::text(after));
                run.append(text, fmt.get("delimiter"));
            }
            out.join(run);
        }
        if open {
            out.join(Rich::text(suffix));
        }
        out
    }
}
