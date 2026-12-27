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

/// The paragraphs of one box, by the line that opens each of them.
pub(super) struct Groups {
    heads: Vec<(usize, String, Tabs)>,
    pub justify_last: bool,
}

impl Groups {
    /// The properties of the paragraph that opens at this line.
    pub fn head(&self, line: usize) -> Option<&str> {
        self.heads.iter().find(|h| h.0 == line).map(|h| &*h.1)
    }

    pub fn tabs(&self, line: usize) -> &[super::tabs::Stop] {
        self.heads.iter().rev().find(|h| h.0 <= line).map_or(&[], |h| h.2.line(line - h.0))
    }
}

/// The lines that cannot follow the one before in the same paragraph. Its
/// first line can start anywhere, the others share the edges that their
/// alignment holds. Words beside a drop cap or a figure do not.
pub(super) fn cuts(
    lines: &[PlacedLine],
    align: Alignment,
    start: impl Fn(&PlacedLine) -> f64,
    end: impl Fn(&PlacedLine) -> f64,
) -> Vec<usize> {
    let rtl = lines[0].line.rtl;
    let (held, far) = match align {
        Alignment::Justify | Alignment::Center => (true, true),
        Alignment::Right => (rtl, !rtl),
        Alignment::Left => (!rtl, rtl),
        Alignment::End => (false, true),
        _ => (true, false),
    };
    let moved = |a: f64, b: f64| (a - b).abs() > 0.05;
    let mut out = vec![];
    let mut open = 0;
    for i in 1..lines.len() {
        if held && i > open + 1 && moved(start(&lines[i]), start(&lines[open + 1]))
            || far && moved(end(&lines[i]), end(&lines[open]))
        {
            out.push(i);
            open = i;
        }
    }
    out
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
        let ending = ending(tail, align, text);
        let body = edges == Edges::RtlBody;
        let near = |l: &PlacedLine| if body { Edges::right(l) } else { inline(l) };
        let far = |l: &PlacedLine| match vertical {
            _ if body => l.bounds.x,
            true => l.bounds.y + l.line.measure,
            false => Edges::right(l),
        };
        let mut opens = vec![0];
        opens.extend(cuts(lines, align, near, far));
        let last = opens[opens.len() - 1];
        let separate = match ending {
            Ending::Right => true,
            Ending::Justify => lines[last..lines.len() - 1].iter().all(|l| l.line.space_ratio.is_none()),
            Ending::Ordinary => false,
        };
        if separate && lines.len() - last > 1 {
            opens.push(lines.len() - 1);
        }
        let margin = twips(slack, dpi);
        let mut heads = Vec::with_capacity(opens.len());
        for (k, &from) in opens.iter().enumerate() {
            let to = opens.get(k + 1).copied().unwrap_or(lines.len());
            let group = &lines[from..to];
            // Only the last line of the text can end in another way.
            let end = if to == lines.len() { ending } else { Ending::Ordinary };
            let jc = match align {
                _ if end == Ending::Right && group.len() == 1 => "right",
                Alignment::Justify
                    if (end == Ending::Justify && group.len() == 1)
                        || group.iter().any(|l| l.line.space_ratio.is_some()) =>
                {
                    "both"
                }
                Alignment::Center => "center",
                Alignment::Right if !rtl => "right",
                Alignment::Left if rtl => "right",
                Alignment::End => "right",
                _ => "left",
            };
            let mut indent = [margin, 0, 0];
            if matches!(jc, "both" | "center") {
                indent[1] = margin;
            }
            if jc == "right" {
                indent = [0, margin, 0];
            }
            let lead = inline(&group[0]);
            if body {
                indent = bidi_indents(group, jc, rect, dpi);
            } else if k > 0 && separate && to == lines.len() {
                // The proof sign, or the full line that carries it.
                let right = twips(rect.right() - lead - tail.line.measure, dpi);
                indent = [if jc == "right" { 0 } else { twips(lead - rect.x, dpi) }, right, 0];
            } else if edges != Edges::RtlMarker {
                let normal = group.get(1).map_or(lead, &inline);
                indent[0] += twips(normal - start, dpi);
                indent[2] = twips(lead - normal, dpi);
                if rtl && jc == "right" {
                    // The end of a line set right to left is its left edge.
                    indent = [0, twips(lead - rect.x, dpi).max(0), 0];
                } else if !vertical && matches!(jc, "both" | "center" | "right") {
                    indent[1] = twips(rect.right() - Edges::right(&group[0]), dpi).max(0);
                }
            }
            let tabs = if (jc == "left" || jc == "both" && end != Ending::Justify) && !rtl && !vertical {
                self.tabs(group, rect.x, indent[0])?
            } else {
                Tabs::default()
            };
            heads.push((from, paragraph(name, pitch, rtl, jc, indent, 0, tabs.xml())?, tabs));
        }
        Ok(Groups { heads, justify_last: ending == Ending::Justify })
    }
}
