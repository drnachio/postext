use super::{Record, Sheet, activity, chip, comic, figures, font, hex, line, rect, resource, slot, styled};
use crate::tree::value::{Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    Alignment, BlockId, BlockKind, GlyphRun, ParagraphStyle, Rect, Snapshot, SourceRange, TextStyle, Transform,
    markup::ListKind,
    vdt::{
        Callout, ComposedFrame, Fragment, GeneratedKind, LineRole, Location, Page, PlacedLine, Role,
        passages::{Passage, passages},
    },
};
use std::{collections::BTreeMap, ops::Range};

/// The part of an ordinal that counts. The rest tells its kind.
const ORDINAL: usize = (1 << 30) - 1;

/// Names and numbers of the blocks in the order of the book. They are known
/// before any page is written, so that each page can be written by itself.
#[derive(Default, PartialEq)]
pub(super) struct Names {
    /// The number of the story of a frame, the name of its first frame and
    /// the frames that it filled.
    frames: BTreeMap<BlockId, (usize, String, usize)>,
    bare: usize,
    /// The story of each frame, by page and frame: its fence, or its first
    /// block if it has none.
    stories: BTreeMap<(usize, usize), BlockId>,
    /// The last block of each story without a fence. 1.x counts a start and
    /// an end around them.
    ends: BTreeMap<BlockId, BlockId>,
    /// The boxes already named, by page and frame.
    boxes: BTreeMap<(usize, usize), (usize, String, Option<usize>)>,
    /// The style that a passage gives to its paragraphs.
    styles: BTreeMap<BlockId, String>,
    /// The alignment and the indents that its fence asks for.
    layouts: BTreeMap<BlockId, Value>,
    /// Rows and entries that each block of the manuscript makes, less one.
    made: BTreeMap<BlockId, usize>,
    /// The text panels of the comics, by their first block.
    panels: BTreeMap<BlockId, comic::Story>,
    /// The first call of each note, in the chapters where the book makes blocks.
    calls: BTreeMap<(usize, String), BlockId>,
    /// The number of each box made for what crosses the columns, by the page
    /// and the fragment in it.
    spans: BTreeMap<(usize, usize), usize>,
    pages: Option<crate::layout::PageStyles>,
}

/// A part that an exercise draws after the block that asks for it: the bank
/// of words, a room to write or a grid. 1.x counts it as a block of its own.
fn drawn(book: &Snapshot, f: &Fragment) -> bool {
    let inner = || book.exercises().at(f.block).is_some_and(|e| e.start != f.block);
    f.generated.is_none() && (activity::of(f).is_some() || f.callout.is_some() && (inner() || answers(book, f)))
}

/// The box of the answers, which the book sets after the block it follows.
fn answers(book: &Snapshot, f: &Fragment) -> bool {
    !book.block(f.block).is_some_and(|b| matches!(b.kind, BlockKind::Begin(_)))
        && book.locations(f.block).iter().any(|l| {
            let g = book.page(l.page).and_then(|p| p.fragments[l.fragment].generated.as_ref());
            g.is_some_and(|g| matches!(g.kind, GeneratedKind::Exercise(_)))
        })
}

/// The layout that a fence of paragraphs asks for, in ems of its text.
fn asked(book: &Snapshot, passage: &Passage<'_>) -> Option<Value> {
    let attrs = &passage.fence.attrs;
    let styles = book.styles();
    let style = passage.style.and_then(|id| styles.named.get(id)).unwrap_or(&styles.body);
    let em = style.text.size;
    let mut out = Record::default();
    let align = attrs.get("align").and_then(|a| match a.trim().to_lowercase().as_str() {
        "start" | "left" => Some("left"),
        "end" | "right" => Some("right"),
        "center" | "centre" => Some("center"),
        "justify" => Some("justify"),
        _ => None,
    });
    out.some("textAlign", align);
    for (key, name) in [("indent", "indentEm"), ("endIndent", "endIndentEm")] {
        let room = attrs.get(key).and_then(|raw| crate::layout::passages::extent(raw, style.dpi, em));
        out.some(name, room.filter(|_| em > 0.).map(|v| (v / em).max(0.)));
    }
    (!out.0.is_empty()).then_some(Value::Object(out.0))
}

impl Names {
    /// The styles that a chapter is set in.
    pub fn chapter(&self, index: usize) -> Option<&crate::Styles> {
        Some(self.pages.as_ref()?.chapter(index))
    }

    pub fn of(book: &Snapshot) -> Self {
        let set = passages(book);
        let styles = set.iter().filter_map(|(id, p)| Some((*id, p.style?.to_owned())));
        let layouts = set.iter().filter_map(|(id, p)| Some((*id, asked(book, p)?)));
        let mut out = Self {
            styles: styles.collect(),
            layouts: layouts.collect(),
            pages: crate::layout::PageStyles::of(book),
            ..Self::default()
        };
        for f in book.pages().filter(|p| p.composed.is_none()).flat_map(|p| p.fragments.iter()) {
            // Each system of a score is a block.
            if f.role == Role::Score && f.generated.is_none() {
                out.made.insert(f.block, book.locations(f.block).len().saturating_sub(1));
            }
        }
        for f in book.pages().flat_map(|p| p.fragments.iter()) {
            if drawn(book, f) {
                let last = out.made.entry(f.block).or_default();
                *last = 1.max(*last);
            }
            if let Some(g) = &f.generated {
                let count = match g.kind {
                    // They stand beside the block that makes them.
                    GeneratedKind::CitationNote(_)
                    | GeneratedKind::Definition(_)
                    | GeneratedKind::BibliographyHeading
                    | GeneratedKind::BibliographyEntry(_) => continue,
                    GeneratedKind::Exercise(_) => (g.ordinal & ORDINAL) + 1,
                    _ => g.ordinal,
                };
                let last = out.made.entry(f.block).or_default();
                *last = count.max(*last);
            }
        }
        let stories: Vec<_> = comic::stories(book);
        let counted: std::collections::BTreeSet<_> =
            out.made.keys().map(|b| b.chapter).chain(stories.iter().map(|s| s.first.chapter)).collect();
        for chapter in counted {
            out.called(book, chapter);
        }
        for story in stories {
            out.ends.insert(story.first, story.last);
            out.panels.insert(story.first, story);
        }
        // The last frame with each name, for those that go on from it.
        let mut owners = BTreeMap::new();
        for (page, frames) in book.pages().filter_map(|p| Some((p, &p.composed.as_ref()?.frames))) {
            for (n, frame) in frames.iter().enumerate() {
                if frame.facing.is_some() {
                    continue;
                }
                let held = || page.fragments[frame.fragments.clone()].iter().map(|f| f.block);
                let from = frame.continued_from.as_deref().and_then(|id| owners.get(id)).copied();
                let Some((story, fenced)) =
                    from.or_else(|| Some((frame.fence?, true))).or_else(|| Some((held().min()?, false)))
                else {
                    continue;
                };
                owners.insert(frame.id.as_ref(), (story, fenced));
                out.stories.insert((page.index, n), story);
                if !fenced {
                    let end = out.ends.entry(story).or_insert(story);
                    *end = held().max().unwrap_or(story).max(*end);
                }
            }
        }
        for page in book.pages() {
            for (at, frame) in page.composed.iter().flat_map(|c| c.frames.iter().enumerate()) {
                let named = out.name(book, page.index, at, frame);
                out.boxes.insert((page.index, at), named);
            }
            for (at, f) in page.fragments.iter().enumerate() {
                if spans(book, page, at, f) && out.story(f.block).is_none() {
                    out.spans.insert((page.index, at), out.spans.len());
                }
            }
        }
        out
    }

    /// The styles of the chapters on a page, where they are not those of the book.
    pub fn looks(&self, book: &Snapshot, page: &Page) -> Vec<(usize, std::sync::Arc<crate::Styles>)> {
        self.pages.as_ref().map_or_else(Vec::new, |p| p.on(book, page))
    }

    /// Read where the notes of a chapter are called.
    fn called(&mut self, book: &Snapshot, chapter: usize) {
        for (index, block) in book.chapter(chapter).into_iter().flat_map(|c| c.blocks()).enumerate() {
            for span in block.text.spans.iter() {
                if let crate::Inline::Footnote(key) = &span.role {
                    self.calls.entry((chapter, key.to_string())).or_insert(BlockId { chapter, index });
                }
            }
        }
    }

    /// The number of a block among those of its chapter, where every row that
    /// the book makes counts as one.
    pub fn index(&self, id: BlockId) -> usize {
        let first = BlockId { index: 0, ..id };
        let opened = self.ends.range(first..=id).map(|(_, end)| 1 + usize::from(*end < id)).sum::<usize>();
        id.index + self.made.range(first..id).map(|(_, n)| n).sum::<usize>() + opened
    }

    /// The text panel of a comic that a block is in.
    pub fn story(&self, id: BlockId) -> Option<comic::Story> {
        self.panels.range(..=id).next_back().map(|(_, s)| *s).filter(|s| id <= s.last)
    }

    fn content(&self, book: &Snapshot, f: &Fragment) -> usize {
        let own = f.generated.as_ref().map_or(usize::from(drawn(book, f)), |g| match g.kind {
            // The number of the place already counts the rows of a list of works.
            GeneratedKind::CitationNote(_)
            | GeneratedKind::Definition(_)
            | GeneratedKind::BibliographyHeading
            | GeneratedKind::BibliographyEntry(_) => 0,
            GeneratedKind::Exercise(_) => (g.ordinal & ORDINAL) + 1,
            _ => g.ordinal,
        });
        // A note counts with the block that calls it.
        let call = match &f.role {
            Role::Note(name) if f.floating || !self.panels.is_empty() => {
                self.calls.get(&(f.block.chapter, name.to_string()))
            }
            _ => None,
        };
        let place = call.copied().unwrap_or_else(|| book.interchange_home(f));
        let base = self.index(place) - place.index;
        book.interchange_index(f) + base + own
    }

    /// The number of the story that a frame holds, the same in every frame
    /// that it goes on to, the name of its box in this frame, and the number
    /// of the box among the blocks of its chapter.
    pub fn frame(&self, page: usize, at: usize) -> &(usize, String, Option<usize>) {
        &self.boxes[&(page, at)]
    }

    fn name(
        &mut self,
        book: &Snapshot,
        page: usize,
        at: usize,
        frame: &ComposedFrame,
    ) -> (usize, String, Option<usize>) {
        let next = self.frames.len() + self.bare;
        let id = frame.id.as_ref();
        let own = self.stories.get(&(page, at)).copied();
        let index = own.map(|b| {
            let made = self.index(b) - b.index - usize::from(self.ends.contains_key(&b));
            book.interchange_place(b) + made
        });
        let Some(story) = own else {
            self.bare += 1;
            return (next, id.into(), index);
        };
        let (number, head, filled) = self.frames.entry(story).or_insert_with(|| (next, id.into(), 0));
        *filled += 1;
        (*number, if *filled == 1 { head.clone() } else { format!("{head}-cont-{}", *filled - 1) }, index)
    }

    /// The name of a fragment of a page.
    pub fn fragment(sheet: Sheet<'_>, at: usize) -> String {
        Self::fragment_id(sheet.page, at)
    }

    /// The same address in a finding and in the page itself. A table
    /// and a continued paragraph can both lack a unique source range.
    pub(super) fn fragment_id(sheet: &Page, at: usize) -> String {
        let f = &sheet.fragments[at];
        let (page, BlockId { chapter, index }) = (sheet.index, f.block);
        if f.generated.is_some() {
            return format!("made-{page}-{at}");
        }
        // An illustration can share its source with the paragraph
        // that cites it, or with several other illustrations. Each
        // placement needs its own address in the interchange tree.
        if f.object.is_some() {
            return format!("object-{chapter}-{index}-{page}-{at}");
        }
        // Readers group a split paragraph by stripping a single numeric
        // suffix. Its first row is unique within the shaped paragraph.
        if f.first_line > 0 {
            return format!("block-{chapter}-{index}-cont-{}", f.first_line);
        }
        format!("block-{chapter}-{index}")
    }
}

/// Whether a fragment of a page stands in its columns.
fn within(page: &Page, at: usize) -> bool {
    page.in_columns(at) || endnote(page, &page.fragments[at])
}

/// The blocks outside the columns and those of each column.
pub(super) fn flow(sheet: Sheet<'_>, names: &Names) -> (Vec<Value>, Vec<Vec<Value>>) {
    let Sheet { book, page, .. } = sheet;
    let mut floats = vec![];
    let mut columns = vec![vec![]; page.columns.len()];
    let title = page.part_opener().is_some();
    let mut rest = page.fragments.iter().enumerate();
    // The box of a text panel that its comic had no cell for.
    let mut open: Option<comic::Loose> = None;
    while let Some((at, f)) = rest.next() {
        // The title of a part is in the design of its page.
        if title && page.part_band.as_ref().is_some_and(|b| b.fragment == at) {
            continue;
        }
        if defined(f).is_some() {
            continue;
        }
        if let Some(board) = f.comic() {
            floats.extend(comic::held(sheet, at, board, names));
            if let Some(text) = board.panel_text().filter(|t| !t.fragments.is_empty()) {
                rest.nth(text.fragments.len() - 1);
            }
            if board.strip().is_none() {
                continue;
            }
        }
        let column = columns.get_mut(f.column).filter(|_| within(page, at));
        let Some(column) = column else {
            let id = Names::fragment(sheet, at);
            floats.push(write(sheet, at, f, id, None, names));
            continue;
        };
        if let Some(story) = names.story(f.block) {
            let mut own = open.take().filter(|b| b.story == story.first && b.column == f.column).unwrap_or_else(|| {
                let name = Names::fragment(sheet, at);
                let first = book.locations(story.first).first().and_then(|l| book.fragment(*l)).unwrap_or(f);
                let index = names.content(book, first).saturating_sub(1);
                comic::Loose::open(sheet, f, &story, name, index, column)
            });
            let id = format!("{}-c{}", own.name, own.count);
            let block = write(sheet, at, f, id, Some(own.number), names);
            own.add(sheet, f, block, column);
            open = Some(own);
            continue;
        }
        let id = Names::fragment(sheet, at);
        let span = names.spans.get(&(page.index, at)).map(|n| (format!("{id}-span"), *n));
        let mut block = write(sheet, at, f, id, None, names);
        if let Some((id, number)) = span {
            column.push(comic::spanned(&mut block, id, number));
        }
        column.push(block);
    }
    (floats, columns)
}

/// A note at the end of its chapter is a paragraph of its column.
fn endnote(page: &Page, f: &Fragment) -> bool {
    matches!(f.role, Role::Note(_)) && !f.floating && page.composed.is_none()
}

/// The entry that a note beside the text defines.
pub(super) fn defined(f: &Fragment) -> Option<&str> {
    match &f.generated.as_ref()?.kind {
        GeneratedKind::Definition(id) => Some(id.as_ref()),
        _ => None,
    }
}

/// The definitions beside the text. 1.x sets them on a finished page: they
/// have no column and no place in the manuscript.
pub(super) fn margin_notes(sheet: Sheet<'_>, names: &Names) -> Vec<Value> {
    let mut out = vec![];
    for (at, f) in sheet.page.fragments.iter().enumerate() {
        let Some(id) = defined(f) else { continue };
        let name = format!("gls-margin:{id}#{}", use_number(sheet.book, f, id));
        let mut note = write(sheet, at, f, name, None, names);
        if let Some(note) = note.as_object_mut() {
            for key in ["contentIndex", "refColor", "sourceStart", "sourceEnd", "sourceMap", "plainPrefixLen"] {
                note.shift_remove(key);
            }
            note.insert("columnIndex", json!(-1));
            let lines = note.get_mut("lines").and_then(Value::as_array_mut).into_iter().flatten();
            for line in lines.filter_map(Value::as_object_mut) {
                for key in ["plainStart", "plainEnd", "sourceStart", "sourceEnd"] {
                    line.shift_remove(key);
                }
            }
        }
        out.push(note);
    }
    out
}

/// The number of a use among those of its entry in the chapter, from one.
fn use_number(book: &Snapshot, f: &Fragment, id: &str) -> usize {
    let at = f.generated.as_ref().map_or(0, |g| g.source.start) as i64;
    let id = id.replace(['"', '!'], "");
    let has = |a: &crate::markup::Annotation, key: &str, value: &str| a.attrs.get(key).is_some_and(|v| v == value);
    let uses = |index: usize| {
        let block = book.block(BlockId { index, ..f.block });
        let marks = block.map_or(&[][..], |b| &b.annotations);
        let marks = marks.iter().filter(|a| has(a, "index", "postext-glossary") && has(a, "term", &id));
        marks.filter(|a| index < f.block.index || a.anchor <= at).count()
    };
    (0..=f.block.index).map(uses).sum()
}

pub(super) fn align(a: Alignment) -> &'static str {
    match a {
        Alignment::Justify => "justify",
        Alignment::Center => "center",
        Alignment::End => "right",
        _ => "left",
    }
}

fn spans(book: &Snapshot, page: &Page, at: usize, f: &Fragment) -> bool {
    let spanning = page.columns.get(f.column).is_some_and(|c| c.spanning);
    // In a page of one column a strip has no box.
    (spanning || f.comic().is_none()) && within(page, at) && comic::spans(book, f)
}

/// A fragment as it appears in the 1.x interchange stream. The ordinary
/// lines of a heading may differ from those painted by its design.
#[derive(Clone, Copy, Debug)]
pub struct ExchangeBlock<'a> {
    /// Block type, including generated list items and exercise boxes.
    pub kind: &'static str,
    /// Extent on the flow axes, excluding the gap below a resource.
    pub bounds: Rect,
    /// Column in the enclosing page or frame.
    pub column: usize,
    /// Whether this inline object also needs a surrounding span box.
    pub spanning: bool,
    /// Candidate text lines. Use the body and generated roles for text.
    pub lines: &'a [PlacedLine],
}

fn ordinary<'a>(page: &'a Page, at: usize, f: &'a Fragment) -> &'a [PlacedLine] {
    if f.hidden { &f.title_lines } else { page.heading_band(at).map_or(&f.lines, |band| &band.ordinary) }
}

impl Snapshot {
    /// Read one block on the page axes, without constructing the JSON tree.
    /// For text in a named frame, apply the frame's exchange transform.
    pub fn exchange_block(&self, location: Location) -> Option<ExchangeBlock<'_>> {
        let page = self.page(location.page)?;
        let at = location.fragment;
        let f = page.fragments.get(at)?;
        let axes = page.flow_axes(&self.styles().page);
        let sheet = Sheet { book: self, page, axes, frame: None, looks: &[] };
        let kind = kind(sheet, f);
        let (_, bounds) = geometry(sheet, at, f, kind, false);
        Some(ExchangeBlock {
            kind,
            bounds,
            column: if page.composed.is_some() { 0 } else { f.column },
            spanning: spans(self, page, at, f),
            lines: ordinary(page, at, f),
        })
    }
}

fn geometry(sheet: Sheet<'_>, at: usize, f: &Fragment, kind: &str, framed: bool) -> (Rect, Rect) {
    let Sheet { book, page, .. } = sheet;
    // A picture narrower than the lines of its frame has the room of a line,
    // but for one that stands upright on a vertical page.
    let lone = framed && kind == "resource" && f.parent.is_none();
    let column = (lone && !resource::upright(sheet, f)).then(|| {
        if page.composed.is_none() && f.floating { comic::room(page, at) } else { page.fragment_flow_box(at) }
    });
    let column = column.flatten();
    let mut outer = column.filter(|_| f.transform == Transform::IDENTITY).map_or(f.bounds, |c| Rect {
        x: c.x,
        width: c.width,
        ..f.bounds
    });
    // In the text it ends with its words. The room up to the grid is not
    // its own.
    let level = f.transform == Transform::IDENTITY && page.writing == crate::WritingMode::Horizontal;
    if kind == "resource"
        && !f.floating
        && !framed
        && level
        && let Some(foot) = resource::foot(f)
    {
        outer.height = outer.height.min(foot - outer.y);
    }
    let mut bounds = sheet.place(f.transform.bounds(outer));
    if !framed
        && f.floating
        && f.parent.is_none()
        && kind == "resource"
        && resource::upright(sheet, f)
        && let Some(column) = page.columns.get(f.column)
    {
        // The band of an object that stands upright is as long as the lines.
        let line = sheet.place(column.flow_bounds);
        let end = bounds.right().max(line.right());
        bounds.x = bounds.x.min(line.x);
        bounds.width = end - bounds.x;
    }
    if f.object.is_none()
        && f.callout.is_none()
        && let Some(end) = style(book, f).end_inset
    {
        // The box of a paragraph ends where its lines do.
        bounds.width = (bounds.width - end).max(1.);
    }
    (outer, bounds)
}

pub(super) fn write(
    sheet: Sheet<'_>,
    at: usize,
    f: &Fragment,
    id: String,
    frame: Option<usize>,
    names: &Names,
) -> Value {
    let Sheet { book, page, .. } = sheet;
    let mut out = Record::default();
    // A box printed upside down is written straight, with the point it turns on.
    let [a, b, _, d, x, y] = f.transform.0;
    let straight = ((a, b, d) == (-1., 0., -1.)).then(|| Fragment { transform: Transform::IDENTITY, ..f.clone() });
    let f = straight.as_ref().unwrap_or(f);
    let kind = kind(sheet, f);
    out.set("id", id).set("type", kind);
    if straight.is_some() {
        let centre = sheet.axes.apply(crate::Point::new(x / 2., y / 2.));
        out.set("turn", json!({"cx":centre.x,"cy":centre.y}));
    }
    let (outer, bounds) = geometry(sheet, at, f, kind, frame.is_some());
    out.set("bbox", rect(bounds));
    let band = page.heading_band(at);
    // A hidden title keeps its words in lines without height.
    let lines = ordinary(page, at, f);
    let style = style(book, f);
    let text = f.title.as_deref().or_else(|| book.line_text(f, LineRole::Body));
    let mut words = line::Words::new(text);
    words.made = f.generated.as_ref().zip(book.source(f.block)).map(|(g, span)| made(book, f, g, &span));
    // In the editing interchange, generated exercise paragraphs point to
    // the exercise itself. The maps of their authored words remain exact.
    if book.document().editing()
        && kind == "paragraph"
        && f.generated.is_none()
        && text.is_some_and(|t| t.units() != 0)
        && let Some(name) = style.name.as_deref().filter(|n| n.starts_with("__postext-ex-"))
        && let Some(at) = activity::made_at(book, f.block)
    {
        let marker = if name.ends_with("-instruction") { line::Made::Instruction(at) } else { line::Made::Part(at) };
        words.made = Some((at..at, marker));
    }
    if let Role::Note(name) = &f.role
        && name.starts_with("gls-margin-")
        && let Some(end) = book.source(f.block).map(|s| s.end.utf16)
    {
        // 1.x writes the note of a definition after the end of the text.
        let note = line::Made::Note { start: end + 1, label: label(book, f), words: end };
        words.made = Some((end + 1..end, note));
    }
    words.terms = terms(book, f, text);
    // A number that stands for the title has no words in the manuscript.
    let counter = matches!(f.role, Role::Heading(level) if numeral(book, f.block, level));
    if let Some(span) = book.source(f.block).filter(|_| counter) {
        let at = span.start.utf16;
        words.made = Some((at..at, line::Made::Part(at)));
    }
    // The line that a divided table repeats belongs to its legend.
    let own =
        |l: &&crate::vdt::PlacedLine| l.role == LineRole::Body || l.role == LineRole::Generated && kind != "resource";
    let own: Vec<_> = lines.iter().filter(own).collect();
    let written: Vec<_> = own.iter().map(|l| line::write(sheet, f, l, &words, style)).collect();
    out.set("lines", written);
    out.set("pageIndex", page.index).set("columnIndex", if page.composed.is_some() { 0 } else { f.column });
    out.set("dirty", false).set("snappedToGrid", false);
    match kind {
        "mathDisplay" => {
            let (body, math) = (&style.text, &style.math);
            out.set("fontString", styled(sheet.book, body, body.weight, body.italic, body.size * math.font_size_scale));
            // The formula stands in the middle of the block, not its line.
            out.set("color", hex(math.color.unwrap_or(body.color))).set("textAlign", "center");
            let runs = own.iter().flat_map(|l| l.line.runs.iter());
            if let Some(equation) = runs.filter_map(|r| r.equation.as_deref()).next() {
                out.set("mathRender", super::math::write(equation, math.color));
                out.set("tex", equation.authored());
                if let Some(line) = out.0.get_mut("lines").and_then(|l| l.as_array_mut()?.first_mut()) {
                    line["text"] = "".into();
                    if let Some(sign) = line["segments"].as_array_mut().and_then(|s| s.first_mut()?.as_object_mut()) {
                        sign.shift_remove("rtl");
                    }
                }
            }
        }
        "resource" | "callout" | "score" => {
            let body = &book.styles().body.text;
            out.set("fontString", styled(sheet.book, body, body.weight, body.italic, body.size));
            out.set("color", hex(body.color)).set("textAlign", "left");
        }
        _ => {
            faces(&mut out, book, style, matches!(kind, "paragraph" | "listItem" | "code"));
            out.set("textAlign", align(style.align));
            // Its own direction, where the page reads the other way. Boxes and
            // frames do not tell that of their text.
            let own = frame.is_none() && f.parent.is_none();
            if own && !style.writing.vertical() && style.rtl != (sheet.axes.0[0] < 0.) {
                out.set("direction", if style.rtl { "rtl" } else { "ltr" });
            }
        }
    }
    let tracking = own.first().map_or(style.text.tracking, |l| l.line.letter_spacing);
    if tracking != 0. {
        out.set("letterSpacing", tracking);
    }
    // A listing has the emphasis of the body text, though it prints none.
    let emphasis = if kind == "code" { sheet.styles(f).body.emphasis } else { style.emphasis };
    if emphasis == crate::Emphasis::Overline
        && matches!(kind, "paragraph" | "listItem" | "heading" | "blockquote" | "code")
    {
        out.set("emphasis", "overline");
    }
    if style.text.word_spacing != 0. && matches!(kind, "paragraph" | "listItem" | "heading") {
        out.set("wordSpacing", style.text.word_spacing);
    }
    let mut prefix = 0;
    if let Role::Heading(level) = f.role
        && f.first_line == 0
    {
        prefix = heading(&mut out, sheet, f, level);
        if (frame.is_some() || f.parent.is_some()) && !f.hidden && designs(book, f, level) {
            // What the design of a title in a box is made from.
            let mut design = Record::default();
            design.some("styleId", out.0.get("headingStyleId").cloned());
            design.some("attrs", out.0.get("attrs").cloned());
            design.some("attrSources", out.0.get("attrSources").cloned());
            out.set("boxDesign", design);
        }
    }
    marker(&mut out, sheet, f);
    out.flag("hidden", f.hidden || band.is_some_and(|b| b.opener));
    out.set("contentIndex", names.content(book, f));
    // A figure set after its paragraph stands at the end of it.
    let place =
        if kind == "resource" && f.generated.is_none() { book.fragment_source(f) } else { book.source(f.block) };
    if let Some(span) = place {
        let made = words.made.clone();
        let ends = own.first().zip(own.last()).filter(|_| !matches!(kind, "callout" | "resource" | "mathDisplay"));
        let ends = ends.and_then(|(a, b)| book.exchange_line_source(f, a).zip(book.exchange_line_source(f, b)));
        let (start, end) = ends.map_or((span.start.utf16, span.end.utf16), |(a, b)| (a.start.utf16, b.end.utf16));
        let (start, end) = made.as_ref().map_or((start, end), |(r, _)| (r.start, r.end));
        // A note that goes on after its words only has the room of its code.
        let code = f.generated.as_ref().is_some_and(|g| g.code.is_some());
        let start = if code && own.first().is_some_and(|l| l.line.text.is_empty()) { end } else { start };
        out.set("sourceStart", start).set("sourceEnd", end);
        if text.is_some() && !matches!(kind, "callout" | "resource") {
            // The characters of a formula have no places of their own.
            let mut map =
                if kind == "mathDisplay" { vec![] } else { words.map(prefix, span.start.utf16, made.map(|m| m.1)) };
            if kind == "blockquote" {
                line::quoted(&mut map, book, span);
            }
            if counter {
                map.clear();
            }
            // A made row that goes on in the next column ends with the place
            // of its last character here.
            if f.generated.is_some() && !f.last {
                let last = out.0.get("lines").and_then(Value::as_array).and_then(|lines| lines.last());
                let ends = last.and_then(|l| Some((l.get("plainEnd")?.as_u64()?, l.get("sourceEnd").cloned())));
                if let Some((at, own)) = ends {
                    out.some("sourceEnd", map.get(at as usize).map(|&place| Value::from(place)).or(own));
                }
            }
            out.set("sourceMap", Value::places(map)).set("plainPrefixLen", prefix);
        }
    }
    if let Some(cap) = f.opening.as_ref().and_then(|o| o.initial.as_ref()) {
        initial(&mut out, sheet, f, cap, text);
    }
    named(&mut out, sheet, f, names);
    before(&mut out, book, f, frame.is_some() || f.parent.is_some());
    if let Some(GeneratedKind::Index(entry)) = f.generated.as_ref().map(|g| &g.kind) {
        out.some("indexLevel", entry.terms.last().map(|t| t.level));
    }
    if kind == "resource" {
        // A float where a box across the page cuts the columns is in their
        // flow, but it is still a float.
        // One in a box or in a group of columns stands in the text of its box.
        let held = frame.is_some() || f.parent.is_some();
        let floats = if frame.is_some() {
            f.floating && page.composed.is_some()
        } else {
            !held && (f.floating || book.floats_at_cut(f))
        };
        if let Some(board) = f.comic() {
            comic::caption(&mut out, sheet, f, board, outer, floats);
        } else if !floats {
            // It takes the place of a line in the column. The line
            // is as wide as its picture or table.
            let mut area = sheet.place(f.transform.bounds(outer));
            if held || resource::foot(f).is_some() {
                let drawn = f.exchange_resource_line(Transform::IDENTITY, f.bounds).unwrap_or(f.bounds);
                area.width = sheet.place(f.transform.bounds(drawn)).width;
            }
            if held {
                out.set("sourceMap", json!([])).set("plainPrefixLen", 0);
            } else if beside(page, f)
                && let Some(drawn) = f.exchange_resource_line(Transform::IDENTITY, f.bounds)
            {
                area.width = sheet.place(f.transform.bounds(drawn)).width;
            }
            let area = rect(area);
            let line =
                json!({"text":"","baseline":&area["y"],"bbox":area,"hyphenated":false,"segments":[],"isLastLine":true});
            out.set("lines", json!([line]));
        }
        out.some("resourceBlock", resource::write(sheet, f, outer));
        if floats && f.comic().is_none() {
            // It belongs to no place of the manuscript.
            out.0.shift_remove("sourceStart");
            out.0.shift_remove("sourceEnd");
        }
    }
    contained(&mut out, book, page, f, frame);
    if kind == "score" {
        let index = super::drawing::score(&mut out, sheet, f, Location { page: page.index, fragment: at });
        out.set("contentIndex", names.content(book, f) + index);
    }
    if let Some(t) = activity::of(f) {
        activity::write(&mut out, sheet, f, t);
    }
    if let Role::Note(name) = &f.role {
        out.set("footnoteNote", name.as_ref());
        if endnote(sheet.page, f) {
            out.set("paragraphStyleId", "__postext-footnote");
        }
    }
    // The design of an opening stands on its page.
    let designed = band.is_some();
    out.some("designOverlay", band.filter(|b| !b.opener).map(|b| slot::heading(sheet, at, f, b)));
    // Its letters are painted by the design, which has no columns to clip.
    if designed || out.0.contains_key("designOverlay") {
        for line in out.0.get_mut("lines").and_then(Value::as_array_mut).into_iter().flatten() {
            line.as_object_mut().and_then(|l| l.shift_remove("markInk"));
        }
    }
    if let Some(c) = &f.callout {
        out.set("designOverlay", slot::boxed(sheet, f, c));
        let framed = frame.is_some();
        let mut frame = Record::default();
        frame.set("styleId", c.style.as_ref());
        if let Some(art) = &c.art
            && let Some(icon) = art.elements.iter().find(|e| e.id.as_ref() == "icon")
            && let crate::vdt::HeadingContent::Image(image) = &icon.content
        {
            frame.some("iconFileId", image.file.as_deref());
        }
        let body = sheet.place(f.transform.bounds(c.body));
        frame.set("span", c.span).set("placement", c.placement);
        frame.set("innerRect", super::inner(bounds, body));
        frame.flag("turned", straight.is_some());
        // The fragments of the box, without those of its opening line.
        let boxes = |l: &&Location| book.fragment(**l).is_some_and(|f| f.callout.is_some());
        let parts: Vec<_> = book.locations(f.block).iter().filter(boxes).collect();
        let place = Location { page: page.index, fragment: at };
        // 1.x counts the parts of a box of the column, not of one inside it.
        let own = !out.0.contains_key("calloutPath");
        if let Some(part) = parts.iter().position(|l| **l == place).filter(|_| own && parts.len() > 1) {
            frame.set("part", part).set("continued", !f.last);
        }
        out.set("callout", frame);
        if let Some((start, end)) = box_source(book, page, f, c, framed || f.parent.is_some()) {
            out.set("sourceStart", start).set("sourceEnd", end);
        }
    }
    if out.0.contains_key("callout")
        && let Some(at) = activity::made_at(book, f.block)
    {
        out.set("sourceStart", at).set("sourceEnd", at);
    }
    let mut block = out.into();
    if let Role::Note(key) = &f.role
        && let Some(source) = super::carried::from(book, f.block.chapter)
    {
        source.note(book, f.block, key, &mut block);
    }
    block
}

/// The words that stand for an entry of the glossary: a term where it is
/// defined, a short form, and the head of an entry in a list.
fn terms(book: &Snapshot, f: &Fragment, text: Option<&crate::markup::Text>) -> Vec<(Range<usize>, Value)> {
    let Some(text) = text else { return vec![] };
    match f.generated.as_ref().map(|g| &g.kind) {
        Some(GeneratedKind::Glossary(id)) => {
            let settings = &book.styles().settings["glossary"];
            let separator = settings["separator"].as_str().unwrap_or("\u{2002}");
            let end = text.value.find(separator).filter(|_| !separator.is_empty()).unwrap_or(text.value.len());
            let head = 0..text.value[..end].utf16_len();
            return vec![(head, json!({"id":id.as_ref(),"role":"head","n":0}))];
        }
        Some(_) => return vec![],
        None => (),
    }
    let marks = book.block(f.block).map_or(&[][..], |b| &b.annotations);
    let uses = marks.iter().filter(|a| a.attrs.get("index").is_some_and(|i| i == "postext-glossary"));
    let uses = uses.filter_map(|a| {
        let (what, id) = a.attrs.get("use").zip(a.attrs.get("term"))?;
        let range = text.written_at(a.range.start.max(0) as usize..a.range.end.max(0) as usize)?;
        let mut out = json!({"id":id,"role":if what == "short" {"abbr"} else {"dfn"}});
        if let Some(long) = a.attrs.get("long").filter(|_| what == "short") {
            out["expansion"] = long.as_str().into();
        }
        Some((range, out))
    });
    let mut uses: Vec<(Range<usize>, Value)> = uses.collect();
    // A use has its number among the links of the paragraph.
    let mut starts: std::collections::BTreeSet<usize> = uses.iter().map(|(r, _)| r.start).collect();
    let mut last = None;
    for span in text.spans.iter() {
        let link = span.hyperlink();
        if link.is_some() && link != last {
            starts.insert(span.range.start);
        }
        last = link;
    }
    for (range, out) in &mut uses {
        out["n"] = starts.range(..range.start).count().into();
    }
    uses
}

/// The length of the number of a note with the space after it.
fn label(book: &Snapshot, f: &Fragment) -> usize {
    let gap = |s: &&crate::markup::Span| matches!(&s.role, crate::Inline::Mark(m) if m.as_ref() == "fixed-gap");
    book.line_text(f, LineRole::Body).and_then(|t| t.spans.iter().find(gap)).map_or(0, |s| s.range.end)
}

/// The place in the manuscript of what the book writes itself.
fn made(book: &Snapshot, f: &Fragment, g: &crate::vdt::Generated, span: &SourceRange) -> (Range<usize>, line::Made) {
    use line::Made;
    let (start, end) = (span.start.utf16, span.end.utf16);
    match &g.kind {
        GeneratedKind::Exercise(id) => {
            let at = book.source(*id).map_or(start, |s| s.start.utf16);
            (at..at, Made::Part(at))
        }
        GeneratedKind::Statement => (start..end, Made::Part(start)),
        GeneratedKind::CitationNote(_) => {
            // Its words come from the first of those that call it.
            let first = book.block(f.block).and_then(|b| b.text.original_range(0..1));
            let words = first.map_or(start, |r| start + r.start);
            (start..end, Made::Note { start, label: label(book, f), words })
        }
        // The data of the references are no place for their list.
        GeneratedKind::BibliographyHeading | GeneratedKind::BibliographyEntry(_)
            if book
                .block(f.block)
                .is_some_and(|b| matches!(&b.kind, BlockKind::Directive(n) if n.as_ref() == "references")) =>
        {
            (end..end, Made::Whole(end))
        }
        GeneratedKind::BibliographyHeading | GeneratedKind::BibliographyEntry(_)
            if g.before && book.block(f.block).is_some_and(|b| matches!(b.kind, BlockKind::Directive(_))) =>
        {
            (start..start, Made::Whole(start))
        }
        // A list without a directive follows the last words of the text, or
        // stands before the title of the next chapter.
        GeneratedKind::BibliographyHeading | GeneratedKind::BibliographyEntry(_) => {
            let at = if g.before { start } else { end };
            (at..at, Made::Whole(at))
        }
        _ if book.block(f.block).is_some_and(|b| matches!(b.kind, BlockKind::Directive(_))) => {
            (start..end, Made::Whole(start))
        }
        _ => (end..end, Made::Whole(end)),
    }
}

/// The fence that closes a box, or its only block.
pub(super) fn closing(book: &Snapshot, begin: BlockId) -> Option<BlockId> {
    let mut open = 0;
    for index in begin.index.. {
        let block = BlockId { index, ..begin };
        match book.block(block)?.kind {
            BlockKind::Begin(_) => open += 1,
            BlockKind::End(_) => open -= 1,
            _ => (),
        }
        if open == 0 {
            return Some(block);
        }
    }
    None
}

/// Where the first words start in a part of a box that goes on, however deep
/// they stand in it.
fn first_words(book: &Snapshot, page: &Page, c: &Callout) -> Option<crate::Offset> {
    let first = page.fragments[c.children.clone()].iter().min_by_key(|f| f.block)?;
    match &first.callout {
        Some(inner) if first.first_line > 0 && !inner.children.is_empty() => first_words(book, page, inner),
        _ => Some(book.source(first.block)?.start),
    }
}

/// The passage of a box: whole where the first of its blocks starts and
/// where the last one ends, and that of its blocks at the other breaks.
///
/// A box inside another one, or in the frame of a page, always opens and ends
/// at the words that its part holds.
fn box_source(book: &Snapshot, page: &Page, f: &Fragment, c: &Callout, inner: bool) -> Option<(usize, usize)> {
    let whole = book.source(f.block)?;
    let close = closing(book, f.block)?;
    if inner {
        let start = if f.first_line == 0 { whole.start } else { first_words(book, page, c)? };
        let end = if f.last {
            book.source(close)?.end
        } else {
            let parts = page.fragments[c.children.clone()].iter().filter(|p| f.block < p.block && p.block < close);
            let ends = parts.filter_map(|p| {
                let shut = p.callout.is_some() && p.last;
                book.source(shut.then(|| closing(book, p.block)).flatten().unwrap_or(p.block))
            });
            ends.map(|s| s.end).max_by_key(|at| at.utf16)?
        };
        return Some((start.utf16, end.utf16));
    }
    let within = page.fragments[c.children.clone()].iter().map(|f| f.block);
    let within: Vec<_> = within.filter(|&b| f.block < b && b < close).collect();
    // The fences of a passage are blocks of the box, though they print nothing.
    let inside = |id: &BlockId| {
        book.block(*id).is_some_and(|b| match &b.kind {
            BlockKind::Begin(name) | BlockKind::End(name) => name.as_ref() == "paragraphs",
            _ => true,
        })
    };
    let ids = || (f.block.index + 1..close.index).map(|index| BlockId { index, ..f.block }).filter(inside);
    // The fences of a listing are apart from its lines.
    let parted = |id: BlockId, cut: fn(&Fragment) -> bool| {
        let code = book.block(id).is_some_and(|b| matches!(b.kind, BlockKind::Code(_)));
        code && page.fragments[c.children.clone()].iter().any(|p| p.block == id && p.callout.is_some() && cut(p))
    };
    let opens = f.first_line == 0
        || within.iter().min().is_some_and(|&b| Some(b) == ids().next() && !parted(b, |p| p.first_line > 0));
    let closes =
        f.last || within.iter().max().is_some_and(|&b| Some(b) == ids().next_back() && !parted(b, |p| !p.last));
    let start = if opens { whole.start } else { book.source(*within.iter().min()?)?.start };
    let end = if closes { book.source(close)?.end } else { book.source(*within.iter().max()?)?.end };
    Some((start.utf16, end.utf16))
}

/// Whether text of the same column runs beside an object.
fn beside(page: &Page, f: &Fragment) -> bool {
    let near = f.bounds.expand(-0.5);
    let text = |t: &&Fragment| t.object.is_none() && t.callout.is_none() && !t.floating && t.parent == f.parent;
    page.fragments.iter().filter(text).any(|t| t.column == f.column && t.bounds.intersects(near))
}

/// The outermost box around the fragment and those between both.
/// A group of columns. 1.x gives it no box of its own in a frame.
pub(super) fn columns(f: &Fragment) -> bool {
    f.callout.as_ref().is_some_and(|c| c.style.starts_with("__postext-flow-columns"))
}

fn contained(out: &mut Record, book: &Snapshot, page: &Page, f: &Fragment, frame: Option<usize>) {
    // The record of an exercise names its own box and those drawn in it.
    let id = |f: &Fragment| {
        let own = book.exercises().at(f.block).filter(|e| e.start == f.block);
        activity::first(f.block) + own.map_or((1 << 23) + f.block.index as u64, |e| e.id as u64)
    };
    let mut path = vec![];
    if f.callout.is_some() {
        path.push(id(f));
    } else if let Some(t) = activity::of(f).and_then(|t| t.answer.as_ref()) {
        path.push(activity::first(f.block) + t.id as u64);
    }
    let mut parent = f.parent;
    while let Some(i) = parent {
        let frame = &page.fragments[i];
        if frame.callout.is_some() && !(columns(frame) && page.composed.is_some()) {
            path.push(id(frame));
        }
        parent = frame.parent;
    }
    path.extend(frame.map(|n| n as u64));
    out.some("containerId", path.pop());
    if !path.is_empty() {
        path.reverse();
        out.set("calloutPath", path);
    }
}

fn kind(sheet: Sheet<'_>, f: &Fragment) -> &'static str {
    match f.object.as_deref() {
        Some(_) if activity::of(f).is_some() => "callout",
        Some(crate::vdt::Object::Vector { .. }) if f.role == Role::Score && sheet.page.composed.is_none() => "score",
        Some(_) => "resource",
        None if f.callout.is_some() => "callout",
        None => match f.role {
            Role::Heading(_) => "heading",
            Role::ListItem(_) => "listItem",
            Role::Quote => "blockquote",
            Role::Code => "code",
            Role::Formula => "mathDisplay",
            // The mark of a contents row makes it a list item.
            _ if f.contents_entry().is_some_and(|e| e.level > 0 && !e.number.is_empty()) => "listItem",
            Role::Score if sheet.page.composed.is_none() => "score",
            _ => "paragraph",
        },
    }
}

pub(crate) fn style<'a>(book: &'a Snapshot, f: &'a Fragment) -> &'a ParagraphStyle {
    if let Some(style) = &f.written {
        return style;
    }
    let styles = book.styles();
    book.paragraph_style(f.block).unwrap_or(match f.role {
        Role::Note(_) => &styles.note,
        Role::Code => &styles.code,
        Role::Quote => &styles.quote,
        _ => &styles.body,
    })
}

/// The large letter that opens a paragraph, out of its lines.
fn initial(out: &mut Record, sheet: Sheet<'_>, f: &Fragment, cap: &crate::Initial, text: Option<&crate::markup::Text>) {
    let Sheet { book, axes, .. } = sheet;
    let place = |role| f.lines.iter().find(|l| l.role == role);
    let Some((letter, run)) = place(LineRole::Initial).and_then(|l| Some((l, l.line.runs.first()?))) else { return };
    let base = |l: &crate::vdt::PlacedLine| {
        let r = l.exchange_bounds(axes);
        (r.x, r.y + l.exchange_baseline(book.fonts()))
    };
    let (x, y) = base(letter);
    let mut it = Record::default();
    it.set("text", letter.text()).set("fontString", face(book, run)).set("color", hex(run.color));
    it.set("x", x).set("baselineY", y).set("width", letter.line.advance).set("fontSizePx", run.size);
    it.set("lines", cap.lines).set("sink", cap.sink);
    if let Some(span) = book.source(f.block) {
        let start = span.start.utf16 + cap.exchange_source.start;
        it.set("sourceStart", start).set("sourceEnd", span.start.utf16 + cap.exchange_source.end);
        let first = out.0.get("sourceStart").and_then(Value::as_u64).map_or(start, |v| start.min(v as usize));
        out.set("sourceStart", first);
    }
    it.set("plainStart", cap.exchange_plain.start).set("plainEnd", cap.exchange_plain.end);
    it.set("word", cap.word.as_ref()).set("wordRest", cap.word_rest);
    let gap = cap.separator(text);
    it.some("spaceAfter", (!gap.is_empty()).then_some(gap));
    let own = text.and_then(|t| t.spans.iter().find(|s| s.range.contains(&cap.exchange_plain.start)));
    it.some("href", own.and_then(|s| s.hyperlink()));
    if let Some((l, run)) = place(LineRole::Hanging).and_then(|l| Some((l, l.line.runs.first()?))) {
        let (x, y) = base(l);
        it.set(
            "hang",
            json!({"text":l.text(),"fontString":face(book, run),"x":x,"baselineY":y,"width":l.line.advance}),
        );
    }
    out.set("dropCap", it);
}

/// Whether the titles of a level or of a named style have a design.
fn designs(book: &Snapshot, f: &Fragment, level: u8) -> bool {
    let settings = &book.styles().settings;
    let named = book.block(f.block).and_then(|b| crate::math::numbering::heading_style(b, settings));
    let named = named.map(|(_, style)| &style["advancedDesign"]).filter(|d| d.is_object());
    let levels = settings["headings"]["levels"].as_array();
    let own = || Some(&levels?.iter().find(|l| l["level"] == level)?["advancedDesign"]);
    named.or_else(own).is_some_and(|d| d["enabled"] == true)
}

/// Whether the number of a title is printed in place of its words.
pub(super) fn numeral(book: &Snapshot, id: BlockId, level: u8) -> bool {
    let settings = &book.styles().settings;
    let Some(block) = book.block(id).filter(|b| crate::math::numbering::counted(b, settings)) else { return false };
    let named = crate::math::numbering::heading_style(block, settings).map(|(_, style)| style);
    let levels = settings["headings"]["levels"].as_array();
    let own = levels.and_then(|l| l.iter().find(|l| l["level"] == level));
    let set = |key: &str| named.and_then(|s| s[key].as_str()).or_else(|| own.and_then(|l| l[key].as_str()));
    set("numberPosition") == Some("replace") && set("numberingTemplate").is_some_and(|t| !t.is_empty())
}

/// The number and the attributes of a title. Returns the length of its number.
fn heading(out: &mut Record, sheet: Sheet<'_>, f: &Fragment, level: u8) -> usize {
    let book = sheet.book;
    out.set("headingLevel", level);
    if let Some(block) = book.block(f.block)
        && !block.attrs.is_empty()
    {
        out.flag("unnumbered", !crate::math::numbering::counted(block, &book.styles().settings));
        out.set("attrs", json!(&block.attrs));
        let places = book.document().chapter(f.block.chapter).zip(book.source(f.block));
        // The passage of a title ends with its words, before its attributes.
        let places = places.and_then(|(c, mut span)| {
            let text = c.source.slice(span.start.utf8..c.source.len().utf8).ok()?;
            let line = text.split('\n').next()?;
            span.end = span.start + crate::Offset::len_of(line);
            crate::composed::attributes(&c.source, span, block).ok()
        });
        let place = |(k, r): (String, SourceRange)| (k, json!({"start":r.start.utf16,"end":r.end.utf16}));
        let places: crate::tree::value::Map = places.unwrap_or_default().into_iter().map(place).collect();
        if !places.is_empty() {
            out.set("attrSources", places);
        }
        let known = |id: &&String| {
            let styles = &book.styles().settings["headingStyles"];
            styles.as_array().is_some_and(|l| l.iter().any(|s| s["id"] == id.as_str()))
        };
        out.some("headingStyleId", block.attrs.get("style").filter(known).cloned());
        let named = crate::math::numbering::heading_style(block, &book.styles().settings);
        out.flag("notRunningChapter", level == 1 && named.is_some_and(|(_, s)| s["runningChapter"] == false));
    }
    let Some(whole) = f.title.as_deref().or_else(|| book.resolved_text(f.block)) else { return 0 };
    if numeral(book, f.block, level) {
        return whole.units();
    }
    if let Some(title) = book.block(f.block).map(|b| &b.text).filter(|t| !t.value.is_empty()) {
        // Indices belong to the parsed title. Numbering and book-title
        // brackets are inserted later, and a wrap may hide a separator.
        if title.value.contains('\u{2028}') {
            let at = title.value.encode_utf16().enumerate().filter_map(|(i, u)| (u == 0x2028).then_some(i));
            out.set("titleBreaks", at.collect::<Vec<_>>()).set("titleLength", title.units());
        }
        if style(book, f).uppercase && !title.spans.iter().any(|s| matches!(s.role, crate::Inline::Reference(_))) {
            let brackets = crate::paragraph::titled(title, &book.styles().body);
            out.set("sourceTitle", crate::markup::part::plain(&title.with(&brackets)).as_ref());
        }
    }
    // What stands before the words of the title is its number. A reference
    // prints words of its own: up to the first one, both texts agree.
    let opens = |t: &crate::markup::Text| {
        let refers = |s: &&crate::markup::Span| matches!(s.role, crate::Inline::Reference(_));
        t.spans.iter().find(refers).map_or(t.units(), |s| s.range.start)
    };
    // A formula that is not read is printed with its signs.
    let math = |s: &&crate::markup::Span| matches!(s.role, crate::Inline::Math(_));
    let read = whole.spans.iter().any(|s| math(&s));
    let written = |t: &crate::markup::Text| {
        let end = opens(t);
        let own = t.spans.iter().filter(|s| !read && s.range.start < end).filter(math);
        end + own.filter_map(|s| Some(s.replacement.as_ref()?.len().saturating_sub(s.range.len()))).sum::<usize>()
    };
    let added = opens(whole).saturating_sub(book.block(f.block).map_or(0, |b| written(&b.text)));
    if added > 0 {
        let end = whole.value.char_indices().scan(0, |n, (i, c)| {
            let at = *n;
            *n += c.len_utf16();
            Some((at, i))
        });
        let end = end.into_iter().find(|&(n, _)| n >= added).map_or(whole.value.len(), |(_, i)| i);
        let number = &whole.value[..end];
        let levels = &book.styles().settings["headings"]["levels"];
        let own = levels.as_array().and_then(|l| l.iter().find(|l| l["level"] == level));
        let styled =
            book.block(f.block).and_then(|b| crate::math::numbering::heading_style(b, &book.styles().settings));
        let own = styled.map(|(_, s)| s).filter(|s| s["numberSeparator"].is_string()).or(own);
        // Spaces of the separator may stand as one in the text.
        let separator = own.and_then(|l| l["numberSeparator"].as_str()).unwrap_or(" ");
        let set = crate::layout::collapsed(separator);
        let bare = number.strip_suffix(separator).or_else(|| number.strip_suffix(&*set));
        out.set("numberPrefix", bare.unwrap_or(number));
        if bare.is_none() || separator != " " {
            out.set("numberSeparator", if bare.is_none() { "" } else { separator });
        }
    }
    added
}

/// The mark of a list item or of a contents row, on its first part.
fn marker(out: &mut Record, sheet: Sheet<'_>, f: &Fragment) {
    let Sheet { book, axes, .. } = sheet;
    let depth = match f.role {
        Role::ListItem(depth) => depth,
        _ => match f.contents_entry() {
            Some(e) if e.level > 0 && !e.number.is_empty() => 1,
            _ => return,
        },
    };
    out.set("listDepth", depth);
    let kind = match book.block(f.block).map(|b| &b.kind) {
        Some(BlockKind::ListItem(ListKind::Bullet, ..)) => "unordered",
        Some(BlockKind::ListItem(ListKind::Task(_), ..)) => "task",
        _ => "ordered",
    };
    out.set("listKind", kind);
    if matches!(book.block(f.block).map(|b| &b.kind), Some(BlockKind::ListItem(ListKind::Task(true), ..)))
        && book.styles().completed_task().0
    {
        out.set("strikethroughText", true);
    }
    let Some(placed) = f.lines.iter().find(|l| l.role == LineRole::Marker) else { return };
    let line = &placed.line;
    let bounds = axes.bounds(placed.bounds);
    let run = line.runs.first();
    out.set("bulletOffsetX", bounds.x);
    if let Some(task) = placed.task_box() {
        let side = task.bounds.width;
        out.set("bulletBox", json!({"side":side,"stroke":task.stroke,"checked":task.checked}));
        out.set("bulletColor", hex(task.color)).set("bulletY", bounds.y + bounds.height / 2.);
        return;
    }
    if let Some(chip) = run.and_then(|r| r.chip.as_ref()) {
        out.set("bulletChip", chip::label(sheet, chip, None)).set("bulletColor", hex(line.base_color));
        let at = bounds.y + placed.exchange_baseline(book.fonts());
        out.set("bulletBaselineY", at).set("bulletY", at - 0.3 * style(book, f).text.size);
        return;
    }
    // The marks before and after a number can be set apart from it.
    let alike = |a: &GlyphRun, b: &GlyphRun| {
        (a.font, a.size, a.color) == (b.font, b.size, b.color) && (a.start + a.advance - b.start).abs() < 0.01
    };
    let mut number = placed.text().to_owned();
    let mut run = run;
    if line.runs.len() > 1 && !style_rtl(line) && line.runs.windows(2).any(|w| !alike(&w[0], &w[1])) {
        let words = |r: &GlyphRun| line.text[r.text.clone()].to_owned();
        if let Some(n) = line.runs.iter().position(|r| words(r).chars().any(char::is_alphanumeric)) {
            let end = line.runs[n..].iter().position(|r| !words(r).chars().any(char::is_alphanumeric));
            let end = end.map_or(line.runs.len(), |e| n + e);
            number = line.runs[n..end].iter().map(words).collect();
            run = line.runs.get(n);
            if n > 0 {
                out.set("prefixText", line.runs[..n].iter().map(words).collect::<String>());
                out.set("prefixX", bounds.x + line.runs[0].start);
            }
            if let Some(after) = line.runs.get(end) {
                out.set("separatorText", line.runs[end..].iter().map(words).collect::<String>());
                out.set("separatorX", bounds.x + after.start).set("separatorColor", hex(after.color));
                out.set("separatorFontString", face(book, after));
            }
            out.set("bulletOffsetX", bounds.x + line.runs[n].start);
        }
    }
    out.set("bulletColor", hex(run.map_or(line.base_color, |r| r.color)));
    let size = run.map_or(0., |r| r.size);
    let at = bounds.y + placed.exchange_baseline(book.fonts());
    out.set("bulletY", at - 0.3 * size);
    if f.contents_entry().is_some() {
        // It is centred on the letters of the row and not on its own.
        out.set("bulletBaselineY", at).set("bulletY", at - 0.3 * style(book, f).text.size);
    }
    // The blank at the end of a mark of a vertical line is held in it.
    let held = number.trim_end_matches('\u{a0}').len();
    if line.writing.vertical() && held < number.len() {
        number = number[..held].to_owned() + &" ".repeat(number[held..].chars().count());
    }
    out.set("bulletText", number);
    out.some("bulletFontString", run.map(|r| face(book, r)));
    let style = style(book, f);
    if style.rtl && !style.writing.vertical() {
        out.set("bulletDirection", if style.arabic_numbers { "rtl-arabic" } else { "rtl" });
    }
}

fn style_rtl(line: &crate::Line) -> bool {
    line.rtl || line.runs.iter().any(GlyphRun::rtl)
}

/// The space and the page break that the author writes before a block.
fn before(out: &mut Record, book: &Snapshot, f: &Fragment, each: bool) {
    // Of the rows that a block makes, the first one.
    let made = f.generated.as_ref().is_some_and(|g| {
        let list = matches!(
            g.kind,
            GeneratedKind::BibliographyHeading
                | GeneratedKind::BibliographyEntry(_)
                | GeneratedKind::Contents(_)
                | GeneratedKind::Index(_)
                | GeneratedKind::Glossary(_)
        );
        !list || g.ordinal > 0
    });
    let away = f.floating && f.object.is_some() && f.parent.is_none();
    // The parts of the contents that open a page, but the first one.
    let part = |f: &Fragment| match f.generated.as_ref().map(|g| (&g.kind, g.ordinal)) {
        Some((GeneratedKind::Contents(e), n)) if e.level == 0 => Some(n),
        _ => None,
    };
    if f.first_line == 0
        && book.styles().settings["toc"]["parts"]["breakBefore"] == true
        && let Some(own) = part(f)
    {
        let rows = book.locations(f.block).iter().filter_map(|l| part(&book.page(l.page)?.fragments[l.fragment]));
        out.flag("pageBreakBefore", rows.into_iter().any(|n| n < own));
    }
    // In the frames of a page and in a box each part of a paragraph says it.
    if f.first_line > 0 && !each || made || away || f.callout.is_some() || matches!(f.role, Role::Note(_)) {
        return;
    }
    let mut lines = 0.;
    // A break of the page or of the column takes the space before it.
    let mut broken = false;
    // A list without rows gives what is before it to the next block.
    let bare = |index, name: &str| {
        matches!(name, "toc" | "index" | "glossary") && book.locations(BlockId { index, ..f.block }).is_empty()
    };
    let set = |index| match book.block(BlockId { index, ..f.block }).map(|b| &b.kind) {
        Some(BlockKind::Directive(n)) => {
            let none = ["pagebreak", "columnbreak", "space", "numbering", "terms", "references"];
            !none.contains(&n.as_ref()) && !bare(index, n)
        }
        Some(BlockKind::Begin(_) | BlockKind::End(_)) | None => false,
        Some(_) => true,
    };
    for index in (0..f.block.index).rev() {
        let Some(block) = book.block(BlockId { index, ..f.block }) else { break };
        match &block.kind {
            BlockKind::Directive(name) if name.as_ref() == "space" => {
                let own = block.attrs.get("lines").and_then(|n| n.parse::<f64>().ok()).unwrap_or(1.);
                lines += if broken { 0. } else { own };
            }
            BlockKind::Directive(name) if name.as_ref() == "pagebreak" => {
                // A break that opens the text comes before nothing.
                out.flag("pageBreakBefore", (0..index).any(set));
                broken = true;
            }
            BlockKind::Directive(name) if name.as_ref() == "columnbreak" => broken = true,
            BlockKind::Directive(name) if matches!(name.as_ref(), "numbering" | "terms" | "references") => (),
            BlockKind::Begin(name) | BlockKind::End(name) if name.as_ref() != "part" => (),
            BlockKind::Directive(name) if bare(index, name) => (),
            _ => break,
        }
    }
    // Room asked for before all text is above nothing.
    if lines > 0. && (0..f.block.index).any(set) {
        out.set("spaceBefore", lines);
    }
}

/// The lines of a listing on all its pages.
fn rows(book: &Snapshot, id: BlockId) -> impl Iterator<Item = &PlacedLine> {
    let parts = book.locations(id).iter().filter_map(|l| book.fragment(*l)).filter(|f| f.role == Role::Code);
    parts.flat_map(|f| f.lines.iter()).filter(|l| l.role == LineRole::Body)
}

/// The room and the look of the numbers of a listing.
fn gutter(book: &Snapshot, id: BlockId) -> Option<Value> {
    let (line, label) = rows(book, id).find_map(|l| {
        let row = l.line.listing.as_ref().filter(|r| r.number.is_some())?;
        Some((&l.line, row.label.as_ref()?))
    })?;
    let run = label.runs.first()?;
    let gap = line.offset - label.offset - label.natural;
    Some(json!({"gap":gap,"fontString":face(book, run),"color":hex(run.color)}))
}

/// How the rows that are too long for a listing were set.
pub(super) fn fit(book: &Snapshot, id: BlockId) -> Option<Value> {
    // Any other word is read as none.
    let mode = book.styles().settings["codeStyle"]["overflow"].as_str();
    let mode = mode.filter(|m| matches!(*m, "shrink" | "clip")).unwrap_or("wrap");
    if mode == "shrink" {
        let (scale, count) = rows(book, id).find_map(|l| l.line.listing.as_ref()?.shrunk)?;
        return Some(json!({"mode":mode,"lines":count,"scale":scale}));
    }
    let long =
        |l: &&PlacedLine| l.line.listing.as_ref().is_some_and(|r| r.wrapped && !r.continued || r.clipped.is_some());
    let count = rows(book, id).filter(long).count();
    (count > 0).then(|| json!({"mode":mode,"lines":count,"scale":1}))
}

/// The names that a paragraph has: its style, and the entry that it is.
fn named(out: &mut Record, sheet: Sheet<'_>, f: &Fragment, names: &Names) {
    let book = sheet.book;
    let block = book.block(f.block);
    if let Some(BlockKind::Code(info)) = block.map(|b| &b.kind)
        && f.role == Role::Code
    {
        let mut code = Record::default();
        let lang = info.split(|c: char| c.is_whitespace() || c == '{').next().filter(|l| !l.is_empty());
        code.some("lang", lang).some("numbers", gutter(book, f.block)).some("fit", fit(book, f.block));
        out.set("code", code).some("direction", (sheet.axes.0[0] < 0.).then_some("ltr"));
    }
    if matches!(f.role, Role::Paragraph) {
        out.some("paragraphStyleId", f.written.as_ref().and_then(|s| s.name.as_deref()));
    }
    let Some(generated) = &f.generated else {
        let named = &book.styles().named;
        let id = |b: &crate::Block| {
            let id = b.attrs.get("style").or_else(|| b.attrs.get("class")).filter(|id| named.contains_key(*id))?;
            Some(id.clone())
        };
        if matches!(f.role, Role::Paragraph) && f.written.is_none() {
            out.some("paragraphStyleId", block.and_then(id).or_else(|| names.styles.get(&f.block).cloned()));
            out.some("paragraphLayout", names.layouts.get(&f.block).cloned());
        }
        return;
    };
    match &generated.kind {
        GeneratedKind::Contents(entry) => {
            let mut row = Record::default();
            // A figure is where it stands and not where the text cites it.
            let place = match entry.resource {
                Some(_) => book.contents_destination(f),
                None => entry.destination.or(Some(entry.target)).and_then(|id| book.locations(id).first().copied()),
            };
            let given = entry.book.as_deref();
            let page = given.map_or_else(|| place.map(|l| l.page), |row| row.page);
            if entry.level == 0 {
                // The words of a part are the ones of its design.
                row.flag("continued", entry.continued).set("number", entry.number.as_ref());
                row.set("title", entry.title.as_ref()).set("pageLabel", entry.label.as_deref().unwrap_or_default());
                let colors = book.block(entry.target).and_then(|b| b.attrs.get("palette"));
                let colors = match given {
                    Some(row) => super::marks::palette(&row.palette),
                    None => colors.and_then(|p| super::marks::palette(&crate::layout::part_palette(p))),
                };
                row.some("palette", colors).some("pageIndex", page);
                out.set("tocPart", row).set("sourceMap", json!([]));
                let start = out.0.get("sourceStart").cloned();
                if let Some(at) = start {
                    if let Some(line) = out.0.get_mut("lines").and_then(|l| l.as_array_mut()?.first_mut()) {
                        line["sourceEnd"] = at.clone();
                    }
                    out.set("sourceEnd", at);
                }
                out.some("designOverlay", slot::contents(sheet, f));
                return;
            }
            row.some("pageIndex", page).flag("continued", entry.continued);
            row.some("resourceId", entry.resource.as_deref());
            if let Some(row_of) = given {
                row.some("headingSource", row_of.head.and_then(|at| book.document().context()?.source(at)));
            } else if entry.resource.is_none() {
                // From the start of the text, after the front matter.
                let text = book.chapter(entry.target.chapter).map_or(0, |c| c.front.body.utf16);
                row.some("headingSource", book.source(entry.target).map(|s| s.start.utf16 - text));
            }
            row.some("list", block.filter(|b| b.attrs.contains_key("of")).and_then(|_| listed(book, f)));
            out.set("tocEntry", row);
        }
        GeneratedKind::Glossary(id) => {
            out.set("glossEntry", id.as_ref());
        }
        GeneratedKind::BibliographyEntry(id) => {
            out.set("bibEntry", id.as_ref());
        }
        _ => (),
    }
    let style = match generated.kind {
        GeneratedKind::Glossary(_) => {
            let own = &book.styles().settings["glossary"]["paragraphStyle"];
            own.as_str().unwrap_or("__postext-glossary")
        }
        GeneratedKind::BibliographyHeading | GeneratedKind::BibliographyEntry(_) => "__postext-bibliography",
        _ => return,
    };
    let known = |id: &&str| id.starts_with("__postext-") || book.styles().named.contains_key(*id);
    out.some("paragraphStyleId", Some(style).filter(known));
}

/// The type of the resource that a row of a list stands for. A title has
/// the type of the row under it.
fn listed(book: &Snapshot, f: &Fragment) -> Option<String> {
    if let Some(row) = f.contents_entry().and_then(|e| e.book.as_ref()) {
        return row.list.as_deref().map(str::to_owned);
    }
    let rows = book.locations(f.block).iter().filter_map(|l| book.fragment(*l)).chain([f]);
    let mut rows = rows.skip_while(|r| !std::ptr::eq(*r, f)).filter_map(|r| r.contents_entry());
    let (target, key) = rows.find_map(|e| Some((e.target, e.resource.as_deref()?)))?;
    let doc = book.document();
    let own = book.block(target).filter(|b| matches!(&b.kind, BlockKind::Resource(id) if id.as_ref() == key));
    let own = own.and_then(|b| doc.block_resource(b)).and_then(|r| r["typeId"].as_str().map(str::to_owned));
    own.or_else(|| Some(doc.resource(key)?.type_id().to_owned()))
}

/// The font of a run as CSS writes it.
pub(super) fn face(book: &Snapshot, run: &GlyphRun) -> String {
    font(book, &figures::tagged(family(book, run), run.figures), run.weight, run.italic, run.size)
}

/// A CSS consumer can load an explicitly named face after layout. Keep
/// the requested family while its metrics are estimated, but never mask
/// an actual glyph fallback or an explicitly selected alternative.
pub(super) fn requested_face(book: &Snapshot, run: &GlyphRun, name: &str) -> Option<String> {
    let fonts = book.fonts();
    if fonts.matching() != crate::FontMatching::Css || run.font != run.asked {
        return None;
    }
    let (name, _) = figures::split(name);
    if fonts.select(&name, run.weight, run.italic).is_some() {
        return None;
    }
    Some(font(book, &figures::tagged(&name, run.figures), run.weight, run.italic, run.size))
}

fn family<'a>(book: &'a Snapshot, run: &GlyphRun) -> &'a str {
    let fonts = book.fonts();
    let family = |id| fonts.get(id).map_or("", |f| &*f.descriptor().family);
    // The font string lists the family of the symbols after the one asked for.
    let drawn = family(run.font);
    if fonts.symbol_family() == Some(drawn) { family(run.asked) } else { drawn }
}

/// Whether [face] is the font of a text in this weight and slant.
pub(super) fn faced(
    book: &Snapshot,
    run: &GlyphRun,
    text: &TextStyle,
    weight: u16,
    italic: bool,
    inherits: impl FnOnce() -> bool,
) -> bool {
    if (run.weight, run.italic, run.size, run.figures) != (weight, italic, text.size, figures::mask(&text.features)) {
        return false;
    }
    if family(book, run) == &*text.family {
        return true;
    }
    // A CSS host can supply a missing family at paint time. Do not mask
    // the block's chosen face with the one used to estimate its metrics.
    // Keep an explicit cut for a named style or actual glyph fallback.
    let fonts = book.fonts();
    fonts.matching() == crate::FontMatching::Css
        && run.font == run.asked
        && inherits()
        && fonts.select(&text.family, weight, italic).is_none()
        && !text.fallback.iter().any(|name| fonts.select(name, weight, italic).is_some())
}

fn faces(out: &mut Record, book: &Snapshot, style: &ParagraphStyle, inks: bool) {
    let t = &style.text;
    let face = |weight, flip: bool| styled(book, t, weight, t.italic != flip, t.size);
    // Emphasis in bold, in a colour or under a rule has the slant of the text.
    let slant = style.emphasis == crate::Emphasis::Italic;
    let weight = if style.emphasis == crate::Emphasis::Bold { t.bold_weight } else { t.weight };
    out.set("fontString", face(t.weight, false)).set("color", hex(t.color));
    out.set("boldFontString", face(t.bold_weight, false)).set("italicFontString", face(weight, slant));
    out.set("boldItalicFontString", face(t.bold_weight, slant));
    if inks {
        out.set("boldColor", hex(t.bold_color)).set("italicColor", hex(t.italic_color));
        out.set("refColor", hex(t.reference_color));
    }
}
