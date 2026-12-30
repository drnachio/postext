pub(super) mod side;
use super::{Color, WritingMode, flag, number, pixels, string};
use crate::{Diagnostic, Error, Rect, Result};
use serde_json::Value;

/// Margins of the content area, in document pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /// Top margin.
    pub top: f64,
    /// Right margin.
    pub right: f64,
    /// Bottom margin.
    pub bottom: f64,
    /// Left margin.
    pub left: f64,
}

/// Resolved page geometry and reading order.
#[derive(Clone, Debug, PartialEq)]
pub struct PageStyle {
    /// Physical pixels per inch used for point and metric dimensions.
    pub dpi: f64,
    /// Trim width.
    pub width: f64,
    /// Trim height.
    pub height: f64,
    /// Geometry of the untrimmed sheet when crop marks are enabled.
    pub cut_lines: Option<std::sync::Arc<super::CutLines>>,
    /// Unmirrored page margins.
    pub margins: Insets,
    /// Exchange inside and outside margins on the verso.
    pub mirror: bool,
    /// Number of principal text frames.
    pub columns: usize,
    /// Inter-column gap in pixels.
    pub gutter: f64,
    /// Side column share of the full inline extent before deducting the gutter.
    pub side: Option<f64>,
    /// Place the side frame at the leading edge of an unmirrored flow.
    pub side_left: bool,
    /// Swap inner and outer positions when the binding and margins mirror the flow.
    pub side_mirrored: bool,
    /// Whether the side frame takes part in the main text flow.
    pub side_text: bool,
    /// Stack and advance directions.
    pub writing: WritingMode,
    /// Right binding. Physical spread positions follow this setting.
    pub right_binding: bool,
    /// Horizontal page flow starts at the right edge. Vertical page flow
    /// already has its own mapping independently of the text direction.
    pub mirrored_flow: bool,
    /// Balance the final column band.
    pub balance: bool,
    /// Enable local Markdown column groups and cuts inside boxed groups.
    /// A historical opt-out leaves ordinary page columns available.
    pub flow: bool,
    /// Pages of the book before the first one, in a book that continues a
    /// longer one. An odd number makes the first page a verso.
    pub before: usize,
    /// Starting page number.
    pub first_number: i64,
    /// Numbering format, for example decimal or lower-roman.
    pub numbering: String,
    /// Page background.
    pub background: Color,
}

// The two-column preset is separate. Round before cutting frames, keeping
// the supplied value on the document for diagnostics and round trips.
pub(crate) fn column_count(value: &Value) -> usize {
    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())
        .filter(|n| n.is_finite())
        .unwrap_or(3.)
        .round()
        .clamp(3., 8.) as usize
}

impl PageStyle {
    pub(crate) fn column_warnings(config: &Value, out: &mut Vec<Diagnostic>) {
        let mut check = |layout: &Value, style: Option<usize>| {
            if layout["layoutType"] != "multiple" {
                return;
            }
            let Some(value) = layout.get("columnCount") else { return };
            let used = column_count(value);
            if value.as_f64() == Some(used as f64) {
                return;
            }
            let path = match style {
                None => "layout.columnCount".to_owned(),
                Some(i) => format!("headingStyles[{i}].layout.columnCount"),
            };
            let input = match value {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.as_f64().unwrap_or_default().to_string(),
                _ => value.to_string(),
            };
            out.push(Diagnostic::warning(
                "columnCountClamped",
                format!("{path}: {input} is not a column count from 3 to 8 — the page is cut into {used} columns"),
            ));
        };
        check(&config["layout"], None);
        if let Some(styles) = config["headingStyles"].as_array() {
            for (i, style) in styles.iter().enumerate() {
                check(&style["layout"], Some(i));
            }
        }
    }

    /// A partial design can change the trim while retaining the book's
    /// cover margins. Drop the pair on an axis only when there is no room
    /// left on that axis. Malformed measures still reach the page reader.
    pub(super) fn rejected_margins(&self, m: &Value) -> impl Fn(&str) -> bool + use<> {
        let resolve = |key: &str, base| {
            if m[key].is_null() { Some(base) } else { pixels(&m[key], self.dpi, self.dpi * 8. / 72.).ok() }
        };
        let b = self.margins;
        let x = resolve("left", b.left).zip(resolve("right", b.right));
        let y = resolve("top", b.top).zip(resolve("bottom", b.bottom));
        let wide = x.is_some_and(|(l, r)| self.width - l - r < 1.);
        let tall = y.is_some_and(|(t, b)| self.height - t - b < 1.);
        move |key| match key {
            "left" | "right" => wide,
            "top" | "bottom" => tall,
            _ => false,
        }
    }

    pub(super) fn read(config: &Value) -> Result<Self> {
        let p = &config["page"];
        let layout = &config["layout"];
        let dpi = number(&p["dpi"], 300.0);
        if !(1.0..=96_000.0).contains(&dpi) {
            return Err(Error::Configuration("invalid page resolution".into()));
        }
        let dim = |v: &Value| pixels(v, dpi, dpi * 8.0 / 72.0);
        let width = dim(&p["width"])?;
        let height = dim(&p["height"])?;
        let m = &p["margins"];
        let margins = Insets {
            top: dim(&m["top"])?,
            right: dim(&m["right"])?,
            bottom: dim(&m["bottom"])?,
            left: dim(&m["left"])?,
        };
        let gutter = dim(&layout["gutterWidth"])?;
        let writing = match string(&layout["writingMode"], "horizontal-tb") {
            "vertical-rl" => WritingMode::VerticalRl,
            "vertical-lr" => WritingMode::VerticalLr,
            "horizontal-tb" => WritingMode::Horizontal,
            name => return Err(Error::Configuration(format!("unknown writing mode {name}"))),
        };
        let mut side = None;
        let columns = match string(&layout["layoutType"], "double") {
            "single" => 1,
            "double" => 2,
            "multiple" => column_count(&layout["columnCount"]),
            "oneAndHalf" => {
                let measure = if writing.vertical() {
                    height - margins.top - margins.bottom
                } else {
                    width - margins.left - margins.right
                };
                side = Some(side::share(&layout["sideColumnPercent"], measure, gutter) / 100.);
                2
            }
            name => return Err(Error::Configuration(format!("unknown page layout {name}"))),
        };
        let balance = &config["headings"]["balancing"];
        let result = Self {
            dpi,
            width,
            height,
            cut_lines: super::CutLines::read(&p["cutLines"], dpi)?,
            margins,
            mirror: flag(&m["mirror"], false),
            columns,
            gutter,
            side,
            side_left: matches!(layout["sideColumnSide"].as_str(), Some("left" | "inner")),
            side_mirrored: matches!(layout["sideColumnSide"].as_str(), Some("inner" | "outer")),
            side_text: layout["sideColumnRole"] != "floats",
            writing,
            right_binding: p["binding"] == "right",
            mirrored_flow: !writing.vertical() && config["direction"] == "rtl",
            balance: flag(&balance["enabled"], true) && flag(&balance["trailing"], true),
            flow: flag(&layout["flowColumns"], true),
            before: 0,
            first_number: p["pageNumbering"]["startAt"].as_i64().unwrap_or(1),
            numbering: string(&p["pageNumbering"]["format"], "decimal").to_owned(),
            background: Color::read(&p["backgroundColor"], Color::CLEAR),
        };
        result.validate()?;
        Ok(result)
    }
    /// Reject impossible, nonfinite or unbounded geometry.
    pub fn validate(&self) -> Result<()> {
        let area = self.content_area(0);
        if self.width <= 0.0
            || self.height <= 0.0
            || !self.sheet().is_valid()
            || !area.is_valid()
            || area.height < 1.0
            || !(1..=64).contains(&self.columns)
            || !self.gutter.is_finite()
            || self.gutter < 0.0
            || self.side.is_some_and(|s| !(0.01..=0.99).contains(&s))
            || self.slots(0, false).iter().any(|r| !r.is_valid() || r.width < 1.0 || r.height < 1.0)
        {
            return Err(Error::Configuration("page margins, columns and gutter leave no usable frame".into()));
        }
        Ok(())
    }
    /// Distance between the sheet edge and the trim.
    pub fn trim_offset(&self) -> f64 {
        self.cut_lines.as_ref().map_or(0., |m| m.inset())
    }
    /// Full physical page, including margins for registration marks.
    pub fn sheet(&self) -> Rect {
        let t = self.trim_offset() * 2.;
        Rect::new(0., 0., self.width + t, self.height + t)
    }
    /// Full trim rectangle in sheet coordinates.
    pub fn trim(&self) -> Rect {
        let t = self.trim_offset();
        Rect::new(t, t, self.width, self.height)
    }
    /// Limits of printed artwork, including any bleed.
    pub fn bleed(&self) -> Rect {
        let b = self.cut_lines.as_ref().map_or(0., |m| m.bleed);
        let t = self.trim_offset() - b;
        Rect::new(t, t, self.width + b * 2., self.height + b * 2.)
    }
    /// Map an unrotated physical sheet to the axes of a 1.x template.
    /// Use the actual trim of the sheet, including a possible foldout.
    /// Physical glyph and hit-test coordinates already include this turn.
    pub fn page_to_flow(&self, trim: Rect) -> crate::Transform {
        Self::axes(self.writing, self.mirrored_flow, trim)
    }
    pub(crate) fn axes(writing: WritingMode, mirrored: bool, trim: Rect) -> crate::Transform {
        use crate::Transform;
        let width = trim.x * 2. + trim.width;
        match writing {
            WritingMode::VerticalRl => Transform([0., -1., 1., 0., 0., width]),
            WritingMode::VerticalLr => Transform([0., 1., 1., 0., 0., 0.]),
            WritingMode::Horizontal if mirrored => Transform([-1., 0., 0., 1., width, 0.]),
            WritingMode::Horizontal => Transform::IDENTITY,
        }
    }
    /// Inverse of [PageStyle::page_to_flow], for template and exchange data.
    pub fn flow_to_page(&self, trim: Rect) -> crate::Transform {
        self.page_to_flow(trim).inverse().expect("orthogonal page axes")
    }
    /// Whether a zero-based page is the front of its leaf.
    pub fn recto(&self, page: usize) -> bool {
        (page + self.before).is_multiple_of(2)
    }
    /// The first verso from a zero-based page on, where a spread opens.
    pub(crate) fn spread_from(&self, page: usize) -> usize {
        page + usize::from(self.recto(page))
    }
    /// The leaf of a zero-based page, counted from the front of the book.
    pub(crate) fn leaf(&self, page: usize) -> usize {
        (page + self.before) / 2
    }
    /// Content area for a zero-based physical page.
    pub fn content_area(&self, page: usize) -> Rect {
        let m = self.margins;
        let t = self.trim_offset();
        let width = self.width - m.left - m.right;
        // Reflect the resolved rectangle about the physical sheet. A
        // separately converted right inset can differ by one rounding
        // step, which propagates through a facing grid and its lettering.
        let mut x = m.left + t;
        if self.mirror && self.recto(page) == self.right_binding {
            x = self.sheet().width - (x + width);
        }
        Rect::new(x, m.top + t, width, self.height - m.top - m.bottom)
    }
    /// Text frames in reading order. Vertical columns of lines can stack
    /// into multiple bands separated by horizontal gutters.
    pub fn frames(&self, page: usize, rtl: bool) -> Vec<Rect> {
        let mut slots = self.slots(page, rtl);
        if self.has_float_side() {
            slots.pop();
        }
        slots
    }
}
