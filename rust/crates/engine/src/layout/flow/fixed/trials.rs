//! Remeasure only a story that can change the fit decision. Do not
//! overwrite its cached, full-size measurement with a rejected trial.
use super::{Content, Format, Item, Job, Prepared};
use crate::{Alignment, Composer, Measures, Paragraph, Rect, Result, Statistics, Styles, layout::reuse::Working};
use serde_json::Value;

pub(in crate::layout) struct Trials<'a, 'b> {
    pub(super) plan: &'a super::Plan<'a>,
    pub(super) routes: &'a mut super::Routes,
    pub(super) outgoing: Vec<super::routes::Delivery>,
    pub work: &'a mut Working<'b>,
    pub worker: &'a mut Composer,
    pub stats: &'a mut Statistics,
}
impl<'a, 'b> Trials<'a, 'b> {
    pub(in crate::layout) fn new(
        plan: &'a super::Plan<'a>,
        routes: &'a mut super::Routes,
        work: &'a mut Working<'b>,
        worker: &'a mut Composer,
        stats: &'a mut Statistics,
    ) -> Self {
        Self { plan, routes, outgoing: vec![], work, worker, stats }
    }
}
pub(super) fn divides(story: &[Item]) -> bool {
    story.iter().any(|item| {
        matches!(&item.content,Content::Text{paragraph,..}
        if paragraph.lines.iter().any(|line|line.hyphenated && !line.text.trim().contains(char::is_whitespace)))
    })
}
fn scales(min: f64) -> Vec<f64> {
    let mut result = Vec::new();
    for k in 1..40 {
        let s = 1. - f64::from(k) * 0.025;
        if s <= min + 1e-6 {
            break;
        }
        result.push((s * 10000.).round() / 10000.);
    }
    if min < 1. - 1e-6 {
        result.push((min * 10000.).round() / 10000.)
    }
    result
}
impl Trials<'_, '_> {
    fn try_width(&mut self, story: &[Item], width: f64, job: &Job<'_>) -> Result<Vec<Item>> {
        let mut next = story.to_vec();
        for item in &mut next {
            job.cancel.check()?;
            if let Content::Text { paragraph, .. } = &mut item.content
                && let Some(measured) = self.work.measured[item.id.chapter][item.id.index].as_ref()
            {
                *paragraph =
                    self.worker.text(&measured.text, measured.length, &item.style, &Measures::uniform(&width))?;
                self.stats.measured += 1;
            }
        }
        Ok(next)
    }
    pub(super) fn adjust(
        &mut self,
        input: &mut Prepared,
        stories: &mut [Vec<Item>],
        rects: &[Rect],
        job: &Job<'_>,
    ) -> Result<()> {
        let template = &input.plan.template;
        let mut budget = 95;
        for (i, story) in stories.iter_mut().enumerate() {
            if input.received.contains_key(&i) {
                continue;
            }
            let chain = template.chain(&input.plan.stories[i].head);
            // A linked chain has one scale for its entire run. A single
            // receiver must never shrink its own part in isolation.
            let [k] = chain[..] else { continue };
            let format = &mut input.formats[k];
            let f = &template.frames()[k];
            let fit = &f["fit"];
            let mode = format.body.writing;
            let col = format.column(rects[k], 0);
            let capacity = mode.depth(col);
            if format.count > 1 && f["overflow"]["continueIn"] == "next-page" && !story.is_empty() {
                format.deferred = super::fit::columns::deferred(story, format, capacity);
            }
            if fit["shrinkText"] == false
                || story.is_empty()
                || budget == 0
                || !story.iter().all(|it| matches!(it.content, Content::Text { .. } | Content::Control(_)))
            {
                continue;
            }
            let measure = |scale| mode.measure(format.column_at(rects[k], 0, scale)).max(1.);
            let can_continue = !format.deferred && super::fit::off_page(&input.source, f);
            let short = super::fit::excess(story, format, capacity) > 0.5;
            let whole = !short && divides(story);
            if !(short || whole) || (short && can_continue && fit["preferContinue"] != false) {
                continue;
            }
            let candidates = scales(fit["minScale"].as_f64().unwrap_or(0.9).clamp(0.1, 1.));
            if candidates.is_empty() {
                continue;
            }
            let mut hi = candidates.len() - 1;
            let mut lo = 0;
            let mut best = None;
            let mut index = hi;
            loop {
                let scale = candidates[index];
                let candidate = self.try_width(story, measure(scale), job)?;
                budget -= 1;
                let fits = super::fit::excess(&candidate, format, capacity / scale) * scale <= 0.5
                    && (!whole || !divides(&candidate));
                if fits || (best.is_none() && short && !can_continue) {
                    best = Some((scale, candidate));
                }
                if !fits && index == hi {
                    break;
                }
                if fits {
                    hi = index
                } else {
                    lo = index + 1
                }
                if lo >= hi || budget == 0 {
                    break;
                }
                index = (lo + hi) / 2;
            }
            if let Some((scale, chosen)) = best {
                *story = chosen;
                format.measure = measure(scale);
                format.scale = scale;
            }
        }
        Ok(())
    }
    pub(super) fn mark(
        &mut self,
        styles: &Styles,
        format: &Format,
        frame: &Value,
        incoming: bool,
        page: usize,
        inherited: Option<&str>,
    ) -> Result<Option<Paragraph>> {
        let tag = &format.body.text.language;
        let key =
            crate::project::label_key(styles.settings["locale"].as_str().filter(|s| !s.is_empty()).unwrap_or(tag));
        let style = styles.settings["calloutStyles"]
            .as_array()
            .and_then(|list| list.iter().find(|it| it["id"] == frame["style"]));
        let style = style.unwrap_or(&Value::Null);
        let value = &frame["overflow"][if incoming { "fromMark" } else { "mark" }];
        if value == false || (incoming && !value.is_string() && inherited.is_none()) {
            return Ok(None);
        }
        let text = value
            .as_str()
            .or(inherited)
            .or_else(|| style["continuesMarker"].as_str())
            .unwrap_or_else(|| {
                include_str!("../../../../data/continuations.tsv")
                    .lines()
                    .filter_map(|line| line.split_once('\t'))
                    .find(|(k, _)| *k == key)
                    .and_then(|(_, v)| v.split_once('\t'))
                    .map_or("Continued", |(label, _)| label)
            })
            .trim();
        if text.is_empty() {
            return Ok(None);
        }
        let mut opts = (*format.body).clone();
        opts.first_indent = 0.;
        opts.indent = 0.;
        opts.hyphenate = false;
        opts.text.italic = style["continuesMarkerItalic"] != false;
        opts.align = match style["continuesMarkerAlign"].as_str() {
            Some("left") => Alignment::Left,
            Some("center") => Alignment::Center,
            _ if incoming => Alignment::Left,
            _ => Alignment::Right,
        };
        self.stats.measured += 1;
        self.worker.plain(&text.replace("{page}", &page.to_string()), &opts, format.measure).map(Some)
    }
}

impl Trials<'_, '_> {
    // Same-measure stories cost no new shaping. At a different width
    // only the remaining text changes. Prefix lines keep their numbers
    // and source and glyph objects in every previously emitted page.
    pub(super) fn reflow(
        &mut self,
        items: &mut [Item],
        cursor: super::fit::Cursor,
        width: f64,
        job: &Job<'_>,
    ) -> Result<()> {
        use crate::Error;
        use std::{num::NonZeroU32, sync::Arc};
        for (i, item) in items.iter_mut().enumerate().skip(cursor.item) {
            job.cancel.check()?;
            let Content::Text { paragraph, .. } = &mut item.content else { continue };
            let Some(record) = self.work.measured[item.id.chapter][item.id.index].as_deref() else { continue };
            let cut = if i == cursor.item { cursor.line } else { 0 };
            if cut == 0 {
                *paragraph = if (record.width - width).abs() < 1e-8 && *record.style == *item.style {
                    record.paragraph.clone()
                } else {
                    self.stats.measured += 1;
                    self.worker.text(&record.text, record.length, &item.style, &Measures::uniform(&width))?
                };
                continue;
            }
            let first = paragraph.lines.get(cut).ok_or(Error::InvalidPosition)?;
            let start = first.plain.start;
            let (tail, drop_spans) = record.text.remainder(start)?;
            let mut style = (*item.style).clone();
            style.first_indent = 0.;
            let mut rest = self.worker.text(&tail, record.length, &style, &Measures::uniform(&width))?;
            self.stats.measured += 1;
            let mut lines = paragraph.lines[..cut].to_vec();
            for (n, next) in Arc::make_mut(&mut rest.lines).iter_mut().enumerate() {
                let line = Arc::make_mut(next);
                if n == 0 {
                    line.source.start = first.source.start;
                }
                line.plain = line.plain.start + start..line.plain.end + start;
                if drop_spans != 0 && line.runs.iter().any(|r| r.link_span.is_some()) {
                    for run in Arc::make_mut(&mut line.runs) {
                        if let Some(span) = run.link_span {
                            run.link_span = span.get().checked_add(drop_spans as u32).and_then(NonZeroU32::new);
                        }
                    }
                }
                lines.push(next.clone());
            }
            rest.depth = lines.iter().map(|l| l.height).sum();
            rest.lines = lines.into();
            *paragraph = rest;
        }
        Ok(())
    }
}
