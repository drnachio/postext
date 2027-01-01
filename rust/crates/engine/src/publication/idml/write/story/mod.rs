//! Paragraph decisions are shared by independent frames, threaded text,
//! table cells, and master stories.
mod format;
mod kept;
mod paragraph;
use super::{
    Writer,
    input::Text,
    markup::{attr, part},
    parts::Part,
    runs::{Piece, common, join},
    style::{Format, Tab},
};
use format::{Edges, alignment, dominant};
use kept::Kept;
use paragraph::{Paragraph, serialize};
use std::{borrow::Cow, fmt::Write};

pub(super) struct Entry<'a> {
    pub text: Cow<'a, Text>,
    pub frame: String,
    pub style: Option<String>,
    pub callout: Option<String>,
    pub anchors: String,
    pub anchor_height: f64,
    pub carry: bool,
    pub forced: bool,
    pub scale: f64,
}
impl<'a> Entry<'a> {
    pub fn new(t: &'a Text) -> Self {
        Self {
            text: Cow::Borrowed(t),
            frame: String::new(),
            style: None,
            callout: None,
            anchors: String::new(),
            anchor_height: 0.,
            carry: false,
            forced: false,
            scale: 1.,
        }
    }
}
pub(super) fn label(keep: bool, codes: &str) -> String {
    let policy = if keep { "k" } else { "r" };
    format!(r#"<Label><KeyValuePair Key="postext:thread" Value="{policy}:{codes}"/></Label>"#)
}
pub(super) fn story(id: &str, paras: &str, rtl: bool, vertical: bool) -> Part {
    let orientation = if vertical { "Vertical" } else { "Horizontal" };
    let direction = if rtl { "RightToLeftDirection" } else { "LeftToRightDirection" };
    let mut xml = part("Story");
    write!(xml,r#"<Story Self="{id}" AppliedTOCStyle="n" TrackChanges="false" StoryTitle="$ID/" AppliedNamedGrid="n"><StoryPreference OpticalMarginAlignment="false" OpticalMarginSize="12" FrameType="TextFrameType" StoryOrientation="{orientation}" StoryDirection="{direction}"/><InCopyExportOption IncludeGraphicProxies="true" IncludeAllResources="false"/>"#).expect("String writer");
    xml.push_str(paras);
    xml.push_str("</Story></idPkg:Story>");
    Part { id: id.to_owned(), xml }
}
/// A story can contain paragraphs with different base directions.
/// Vertical paragraphs already specify their own composer.
fn right_to_left(attrs: &mut String, vertical: bool) {
    attrs.push_str(r#" ParagraphDirection="RightToLeftDirection""#);
    if !vertical {
        attrs.push_str(r#" Composer="$ID/HL Single Optyca""#);
    }
}

impl Writer<'_> {
    pub(super) fn emit_story(&mut self, id: &str, items: &[Entry<'_>], labelled: bool) -> String {
        let rtl = items.iter().any(|e| e.text.lines.iter().any(|l| l.rtl));
        let vertical = items.iter().any(|e| e.text.vertical());
        let saved = self.joins.take();
        if labelled {
            self.joins = Some(String::new())
        }
        let paras = self.paragraphs(items, false);
        if self.styles.ready {
            self.book.stories.push(story(id, &paras, rtl, vertical))
        }
        let codes = self.joins.take();
        self.joins = saved;
        match codes {
            Some(s) if !s.is_empty() => label(self.keep(), &s),
            _ => String::new(),
        }
    }
    fn heading_after(&self, e: &Entry<'_>, next: Option<&Entry<'_>>) -> f64 {
        if self.joins.is_none() || e.text.role != "heading" {
            return 0.;
        }
        let Some(next) = next.filter(|n| !n.carry && n.frame == e.frame) else { return 0. };
        let (Some(tail), Some(head)) = (e.text.lines.last(), next.text.lines.first()) else { return 0. };
        let above = self.paragraph_design(&next.text).map_or(0., |s| s.before * next.scale * self.k);
        ((head.baseline - tail.baseline - head.line_height) * self.k - above).max(0.)
    }
    pub(super) fn paragraphs(&mut self, items: &[Entry<'_>], next_page: bool) -> String {
        let keep = self.keep();
        let edges = Edges::from(items);
        let mut marker: Option<(Vec<Piece>, f64)> = None;
        let mut paras = Vec::<Paragraph>::new();
        let mut prev: Option<&Entry<'_>> = None;
        for (i, e) in items.iter().enumerate() {
            let t = &*e.text;
            if t.lines.is_empty() {
                continue;
            }
            if t.role == "marker" {
                let runs = self.rows(t, false, false, 0.).into_iter().flat_map(|r| r.pieces).collect();
                marker = Some((runs, t.lines[0].runs.first().map_or(t.bbox.x, |r| r.x)));
                continue;
            }
            let edge = edges[e.frame.as_str()];
            let tabs = if marker.is_some() { vec![] } else { self.tabs(t, edge.right - edge.left, e.scale) };
            let mut rows = self.rows(t, keep, !tabs.is_empty(), edge.left);
            self.alternate_rows(&mut rows, t, !tabs.is_empty(), edge.left);
            // End an audience-specific paragraph at its own break. Use the
            // first shared range as the boundary without inserting a marker.
            if self.switching
                && let Some(previous) = paras.last().and_then(|p| p.marks.mark.as_deref())
                && let Some(first) = rows.first_mut().and_then(|r| r.pieces.first_mut())
                && first.mark.is_none()
                && let Some(plan) = self.plan
            {
                first.mark = plan.shared_after(previous);
            }
            let mut hang = None;
            if let Some((mut runs, x)) = marker.take() {
                for r in &mut runs {
                    r.text.push('\t')
                }
                runs.append(&mut rows[0].pieces);
                rows[0].pieces = runs;
                let start =
                    t.lines.iter().map(|l| l.runs.first().map_or(t.bbox.x, |r| r.x)).fold(f64::INFINITY, f64::min);
                hang = Some(((start - edge.left) * self.k, (x - start) * self.k));
            }
            let Some((props, chars)) = dominant(&rows) else { continue };
            let head = &t.lines[0];
            let leading = head.line_height * self.k;
            let reflow_rtl = !keep && t.lines.iter().any(|line| line.rtl);
            let align = match alignment(&t.lines, false) {
                Some("LeftJustified") if reflow_rtl => Some("RightJustified"),
                other => other,
            };
            let design = self.paragraph_design(t);
            let base = design.map(|s| (s.inset + s.indent) * e.scale);
            let mut format = edge.indent(&t.lines, base, reflow_rtl, self.k);
            // Alone in its column, a paragraph does not show what it leaves
            // free at the end.
            let end = design.filter(|s| self.joins.is_some() && !s.rtl).and_then(|s| s.end_inset);
            format.right = format.right.max(end.unwrap_or(0.) * e.scale * self.k);
            format.after =
                design.map_or_else(|| self.heading_after(e, items.get(i + 1)), |s| s.after * e.scale * self.k);
            format.tabs = tabs;
            if let Some((left, first)) = hang {
                format = Format { left, first, right: format.right, after: 0., tabs: vec![Tab::left(left)] };
            }
            let joins = !keep && e.carry && !paras.is_empty();
            if let Some(last) = paras.last().filter(|_| joins) {
                format = last.format.clone()
            }
            let name = self.style_name(e);
            let Some(style) =
                self.styles.paragraph(&name, props, leading, align.unwrap_or("LeftAlign"), &format, chars)
            else {
                continue;
            };
            if matches!(t.role.as_str(), "heading" | "opener" | "design") && self.is_title(t) {
                *self.title_styles.entry(style.id.clone()).or_default() += 1;
            }
            let mut before = None;
            let mut first_leading = leading;
            let mut code = None;
            if let (Some(last), Some(prior)) = (paras.last_mut(), prev) {
                let tail = prior.text.lines.last().expect("nonempty paragraph");
                if joins
                    && !tail.added_hyphen
                    && !tail.text.ends_with(char::is_whitespace)
                    && let Some(p) = rows[0].pieces.first_mut()
                    && !p.text.starts_with(char::is_whitespace)
                {
                    if p.variable.is_some() {
                        let space = Piece { text: " ".into(), variable: None, ..p.clone() };
                        rows[0].pieces.insert(0, space)
                    } else {
                        p.text.insert(0, ' ')
                    }
                }
                if !joins && prior.frame == e.frame {
                    let gap = (head.baseline - tail.baseline) * self.k - leading;
                    let space = gap - last.format.after;
                    if space > 0.05 {
                        let measured = (space - e.anchor_height * self.k).max(0.);
                        if measured > 0. {
                            before = Some(measured)
                        }
                    } else if space < -0.05 {
                        last.format.after = gap.max(0.);
                        if keep && gap < -0.05 {
                            first_leading = (leading + gap).max(0.1)
                        }
                    }
                }
                if keep && prior.frame != e.frame || e.forced {
                    last.ending = Some("NextFrame")
                }
                if self.joins.is_some() && !joins {
                    code = Some(if keep && e.carry {
                        join(tail, Some(head))
                    } else if e.forced {
                        'c'
                    } else {
                        'p'
                    })
                }
            }
            prev = Some(e);
            if keep {
                self.kept(
                    &mut paras,
                    e,
                    &rows,
                    Kept { style, edge, format, marker: hang.is_some(), leading: first_leading, before, join: code },
                );
                continue;
            }
            if let (Some(c), Some(codes)) = (code, &mut self.joins) {
                codes.push(c)
            }
            let mut attrs = String::new();
            if let Some(a) = align
                && style.alignment != a
            {
                attr(&mut attrs, "Justification", a)
            }
            let own = ((style.leading - leading).abs() >= 0.01).then_some(leading);
            let mut ranges = e.anchors.clone();
            for run in &rows[0].pieces {
                self.range(&mut ranges, run, &style.props, own, false, t.vertical())
            }
            if t.lines.iter().any(|l| l.added_hyphen) {
                attr(&mut attrs, "Hyphenation", true)
            }
            if reflow_rtl {
                right_to_left(&mut attrs, t.vertical());
            }
            let mut kinsoku = None;
            if t.vertical() {
                attrs.push_str(r#" Composer="$ID/HL Composer J" LeadingModel="LeadingModelRoman""#);
                let design = self.paragraph_design(t).unwrap_or(&self.design.body);
                kinsoku = match design.cjk["lineBreak"].as_str() {
                    Some("ja-very-strict" | "ja-strict") => Some("HardKinsoku"),
                    Some("ja-loose") => Some("SoftKinsoku"),
                    _ => None,
                };
                if let Some(name) = kinsoku {
                    self.book.kinsoku.insert(name);
                    self.warn("text.vertical.kinsoku","Japanese reflow uses InDesign's kinsoku rules and the document's character spacing (mojikumi). Check line endings after reflow.");
                } else {
                    self.warn("text.vertical.kinsoku","Vertical text left to InDesign's composer takes the document's line-breaking (kinsoku) and spacing (mojikumi) sets: choose them in InDesign");
                }
            }
            let marks = common(rows[0].pieces.iter());
            paras.push(Paragraph { style, attrs, format, before, ranges, joins, ending: None, kinsoku, marks });
        }
        if next_page && let Some(last) = paras.last_mut() {
            last.ending = Some("NextPage")
        }
        serialize(&paras, !next_page)
    }
}
