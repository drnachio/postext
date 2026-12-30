//! Definitions beside the text. Each stands level with the line of its use,
//! in the margin of the page or in the column kept for objects. They are set
//! on finished pages and take no room from the text. One that finds none is
//! set as a footnote by composing the document again, or left out.
use super::{Glossary, INDEX};
use crate::{
    Alignment, BlockId, BlockKind, Composer, Diagnostic, Document, Page, Paragraph, ParagraphStyle, ParsedChapter,
    Parser, Rect, Result, Styles, Transform,
    layout::{
        Outline,
        contents::stamp,
        places::{Row, rows},
    },
    markup::{BookGlossary, Text, glossary::Footnoted},
    style::{Rows, dim},
    vdt::{Fragment, Generated, GeneratedKind, LineRole, PlacedLine, Role},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub(in crate::layout) fn settings(doc: &Document) -> Option<&Value> {
    Some(&doc.config()["glossary"]["margin"]).filter(|v| v["enabled"] == true)
}

/// The uses a first layout had no room for, and those of them that the next
/// one defines in a footnote.
#[derive(Default)]
pub(in crate::layout) struct Fallback {
    pub notes: Footnoted,
    pub warnings: Vec<Diagnostic>,
}

/// A use with a definition of its own beside it.
struct Use {
    mark: usize,
    entry: usize,
    number: usize,
}

struct Unplaced {
    note: usize,
    reason: &'static str,
}

/// The uses that get a definition, in the order of the text.
fn chosen(
    doc: &Document,
    chapters: &[Arc<ParsedChapter>],
    outline: &Outline,
    glossary: &Glossary,
    cfg: &Value,
    done: &Footnoted,
) -> Vec<Use> {
    let which = cfg["use"].as_str().unwrap_or("first");
    let scope = doc.config()["glossary"]["firstUse"]["scope"].as_str().unwrap_or("book");
    let book = (which == "first" && scope == "book" && BookGlossary::applies(doc))
        .then(|| doc.glossary.get_or_init(|| BookGlossary::collect(doc)));
    let mut out = vec![];
    let mut count = vec![0; glossary.entries.len()];
    let mut seen = BTreeSet::new();
    let mut at = BlockId { chapter: usize::MAX, index: 0 };
    for (n, mark) in outline.marks.iter().enumerate().filter(|(_, m)| &*m.index == INDEX) {
        let Some(entry) = mark.path.first().and_then(|id| glossary.marked(id)) else { continue };
        if mark.block.chapter != at.chapter {
            count.fill(0);
            seen.clear();
            at = BlockId { index: 0, ..mark.block };
        }
        if which == "firstPerChapter" {
            let chapter = &chapters[at.chapter];
            let title = |i| chapter.block(i).is_some_and(|b| matches!(b.kind, BlockKind::Heading(1)));
            if (at.index..=mark.block.index).any(title) {
                seen.clear();
            }
            at.index = mark.block.index + 1;
        }
        count[entry] += 1;
        let e = &glossary.entries[entry];
        let first = seen.insert(entry) && !book.is_some_and(|b| b.introduced(&e.id, at.chapter));
        let key = (at.chapter, e.id.to_string(), count[entry]);
        if (first || which == "every") && mark.anchor >= 0 && e.beside.is_some() && !done.contains(&key) {
            out.push(Use { mark: n, entry, number: count[entry] });
        }
    }
    out
}

/// The named style, or the text of the book at four fifths of its size.
/// Lines break one at a time, as beside a figure.
pub(crate) fn face(styles: &Styles, cfg: &Value) -> ParagraphStyle {
    let mut style = match cfg["paragraphStyle"].as_str().and_then(|name| styles.named.get(name)) {
        Some(own) => own.as_ref().clone(),
        None => {
            let mut own = styles.body.as_ref().clone();
            own.text.size *= 0.8;
            own.text.leading *= 0.8;
            own.align = Alignment::Left;
            own.hyphenate = styles.settings["bodyText"]["hyphenation"]["enabled"] != false;
            own
        }
    };
    style.text.bold_weight = style.text.bold_weight.max(style.text.weight);
    (style.inset, style.indent, style.first_indent, style.end_inset) = (0., 0., 0., None);
    style.optimal = false;
    style.zone = None;
    style.runt.0 = 0.;
    style.tighten = None;
    style.span = false;
    style.rows = Some(Rows::Free);
    style
}

/// The column of a page that takes the notes beside a line, and what stands
/// in it already.
struct Lane {
    x: f64,
    width: f64,
    top: f64,
    bottom: f64,
    taken: Vec<Rect>,
}

impl Lane {
    fn on(page: &Page, styles: &Styles, cfg: &Value, style: &ParagraphStyle, baseline: f64) -> Self {
        let side = |c: &&crate::vdt::Column| c.reserved_for_floats;
        let level =
            |c: &&crate::vdt::Column| c.flow_bounds.y <= baseline && baseline <= c.flow_bounds.y + c.flow_bounds.height;
        let column = page.columns.iter().filter(side).find(level).or_else(|| page.columns.iter().find(side));
        let (x, width, top, bottom) = if let Some(c) = column {
            let r = c.flow_bounds;
            (r.x, r.width, r.y, r.y + r.height)
        } else {
            let area = page.content;
            let px = |key: &str, default| dim(&cfg[key], style.dpi, style.text.size, default);
            let gap = px("gap", 4. / 25.4 * style.dpi);
            let outer = styles.page.recto(page.index) != styles.page.right_binding;
            let right = match cfg["side"].as_str() {
                Some("left") => false,
                Some("right") => true,
                Some("inner") => !outer,
                _ => outer,
            };
            let (x, room) = if right {
                let x = area.x + area.width + gap;
                (x, page.trim.x + page.trim.width - x)
            } else {
                (page.trim.x, area.x - gap - page.trim.x)
            };
            let width = if cfg["width"].is_null() { room - gap } else { px("width", 0.).min(room) };
            (if right { x } else { x + room - width }, width.max(0.), area.y, area.y + area.height)
        };
        let across = |r: &Rect| r.x < x + width && x < r.x + r.width;
        let objects = page
            .fragments
            .iter()
            .filter(|f| f.floating || column.is_some_and(|c| f.column == c.index))
            .map(Fragment::page_bounds);
        let running = page.running.iter().map(|e| e.bounds).filter(|r| r.width > 0. && r.height > 0.);
        Self { x, width, top, bottom, taken: objects.chain(running).filter(across).collect() }
    }

    fn met(&self, top: f64, height: f64) -> Option<&Rect> {
        self.taken.iter().find(|r| r.y < top + height && top < r.y + r.height)
    }

    /// The top of a note: down past what it meets, then up from the foot as
    /// far as the note above it.
    fn seat(&self, wanted: f64, height: f64, floor: f64, spacing: f64) -> Option<f64> {
        let mut top = wanted;
        for _ in 0..=self.taken.len() {
            let Some(r) = self.met(top, height) else { break };
            top = r.y + r.height + spacing;
        }
        if top + height <= self.bottom + 0.5 && self.met(top, height).is_none() {
            return Some(top);
        }
        top = self.bottom - height;
        while top >= floor - 0.5 {
            let Some(r) = self.met(top, height) else { return Some(top.max(floor)) };
            top = r.y - spacing - height;
        }
        None
    }
}

/// The line that holds a character, on the first page it is on, or the next.
fn line(rows: &[Row], at: usize) -> Option<&Row> {
    let next = rows.partition_point(|r| r.source.start <= at);
    let held = rows[next.saturating_sub(64)..next].iter().rev().filter(|r| at < r.source.end);
    held.min_by_key(|r| r.page).or_else(|| rows.get(next))
}

/// Set the definitions of a finished layout. Those that found no room go to
/// `fallback`, and it tells whether the document is to be composed again
/// with their footnotes.
#[allow(clippy::too_many_arguments)]
pub(in crate::layout) fn place(
    doc: &Document,
    styles: &Styles,
    chapters: &[Arc<ParsedChapter>],
    outline: &Outline,
    pages: &mut [Arc<Page>],
    worker: &mut Composer,
    fallback: &mut Fallback,
) -> Result<bool> {
    let (Some(cfg), Some(glossary)) = (settings(doc), &outline.glossary) else { return Ok(false) };
    let uses = chosen(doc, chapters, outline, glossary, cfg, &fallback.notes);
    if uses.is_empty() {
        return Ok(false);
    }
    let style = Arc::new(face(styles, cfg));
    let size = style.text.size;
    let leading = style.text.leading;
    let spacing = dim(&cfg["spacing"], style.dpi, size, 0.5 * size);
    let longest = cfg["maxLines"].as_f64().filter(|n| *n >= 1.).map_or(8, |n| n as usize);
    let lines = rows(chapters, pages);
    let mut sheets: BTreeMap<usize, Vec<(f64, f64, usize)>> = BTreeMap::new();
    for (n, u) in uses.iter().enumerate() {
        let mark = &outline.marks[u.mark];
        let Some(row) = line(&lines[mark.block.chapter], mark.anchor as usize) else { continue };
        let at = row.line(&pages[row.page]);
        sheets.entry(row.page).or_default().push((at.baseline(), at.bounds.x, n));
    }
    let mut left = vec![];
    for (number, mut notes) in sheets {
        let page = &pages[number];
        if styles.page.writing.vertical() {
            left.extend(notes.iter().map(|&(.., note)| Unplaced { note, reason: "vertical" }));
            continue;
        }
        notes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut cursor = f64::NEG_INFINITY;
        let mut placed = vec![];
        for (baseline, _, note) in notes {
            let lane = Lane::on(page, styles, cfg, &style, baseline);
            let mut fail = |reason| left.push(Unplaced { note, reason });
            // Four characters is the least that reads as a line.
            if lane.width < 4. * size {
                fail("narrow");
                continue;
            }
            let u = &uses[note];
            let entry = &glossary.entries[u.entry];
            let text = Parser::snippet(entry.beside.as_deref().unwrap_or_default(), doc.config());
            let paragraph = worker.short(&text, &style, lane.width)?;
            let count = paragraph.lines.len();
            if count == 0 {
                continue;
            }
            if count > longest {
                fail("long");
                continue;
            }
            let height = count as f64 * leading;
            let ascent = paragraph.lines[0].baseline;
            let ascent = if ascent > 0. && ascent <= leading { ascent } else { 0.8 * leading };
            let floor = lane.top.max(cursor);
            let Some(top) = lane.seat(floor.max(baseline - ascent), height, floor, spacing) else {
                fail("full");
                continue;
            };
            cursor = top + height + spacing;
            let mark = &outline.marks[u.mark];
            let start = chapters[mark.block.chapter].range(mark.block.index).map_or(0, |r| r.start.utf16);
            let at = (mark.anchor as usize).saturating_sub(start);
            let bounds = Rect::new(lane.x, top, lane.width, height);
            // The number of the mark keeps apart two notes of one paragraph
            // that a page break divides.
            placed.push(beside(&style, text, paragraph, bounds, (mark.block, at, u.mark), entry.id.clone()));
        }
        if !placed.is_empty() {
            let page = Arc::make_mut(&mut pages[number]);
            page.fragments = page.fragments.iter().cloned().chain(placed).collect();
        }
    }
    let again = !left.is_empty() && fallback.warnings.is_empty() && cfg["fallback"] != "none";
    for Unplaced { note, reason } in left {
        let u = &uses[note];
        let id = &glossary.entries[u.entry].id;
        let block = outline.marks[u.mark].block;
        let fate = if again { "is in a footnote" } else { "is left out" };
        let text = format!("the definition of {id} has no room in the margin ({reason}) and {fate}");
        let warning = Diagnostic::warning("glossaryMarginUnplaced", text)
            .with("id", id.as_ref())
            .with("reason", reason)
            .with("handling", if again { "footnote" } else { "dropped" });
        // The use itself: a paragraph can have several.
        let at = outline.marks[u.mark].start as usize;
        let place = doc.chapter(block.chapter).and_then(|c| c.source.at_utf16(at).ok());
        let place = place.map(|at| crate::SourceRange { chapter: block.chapter, start: at, end: at });
        fallback.warnings.push(match place.or_else(|| chapters[block.chapter].range(block.index)) {
            Some(range) => warning.at(range),
            None => warning,
        });
        if again {
            fallback.notes.insert((block.chapter, id.to_string(), u.number));
        }
    }
    Ok(again)
}

/// A definition set in its place. It belongs to the block of the use.
fn beside(
    style: &Arc<ParagraphStyle>,
    text: Text,
    mut paragraph: Paragraph,
    bounds: Rect,
    (block, at, ordinal): (BlockId, usize, usize),
    id: Arc<str>,
) -> Fragment {
    let leading = style.text.leading;
    let lines = Arc::make_mut(&mut paragraph.lines);
    let place = |(i, line): (usize, &mut Arc<crate::Line>)| {
        stamp(Arc::make_mut(line), at, at);
        let depth = i as f64 * leading;
        let area = Rect::new(bounds.x + line.offset, bounds.y + depth, line.natural, leading);
        PlacedLine::new(area, line.clone(), LineRole::Generated).at_row(bounds.y, depth)
    };
    let lines = lines.iter_mut().enumerate().map(place).collect();
    let kind = GeneratedKind::Definition(id);
    Fragment {
        hidden: false,
        opening: None,
        parent: None,
        callout: None,
        caption: None,
        caption_background: None,
        resource_note: None,
        generated: Some(Arc::new(Generated {
            ordinal,
            kind,
            design: None,
            code: None,
            text,
            before: false,
            source: at..at,
        })),
        title: None,
        title_lines: [].into(),
        written: Some(style.clone()),
        block,
        role: Role::Other("definition".into()),
        column: 0,
        floating: true,
        bounds,
        lines,
        object: None,
        first_line: 0,
        last: true,
        transform: Transform::IDENTITY,
        language: style.text.language.clone(),
        anchor: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(taken: &[(f64, f64)]) -> Lane {
        let taken = taken.iter().map(|&(top, bottom)| Rect::new(0., top, 50., bottom - top)).collect();
        Lane { x: 0., width: 50., top: 0., bottom: 100., taken }
    }

    #[test]
    fn a_note_stands_level_with_its_line_while_it_fits() {
        assert_eq!(lane(&[]).seat(30., 20., 0., 5.), Some(30.));
        // Down past an object, or up from the foot.
        assert_eq!(lane(&[(40., 60.)]).seat(30., 20., 0., 5.), Some(65.));
        assert_eq!(lane(&[]).seat(90., 20., 0., 5.), Some(80.));
        assert_eq!(lane(&[(75., 100.)]).seat(70., 20., 0., 5.), Some(50.));
    }

    #[test]
    fn a_note_never_passes_the_one_above_it() {
        assert_eq!(lane(&[]).seat(90., 20., 85., 5.), None);
        assert_eq!(lane(&[(60., 100.)]).seat(70., 20., 45., 5.), None);
    }
}
