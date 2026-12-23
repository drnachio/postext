//! Choose Word paragraph boundaries from already placed lines.
//! Only split a fixed text box when a line needs its own alignment.
//! Both paragraphs remain inside the same bookmark.
use super::{PageWriter, Result, tabs::Tabs, text::paragraph, twips};
use crate::{Alignment, PlacedLine, Rect, markup::Text};

/// A body line occupies its logical measure. The marker beside it
/// has its own physical edge and sets direction on the run instead.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Edges {
    Frame,
    RtlBody,
    RtlMarker,
}

impl Edges {
    pub fn of(first: &PlacedLine, role: &str, slot: bool) -> Self {
        if slot || !first.line.rtl || first.line.writing.vertical() {
            return Self::Frame;
        }
        match role {
            "body" | "list" | "quote" | "footnote" => Self::RtlBody,
            "marker" => Self::RtlMarker,
            _ => Self::Frame,
        }
    }

    pub fn right(line: &PlacedLine) -> f64 {
        line.bounds.x + line.line.measure
    }

    pub fn left(placed: &PlacedLine) -> f64 {
        let start = placed.bounds.x;
        let line = &placed.line;
        let ink = line
            .runs
            .iter()
            .filter(|r| !r.text.is_empty())
            .map(|r| start + line.alignment + r.start)
            .fold(start, f64::min);
        if ink < start - 0.05 { ink } else { start }
    }
}

// Word reads left/right as start/end in a bidi paragraph. Derive
// both the first-line displacement and a hanging indent from the
// physical right edges of the actual lines in this fragment.
fn bidi_indents(group: &[PlacedLine], jc: &str, rect: Rect, dpi: f64) -> [i64; 3] {
    let first = &group[0];
    let regular = Edges::right(group.get(1).unwrap_or(first));
    let mut start = 0;
    let mut extra = 0;
    if jc != "right" {
        start = twips(rect.right() - regular, dpi);
        extra = twips(regular - Edges::right(first), dpi);
    }
    let mut end = if jc == "left" { 0 } else { twips(Edges::left(first) - rect.x, dpi) };
    if jc == "center" {
        // Remove equal inset on both sides without moving either axis.
        let room = start.min(start + extra).min(end).max(0);
        start -= room;
        end -= room;
    }
    [start, end, extra]
}

pub(super) struct Measure<'a> {
    pub edges: Edges,
    pub name: &'a str,
    pub pitch: i64,
    pub align: Alignment,
    pub start: f64,
    pub rect: Rect,
    pub slack: f64,
}

pub(super) struct Groups {
    pub head: String,
    pub tabs: Tabs,
    pub split: Option<(usize, String)>,
    pub justify_last: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    Ordinary,
    Justify,
    Right,
}

fn ending(tail: &PlacedLine, align: Alignment, text: Option<&Text>) -> Ending {
    let line = &tail.line;
    if !line.last
        || line.rtl
        || line.writing.vertical()
        || !matches!(align, Alignment::Left | Alignment::Start | Alignment::Justify)
    {
        return Ending::Ordinary;
    }
    let Some(mark) = text.and_then(|t| t.spans.last()).filter(|s| s.proof_end()) else {
        return Ending::Ordinary;
    };
    // Empty leading advances have no character to carry a tab. Use
    // the end of the actual measure, including on a continuation.
    if line.plain == mark.range
        && line.runs.first().is_some_and(|r| r.start > 0. && !r.rtl())
        && (line.advance - line.measure).abs() <= 0.05
    {
        return Ending::Right;
    }
    // As in the display list, a proof line just wider than its
    // measure is justified, even on the last line. Compare the
    // placed advances including the space before the sign.
    if align == Alignment::Justify && line.advance > line.measure && line.runs.iter().any(|r| r.space) {
        return Ending::Justify;
    }
    Ending::Ordinary
}

impl PageWriter<'_, '_> {
    pub(super) fn groups(
        &self,
        lines: &[PlacedLine],
        text: Option<&Text>,
        measure: Measure<'_>,
        inline: impl Fn(&PlacedLine) -> f64,
    ) -> Result<Groups> {
        let Measure { edges, name, pitch, align, start, rect, slack } = measure;
        let dpi = self.dpi;
        let first = &lines[0];
        let tail = &lines[lines.len() - 1];
        let rtl = first.line.rtl && edges != Edges::RtlMarker;
        let vertical = first.line.writing.vertical();
        let end = ending(tail, align, text);
        let force_end = end == Ending::Justify;
        let separate = match end {
            Ending::Right => true,
            Ending::Justify => lines[..lines.len() - 1].iter().all(|l| l.line.space_ratio.is_none()),
            Ending::Ordinary => false,
        };
        let split_at = lines.len() - usize::from(lines.len() > 1 && separate);
        let group = &lines[..split_at];
        let jc = match align {
            _ if end == Ending::Right && split_at == lines.len() => "right",
            Alignment::Justify
                if (force_end && split_at == lines.len()) || group.iter().any(|l| l.line.space_ratio.is_some()) =>
            {
                "both"
            }
            Alignment::Center => "center",
            Alignment::Right if !rtl => "right",
            Alignment::Left if rtl => "right",
            Alignment::End => "right",
            _ => "left",
        };
        let margin = twips(slack, dpi);
        let mut indent = [margin, 0, 0];
        if matches!(jc, "both" | "center") {
            indent[1] = margin;
        }
        if jc == "right" {
            indent = [0, margin, 0];
        }
        if edges == Edges::RtlBody {
            indent = bidi_indents(group, jc, rect, dpi);
        } else if group.len() == 1 && split_at < lines.len() {
            indent[0] += twips(inline(first) - start, dpi);
        } else if group.len() > 1 {
            let normal = inline(&lines[1]);
            indent[0] += twips(normal - start, dpi);
            indent[2] = twips(inline(first) - normal, dpi);
        }
        let tabs = if (jc == "left" || jc == "both" && !force_end) && !rtl && !vertical {
            self.tabs(group, rect.x, indent[0])?
        } else {
            Tabs::default()
        };
        let head = paragraph(name, pitch, rtl, jc, indent, 0, tabs.xml())?;
        let split = if split_at < lines.len() {
            let at = twips(inline(tail) - rect.x, dpi);
            let right = twips(rect.right() - inline(tail) - tail.line.measure, dpi);
            let (align, indent) =
                if end == Ending::Right { ("right", [0, right, 0]) } else { ("both", [at, right, 0]) };
            Some((split_at, paragraph(name, pitch, rtl, align, indent, 0, "")?))
        } else {
            None
        };
        Ok(Groups { head, tabs, split, justify_last: force_end })
    }
}
