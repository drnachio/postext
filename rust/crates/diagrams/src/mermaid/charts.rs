//! Pie, xy and quadrant charts.
use super::common::{SourceLine, label_text, unquote};
use crate::{
    model::{Model, Parsed, Pie, Quadrant, Series, SeriesForm, Skipped, Slice, Spot, XyChart},
    pattern::re,
    text::{number, trim},
};

/// What stands between the brackets of a list, when it has them.
fn unbracketed(list: &str) -> &str {
    let list = list.strip_prefix('[').unwrap_or(list);
    list.strip_suffix(']').unwrap_or(list)
}

fn numbers(list: &str) -> Vec<f64> {
    unbracketed(list).split(',').filter_map(number).filter(|n| n.is_finite()).collect()
}

/// The labels of `[a, "b, c", d]`.
fn labels(list: &str) -> Vec<String> {
    let all = re!(r#"\s*("([^"]*)"|[^,]+)\s*(?:,|$)"#).all(unbracketed(trim(list)));
    all.iter().map(|m| m.get(2).unwrap_or_else(|| trim(m.at(1))).into()).collect()
}

pub(super) fn pie(lines: &[SourceLine], rest: &str) -> Parsed {
    let mut model = Pie {
        title: re!(r"\btitle\s+(.+)$").find(rest).map(|m| label_text(m.at(1))),
        show_data: re!(r"\bshowData\b").test(rest),
        slices: vec![],
    };
    let mut skipped = Vec::new();
    for SourceLine { line, text } in lines {
        if text == "showData" {
            model.show_data = true;
        } else if let Some(m) = re!(r"^title\s+(.+)$").find(text) {
            model.title = Some(label_text(m.at(1)));
        } else if let Some(m) =
            re!(r#"^("[^"]*"|'[^']*'|[^:]+?)\s*:\s*([-+]?\d*\.?\d+(?:e[-+]?\d+)?)\s*$"#, "i").find(text)
        {
            let value = number(m.at(2)).unwrap_or_default();
            model.slices.push(Slice { label: label_text(unquote(m.at(1))), value });
        } else {
            skipped.push(Skipped { line: *line, text: text.clone() });
        }
    }
    let title = model.title.clone().filter(|t| !t.is_empty());
    Parsed { title, skipped, ..Parsed::new(Model::Pie(model)) }
}

/// A line that describes an axis: its title and its labels or its range.
#[derive(Default)]
struct Axis {
    title: Option<String>,
    categories: Option<Vec<String>>,
    range: Option<[f64; 2]>,
}

impl Axis {
    fn read(text: &str) -> Self {
        let mut out = Self::default();
        let mut rest = trim(text);
        if let Some(m) = re!(r#"^("[^"]*"|[^\s[\d-][^\s[]*)\s*"#).find(rest) {
            out.title = Some(label_text(m.at(1))).filter(|t| !t.is_empty());
            rest = &rest[m.end()..];
        }
        if let Some(m) = re!(r"^(-?\d*\.?\d+)\s*-->\s*(-?\d*\.?\d+)$").find(rest) {
            out.range = number(m.at(1)).zip(number(m.at(2))).map(<[f64; 2]>::from);
        } else if rest.starts_with('[') {
            out.categories = Some(labels(rest));
        }
        out
    }
}

pub(super) fn xy(lines: &[SourceLine], rest: &str) -> Parsed {
    let mut model = XyChart {
        title: None,
        horizontal: re!(r"\bhorizontal\b").test(rest),
        x_title: None,
        categories: None,
        x_range: None,
        y_title: None,
        y_range: None,
        series: vec![],
    };
    let mut skipped = Vec::new();
    for SourceLine { line, text } in lines {
        if let Some(m) = re!(r"^title\s+(.+)$").find(text) {
            model.title = Some(label_text(m.at(1)));
        } else if let Some(m) = re!(r"^x-axis\b\s*(.*)$").find(text) {
            let axis = Axis::read(m.at(1));
            model.x_title = axis.title.or(model.x_title);
            model.categories = axis.categories.or(model.categories);
            model.x_range = axis.range.or(model.x_range);
        } else if let Some(m) = re!(r"^y-axis\b\s*(.*)$").find(text) {
            let axis = Axis::read(m.at(1));
            model.y_title = axis.title.or(model.y_title);
            model.y_range = axis.range.or(model.y_range);
        } else if let Some(m) = re!(r#"^(bar|line)\s*(?:("[^"]*")\s*)?(\[.*\])$"#).find(text) {
            model.series.push(Series {
                form: if m.at(1) == "bar" { SeriesForm::Bar } else { SeriesForm::Line },
                label: m.get(2).map(|l| unquote(l).into()),
                values: numbers(m.at(3)),
            });
        } else if text == "horizontal" {
            model.horizontal = true;
        } else {
            skipped.push(Skipped { line: *line, text: text.clone() });
        }
    }
    let title = model.title.clone().filter(|t| !t.is_empty());
    Parsed { title, skipped, ..Parsed::new(Model::XyChart(model)) }
}

pub(super) fn quadrant(lines: &[SourceLine]) -> Parsed {
    let mut model = Quadrant {
        title: None,
        x_low: None,
        x_high: None,
        y_low: None,
        y_high: None,
        quadrants: Default::default(),
        points: vec![],
    };
    let mut skipped = Vec::new();
    for SourceLine { line, text } in lines {
        if let Some(m) = re!(r"^title\s+(.+)$").find(text) {
            model.title = Some(label_text(m.at(1)));
        } else if let Some(m) = re!(r"^x-axis\s+(.+?)(?:\s*-->\s*(.+))?$").find(text) {
            model.x_low = Some(label_text(m.at(1)));
            model.x_high = m.get(2).map(label_text).or(model.x_high);
        } else if let Some(m) = re!(r"^y-axis\s+(.+?)(?:\s*-->\s*(.+))?$").find(text) {
            model.y_low = Some(label_text(m.at(1)));
            model.y_high = m.get(2).map(label_text).or(model.y_high);
        } else if let Some(m) = re!(r"^quadrant-([1-4])\s+(.+)$").find(text) {
            let place = usize::from(m.at(1).as_bytes()[0] - b'1');
            model.quadrants[place] = Some(label_text(m.at(2)));
        } else if let Some(m) = re!(r"^(.+?)(?::::([\w-]+))?\s*:\s*\[\s*([\d.]+)\s*,\s*([\d.]+)\s*\]").find(text) {
            model.points.push(Spot {
                label: label_text(m.at(1)),
                x: number(m.at(3)).unwrap_or(f64::NAN),
                y: number(m.at(4)).unwrap_or(f64::NAN),
                classes: m.get(2).map(Into::into).into_iter().collect(),
            });
        } else if !re!(r"^classDef\b").test(text) {
            skipped.push(Skipped { line: *line, text: text.clone() });
        }
    }
    let title = model.title.clone().filter(|t| !t.is_empty());
    Parsed { title, skipped, ..Parsed::new(Model::Quadrant(model)) }
}
