//! Number columns are decided before setting the first text line. Keep
//! measurements only for the current run at each depth, except when the
//! edition explicitly requests a common width for the entire level.
use super::{BlockId, BlockKind, Composer, Job, ParagraphStyle, Plan, Result};
use crate::{DigitSystem, Line, Styles, language::tag, markup::ListKind, parse_number_format, style::dim};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Default)]
struct Track {
    ready: VecDeque<(usize, Arc<Line>)>,
    widest: f64,
}

// A passage changes the document digits only when it changes the
// language. A regional variant of that language keeps an explicit choice.
fn label(index: u32, settings: &Value, styles: &Styles, language: Option<&str>) -> String {
    let digits = match language.filter(|s| !s.is_empty()) {
        Some(local)
            if tag::parts(&tag::normalized(local)).language
                != tag::parts(&tag::normalized(&styles.locale)).language =>
        {
            DigitSystem::resolve(None, local)
        }
        _ => styles.numerals,
    };
    let format =
        settings["numberFormat"].as_str().and_then(|s| parse_number_format(s, &styles.locale)).unwrap_or("decimal");
    let roman = matches!(format, "lower-roman" | "upper-roman");
    let number = digits.format(index.into(), if roman && index >= 4000 { "decimal" } else { format });
    // Some series have their own zero. Others use the document's digits.
    let number = if number.is_empty() { digits.zero().to_string() } else { number };
    format!("{}{}{}", settings["prefix"].as_str().unwrap_or(""), number, settings["separator"].as_str().unwrap_or("."))
}

struct Measurement<'a, 'p> {
    worker: &'a mut Composer,
    plan: &'a Plan<'p>,
    style: &'a ParagraphStyle,
    settings: &'a Value,
    cancel: &'a crate::CancellationToken,
}

impl Measurement<'_, '_> {
    fn shape(&mut self, text: &str) -> Result<Option<Arc<Line>>> {
        self.worker.mark(text, self.style, self.plan.styles.page.width)
    }

    fn ordered(
        &mut self,
        track: &mut Track,
        id: BlockId,
        level: u8,
        counter: u32,
        mode: &str,
    ) -> Result<Option<Arc<Line>>> {
        if mode == "item" {
            return self.shape(&label(
                counter,
                self.settings,
                self.plan.styles,
                self.plan.chapters[id.chapter].block(id.index).and_then(|b| b.language.as_deref()),
            ));
        }
        while track.ready.front().is_some_and(|(i, _)| *i < id.index) {
            track.ready.pop_front();
        }
        if track.ready.front().is_none_or(|(i, _)| *i != id.index) {
            track.ready.clear();
            track.widest = 0.;
            let chapter = &self.plan.chapters[id.chapter];
            let mut next = counter;
            for i in id.index..chapter.len() {
                if (i - id.index).is_multiple_of(64) {
                    self.cancel.check()?
                }
                let Some(b) = chapter.block(i) else { break };
                match b.kind {
                    BlockKind::ListItem(ListKind::Ordered, d, n) if d == level => {
                        let value = n.unwrap_or(next);
                        next = value.saturating_add(1);
                        if let Some(line) =
                            self.shape(&label(value, self.settings, self.plan.styles, b.language.as_deref()))?
                        {
                            track.widest = track.widest.max(line.natural);
                            track.ready.push_back((i, line));
                        }
                    }
                    // Deeper lists do not close a run of their parent.
                    BlockKind::ListItem(_, d, _) if d > level => (),
                    _ if mode == "level" => next = 1,
                    _ => break,
                }
            }
        }
        Ok(track.ready.pop_front().map(|(_, l)| l))
    }
}

pub(in crate::layout) struct Options<'a> {
    pub label: Option<&'a str>,
    pub previous: Option<&'a crate::layout::ListMarker>,
    pub local: Option<&'a Value>,
}

// Keep overrides borrowed. A frame's list settings can apply to thousands
// of items, including levels with distinct faces and colours.
struct Settings<'a> {
    base: &'a Value,
    common: &'a Value,
    local: &'a Value,
    ordered: bool,
}
impl<'a> Settings<'a> {
    fn new(plan: &'a Plan<'_>, ordered: bool, local: Option<&'a Value>) -> Self {
        let global = &plan.styles.settings;
        let base = &global[if ordered { "orderedLists" } else { "unorderedLists" }];
        let common = if local.is_some() { &global["unorderedLists"] } else { base };
        Self { base, common, local: local.unwrap_or(&Value::Null), ordered }
    }

    fn level(&self, depth: usize) -> &'a Value {
        self.base["levels"].get(depth.min(4)).unwrap_or(self.base)
    }

    fn dimension(&self, name: &str) -> &Value {
        let parent = match name {
            "indent" | "gap" | "itemSpacing" => self.common,
            _ => self.base,
        };
        self.local.get(name).filter(|v| !v.is_null()).unwrap_or(&parent[name])
    }

    fn bullet(&self, level: &'a Value) -> &'a str {
        let authored = &self.local["bulletChar"];
        let value =
            if !authored.is_null() && authored != &self.base["bulletChar"] { authored } else { &level["bulletChar"] };
        value.as_str().unwrap_or("•")
    }

    fn face(&self, level: &Value, body: &ParagraphStyle, plan: &Plan<'_>) -> Result<ParagraphStyle> {
        let bullet = if self.ordered { &Value::Null } else { self.local };
        let mut face = body.list_face(level, bullet, &plan.styles.page, &plan.styles.body)?;
        let color = &self.local["color"];
        if !color.is_null() && (self.ordered || color["hex"] != self.base["color"]["hex"]) {
            face.text.color = crate::Color::read(color, face.text.color);
        }
        Ok(face)
    }
}

#[derive(Default)]
pub(in crate::layout) struct Lists {
    numbers: [Track; 9],
    counters: [u32; 9],
    widths: [f64; 9],
    bullets: [Option<f64>; 5],
    pub(in crate::layout) active: Option<(bool, usize)>,
    previous_spacing: f64,
}

impl crate::layout::ListMarker {
    pub(in crate::layout) fn place(mut self, body: &crate::Paragraph, worker: &Composer) -> Arc<Self> {
        if let Some(first) = body.lines.first() {
            self.shift += first.exchange_baseline(worker.fonts());
        }
        Arc::new(self)
    }
}

impl Lists {
    fn indent(
        &mut self,
        settings: &Settings<'_>,
        depth: usize,
        style: &ParagraphStyle,
        plan: &Plan<'_>,
        worker: &mut Composer,
        gap: f64,
    ) -> Result<f64> {
        let px = |v| dim(v, plan.styles.page.dpi, style.text.size, 0.);
        let mut offset = 0.;
        // The parent of an unordered level uses the bullet cascade even
        // when the actual preceding item happens to be numbered.
        for i in (0..=depth.min(4)).rev() {
            let level = settings.level(i);
            if !level["indent"].is_null() {
                return Ok(offset + px(&level["indent"]));
            }
            if i == 0 {
                break;
            }
            let parent = settings.level(i - 1);
            let width = if settings.ordered && self.widths[i - 1] > 0. {
                self.widths[i - 1]
            } else if !settings.ordered
                && let Some(width) = self.bullets[i - 1]
            {
                width
            } else {
                let body = if settings.ordered { &plan.styles.body } else { style };
                let face = settings.face(parent, body, plan)?;
                let sample;
                let text = if settings.ordered {
                    sample = format!(
                        "{}{}{}",
                        parent["prefix"].as_str().unwrap_or(""),
                        plan.styles.numerals.format(99, "decimal"),
                        parent["separator"].as_str().unwrap_or(".")
                    );
                    &sample
                } else {
                    settings.bullet(parent)
                };
                let width = worker.mark(text, &face, plan.styles.page.width)?.map_or(0., |l| l.natural);
                if !settings.ordered {
                    self.bullets[i - 1] = Some(width);
                }
                width
            };
            offset += width + gap;
        }
        Ok(offset + px(settings.dimension("indent")))
    }

    pub(in crate::layout) fn marker(
        &mut self,
        worker: &mut Composer,
        plan: &Plan<'_>,
        id: BlockId,
        options: Options<'_>,
        style: &mut ParagraphStyle,
        job: &Job<'_>,
    ) -> Result<Option<crate::layout::ListMarker>> {
        let chapter = &plan.chapters[id.chapter];
        let b = chapter.block(id.index).ok_or(crate::Error::InvalidPosition)?;
        let ends = chapter.block(id.index + 1).is_none_or(|n| !matches!(n.kind, BlockKind::ListItem(..)));
        let BlockKind::ListItem(kind, level, explicit) = b.kind else {
            self.active = None;
            return Ok(None);
        };
        let ordered = kind == ListKind::Ordered;
        let depth = usize::from(level.saturating_sub(1)).min(8);
        let settings = Settings::new(plan, ordered, options.local);
        let base = settings.base;
        let level_style = settings.level(depth);
        let previous = self.active;
        if previous.is_none() {
            self.widths.fill(0.);
            self.bullets.fill(None);
        }
        if previous.is_none_or(|(was, old)| was != ordered || depth > old) {
            self.counters[depth] = 0;
            self.widths[depth] = 0.;
        }
        self.active = Some((ordered, depth));
        self.counters[depth] = explicit.unwrap_or_else(|| self.counters[depth].saturating_add(1));
        let page = &plan.styles.page;
        let marker = settings.face(level_style, style, plan)?;
        if kind == ListKind::Task(true) {
            let (strike, color) = plan.styles.completed_task();
            style.strike = strike;
            if let Some(color) = color {
                style.text.color = color;
                style.text.italic_color = color;
                style.text.bold_color = color;
            }
        }
        // Run columns use the document measure, even when the box paints
        // its numbers at a different body-relative size.
        let previous_number = options.previous.filter(|_| ordered && options.label.is_none());
        let metric = (ordered
            && previous_number.is_none()
            && options.label.is_none()
            && style.text.size != plan.styles.body.text.size)
            .then(|| settings.face(level_style, &plan.styles.body, plan))
            .transpose()?;
        let mut measure = Measurement {
            worker,
            plan,
            style: metric.as_ref().unwrap_or(&marker),
            settings: level_style,
            cancel: job.cancel,
        };
        let track = &mut self.numbers[depth];
        let mode = base["numberWidth"].as_str().unwrap_or("run");
        let line = if let Some(number) = previous_number {
            measure.shape(&number.line.text)?
        } else if let Some(custom) = options.label {
            measure.shape(custom)?
        } else {
            match kind {
                ListKind::Ordered => measure.ordered(track, id, level, self.counters[depth], mode)?,
                ListKind::Task(done) => {
                    let key = if done { "taskCheckedChar" } else { "taskCheckboxChar" };
                    let task = crate::TaskMark { checked: done, weight: marker.text.weight };
                    let text = base[key].as_str().unwrap_or(task.text());
                    if base["taskBox"] != "character" && text == task.text() {
                        Some(task.line(&marker))
                    } else {
                        measure.shape(text)?
                    }
                }
                ListKind::Bullet => measure.shape(settings.bullet(level_style))?,
            }
        };
        let Some(line) = line else { return Ok(None) };
        let em = style.text.size;
        let px = |v| dim(v, page.dpi, em, 0.0);
        let width = if let Some(number) = previous_number {
            number.column
        } else if ordered && options.label.is_none() && mode != "item" {
            track.widest
        } else {
            line.natural
        };
        if ordered {
            self.widths[depth] = width;
        } else if kind == ListKind::Bullet && options.label.is_none() {
            self.bullets[depth.min(4)] = Some(width);
        }
        let align = if let Some(number) = previous_number {
            number.align
        } else if ordered && base["numberAlign"] != "start" {
            (width - line.natural).max(0.)
        } else {
            0.
        };
        let mut placed = if metric.is_some() {
            measure.style = &marker;
            let Some(label) = measure.shape(&line.text)? else { return Ok(None) };
            label
        } else {
            line
        };
        let gap = px(settings.dimension("gap"));
        let indent = self.indent(&settings, depth, style, plan, worker, gap)?;
        let offset = indent + width + gap;
        // A marker and gap are outside the paragraph's own indent.
        // Japanese bracket compression must never eat into that column.
        if style.cjk["paragraphStartBracket"].is_string() {
            Arc::make_mut(&mut style.cjk)["paragraphStartBracket"] = serde_json::Value::Null;
        }
        style.first_indent = offset;
        style.indent = if base["hangingIndent"] != false { offset } else { 0.0 };
        // A change of marker resets its counter, but adjacent items still share
        // a single vertical list. The shallower item determines their gap.
        let spacing = px(settings.dimension("itemSpacing"));
        style.before = match previous {
            None => px(settings.dimension("marginTop")),
            Some((_, old)) if depth < old => spacing,
            Some(_) => self.previous_spacing,
        };
        self.previous_spacing = spacing;
        style.after = if ends { px(settings.dimension("marginBottom")) } else { 0.0 };
        style.snap = ends;
        let marker_start = indent + align;
        if marker_start.abs() > 1e-8 {
            Arc::make_mut(&mut placed).offset = marker_start;
        }
        let midpoint = if placed.task.is_some() {
            placed.height / 2.
        } else {
            placed.exchange_baseline(worker.fonts()) - 0.3 * marker.text.size
        };
        let shift = px(&level_style["verticalOffset"]) - 0.3 * em - midpoint;
        Ok(Some(crate::layout::ListMarker { line: placed, shift, column: width, align }))
    }
}
