//! Resolve the character grid once so that every page consumer sees the
//! same gutters and margins, including reference passes and exercises.
use super::{PageStyle, TextStyle, WritingMode, dim};
use crate::{Error, Rect, Result};
use serde_json::{Value, json};

/// Resolved character grid, measured in physical page pixels. Counts refer to
/// the main column. Use [CharacterGrid::cell] for an individual square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterGrid {
    /// Whole characters along a line.
    pub chars_per_line: usize,
    /// Number of lines along the block axis.
    pub lines_per_page: usize,
    /// Whole characters in the optional side column.
    pub side_chars: usize,
    /// Character cell side in pixels.
    pub em: f64,
    /// Distance between adjacent baselines.
    pub pitch: f64,
    /// Gutter width in body characters.
    pub gutter_em: usize,
    /// Requested character count when it exceeded the available width.
    pub clamped_chars: Option<usize>,
    /// Requested line count when it exceeded the available depth.
    pub clamped_lines: Option<usize>,
    /// Show the grid overlay when an editor requests guides.
    pub show: bool,
    /// Writing axes of this grid.
    pub writing: WritingMode,
}
fn count(v: &Value) -> Option<usize> {
    v.as_f64()
        .or_else(|| v.as_str()?.trim().parse().ok())
        .filter(|n| n.is_finite() && *n >= 1.)
        .map(|n| n.floor() as usize)
}
const EPS: f64 = 1e-9;
impl CharacterGrid {
    /// Physical cell in a specific column, with zero-based row and character
    /// offsets. This does not materialize a matrix of the other cells.
    pub fn cell(&self, frame: Rect, row: usize, character: usize) -> Option<Rect> {
        if row >= self.lines_per_page || character >= ((self.writing.measure(frame) / self.em + EPS).floor() as usize) {
            return None;
        }
        let offset =
            if self.writing.vertical() { (self.pitch - self.em) * 0.5 } else { self.pitch * 0.8 - self.em * 0.88 };
        Some(self.writing.physical(
            frame,
            character as f64 * self.em,
            row as f64 * self.pitch + offset,
            self.em,
            self.em,
        ))
    }
    pub(super) fn resolve(page: &mut PageStyle, text: &TextStyle, full: &mut Value) -> Result<Option<Self>> {
        let grid = &full["cjk"]["grid"];
        if grid["enabled"] != true {
            return Ok(None);
        }
        let writing = page.writing;
        let area = page.content_area(0);
        let width = writing.measure(area);
        let depth = writing.depth(area);
        let em = text.size;
        let pitch = text.leading;
        let columns = page.columns;
        let gutter_em = if columns > 1 {
            (dim(&full["layout"]["gutterWidth"], page.dpi, em, page.gutter) / em).round().max(1.) as usize
        } else {
            0
        };
        let gutter = gutter_em as f64 * em;
        let side_chars = page.side.map_or(0, |p| {
            let max = ((width / em + EPS).floor() - gutter_em as f64 - 1.).max(1.);
            (width * p.clamp(0.01, 0.99) / em).round().clamp(1., max) as usize
        });
        let primary = if side_chars == 0 { columns } else { 1 };
        let used = gutter * (columns - 1) as f64 + side_chars as f64 * em;
        let max_chars = (((width - used) / primary as f64 / em + EPS).floor().max(1.)) as usize;
        let max_lines = ((depth / pitch + EPS).floor().max(1.)) as usize;
        let requested = count(&grid["charsPerLine"]);
        let lines = count(&grid["linesPerPage"]);
        let chars_per_line = requested.unwrap_or(max_chars).min(max_chars);
        let lines_per_page = lines.unwrap_or(max_lines).min(max_lines);
        let inline = chars_per_line as f64 * primary as f64 * em + used;
        let block = lines_per_page as f64 * pitch;
        if !inline.is_finite()
            || !block.is_finite()
            || inline > writing.measure(page.trim()) + EPS
            || block > writing.depth(page.trim()) + EPS
        {
            return Err(Error::Configuration("character grid does not fit on the page".into()));
        }
        let (x, y) = ((width - inline) / 2., (depth - block) / 2.);
        let (x, y) = if writing.vertical() { (y, x) } else { (x, y) };
        page.margins.top += y;
        page.margins.bottom += y;
        page.margins.left += x;
        page.margins.right += x;
        let show = grid["show"] == true;
        let px = |value: f64| json!({"unit":"px","value":value});
        let margins = &mut full["page"]["margins"];
        for (key, value) in [
            ("top", page.margins.top),
            ("right", page.margins.right),
            ("left", page.margins.left),
            ("bottom", page.margins.bottom),
        ] {
            margins[key] = px(value)
        }
        if columns > 1 {
            page.gutter = gutter;
            full["layout"]["gutterWidth"] = px(gutter);
        }
        if side_chars > 0 {
            // PageStyle stores a fraction of the available text width. The
            // configuration expresses the share of the full measure.
            page.side = Some(side_chars as f64 * em / (inline - gutter));
            full["layout"]["sideColumnPercent"] = json!(100. * side_chars as f64 * em / inline);
        }
        full["cjk"]["grid"]["charsPerLine"] = json!(chars_per_line);
        full["cjk"]["grid"]["linesPerPage"] = json!(lines_per_page);
        page.validate()?;
        Ok(Some(Self {
            chars_per_line,
            lines_per_page,
            side_chars,
            em,
            pitch,
            gutter_em,
            clamped_chars: requested.filter(|&n| n > max_chars),
            clamped_lines: lines.filter(|&n| n > max_lines),
            show,
            writing,
        }))
    }
}
