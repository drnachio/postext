//! Measure a running element once for each effective design and width.
//! A later page only translates the retained physical lines.
use super::{Design, RunningOwner, Slot, geometry::Size, inherit};
use crate::{
    Composer, Error, ParagraphStyle, PlacedLine, Rect, Result, Transform, WritingMode,
    layout::design,
    quality::{RunningFontIssue, RunningFontProblem},
};
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Key {
    header: bool,
    owner: RunningOwner,
    ordinal: usize,
    text: String,
    room: u64,
    depth: u64,
}
impl Key {
    pub(super) fn new(slot: &Slot<'_>, header: bool, text: String, size: Size) -> Self {
        Self {
            header,
            owner: slot.owner.clone(),
            ordinal: slot.ordinal,
            text,
            room: size.room.to_bits(),
            depth: size.height.map_or(u64::MAX, f64::to_bits),
        }
    }
}

#[derive(Clone)]
pub(super) struct Text {
    pub width: f64,
    pub height: f64,
    pub lines: Arc<[PlacedLine]>,
    pub issues: Arc<[RunningFontIssue]>,
    pub content: Option<Arc<crate::markup::Text>>,
}

fn measure(
    worker: &mut Composer,
    style: &ParagraphStyle,
    text: &str,
    room: f64,
    overflow: &str,
    rich: Option<&crate::markup::Text>,
) -> Result<(Vec<design::Row>, bool)> {
    if let Some(spans) = rich {
        let width = if overflow == "wrap" { room } else { room.max((text.len() + 1) as f64 * style.text.size * 3.) };
        let measured = worker.legend(spans, text.encode_utf16().count(), style, width, None)?;
        return Ok((
            measured.lines.iter().map(|l| design::Row { line: l.clone(), editable: false, lead: 0. }).collect(),
            false,
        ));
    }
    let mut label = design::Label::default();
    label.literal(text);
    design::lines(label, worker, style, room, overflow)
}

impl Slot<'_> {
    pub(super) fn shape(&self, plan: &Design<'_>, worker: &mut Composer, key: &Key, size: Size) -> Result<Text> {
        let v = self.definition;
        let styles = plan.styles;
        let mut style = styles.body.overlay(v, &styles.page)?;
        let authored = self.owner != RunningOwner::Document
            || !plan.doc.config()[if key.header { "header" } else { "footer" }].is_null();
        if !authored {
            inherit(worker, styles, &mut style.text, &key.text)?;
        }
        let leading = design::leading(v, &style);
        design::configure(&mut style, leading, WritingMode::Horizontal, v["hyphenate"] == true);
        style.text.bold_weight = style.text.weight.max(700);
        if let Some("rtl" | "ltr") = v["direction"].as_str() {
            style.rtl = v["direction"] == "rtl";
        }
        let overflow = v["overflow"].as_str().unwrap_or("ellipsis-end");
        let rich = (v["inlineMarks"] == true)
            .then(|| crate::markup::inline_affix(&key.text))
            .filter(|s| *s.value != key.text || s.spans.iter().any(|s| s.marks.bold || s.marks.italic));
        let (rows, shortened) = measure(worker, &style, &key.text, size.room.max(0.01), overflow, rich.as_ref())?;
        let content = (!shortened && overflow != "clip" && super::section::page_element(self))
            .then(|| Arc::new(rich.unwrap_or_else(|| crate::markup::Text::plain(&key.text, 0))));
        let natural = rows.iter().map(|r| r.line.natural).fold(0., f64::max);
        let width = size.width.unwrap_or_else(|| natural.min(size.room));
        let height = size.height.unwrap_or(rows.len() as f64 * style.text.leading);
        let rect = Rect::new(0., 0., width, height);
        let lines: Arc<[PlacedLine]> = design::position(
            rows,
            v,
            style.text.leading,
            rect,
            Transform::IDENTITY,
            false,
            design::TextBox { tracking: style.text.tracking, ..Default::default() },
        )
        .collect();
        let mut issues = Vec::new();
        for l in lines.iter() {
            let found = crate::quality::running::inspect(&l.line, &style.text, &self.source, worker.fonts(), authored);
            if plan.strict
                && found
                    .iter()
                    .any(|issue| matches!(issue.problem, RunningFontProblem::Family | RunningFontProblem::Missing))
            {
                return Err(Error::MissingFont(style.text.family.to_string()));
            }
            issues.extend_from_slice(&found);
        }
        Ok(Text { width, height, lines, content, issues: issues.into() })
    }
}
