use super::{Record, Sheet, activity, chip, font, hex, line, rect, resource, slot};
use crate::{
    Alignment, BlockId, BlockKind, GlyphRun, ParagraphStyle, Rect, Snapshot, SourceRange, Transform,
    markup::ListKind,
    vdt::{Callout, ComposedFrame, Fragment, GeneratedKind, LineRole, Location, Page, Role, passages::passages},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, ops::Range};

/// The part of an ordinal that counts. The rest tells its kind.
const ORDINAL: usize = (1 << 30) - 1;

/// Names and numbers of the blocks in the order of the book.
#[derive(Default)]
pub(super) struct Names {
    next: usize,
    parts: BTreeMap<BlockId, usize>,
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
    /// Rows and entries that each block of the manuscript makes, less one.
    made: BTreeMap<BlockId, usize>,
}

impl Names {
    pub fn of(book: &Snapshot) -> Self {
        let styles = passages(book).into_iter().filter_map(|(id, p)| Some((id, p.style?.to_owned())));
        let mut out = Self { styles: styles.collect(), ..Self::default() };
        for f in book.pages().flat_map(|p| p.fragments.iter()) {
            if let Some(g) = &f.generated {
                let count = match g.kind {
                    // They stand beside the block that makes them.
                    GeneratedKind::CitationNote(_) | GeneratedKind::Definition(_) => continue,
                    GeneratedKind::Exercise(_) => (g.ordinal & ORDINAL) + 1,
                    _ => g.ordinal,
                };
                let last = out.made.entry(f.block).or_default();
                *last = count.max(*last);
            }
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
        out
    }

    /// The number of a block among those of its chapter, where every row that
    /// the book makes counts as one.
    pub fn index(&self, id: BlockId) -> usize {
        let first = BlockId { index: 0, ..id };
        let opened = self.ends.range(first..=id).map(|(_, end)| 1 + usize::from(*end < id)).sum::<usize>();
        id.index + self.made.range(first..id).map(|(_, n)| n).sum::<usize>() + opened
    }

    fn content(&self, book: &Snapshot, f: &Fragment) -> usize {
        let own = f.generated.as_ref().map_or(0, |g| match g.kind {
            GeneratedKind::CitationNote(_) | GeneratedKind::Definition(_) => 0,
            GeneratedKind::Exercise(_) => (g.ordinal & ORDINAL) + 1,
            _ => g.ordinal,
        });
        let base = self.index(f.block) - f.block.index;
        book.interchange_index(f) + base + own
    }

    /// The number of the story that a frame holds, the same in every frame
    /// that it goes on to, the name of its box in this frame, and the number
    /// of the box among the blocks of its chapter.
    pub fn frame(&mut self, page: usize, at: usize, frame: &ComposedFrame) -> (usize, String, Option<usize>) {
        if let Some(known) = self.boxes.get(&(page, at)) {
            return known.clone();
        }
        let named = self.name(page, at, frame);
        self.boxes.insert((page, at), named.clone());
        named
    }

    fn name(&mut self, page: usize, at: usize, frame: &ComposedFrame) -> (usize, String, Option<usize>) {
        let next = self.frames.len() + self.bare;
        let id = frame.id.as_ref();
        let own = self.stories.get(&(page, at)).copied();
        let index = own.map(|b| self.index(b) - usize::from(self.ends.contains_key(&b)));
        let Some(story) = own else {
            self.bare += 1;
            return (next, id.into(), index);
        };
        let (number, head, filled) = self.frames.entry(story).or_insert_with(|| (next, id.into(), 0));
        *filled += 1;
        (*number, if *filled == 1 { head.clone() } else { format!("{head}-cont-{}", *filled - 1) }, index)
    }

    pub fn fragment(&mut self, f: &Fragment) -> String {
        if f.generated.is_none() && f.first_line > 0 {
            let n = self.parts.entry(f.block).or_default();
            *n += 1;
            return format!("block-{}-{}-cont-{n}", f.block.chapter, f.block.index);
        }
        if f.generated.is_none() {
            return format!("block-{}-{}", f.block.chapter, f.block.index);
        }
        self.next += 1;
        format!("made-{}", self.next)
    }
}

/// The blocks outside the columns and those of each column.
pub(super) fn flow(sheet: Sheet<'_>, names: &mut Names) -> (Vec<Value>, Vec<Vec<Value>>) {
    let page = sheet.page;
    let mut floats = vec![];
    let mut columns = vec![vec![]; page.columns.len()];
    let title = page.part_opener().is_some();
    for (at, f) in page.fragments.iter().enumerate() {
        // The title of a part is in the design of its page.
        if title && page.part_band.as_ref().is_some_and(|b| b.fragment == at) {
            continue;
        }
        let id = names.fragment(f);
        let block = write(sheet, at, f, id, None, names);
        match columns.get_mut(f.column) {
            Some(column) if page.in_columns(at) => column.push(block),
            _ => floats.push(block),
        }
    }
    (floats, columns)
}

pub(super) fn align(a: Alignment) -> &'static str {
    match a {
        Alignment::Justify => "justify",
        Alignment::Center => "center",
        Alignment::End => "right",
        _ => "left",
    }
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
    let kind = kind(sheet, f);
    out.set("id", id).set("type", kind);
    // A picture narrower than the lines of its frame has the room of a line.
    let column = page.fragment_flow_box(at).filter(|_| frame.is_some() && kind == "resource" && f.parent.is_none());
    let outer = column.filter(|_| f.transform == Transform::IDENTITY).map_or(f.bounds, |c| Rect {
        x: c.x,
        width: c.width,
        ..f.bounds
    });
    out.set("bbox", rect(sheet.place(f.transform.bounds(outer))));
    let band = page.heading_band(at);
    let lines = band.map_or(f.lines.as_ref(), |band| band.ordinary.as_ref());
    let style = style(book, f);
    let text = book.line_text(f, LineRole::Body);
    let mut words = line::Words::new(text);
    words.made = f.generated.as_ref().zip(book.source(f.block)).map(|(g, span)| made(book, f, &g.kind, &span));
    words.terms = terms(book, f, text);
    let own: Vec<_> = lines.iter().filter(|l| matches!(l.role, LineRole::Body | LineRole::Generated)).collect();
    out.set("lines", own.iter().map(|l| line::write(sheet, f, l, &words, style)).collect::<Vec<_>>());
    out.set("pageIndex", page.index).set("columnIndex", if page.composed.is_some() { 0 } else { f.column });
    out.set("dirty", false).set("snappedToGrid", false);
    match kind {
        "resource" | "callout" | "mathDisplay" | "score" => {
            let body = &book.styles().body.text;
            out.set("fontString", font(&body.family, body.weight, body.italic, body.size));
            out.set("color", hex(body.color)).set("textAlign", "left");
        }
        _ => {
            faces(&mut out, style, matches!(kind, "paragraph" | "listItem" | "code"));
            out.set("textAlign", align(style.align));
        }
    }
    let tracking = own.first().map_or(style.text.tracking, |l| l.line.letter_spacing);
    if tracking != 0. {
        out.set("letterSpacing", tracking);
    }
    if style.text.word_spacing != 0. && matches!(kind, "paragraph" | "listItem") {
        out.set("wordSpacing", style.text.word_spacing);
    }
    let mut prefix = 0;
    if let Role::Heading(level) = f.role
        && f.first_line == 0
    {
        prefix = heading(&mut out, sheet, f, level);
    }
    marker(&mut out, sheet, f);
    out.flag("hidden", f.hidden || band.is_some_and(|b| b.opener));
    out.set("contentIndex", names.content(book, f));
    if let Some(span) = book.source(f.block) {
        let made = words.made.clone();
        let ends = own.first().zip(own.last()).filter(|_| !matches!(kind, "callout" | "resource" | "mathDisplay"));
        let ends = ends.and_then(|(a, b)| book.exchange_line_source(f, a).zip(book.exchange_line_source(f, b)));
        let (start, end) = ends.map_or((span.start.utf16, span.end.utf16), |(a, b)| (a.start.utf16, b.end.utf16));
        let (start, end) = made.as_ref().map_or((start, end), |(r, _)| (r.start, r.end));
        out.set("sourceStart", start).set("sourceEnd", end);
        if text.is_some() && !matches!(kind, "callout" | "resource") {
            out.set("sourceMap", words.map(prefix, span.start.utf16, made.map(|m| m.1))).set("plainPrefixLen", prefix);
        }
    }
    if let Some(cap) = f.opening.as_ref().and_then(|o| o.initial.as_ref()) {
        initial(&mut out, sheet, f, cap, text);
    }
    named(&mut out, sheet, f, names);
    before(&mut out, book, f);
    if let Some(GeneratedKind::Index(entry)) = f.generated.as_ref().map(|g| &g.kind) {
        out.some("indexLevel", entry.terms.last().map(|t| t.level));
    }
    if kind == "resource" {
        if !f.floating {
            // It takes the place of a line in the column. In a frame the
            // line is as wide as its picture.
            let mut area = sheet.place(f.transform.bounds(outer));
            if frame.is_some() {
                let drawn = f.exchange_resource_line(Transform::IDENTITY, f.bounds).unwrap_or(f.bounds);
                area.width = sheet.place(f.transform.bounds(drawn)).width;
                out.set("sourceMap", json!([])).set("plainPrefixLen", 0);
            }
            let area = rect(area);
            let line =
                json!({"text":"","baseline":area["y"],"bbox":area,"hyphenated":false,"segments":[],"isLastLine":true});
            out.set("lines", json!([line]));
        }
        out.some("resourceBlock", resource::write(sheet, f, outer));
        if f.floating {
            // It belongs to no place of the manuscript.
            out.0.remove("sourceStart");
            out.0.remove("sourceEnd");
        }
    }
    contained(&mut out, page, f, frame);
    if let Some(t) = activity::of(f) {
        activity::write(&mut out, sheet, f, t);
    }
    if let Role::Note(name) = &f.role {
        out.set("footnoteNote", name.as_ref());
    }
    // The design of an opening stands on its page.
    out.some("designOverlay", band.filter(|b| !b.opener).map(|b| slot::heading(sheet, at, f, b)));
    if let Some(c) = &f.callout {
        out.set("designOverlay", slot::boxed(sheet, f, c));
        let mut frame = Record::default();
        frame.set("styleId", c.style.as_ref());
        // The fragments of the box, without those of its opening line.
        let boxes = |l: &&Location| book.fragment(**l).is_some_and(|f| f.callout.is_some());
        let parts: Vec<_> = book.locations(f.block).iter().filter(boxes).collect();
        let place = Location { page: page.index, fragment: at };
        if let Some(part) = parts.iter().position(|l| **l == place).filter(|_| parts.len() > 1) {
            frame.set("part", part).set("continued", !f.last);
        }
        out.set("callout", frame);
        if let Some((start, end)) = box_source(book, page, f, c) {
            out.set("sourceStart", start).set("sourceEnd", end);
        }
    }
    out.into()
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
            let head = 0..text.value[..end].encode_utf16().count();
            return vec![(head, json!({"id":id.as_ref(),"role":"head","n":0}))];
        }
        Some(_) => return vec![],
        None => (),
    }
    let marks = book.block(f.block).map_or(&[][..], |b| &b.annotations);
    let uses = marks.iter().filter(|a| a.attrs.get("index").is_some_and(|i| i == "postext-glossary"));
    let uses = uses.enumerate().filter_map(|(n, a)| {
        let (what, id) = a.attrs.get("use").zip(a.attrs.get("term"))?;
        let range = text.written_at(a.range.start.max(0) as usize..a.range.end.max(0) as usize)?;
        let mut out = json!({"id":id,"role":if what == "short" {"abbr"} else {"dfn"},"n":n});
        if let Some(long) = a.attrs.get("long").filter(|_| what == "short") {
            out["expansion"] = long.as_str().into();
        }
        Some((range, out))
    });
    uses.collect()
}

/// The place in the manuscript of what the book writes itself.
fn made(book: &Snapshot, f: &Fragment, kind: &GeneratedKind, span: &SourceRange) -> (Range<usize>, line::Made) {
    use line::Made;
    let (start, end) = (span.start.utf16, span.end.utf16);
    match kind {
        GeneratedKind::Exercise(id) => {
            let at = book.source(*id).map_or(start, |s| s.start.utf16);
            (at..at, Made::Part(at))
        }
        GeneratedKind::Statement => (start..end, Made::Part(start)),
        GeneratedKind::CitationNote(_) => (start..end, Made::Whole(start)),
        // The data of the references are no place for their list.
        GeneratedKind::BibliographyHeading | GeneratedKind::BibliographyEntry(_)
            if book
                .block(f.block)
                .is_some_and(|b| matches!(&b.kind, BlockKind::Directive(n) if n.as_ref() == "references")) =>
        {
            (end..end, Made::Whole(end))
        }
        // A list without a directive follows the last words of the text.
        _ if book.block(f.block).is_some_and(|b| matches!(b.kind, BlockKind::Directive(_))) => {
            (start..end, Made::Whole(start))
        }
        _ => (end..end, Made::Whole(end)),
    }
}

/// The passage of a box: whole where the first of its blocks starts and
/// where the last one ends, and that of its blocks at the other breaks.
fn box_source(book: &Snapshot, page: &Page, f: &Fragment, c: &Callout) -> Option<(usize, usize)> {
    let whole = book.source(f.block)?;
    let mut open = 0;
    let mut close = None;
    for index in f.block.index.. {
        let block = BlockId { index, ..f.block };
        match book.block(block)?.kind {
            BlockKind::Begin(_) => open += 1,
            BlockKind::End(_) => open -= 1,
            _ => (),
        }
        if open == 0 {
            close = Some(block);
            break;
        }
    }
    let close = close?;
    let within = page.fragments[c.children.clone()].iter().map(|f| f.block);
    let within: Vec<_> = within.filter(|&b| f.block < b && b < close).collect();
    let inside =
        |id: &BlockId| book.block(*id).is_some_and(|b| !matches!(b.kind, BlockKind::Begin(_) | BlockKind::End(_)));
    let ids = || (f.block.index + 1..close.index).map(|index| BlockId { index, ..f.block }).filter(inside);
    let opens = f.first_line == 0 || within.iter().min().is_some_and(|b| Some(*b) == ids().next());
    let closes = f.last || within.iter().max().is_some_and(|b| Some(*b) == ids().next_back());
    let start = if opens { whole.start } else { book.source(*within.iter().min()?)?.start };
    let end = if closes { book.source(close)?.end } else { book.source(*within.iter().max()?)?.end };
    Some((start.utf16, end.utf16))
}

/// The outermost box around the fragment and those between both.
/// A group of columns. 1.x gives it no box of its own in a frame.
pub(super) fn columns(f: &Fragment) -> bool {
    f.callout.as_ref().is_some_and(|c| c.style.starts_with("__postext-flow-columns"))
}

fn contained(out: &mut Record, page: &Page, f: &Fragment, frame: Option<usize>) {
    let id = |f: &Fragment| 1 + f.block.index as u64 + ((f.block.chapter as u64) << 24);
    let mut path = vec![];
    if f.callout.is_some() {
        path.push(id(f));
    } else if let Some(t) = activity::of(f).and_then(|t| t.answer.as_ref()) {
        path.push((1 << 48) + ((f.block.chapter as u64) << 24) + t.id as u64);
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

/// The number and the attributes of a title. Returns the length of its number.
fn heading(out: &mut Record, sheet: Sheet<'_>, f: &Fragment, level: u8) -> usize {
    let book = sheet.book;
    out.set("headingLevel", level);
    if let Some(block) = book.block(f.block)
        && !block.attrs.is_empty()
    {
        out.flag("unnumbered", !crate::math::numbering::counted(block, &book.styles().settings));
        out.set("attrs", json!(block.attrs));
        let places = book.document().chapter(f.block.chapter).zip(book.source(f.block));
        // The passage of a title ends with its words, before its attributes.
        let places = places.and_then(|(c, mut span)| {
            let text = c.source.slice(span.start.utf8..c.source.len().utf8).ok()?;
            let line = text.split('\n').next()?;
            span.end = span.start + crate::Offset::len_of(line);
            crate::composed::attributes(&c.source, span, block).ok()
        });
        let place = |(k, r): (String, SourceRange)| (k, json!({"start":r.start.utf16,"end":r.end.utf16}));
        let places: serde_json::Map<_, _> = places.unwrap_or_default().into_iter().map(place).collect();
        if !places.is_empty() {
            out.set("attrSources", places);
        }
        let known = |id: &&String| {
            let styles = &book.styles().settings["headingStyles"];
            styles.as_array().is_some_and(|l| l.iter().any(|s| s["id"] == id.as_str()))
        };
        out.some("headingStyleId", block.attrs.get("style").filter(known).cloned());
    }
    let Some(whole) = book.resolved_text(f.block) else { return 0 };
    if let Some(title) = book.block(f.block).map(|b| &b.text).filter(|t| !whole.value.ends_with(t.value.as_ref()))
        && !title.spans.iter().any(|s| matches!(s.role, crate::Inline::Reference(_)))
    {
        out.set("sourceTitle", title.value.as_ref());
    }
    // What stands before the words of the title is its number. A reference
    // prints words of its own: up to the first one, both texts agree.
    let opens = |t: &crate::markup::Text| {
        let refers = |s: &&crate::markup::Span| matches!(s.role, crate::Inline::Reference(_));
        t.spans.iter().find(refers).map_or(t.units(), |s| s.range.start)
    };
    let added = opens(whole).saturating_sub(book.block(f.block).map_or(0, |b| opens(&b.text)));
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
        out.set("bulletChip", chip::label(sheet, chip)).set("bulletColor", hex(line.base_color));
        let at = bounds.y + placed.exchange_baseline(book.fonts());
        out.set("bulletBaselineY", at)
            .set("bulletY", at - 0.3 * f.lines.last().map_or(0., |l| l.line.runs.first().map_or(0., |r| r.size)));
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
        out.set("bulletBaselineY", at);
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
fn before(out: &mut Record, book: &Snapshot, f: &Fragment) {
    if f.first_line > 0 || f.generated.is_some() || f.callout.is_some() || matches!(f.role, Role::Note(_)) {
        return;
    }
    let mut lines = 0.;
    for index in (0..f.block.index).rev() {
        let Some(block) = book.block(BlockId { index, ..f.block }) else { break };
        match &block.kind {
            BlockKind::Directive(name) if name.as_ref() == "space" => {
                lines += block.attrs.get("lines").and_then(|n| n.parse::<f64>().ok()).unwrap_or(1.);
            }
            BlockKind::Directive(name) if name.as_ref() == "pagebreak" => _ = out.set("pageBreakBefore", true),
            BlockKind::Begin(name) | BlockKind::End(name) if name.as_ref() != "part" => (),
            _ => break,
        }
    }
    if lines > 0. {
        out.set("spaceBefore", lines);
    }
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
        out.set(
            "code",
            Value::from({
                code.some("lang", lang);
                code
            }),
        );
    }
    let Some(generated) = &f.generated else {
        let named = &book.styles().named;
        let id = |b: &crate::Block| {
            let id = b.attrs.get("style").or_else(|| b.attrs.get("class")).filter(|id| named.contains_key(*id))?;
            Some(id.clone())
        };
        if matches!(f.role, Role::Paragraph) {
            out.some("paragraphStyleId", block.and_then(id).or_else(|| names.styles.get(&f.block).cloned()));
        }
        return;
    };
    match &generated.kind {
        GeneratedKind::Contents(entry) => {
            let mut row = Record::default();
            let place = entry.destination.or(Some(entry.target)).and_then(|id| book.locations(id).first().copied());
            if entry.level == 0 {
                // The words of a part are the ones of its design.
                row.flag("continued", entry.continued).set("number", entry.number.as_ref());
                row.set("title", entry.title.as_ref()).set("pageLabel", entry.label.as_deref().unwrap_or_default());
                let colors = book.block(entry.target).and_then(|b| b.attrs.get("palette"));
                let colors = colors.and_then(|p| super::marks::palette(&crate::layout::part_palette(p)));
                row.some("palette", colors).some("pageIndex", place.map(|l| l.page));
                out.set("tocPart", row).set("sourceMap", json!([]));
                let start = out.0.get("sourceStart").cloned();
                if let Some(at) = start {
                    if let Some(line) = out.0.get_mut("lines").and_then(|l| l.get_mut(0)) {
                        line["sourceEnd"] = at.clone();
                    }
                    out.set("sourceEnd", at);
                }
                out.some("designOverlay", slot::contents(sheet, f));
                return;
            }
            row.some("pageIndex", place.map(|l| l.page)).flag("continued", entry.continued);
            row.some("resourceId", entry.resource.as_deref());
            if entry.resource.is_none() {
                row.some("headingSource", book.source(entry.target).map(|s| s.start.utf16));
            }
            row.some("list", block.and_then(|b| b.attrs.get("of").cloned()));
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
        GeneratedKind::Glossary(_) => "__postext-glossary",
        GeneratedKind::BibliographyHeading | GeneratedKind::BibliographyEntry(_) => "__postext-bibliography",
        _ => return,
    };
    out.set("paragraphStyleId", style);
}

/// The font of a run as CSS writes it.
pub(super) fn face(book: &Snapshot, run: &GlyphRun) -> String {
    let family = book.fonts().get(run.font).map(|f| f.descriptor().family.clone()).unwrap_or_default();
    font(&family, run.weight, run.italic, run.size)
}

fn faces(out: &mut Record, style: &ParagraphStyle, inks: bool) {
    let t = &style.text;
    let face = |weight, flip: bool| font(&t.family, weight, t.italic != flip, t.size);
    out.set("fontString", face(t.weight, false)).set("color", hex(t.color));
    out.set("boldFontString", face(t.bold_weight, false)).set("italicFontString", face(t.weight, true));
    out.set("boldItalicFontString", face(t.bold_weight, true));
    if inks {
        out.set("boldColor", hex(t.bold_color)).set("italicColor", hex(t.italic_color));
        out.set("refColor", hex(t.reference_color));
    }
}
