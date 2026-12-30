//! Numbers beside the lines of verse, or of the whole text. They are set
//! in the margin of a finished page and never move a line.
use super::{Composer, Fragment, Page, Plan, Result, Role};
use crate::{
    BlockId, Color, Diagnostic, ParagraphStyle, ParsedChapter, PlacedLine, Rect, SourceRange, Styles,
    markup::BlockKind,
    style::dim,
    vdt::{Decoration, DecorationSource, GeneratedKind, LineRole},
};
use serde_json::Value;
use std::sync::Arc;

/// The running count over the pages, taken in reading order.
pub(super) struct Numbers {
    style: Arc<ParagraphStyle>,
    gap: f64,
    interval: i64,
    start: i64,
    /// Every line counts, not only those of verse.
    all: bool,
    first: bool,
    restart: Arc<str>,
    format: Arc<str>,
    value: i64,
    fresh: bool,
    /// The count did not go on from the number that the book was given.
    restarted: bool,
    /// The next block whose effect on the count is still to be read.
    next: BlockId,
    /// Named styles of the open passages.
    passages: Vec<Option<String>>,
    poem: Poem,
}

/// What the fence of the current poem says about its lines.
#[derive(Clone, Copy)]
struct Poem {
    numbered: bool,
    interval: Option<i64>,
}

struct Pending {
    value: i64,
    column: usize,
    fragment: usize,
    line: usize,
    baseline: f64,
    source: Option<SourceRange>,
}

fn whole(raw: Option<&String>, least: i64) -> Option<i64> {
    raw?.trim().parse().ok().filter(|n| *n >= least)
}

/// The number of the last line counted in a finished book, and whether the
/// count started again in it. None when lines are not numbered.
pub(crate) fn last(book: &crate::Snapshot) -> Option<(i64, bool)> {
    let mut numbers = Numbers::new(book.styles())?;
    for page in book.pages() {
        numbers.count(book.styles(), |n| book.chapter(n), page, |_, _, _, _| ());
    }
    Some((numbers.value, numbers.restarted))
}

impl Numbers {
    pub fn new(styles: &Styles) -> Option<Self> {
        let v = &styles.settings["lineNumbers"];
        if v["enabled"] != true || styles.page.writing.vertical() {
            return None;
        }
        let body = &styles.body;
        let mut style = (**body).clone();
        let text = &mut style.text;
        text.size = dim(&v["fontSize"], body.dpi, body.text.size, 0.8 * body.text.size);
        if let Some(family) = v["fontFamily"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            text.family = family.into();
        }
        if let Some(weight) = v["fontWeight"].as_f64() {
            text.weight = weight.clamp(1., 1000.) as u16;
        }
        text.italic = v["italic"] == true;
        text.color = Color::read(&v["color"], text.color);
        text.leading = text.size;
        (text.tracking, text.word_spacing) = (0., 0.);
        let gap = dim(&v["gap"], body.dpi, text.size, text.size);
        let number = |key: &str, least: f64, or: i64| {
            v[key].as_f64().filter(|n| *n >= least && *n < 1e9).map_or(or, |n| n.floor() as i64)
        };
        let all = v["count"] == "all";
        let start = number("startAt", 0., 1);
        let restart = v["restart"]
            .as_str()
            .filter(|s| matches!(*s, "document" | "chapter" | "section" | "page" | "poem"))
            .unwrap_or(if all { "page" } else { "poem" });
        let format = v["format"].as_str().map(str::trim).filter(|s| !s.is_empty());
        let format = format.and_then(|s| crate::parse_number_format(s, &styles.locale)).unwrap_or("decimal");
        // A count that starts again on each page or poem inherits nothing.
        let given = styles.start.line;
        let inherited = given.filter(|_| !matches!(restart, "page" | "poem"));
        Some(Self {
            style: style.into(),
            gap,
            interval: number("interval", 1., 5),
            start,
            all,
            first: v["numberFirst"] == true,
            restart: restart.into(),
            format: styles.numerals.style(format).into(),
            value: inherited.unwrap_or(start - 1),
            fresh: inherited.is_none(),
            restarted: given.is_some() && inherited.is_none(),
            next: BlockId { chapter: 0, index: 0 },
            passages: Vec::new(),
            poem: Poem { numbered: true, interval: None },
        })
    }

    fn begin(&mut self, value: i64) {
        self.value = value - 1;
        self.fresh = true;
        self.restarted = true;
    }

    /// Read the blocks up to this one: the titles, fences and poems that
    /// start the count again, and the style the text is set in.
    fn advance<'c>(&mut self, chapter: impl Fn(usize) -> Option<&'c ParsedChapter>, to: BlockId) {
        while self.next <= to {
            let id = self.next;
            let Some(chapter) = chapter(id.chapter) else { return };
            let Some(b) = chapter.block(id.index) else {
                self.next = BlockId { chapter: id.chapter + 1, index: 0 };
                self.passages.clear();
                continue;
            };
            self.next.index += 1;
            match &b.kind {
                BlockKind::Heading(level) => {
                    let least = match &*self.restart {
                        "chapter" => 1,
                        "section" => 2,
                        _ => 0,
                    };
                    if *level <= least {
                        self.begin(self.start);
                    }
                }
                BlockKind::Directive(name) if &**name == "numbering" => {
                    if let Some(n) = whole(b.attrs.get("lines"), 0) {
                        self.begin(n);
                    }
                }
                BlockKind::Begin(_) => self.passages.push(b.attrs.get("style").cloned()),
                BlockKind::End(_) => {
                    self.passages.pop();
                }
                _ if b.verse && b.model.as_ref().is_none_or(|m| m["stanza"].as_u64().unwrap_or(0) == 0) => {
                    let off = b.attrs.get("numbered").map(|s| s.trim().to_ascii_lowercase());
                    self.poem = Poem {
                        numbered: !matches!(off.as_deref(), Some("false" | "no" | "0")),
                        interval: whole(b.attrs.get("interval"), 1),
                    };
                    if let Some(n) = whole(b.attrs.get("lineStart"), 0) {
                        self.begin(n);
                    } else if &*self.restart == "poem" {
                        self.begin(self.start);
                    }
                }
                _ => (),
            }
        }
    }

    /// Whether the lines of a piece are counted, and as verse.
    fn counts(&self, styles: &Styles, chapter: Option<&ParsedChapter>, f: &Fragment) -> Option<bool> {
        let ordinary = matches!(f.role, Role::Paragraph | Role::ListItem(_) | Role::Quote)
            && !f.hidden
            && !f.floating
            && f.contents_entry().is_none()
            && f.generated.as_ref().is_none_or(|g| matches!(g.kind, GeneratedKind::Exercise(_)));
        if !ordinary {
            return None;
        }
        let b = chapter?.block(f.block.index)?;
        let named = b.attrs.get("style").filter(|_| b.verse).or_else(|| self.passages.iter().rev().flatten().next());
        let own = named.and_then(|id| {
            let list = styles.settings["paragraphStyles"].as_array()?;
            list.iter().find(|s| s["id"] == id.as_str())?["lineNumbers"].as_bool()
        });
        // The text of a box is only counted when its style asks for it.
        let counted = if f.parent.is_some() {
            own.unwrap_or(false)
        } else if b.verse {
            self.poem.numbered && own.unwrap_or(true)
        } else {
            own.unwrap_or(self.all)
        };
        counted.then_some(b.verse)
    }

    /// Count the lines of a page, and show those that are given a number.
    fn count<'c>(
        &mut self,
        styles: &Styles,
        chapter: impl Fn(usize) -> Option<&'c ParsedChapter> + Copy,
        page: &Page,
        mut show: impl FnMut(i64, usize, usize, usize),
    ) {
        if &*self.restart == "page" {
            self.begin(self.start);
        }
        for (column, c) in page.columns.iter().enumerate().filter(|(_, c)| !c.reserved_for_floats) {
            for &fragment in c.fragments.iter() {
                let f = &page.fragments[fragment];
                self.advance(chapter, f.block);
                let own = chapter(f.block.chapter);
                let Some(verse) = self.counts(styles, own, f) else { continue };
                let interval = self.poem.interval.filter(|_| verse).unwrap_or(self.interval);
                for (line, l) in f.lines.iter().enumerate().filter(|(_, l)| l.role == LineRole::Body) {
                    // A turned over line and the second half of a pair
                    // belong to the line of verse above them. A step is a
                    // line of its own.
                    let step = || {
                        let block = own.and_then(|c| c.block(f.block.index));
                        let mut units = block.into_iter().flat_map(|b| b.text.value.encode_utf16());
                        let before = l.line.plain.start.checked_sub(1).and_then(|at| units.nth(at));
                        before == Some(u16::from(b'\n'))
                    };
                    if l.text().is_empty() || verse && l.line.joined && !step() {
                        continue;
                    }
                    self.value = self.value.saturating_add(1);
                    let first = std::mem::take(&mut self.fresh) && self.first;
                    if self.value % interval == 0 || first {
                        show(self.value, column, fragment, line);
                    }
                }
            }
        }
    }

    pub fn page(
        &mut self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        page: &mut Page,
        findings: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        let mut pending = Vec::new();
        let chapter = |n: usize| plan.chapters.get(n).map(AsRef::as_ref);
        self.count(plan.styles, chapter, page, |value, column, fragment, line| {
            let f = &page.fragments[fragment];
            let l = &f.lines[line];
            let whole = plan.chapters[f.block.chapter].range(f.block.index);
            let source = whole.and_then(|whole| {
                let text = &plan.doc.chapter(f.block.chapter)?.source;
                let at = |units: usize| text.at_utf16(whole.start.utf16 + units).ok();
                let (start, end) = (at(l.line.source.start)?, at(l.line.source.end)?);
                Some(SourceRange { start, end, ..whole })
            });
            pending.push(Pending { value, column, fragment, line, baseline: l.baseline(), source });
        });
        if pending.is_empty() {
            return Ok(());
        }
        self.place(plan, worker, page, pending, findings)
    }

    /// Whether the numbers of a column stand on its right.
    fn right(&self, plan: &Plan<'_>, page: &Page, column: usize) -> bool {
        let v = &plan.styles.settings["lineNumbers"];
        let outer = plan.styles.page.recto(page.index) != plan.styles.page.right_binding;
        let base = match v["position"].as_str() {
            Some("left") => false,
            Some("right") => true,
            Some("inner") => !outer,
            Some("start") => plan.styles.body.rtl,
            Some("end") => !plan.styles.body.rtl,
            _ => outer,
        };
        let col = &page.columns[column];
        if col.spanning {
            return base;
        }
        let band = page.columns.iter().filter(|c| !c.reserved_for_floats && !c.spanning && c.band == col.band);
        let (mut count, mut at) = (0, 0);
        for c in band {
            count += 1;
            at += usize::from(c.flow_bounds.x < col.flow_bounds.x);
        }
        match v["multiColumn"].as_str() {
            _ if count < 2 => base,
            Some("gutter") => at == 0,
            Some("each") => base,
            _ if at == 0 => false,
            _ if at + 1 == count => true,
            _ => base,
        }
    }

    fn place(
        &self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        page: &mut Page,
        pending: Vec<Pending>,
        findings: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        let v: &Value = &plan.styles.settings["lineNumbers"];
        let size = self.style.text.size;
        // A part or a section may change the colour the numbers link to.
        let color = Color::read(&v["color"], plan.styles.body.text.color);
        let recoloured = (color != self.style.text.color).then(|| {
            let mut style = (*self.style).clone();
            style.text.color = color;
            style
        });
        let style = recoloured.as_ref().unwrap_or(&self.style);
        let mut lines = Vec::with_capacity(pending.len());
        for p in &pending {
            let label = crate::format_numeral(p.value, &self.format);
            lines.push(worker.mark(&label, style, f64::MAX)?);
        }
        let widest = lines.iter().flatten().map(|l| l.natural).fold(0., f64::max);
        let mut out = page.decorations.to_vec();
        let mut sources = page.decoration_sources.to_vec();
        let mut marks = Vec::with_capacity(pending.len());
        for (p, line) in pending.iter().zip(lines) {
            let Some(mut line) = line else { continue };
            let w = line.natural;
            let column = page.columns[p.column].flow_bounds;
            let beside = page.columns.iter().filter(|c| v["position"] == "side" && c.reserved_for_floats);
            let level = |r: Rect| p.baseline >= r.y && p.baseline <= r.bottom();
            let beside = beside.clone().find(|c| level(c.flow_bounds)).or_else(|| beside.clone().next());
            // The edge the numbers stand against, and whether they
            // start there or end there.
            let (edge, starts) = match beside.map(|c| c.flow_bounds) {
                Some(r) if r.x >= column.x => (r.x, true),
                Some(r) => (r.right(), false),
                None if self.right(plan, page, p.column) => (column.right() + self.gap, true),
                None => (column.x - self.gap, false),
            };
            let x = match (starts, v["align"].as_str()) {
                (true, Some("right")) => edge + widest - w,
                (true, _) => edge,
                (false, Some("left")) => edge - widest,
                (false, _) => edge - w,
            };
            let l = Arc::make_mut(&mut line);
            (l.height, l.baseline) = (size, 0.8 * size);
            let bounds = Rect::new(x, p.baseline - 0.8 * size, w, size);
            let taken = |f: &Fragment| (f.floating || f.callout.is_some()) && f.page_bounds().intersects(bounds);
            if beside.is_some() && page.fragments.iter().any(taken) {
                let mut d = Diagnostic::warning("lineNumberOverlap", format!("line number {} meets a float", p.value));
                d = d.with("number", &*l.text);
                d.source = p.source;
                d.page = Some(page.index);
                findings.push(d);
            }
            marks.push(crate::LineNumberMark {
                number: p.value,
                label: l.text.clone(),
                column: p.column,
                fragment: p.fragment,
                line: p.line,
            });
            out.push(Decoration::Text(PlacedLine::new(bounds, line, LineRole::Generated)));
            sources.push(DecorationSource::LineNumber);
        }
        page.decorations = out.into();
        page.decoration_sources = sources.into();
        page.line_number_marks = marks.into();
        Ok(())
    }
}
