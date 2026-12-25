//! Fixed line endings and measured baselines. Only split a paragraph
//! when a forced break or the changing measure cannot be expressed by
//! one set of indents and tab stops.
use super::super::{
    input::Line,
    markup::attr,
    runs::{Piece, Row, common, join},
    style::{Format, Style},
};
use super::{
    Entry, Writer,
    format::{Edges, alignment},
    paragraph::Paragraph,
};
use std::sync::Arc;

pub(super) struct Kept {
    pub style: Arc<Style>,
    pub edge: Edges,
    pub format: Format,
    pub marker: bool,
    pub leading: f64,
    pub before: Option<f64>,
    pub join: Option<char>,
}
fn spread(values: impl Iterator<Item = f64>) -> f64 {
    let (min, max) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    (max - min).max(0.)
}
fn groups(lines: &[Line], rows: &[Row], c: &Kept) -> Vec<usize> {
    let justified = lines.iter().any(|l| l.align == "justify");
    let rtl = lines.iter().any(|l| l.rtl);
    let irregular = !c.marker
        && lines.len() > 1
        && (rows.iter().any(|r| !r.tabs.is_empty())
            || spread(lines.iter().skip(usize::from(!rtl)).map(|l| c.edge.start(l))) > 0.75
            || spread(lines.iter().skip(usize::from(rtl)).map(|l| c.edge.room(l))) > 0.75);
    let mut bounds = vec![0];
    for (i, l) in lines.iter().enumerate().take(lines.len().saturating_sub(1)) {
        if irregular || l.last || (justified && l.hard_break) {
            bounds.push(i + 1)
        }
    }
    bounds.push(lines.len());
    bounds
}
impl Writer<'_> {
    pub(super) fn kept(&mut self, out: &mut Vec<Paragraph>, entry: &Entry<'_>, rows: &[Row], c: Kept) {
        let lines = &entry.text.lines;
        let cuts = groups(lines, rows, &c);
        let style = c.style;
        let initial = out.len();
        for pair in cuts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let group = &lines[a..b];
            let rtl = group.iter().any(|l| l.rtl);
            let vertical = group.iter().any(|l| l.vertical);
            let mut format = if !c.marker && (rtl || cuts.len() > 2) {
                let mut fmt = c.edge.indent(group, None, rtl, self.k);
                fmt.tabs = c.format.tabs.clone();
                fmt.after = c.format.after;
                fmt
            } else {
                let mut fmt = c.format.clone();
                if c.marker && a > 0 {
                    fmt.first = 0.;
                    fmt.tabs.clear()
                }
                fmt
            };
            if b != lines.len() {
                format.after = 0.
            }
            if rows[a..b].iter().any(|r| !r.tabs.is_empty()) {
                format.tabs = rows[a..b].iter().flat_map(|r| r.tabs.iter().cloned()).collect();
                format.tabs.sort_by(|a, b| a.position.total_cmp(&b.position))
            }
            let mut attrs = String::new();
            if let Some(alignment) = alignment(group, true)
                && style.alignment != alignment
            {
                attr(&mut attrs, "Justification", alignment)
            }
            if rtl {
                attrs.push_str(r#" ParagraphDirection="RightToLeftDirection" Composer="$ID/HL Single Optyca""#)
            }
            if vertical {
                attrs.push_str(r#" Composer="$ID/HL Single J" LeadingModel="LeadingModelRoman" AutoTcy="0" RotateSingleByteCharacters="false""#)
            }
            let mut ranges = if out.len() == initial { entry.anchors.clone() } else { String::new() };
            let mut codes = String::new();
            for i in a..b {
                let lead =
                    if i == 0 { c.leading } else { ((lines[i].baseline - lines[i - 1].baseline) * self.k).max(0.1) };
                let extra = ((lead - style.leading).abs() >= 0.01).then_some(lead);
                let pieces = &rows[i].pieces;
                for r in pieces {
                    self.range(&mut ranges, r, &style.props, extra, true, vertical)
                }
                if i + 1 < b {
                    codes.push(join(&lines[i], Some(&lines[i + 1])));
                    let last = pieces.last();
                    let br = Piece {
                        text: "\u{2028}".into(),
                        props: last.map_or(&style.props, |p| &p.props).clone(),
                        named: last.and_then(|p| p.named.clone()),
                        mark: common(pieces.iter()).mark,
                        ..Default::default()
                    };
                    self.range(&mut ranges, &br, &style.props, extra, false, vertical);
                }
            }
            if ranges.is_empty() {
                continue;
            }
            if let Some(joins) = &mut self.joins {
                if a == 0 {
                    if let Some(code) = c.join {
                        joins.push(code)
                    }
                } else if out.len() > initial {
                    joins.push(if lines[a - 1].last { 'p' } else { join(&lines[a - 1], lines.get(a)) })
                }
                joins.push_str(&codes);
            }
            out.push(Paragraph {
                style: style.clone(),
                attrs,
                format,
                before: if a == 0 { c.before } else { None },
                ranges,
                vertical,
                joins: false,
                ending: None,
                marks: common(rows[a..b].iter().flat_map(|r| &r.pieces)),
            });
        }
    }
}
