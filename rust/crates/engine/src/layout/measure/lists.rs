//! Number columns are decided before setting the first text line. Keep
//! measurements only for the current run at each depth, except when the
//! edition explicitly requests a common width for the entire level.
use super::{BlockId, BlockKind, Composer, Job, ParagraphStyle, Plan, Result};
use crate::{Alignment, Line, format_numeral, markup::ListKind, style::dim};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Default)]
struct Track {
    ready: VecDeque<(usize, Arc<Line>)>,
    widest: f64,
}

fn label(index: u32, settings: &Value) -> String {
    let format = settings["numberFormat"].as_str().unwrap_or("decimal");
    let roman = matches!(format, "lower-roman" | "upper-roman" | "roman-lower" | "roman-upper" | "roman" | "Roman");
    let number = if roman && index >= 4000 { index.to_string() } else { format_numeral(index.into(), format) };
    let number = if number.is_empty() { "0" } else { number.as_str() };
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
        let p = self.worker.plain(text, self.style, self.plan.styles.page.width)?;
        Ok(p.lines.first().cloned())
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
            return self.shape(&label(counter, self.settings));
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
                        if let Some(line) = self.shape(&label(value, self.settings))? {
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

#[derive(Default)]
pub(super) struct Lists {
    numbers: [Track; 9],
    counters: [u32; 9],
    widths: [f64; 9],
    pub(super) active: Option<(bool, usize)>,
    previous_spacing: f64,
    callout: Option<serde_json::Value>,
}
impl Lists {
    pub(super) fn callout(config: Value) -> Self {
        Self { callout: Some(config), ..Self::default() }
    }
    pub(super) fn marker(
        &mut self,
        worker: &mut Composer,
        plan: &Plan<'_>,
        id: BlockId,
        label_override: Option<&str>,
        style: &mut ParagraphStyle,
        job: &Job<'_>,
    ) -> Result<Option<Arc<Line>>> {
        let chapter = &plan.chapters[id.chapter];
        let b = chapter.block(id.index).ok_or(crate::Error::InvalidPosition)?;
        let ends = chapter.block(id.index + 1).is_none_or(|n| !matches!(n.kind, BlockKind::ListItem(..)));
        let BlockKind::ListItem(kind, level, explicit) = b.kind else {
            self.active = None;
            return Ok(None);
        };
        let ordered = kind == ListKind::Ordered;
        let key = if ordered { "orderedLists" } else { "unorderedLists" };
        let v = self.callout.as_ref().unwrap_or(&plan.styles.settings[key]);
        let depth = usize::from(level.saturating_sub(1)).min(8);
        let base = &plan.styles.settings[key];
        let options = base["levels"].as_array().and_then(|levels| levels.get(depth.min(4))).unwrap_or(base);
        let mut overrides = None;
        if let Some(local) = &self.callout {
            let mut cfg = options.clone();
            for (name, attr) in [
                ("bulletFontFamily", "fontFamily"),
                ("bulletFontWeight", "fontWeight"),
                ("bulletFontSize", "fontSize"),
                ("bulletChar", "bulletChar"),
                ("color", "color"),
            ] {
                if !local[name].is_null() && local[name] != base[attr] && (!ordered || name == "color") {
                    cfg[attr] = local[name].clone();
                }
            }
            overrides = Some(cfg);
        }
        let settings = overrides.as_ref().unwrap_or(options);
        let previous = self.active;
        let fresh = self.active.is_none_or(|(was, old)| was != ordered || depth > old);
        if fresh {
            self.counters[depth] = 0;
            self.widths[depth] = 0.0;
        }
        self.active = Some((ordered, depth));
        self.counters[depth] = explicit.unwrap_or_else(|| self.counters[depth].saturating_add(1));
        let page = &plan.styles.page;
        let mut marker = style.overlay(settings, page)?;
        marker.first_indent = 0.0;
        marker.indent = 0.0;
        marker.inset = 0.0;
        marker.end_inset = None;
        marker.align = Alignment::Left;
        marker.hyphenate = false;
        marker.runt.0 = 0.0;
        let mut measure = Measurement { worker, plan, style: &marker, settings, cancel: job.cancel };
        let track = &mut self.numbers[depth];
        let mode = base["numberWidth"].as_str().unwrap_or("run");
        let line = if let Some(custom) = label_override {
            measure.shape(custom)?
        } else {
            match kind {
                ListKind::Ordered => measure.ordered(track, id, level, self.counters[depth], mode)?,
                ListKind::Task(done) => measure.shape(if done { "☑" } else { "☐" })?,
                ListKind::Bullet => measure.shape(settings["bulletChar"].as_str().unwrap_or("•"))?,
            }
        };
        let Some(line) = line else { return Ok(None) };
        let px = |name: &str| dim(&v[name], page.dpi, style.text.size, 0.0);
        let width = if ordered && label_override.is_none() && mode != "item" { track.widest } else { line.natural };
        self.widths[depth] = width;
        let offset = self.widths[..depth].iter().sum::<f64>() + width + (px("indent") + px("gap")) * (depth + 1) as f64;
        style.first_indent = offset;
        style.indent = if v["hangingIndent"] != false { offset } else { 0.0 };
        // A change of marker resets its counter, but adjacent items still share
        // a single vertical list. The shallower item determines their gap.
        let spacing = px("itemSpacing");
        style.before = match previous {
            None => px("marginTop"),
            Some((_, old)) if depth < old => spacing,
            Some(_) => self.previous_spacing,
        };
        self.previous_spacing = spacing;
        style.after = if ends { px("marginBottom") } else { 0.0 };
        style.snap = ends;
        // The text starts one gap after the widest marker in the track.
        // Retain the individual marker's position, including parent tracks
        // and right alignment of narrower list numbers.
        let marker_start =
            offset - px("gap") - if ordered && base["numberAlign"] == "start" { width } else { line.natural };
        let mut placed = line;
        if marker_start.abs() > 1e-8 {
            Arc::make_mut(&mut placed).offset = marker_start;
        }
        Ok(Some(placed))
    }
}
