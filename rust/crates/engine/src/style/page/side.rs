//! Resolve side shares against the full inline extent. Keep the written
//! value in the document so warnings and a later edit see the same input.
use super::{PageStyle, Rect};
use crate::{Diagnostic, composed::Issue, style::dim};
use serde_json::Value;

fn numeric(value: &Value) -> Option<f64> {
    let n = match value {
        Value::Number(n) => n.as_f64()?,
        Value::Bool(v) => f64::from(u8::from(*v)),
        Value::String(s) => {
            let text = s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            if text.is_empty() {
                return Some(0.);
            }
            // Number() accepts a radix prefix only without a sign.
            let prefix = text.as_bytes().get(..2);
            let radix = match prefix {
                Some(b"0x" | b"0X") => 16,
                Some(b"0o" | b"0O") => 8,
                Some(b"0b" | b"0B") => 2,
                _ => 0,
            };
            if radix != 0 {
                let digits = text.get(2..).filter(|s| !s.is_empty())?;
                digits.chars().try_fold(0., |n, c| Some(n * f64::from(radix) + f64::from(c.to_digit(radix)?)))?
            } else {
                text.parse().ok()?
            }
        }
        _ => return None,
    };
    n.is_finite().then_some(n)
}

pub(in crate::style) fn share(value: &Value, measure: f64, gutter: f64) -> f64 {
    let charge = if measure > 0. { gutter / measure * 100. } else { 0. };
    numeric(value).map_or(33., |n| n.min(100. - charge - 1.).max(1.))
}

pub(in crate::style) fn grid_share(value: &Value) -> f64 {
    numeric(value).unwrap_or(33.).clamp(1., 99.)
}

impl PageStyle {
    /// Physical slots in logical order, including a float-only side frame.
    /// The main column is always first on a one-and-a-half layout.
    /// Use [Self::frames] for the columns that take ordinary text.
    pub fn slots(&self, page: usize, rtl: bool) -> Vec<Rect> {
        let r = self.content_area(page);
        let mode = self.writing;
        let measure = mode.measure(r);
        let depth = mode.depth(r);
        let n = self.columns.clamp(1, 64);
        let reverse = rtl && !mode.vertical();
        if let Some(frac) = self.side.filter(|_| n == 2) {
            let side = measure * frac;
            let main = measure - side - self.gutter;
            let mirrored = self.mirror && !mode.vertical() && ((self.recto(page) == self.right_binding) != reverse);
            // Left and right here refer to the flow. A mirrored RTL
            // flow is reflected once more to reach sheet coordinates.
            let left = self.side_left ^ (self.side_mirrored && mirrored) ^ reverse;
            let (start, other) = if left { (side + self.gutter, 0.) } else { (0., main + self.gutter) };
            return vec![mode.physical(r, start, 0., main, depth), mode.physical(r, other, 0., side, depth)];
        }
        let width = (measure - self.gutter * (n - 1) as f64) / n as f64;
        let mut rects = Vec::with_capacity(n);
        let mut x = 0.;
        for _ in 0..n {
            rects.push(mode.physical(r, x, 0., width, depth));
            x += width + self.gutter;
        }
        if reverse {
            rects.reverse();
        }
        rects
    }

    /// Measure of the column of floats.
    pub(crate) fn side_measure(&self) -> f64 {
        self.slots(0, false).get(1).map_or(1., |r| self.writing.measure(*r))
    }

    /// Whether a page-wide item closes the band above it: over several
    /// text columns, or over one beside a column of floats.
    pub(crate) fn banded(&self) -> bool {
        self.columns > 1
    }

    /// Whether the second slot is reserved exclusively for floats.
    pub fn has_float_side(&self) -> bool {
        self.columns == 2 && self.side.is_some() && !self.side_text
    }

    pub(in crate::style) fn side_issues(&self, full: &Value) -> Box<[Issue]> {
        let mut issues = Vec::new();
        let mut check = |layout: &Value, index: Option<usize>, extent: f64, gutter: f64| {
            if layout["layoutType"] != "oneAndHalf" {
                return;
            }
            let value = &layout["sideColumnPercent"];
            if value.is_null() {
                return;
            }
            let used = share(value, extent, gutter);
            if numeric(value) == Some(used) {
                return;
            }
            let path = match index {
                None => "layout.sideColumnPercent".to_owned(),
                Some(i) => format!("headingStyles[{i}].layout.sideColumnPercent"),
            };
            let input = match value {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.as_f64().unwrap_or_default().to_string(),
                _ => value.to_string(),
            };
            issues.push(Issue::new(
                "sideColumnPercentClamped",
                path,
                input,
                &((used * 100.).round() / 100.).to_string(),
            ));
        };
        check(&full["layout"], None, self.writing.measure(self.content_area(0)), self.gutter);
        for (i, section) in super::super::array(&full["headingStyles"]).iter().enumerate() {
            let layout = &section["layout"];
            if layout["layoutType"] != "oneAndHalf" {
                continue;
            }
            let vertical = match layout["writingMode"].as_str() {
                Some("vertical-rl" | "vertical-lr") => true,
                Some("horizontal-tb") => false,
                _ => self.writing.vertical(),
            };
            let m = &section["margins"];
            let em = self.dpi * 8. / 72.;
            let rejected = self.rejected_margins(m);
            let extent = if rejected(if vertical { "top" } else { "left" }) {
                let area = self.content_area(0);
                if vertical { area.height } else { area.width }
            } else if vertical {
                self.height
                    - dim(&m["top"], self.dpi, em, self.margins.top)
                    - dim(&m["bottom"], self.dpi, em, self.margins.bottom)
            } else {
                self.width
                    - dim(&m["left"], self.dpi, em, self.margins.left)
                    - dim(&m["right"], self.dpi, em, self.margins.right)
            };
            let default = &super::super::defaults()["layout"]["gutterWidth"];
            let gutter = dim(&layout["gutterWidth"], self.dpi, em, dim(default, self.dpi, em, 0.));
            check(layout, Some(i), extent, gutter);
        }
        issues.into_boxed_slice()
    }
}

pub(in crate::style) fn warning(issue: &Issue) -> Diagnostic {
    let (path, value, used) = (&issue.path, &issue.value, &issue.used);
    let message = if !value.trim().is_empty() && numeric(&Value::String(value.clone())).is_some() {
        format!("{path}: a side column of {value}% leaves a column with no width — cut at {used}%")
    } else {
        format!("{path}: \"{value}\" is not a percentage — the side column is cut at {used}%")
    };
    Diagnostic::warning(issue.kind, message)
}
