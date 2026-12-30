//! Number columns are decided before setting the first text line. Keep
//! measurements only for the current run at each depth, except when the
//! edition explicitly requests a common width for the entire level.
use super::{BlockId, BlockKind, Composer, Job, ParagraphStyle, Plan, Result};
use crate::style::ListSettings as Settings;
use crate::{DigitSystem, Line, Styles, language::tag, markup::ListKind, parse_number_format, style::dim};
use serde_json::Value;
use std::collections::{BTreeSet, VecDeque};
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

    /// A number whose separator has a face, a colour or a gap of its own is
    /// set in parts. The prefix goes with the separator.
    fn number(&mut self, text: &str) -> Result<Option<Arc<Line>>> {
        let v = self.settings;
        let (prefix, separator) = (v["prefix"].as_str().unwrap_or(""), v["separator"].as_str().unwrap_or("."));
        let gap = dim(&v["separatorGap"], self.plan.styles.page.dpi, self.plan.styles.body.text.size, 0.);
        let differs = [
            ("separatorFontFamily", "fontFamily"),
            ("separatorFontWeight", "fontWeight"),
            ("separatorItalic", "italic"),
        ];
        let own = gap != 0.
            || differs.iter().any(|(own, from)| !v[own].is_null() && v[own] != v[from])
            || !v["separatorColor"].is_null() && v["separatorColor"]["hex"] != v["color"]["hex"];
        let parts = text.strip_prefix(prefix).and_then(|t| t.strip_suffix(separator));
        let Some(number) = parts.filter(|n| own && !separator.is_empty() && !n.is_empty()) else {
            return self.shape(text);
        };
        let mut face = self.style.clone();
        if let Some(family) = v["separatorFontFamily"].as_str() {
            face.text.family = family.into();
        }
        if let Some(weight) = v["separatorFontWeight"].as_u64() {
            face.text.weight = weight as u16;
        }
        face.text.italic = v["separatorItalic"].as_bool().unwrap_or(face.text.italic);
        face.text.color = crate::Color::read(&v["separatorColor"], face.text.color);
        let width = self.plan.styles.page.width;
        let before = self.worker.mark(prefix, &face, width)?;
        let Some(number) = self.shape(number)? else { return self.shape(text) };
        let after = self.worker.mark(separator, &face, width)?;
        let main = usize::from(before.is_some());
        let parts = [before.map(|l| (l, 0.)), Some((number, 0.)), after.map(|l| (l, gap))];
        Ok(Some(Line::assembled(&parts.into_iter().flatten().collect::<Vec<_>>(), main)))
    }

    /// Widest number of a level in the whole chapter.
    fn widest(&mut self, chapter: usize, level: u8) -> Result<f64> {
        let mut labels = BTreeSet::new();
        let mut next = 1;
        for (i, b) in self.plan.chapters[chapter].blocks().enumerate() {
            if i.is_multiple_of(64) {
                self.cancel.check()?
            }
            if let BlockKind::ListItem(ListKind::Ordered, d, n) = b.kind
                && d == level
            {
                let value = n.unwrap_or(next);
                next = value.saturating_add(1);
                labels.insert(label(value, self.settings, self.plan.styles, b.language.as_deref()));
            }
        }
        labels.iter().try_fold(0_f64, |widest, text| Ok(widest.max(self.number(text)?.map_or(0., |l| l.natural))))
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
            return self.number(&label(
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
                    _ if b.footnote.is_some() => (),
                    BlockKind::ListItem(ListKind::Ordered, d, n) if d == level => {
                        let value = n.unwrap_or(next);
                        next = value.saturating_add(1);
                        if let Some(line) =
                            self.number(&label(value, self.settings, self.plan.styles, b.language.as_deref()))?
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
    /// A room to write in follows the item.
    pub area: bool,
    /// A box, a group of columns or a frame holds the item.
    pub held: bool,
}

/// The settings of a level for items in one style. Nearly all the items of a
/// chapter ask for the same ones.
struct Level {
    source: (Arc<Value>, Option<Arc<[Value; 2]>>),
    dpi: f64,
    from: ParagraphStyle,
    face: ParagraphStyle,
    gap: f64,
    spacing: f64,
    top: f64,
    bottom: f64,
    /// Displacement of the mark along the block.
    shift: f64,
    /// Start of the marks of the first level.
    start: f64,
    hangs: bool,
    snaps: bool,
}
impl Level {
    fn read(settings: &Settings<'_>, depth: usize, style: &ParagraphStyle, styles: &Styles) -> Result<Self> {
        let level = settings.level(depth);
        let px = |v| dim(v, styles.page.dpi, style.text.size, 0.);
        let first = &settings.level(0)["indent"];
        Ok(Self {
            source: styles.list_source(),
            dpi: styles.page.dpi,
            from: style.clone(),
            face: settings.face(level, style, styles)?,
            gap: px(settings.dimension("gap")),
            spacing: px(settings.dimension("itemSpacing")),
            top: px(settings.dimension("marginTop")),
            bottom: px(settings.dimension("marginBottom")),
            shift: px(&level["verticalOffset"]),
            start: px(if first.is_null() { settings.dimension("indent") } else { first }),
            hangs: settings.base["hangingIndent"] != false,
            snaps: settings.base["snapTopToGrid"] == true,
        })
    }
}

#[derive(Default)]
pub(in crate::layout) struct Lists {
    /// Bullets and tasks, and then numbers.
    known: [[Option<Arc<Level>>; 5]; 2],
    numbers: [Track; 9],
    counters: [u32; 9],
    bullets: [Option<f64>; 5],
    /// Widest number of each level in a chapter, where deeper levels start.
    levels: [Option<(usize, f64)>; 5],
    pub(in crate::layout) active: Option<(bool, usize)>,
    previous_spacing: f64,
    /// A room to write in stands before the next item.
    pub(in crate::layout) parted: bool,
    /// The last words are those that an exercise made. Its rooms to write in
    /// have none.
    pub(in crate::layout) made: bool,
    explained: Option<super::explained::Explained>,
}

impl crate::layout::ListMarker {
    pub(in crate::layout) fn place(mut self, body: &crate::Paragraph) -> Arc<Self> {
        if let Some(first) = body.lines.first() {
            self.shift += first.alphabetic_baseline();
        }
        Arc::new(self)
    }
}

impl Lists {
    /// The lists around a box. Words that an exercise made at its end still
    /// part them from the next item.
    pub(in crate::layout) fn leave(self, outer: Self) -> Self {
        Self { parted: outer.parted || self.made, made: outer.made || self.made, ..outer }
    }

    fn level(
        &mut self,
        settings: &Settings<'_>,
        depth: usize,
        style: &ParagraphStyle,
        styles: &Styles,
        own: bool,
    ) -> Result<Arc<Level>> {
        let slot = &mut self.known[usize::from(settings.ordered)][depth.min(4)];
        let known = slot
            .as_ref()
            .filter(|l| !own && l.dpi == styles.page.dpi && styles.same_lists(&l.source) && l.from == *style);
        if let Some(level) = known {
            return Ok(level.clone());
        }
        let level = Arc::new(Level::read(settings, depth, style, styles)?);
        if !own {
            *slot = Some(level.clone());
        }
        Ok(level)
    }

    /// The five starts of an ordered list in a story continued by a
    /// separate chapter host. Measure in the donor, which owns the
    /// widest numbers, even when the recipient only sets the suffix.
    pub(in crate::layout) fn ordered_offsets(
        plan: &Plan<'_>,
        chapter: usize,
        worker: &mut Composer,
        job: &Job<'_>,
    ) -> Result<[f64; 5]> {
        let own = Settings::new(plan.styles, true, None);
        let style = &plan.styles.body;
        let mut measure = Measurement { worker, plan, style, settings: own.level(0), cancel: job.cancel };
        let mut lists = Self::default();
        let mut offsets = [0.; 5];
        for (i, x) in offsets.iter_mut().enumerate() {
            *x = lists.indent(&own, i, style, chapter, &mut measure)?;
        }
        Ok(offsets)
    }

    /// Start of the marks of a level. A deeper level starts at the text of
    /// the one above, which in a numbered list is past the widest number
    /// of the chapter.
    fn indent(
        &mut self,
        settings: &Settings<'_>,
        depth: usize,
        style: &ParagraphStyle,
        chapter: usize,
        measure: &mut Measurement<'_, '_>,
    ) -> Result<f64> {
        let plan = measure.plan;
        // The numbers of the chapter are measured as its text sets them, also
        // for a box with lists of its own.
        let own = Settings::new(plan.styles, settings.ordered, None);
        let px = |v| dim(v, plan.styles.page.dpi, style.text.size, 0.);
        let gap = px(settings.dimension("gap"));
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
            let body = if settings.ordered { &plan.styles.body } else { style };
            let known = if settings.ordered {
                match self.levels[i - 1].filter(|(c, _)| *c == chapter) {
                    Some((_, width)) => Some(width),
                    None => {
                        let parent = own.level(i - 1);
                        let style = own.face(parent, body, plan.styles)?;
                        let cancel = measure.cancel;
                        let worker = &mut *measure.worker;
                        let width = Measurement { worker, plan, style: &style, settings: parent, cancel }
                            .widest(chapter, i as u8)?;
                        self.levels[i - 1] = Some((chapter, width));
                        Some(width)
                    }
                }
            } else {
                self.bullets[i - 1]
            };
            let width = if let Some(width) = known.filter(|w| !settings.ordered || *w > 0.) {
                width
            } else {
                let face = settings.face(parent, body, plan.styles)?;
                if settings.ordered {
                    let text = format!(
                        "{}{}{}",
                        parent["prefix"].as_str().unwrap_or(""),
                        plan.styles.numerals.format(99, "decimal"),
                        parent["separator"].as_str().unwrap_or(".")
                    );
                    let cancel = measure.cancel;
                    let worker = &mut *measure.worker;
                    let line = Measurement { worker, plan, style: &face, settings: parent, cancel }.number(&text)?;
                    line.map_or(0., |l| l.natural)
                } else {
                    let line = measure.worker.mark(settings.bullet(parent), &face, plan.styles.page.width)?;
                    let width = line.map_or(0., |l| l.natural);
                    self.bullets[i - 1] = Some(width);
                    width
                }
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
        let item = |b: Option<&crate::Block>| b.is_some_and(|b| matches!(b.kind, BlockKind::ListItem(..)));
        // The fences of a box between two items do not part them in the text.
        // Among what a box, a group or a frame holds they do. The text of a
        // note, written between two items, stands elsewhere.
        let parts = |name: &str| options.held && (name == "columns" || crate::layout::inset::boxed(name));
        let passes = |b: &&crate::Block| {
            b.footnote.is_some() || matches!(&b.kind, BlockKind::Begin(name) | BlockKind::End(name) if !parts(name))
        };
        // The first words of an exercise are its own.
        let asks = |b: &crate::Block| matches!(&b.kind, BlockKind::Begin(name) if &**name == "exercise");
        let next = (id.index + 1..chapter.len()).map_while(|i| chapter.block(i)).find(|b| !passes(b) || asks(b));
        let ends = options.area || !item(next);
        let BlockKind::ListItem(kind, level, explicit) = b.kind else {
            self.active = None;
            return Ok(None);
        };
        let ordered = kind == ListKind::Ordered;
        let depth = usize::from(level.saturating_sub(1)).min(8);
        let settings = Settings::new(plan.styles, ordered, options.local);
        let base = settings.base;
        let level_style = settings.level(depth);
        let previous = self.active;
        let opens = {
            let before = (0..id.index).rev().map_while(|i| chapter.block(i)).find(|b| !passes(b));
            std::mem::take(&mut self.parted) || !item(before)
        };
        self.made = false;
        if previous.is_none() {
            self.bullets.fill(None);
            self.explained = super::explained::Explained::read(chapter, id.index);
        }
        if previous.is_none_or(|(was, old)| was != ordered || depth > old) {
            self.counters[depth] = 0;
        }
        self.active = Some((ordered, depth));
        self.counters[depth] = explicit.unwrap_or_else(|| self.counters[depth].saturating_add(1));
        let known = self.level(&settings, depth, style, plan.styles, options.local.is_some())?;
        let marker = &known.face;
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
        let badge = match self.explained.as_mut().filter(|e| ordered && depth == 0 && e.covers(id.index)) {
            Some(list) if options.label.is_none() && previous_number.is_none() => {
                list.marker(worker, plan, chapter, self.counters[0], &settings, style)?
            }
            _ => None,
        };
        let metric = (ordered
            && badge.is_none()
            && previous_number.is_none()
            && options.label.is_none()
            && style.text.size != plan.styles.body.text.size)
            .then(|| settings.face(level_style, &plan.styles.body, plan.styles))
            .transpose()?;
        let mut measure = Measurement {
            worker,
            plan,
            style: metric.as_ref().unwrap_or(marker),
            settings: level_style,
            cancel: job.cancel,
        };
        let track = &mut self.numbers[depth];
        let mode = base["numberWidth"].as_str().unwrap_or("run");
        let line = if let Some((line, _)) = &badge {
            Some(line.clone())
        } else if let Some(number) = previous_number {
            // A badge or a drawn box is no text to set again.
            if number.line.runs.iter().any(|r| r.chip.is_some()) {
                Some(number.line.clone())
            } else {
                measure.number(&number.line.text)?
            }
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
                        Some(task.line(marker))
                    } else {
                        measure.shape(text)?
                    }
                }
                ListKind::Bullet => measure.shape(settings.bullet(level_style))?,
            }
        };
        // An empty mark still sets the item: its margins, its gap and its
        // hanging lines do not depend on what the mark prints.
        let line = line.unwrap_or_else(|| {
            Arc::new(crate::Line::spacer(marker, 0., marker.text.leading, marker.text.leading * 0.8))
        });
        let em = style.text.size;
        let on_baseline = ordered && line.runs.iter().any(|r| r.chip.is_some());
        let width = if let Some((_, widest)) = &badge {
            *widest
        } else if let Some(number) = previous_number {
            number.column
        } else if ordered && options.label.is_none() && mode != "item" {
            track.widest
        } else {
            line.natural
        };
        if kind == ListKind::Bullet && options.label.is_none() {
            self.bullets[depth.min(4)] = Some(width);
        }
        let align = if let Some(number) = previous_number {
            number.align
        } else if ordered && badge.is_none() && base["numberAlign"] != "start" {
            (width - line.natural).max(0.)
        } else {
            0.
        };
        let mut placed = if metric.is_some() {
            measure.style = marker;
            measure.number(&line.text)?.unwrap_or(line)
        } else {
            line
        };
        let sent = id
            .chapter
            .checked_sub(1)
            .filter(|_| ordered)
            .and_then(|i| plan.doc.context()?.arrivals.get(i))
            .and_then(|e| e["orderedLevelIndentsPx"][depth.min(4)].as_f64())
            .filter(|n| n.is_finite() && n.abs() <= 1_000_000.);
        let indent = match sent {
            Some(width) => width,
            None if depth == 0 => known.start,
            None => self.indent(&settings, depth, style, id.chapter, &mut measure)?,
        };
        let offset = indent + width + known.gap;
        // A marker and gap are outside the paragraph's own indent.
        // Japanese bracket compression must never eat into that column.
        if style.cjk["paragraphStartBracket"].is_string() {
            Arc::make_mut(&mut style.cjk)["paragraphStartBracket"] = serde_json::Value::Null;
        }
        style.first_indent = offset;
        style.indent = if known.hangs { offset } else { 0.0 };
        // A change of marker resets its counter, but adjacent items still share
        // a single vertical list. The shallower item determines their gap.
        let spacing = known.spacing;
        style.before = match previous {
            _ if opens => known.top,
            Some((_, old)) if depth < old => spacing,
            _ => self.previous_spacing,
        };
        self.previous_spacing = spacing;
        style.after = if ends { known.bottom } else { 0.0 };
        style.snap = ends;
        style.snap_top = Some(opens && known.snaps);
        let marker_start = indent + align;
        if marker_start.abs() > 1e-8 {
            Arc::make_mut(&mut placed).offset = marker_start;
        }
        let midpoint = if placed.task.is_some() {
            placed.height / 2.
        } else {
            placed.alphabetic_baseline() - 0.3 * marker.text.size
        };
        let shift = known.shift - if on_baseline { placed.alphabetic_baseline() } else { 0.3 * em + midpoint };
        Ok(Some(crate::layout::ListMarker { line: placed, shift, column: width, align }))
    }
}
