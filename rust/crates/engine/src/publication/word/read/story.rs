//! Traverse the visible Word stories in document order. Runs can split
//! an anchor arbitrarily. A field's instructions and deleted text do not
//! contribute characters to the accepted view.
use super::{
    Block, Cell, Error, Flags, Grid, Item, MATH, Node, Paragraph, Place, REL, Reading, Record, Result, Review, Role,
    WordDocument, attr, child, enabled, equations, invalid,
    look::{CAPITALS, Look},
    opc::{Links, Parts},
    props, val, w,
};
use crate::utf16::Utf16 as _;
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

impl Review {
    pub(super) fn marked_holders(&self) -> bool {
        self.no_proof && self.source.as_ref().is_some_and(|map| map["holders"] == true)
    }
    fn current(&self) -> Option<(String, usize)> {
        let id = self.active.values().next()?;
        Some((id.clone(), self.records.get(id)?.units))
    }
    fn comment(&mut self, n: Node<'_, '_>) {
        let Some(id) = attr(n, "id") else {
            return;
        };
        let Some((name, index)) = self.current() else {
            return;
        };
        if w(n, "commentRangeStart") {
            self.comment_at.insert(id.into(), (name, index));
        } else if let Some((start_id, start)) = self.comment_at.remove(id)
            && name == start_id
            && let Some(rec) = self.records.get_mut(&name)
        {
            rec.comments.push((id.into(), start, index));
        }
    }
    fn boundary(&mut self, n: Node<'_, '_>) {
        let Some(id) = attr(n, "id") else {
            return;
        };
        if w(n, "bookmarkStart") {
            let Some(name) = attr(n, "name").and_then(|v| v.strip_prefix("_ptx_")) else {
                return;
            };
            // LibreOffice can start B just before ending A at a shared
            // boundary. No record may own a character in common. Require
            // the next element to close the sole active bookmark.
            let shared = self.active.len() == 1
                && !self.active.contains_key(id)
                && n.next_siblings().skip(1).find(Node::is_element).is_some_and(|end| {
                    w(end, "bookmarkEnd") && attr(end, "id").is_some_and(|other| self.active.contains_key(other))
                });
            if !self.active.is_empty() && !shared {
                self.damaged = true;
                return;
            }
            self.open(id, name);
        } else if let Some(name) = self.active.remove(id) {
            self.clock += 1;
            if let Some(r) = self.records.get_mut(&name) {
                r.complete = true;
                r.place.to = self.clock;
                r.place.paragraphs.1 = self.paragraph.as_ref().map_or(self.ended, |p| p.number);
            }
            self.section = false;
            if let Some(p) = &mut self.paragraph {
                p.loose = Record::default();
                p.closed = Some(name);
                self.next();
            }
        } else if let Some(at) = self.waiting.iter().position(|w| w.0 == id)
            && let Some((id, name)) = self.waiting.remove(at)
        {
            // It ended before any paragraph. It holds nothing.
            self.open(&id, &name);
            self.active.remove(&id);
            if let Some(r) = self.records.get_mut(&name) {
                r.complete = true;
            }
        }
    }
    fn open(&mut self, id: &str, name: &str) {
        if self.records.contains_key(name) || name.is_empty() || name.len() > 40 {
            self.damaged = true;
            return;
        }
        self.clock += 1;
        let place = self.place();
        self.section = false;
        if let Some(p) = &mut self.paragraph {
            p.marked = true;
            let record = std::mem::take(&mut p.loose);
            // The space between two surviving bookmarks can be the
            // only thing typed when joining their paragraphs.
            if !record.empty() || (p.closed.is_some() && !record.text.is_empty()) {
                let after = p.closed.clone();
                self.loose.push(super::Loose { record, after, before: Some(name.into()), ..Default::default() });
            }
        }
        self.active.insert(id.into(), name.into());
        self.records.insert(name.into(), Record { place, ..Record::default() });
    }
    /// Google Docs writes the start of a bookmark that opens a paragraph
    /// before the paragraph, and several one after the other.
    fn hoist(&mut self, n: Node<'_, '_>) {
        if attr(n, "name").is_some_and(|s| s.starts_with("chapter_")) && attr(n, "id").is_some() {
            self.chapters += 1;
        }
        if let Some(id) = attr(n, "id")
            && let Some(name) = attr(n, "name").and_then(|v| v.strip_prefix("_ptx_"))
        {
            self.waiting.push_back((id.into(), name.into()));
        }
    }
    fn next(&mut self) {
        if self.active.is_empty()
            && let Some((id, name)) = self.waiting.pop_front()
        {
            self.open(&id, &name);
        }
    }
    fn place(&self) -> Place {
        Place {
            from: self.clock,
            to: self.clock,
            style: self.paragraph.as_ref().map(|p| p.style.clone()).unwrap_or_default(),
            table: self.tables.last().copied(),
            paragraphs: self.paragraph.as_ref().map_or((self.ended, self.ended), |p| (p.number, p.number)),
            container: self.container,
            note: self.note.clone(),
        }
    }
    /// Whether text without bookmark can say something.
    fn gathers(&self) -> bool {
        self.study || self.source.is_some() || self.trace.is_some() || !self.records.is_empty()
    }
    fn begin(&mut self, style: &str, role: Role, look: Look) -> Option<Reading> {
        let number = self.joined.take().unwrap_or_else(|| {
            self.paragraphs += 1;
            self.paragraphs
        });
        let outer = self.paragraph.replace(Reading { style: style.into(), role, number, look, ..Reading::default() });
        self.next();
        outer
    }
    fn end(&mut self, outer: Option<Reading>, top: bool) {
        let Some(p) = std::mem::replace(&mut self.paragraph, outer) else {
            return;
        };
        self.ended = p.number;
        if !self.active.is_empty() || !self.gathers() {
            return;
        }
        self.clock += 1;
        if p.loose.empty() {
            if !p.marked
                && let Some(&table) = self.tables.last()
            {
                self.blanks.push((self.clock, table));
            }
        } else if !p.marked || p.closed.is_some() {
            let mut record = p.loose;
            record.place = Place { style: p.style, ..self.place() };
            record.complete = true;
            let section = self.section;
            self.loose.push(super::Loose { record, after: p.closed, before: None, top, section, role: p.role });
        }
    }
    /// Text of a container of its own, a note or a box.
    pub(super) fn contain(&mut self) -> usize {
        self.containers += 1;
        std::mem::replace(&mut self.container, self.containers)
    }
    fn field(&mut self, kind: &str) -> Result<()> {
        match kind {
            "begin" => {
                if self.fields.len() >= 96 {
                    return Err(Error::Limit("Word field nesting"));
                }
                self.fields.push(super::Field::default());
            }
            "separate" => {
                if let Some(f) = self.fields.last_mut()
                    && !f.reading_result
                {
                    f.reading_result = true;
                    let page = f.kind().eq_ignore_ascii_case("PAGEREF");
                    f.skip = ["XE", "INDEX", "TOC"].iter().any(|k| f.kind().eq_ignore_ascii_case(k));
                    if page {
                        self.append("\u{fffc}", None, None);
                        if let Some(f) = self.fields.last_mut() {
                            f.skip = true;
                        }
                    }
                }
            }
            "end" => {
                if let Some(f) = self.fields.pop()
                    && !f.reading_result
                    && f.kind().eq_ignore_ascii_case("PAGEREF")
                {
                    self.append("\u{fffc}", None, None);
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn append(&mut self, text: &str, flags: Option<&Flags>, eq: Option<(String, String)>) {
        // What a list of contents shows is the writer's. A file of ours
        // tells which text that is.
        let own = self.study && self.active.is_empty();
        if self.fields.iter().any(|f| !f.reading_result || (f.skip && !own)) {
            return;
        }
        let gathers = self.gathers();
        // Word writes a separator after a note's number, outside the
        // text bookmark. It survives the loss of that bookmark.
        let text = if let Some(p) = self.paragraph.as_mut()
            && !text.is_empty()
            && std::mem::take(&mut p.note_mark)
            && !p.marked
            && self.active.is_empty()
        {
            text.strip_prefix([' ', '\t']).unwrap_or(text)
        } else {
            text
        };
        let rec = match self.active.values().next() {
            Some(id) => self.records.get_mut(id),
            None => self.paragraph.as_mut().filter(|_| gathers).map(|p| &mut p.loose),
        };
        let Some(rec) = rec else {
            return;
        };
        if let Some(eq) = eq {
            rec.equations.insert(rec.units, eq);
        }
        let start = rec.units;
        rec.units += text.utf16_len();
        rec.text.push_str(text);
        if start == rec.units {
            return;
        }
        if let Some(f) = flags {
            if f.no_proof {
                rec.held.extend(
                    text.encode_utf16()
                        .enumerate()
                        .filter_map(|(i, u)| matches!(u, 0xa0 | 0x2060).then_some(start + i)),
                );
            }
            if let Some(last) = rec.runs.last_mut()
                && &last.2 == f
                && last.1 == start
            {
                last.1 = rec.units;
            } else {
                rec.runs.push((start, rec.units, f.clone()));
            }
        }
        if let Some(last) = rec.looks.last_mut()
            && last.2 == self.look
            && last.1 == start
        {
            last.1 = rec.units;
        } else {
            rec.looks.push((start, rec.units, self.look));
        }
    }
    fn mark(&mut self, note: &str) {
        self.append("\u{fffc}", None, None);
        let rec = match self.active.values().next() {
            Some(id) => self.records.get_mut(id),
            None => self.paragraph.as_mut().map(|p| &mut p.loose),
        };
        if let Some(rec) = rec.filter(|r| r.text.ends_with('\u{fffc}')) {
            rec.notes.push((rec.units - 1, note.into()));
        }
    }
    pub(super) fn close(&mut self) {
        // A missing field end can otherwise turn the rest of the
        // manuscript into a cached result and propose its deletion.
        // Wait for the end of the story, not the end of an XML batch.
        self.damaged |= !self.fields.is_empty() || !self.active.is_empty() || !self.waiting.is_empty();
        self.waiting.clear();
        self.fields.clear();
        self.active.clear();
    }
}

pub(super) struct Reader<'a, 'b> {
    pub parts: &'a mut Parts<'b>,
    pub links: &'a Links,
    pub out: &'a mut WordDocument,
}
pub(super) fn main(parts: &mut Parts<'_>, links: &Links, out: &mut WordDocument, root: Node<'_, '_>) -> Result<()> {
    if !w(root, "document") {
        return Err(invalid("expected a Word document"));
    }
    let body = child(root, "body").ok_or_else(|| invalid("missing body"))?;
    let mut reader = Reader { parts, links, out };
    let mut blocks = std::mem::take(&mut reader.out.blocks);
    reader.blocks(body, &mut blocks, 0)?;
    reader.out.blocks = blocks;
    Ok(())
}
pub(super) fn notes(
    parts: &mut Parts<'_>,
    links: &Links,
    out: &mut WordDocument,
    root: Node<'_, '_>,
    end: bool,
) -> Result<()> {
    let mut reader = Reader { parts, links, out };
    let name = if end { "endnote" } else { "footnote" };
    for n in root.children().filter(|n| w(*n, name)) {
        let Some(id) = attr(n, "id") else {
            continue;
        };
        if matches!(attr(n, "type"), Some("separator" | "continuationSeparator" | "continuationNotice")) {
            continue;
        }
        let key = if end { format!("end{id}") } else { id.to_owned() };
        let mut blocks = vec![];
        let outer = reader.out.review.contain();
        reader.out.review.note = Some(key.clone());
        reader.blocks(n, &mut blocks, 0)?;
        // A missing note story is not evidence that its text was
        // cleared. Require the number and an actual empty paragraph.
        if let [Block::Text(p)] = blocks.as_slice()
            && p.items.iter().all(|i| matches!(i, Item::Tab) || matches!(i, Item::Text(s,_) if s.trim().is_empty()))
            && n.descendants().any(|c| w(c, "footnoteRef") || w(c, "endnoteRef"))
        {
            reader.out.review.empty_notes.insert(key.clone());
        }
        reader.out.review.note = None;
        reader.out.review.container = outer;
        if reader.out.notes.insert(key, blocks).is_some() {
            return Err(invalid("duplicate note id"));
        }
        reader.out.review.close();
    }
    Ok(())
}

impl Reader<'_, '_> {
    fn enter(&self, depth: usize) -> Result<()> {
        if depth > 96 {
            return Err(Error::Limit("Word story depth"));
        }
        self.parts.cancel.check()
    }
    pub(super) fn blocks(&mut self, parent: Node<'_, '_>, out: &mut Vec<Block>, depth: usize) -> Result<()> {
        self.enter(depth)?;
        for n in parent.children().filter(Node::is_element) {
            if w(n, "p") {
                let mut p = Paragraph::default();
                if let Some(pr) = child(n, "pPr") {
                    p.page_before = enabled(pr, "pageBreakBefore");
                    p.manual = ["jc", "ind", "spacing"].iter().any(|k| child(pr, k).is_some());
                    p.style = val(pr, "pStyle").unwrap_or_default().into();
                    p.list = props::list(pr);
                    p.tabs = props::tabs(pr);
                }
                let anchored = !self.out.review.active.is_empty();
                let before = self.out.review.records.len();
                if anchored && self.out.review.joined.is_none() {
                    self.out.review.append("\u{2029}", None, None);
                }
                let look = self.out.paragraph_look(&p.style);
                let pr = child(n, "pPr");
                let outline = pr.and_then(|pr| val(pr, "outlineLvl")).and_then(|v| v.parse().ok());
                let role = Role { list: p.list.clone(), outline: outline.filter(|&v: &u8| v < 6).map(|v| v + 1) };
                let outer = self.out.review.begin(&p.style, role, look);
                let over = std::mem::replace(&mut self.out.review.look, look.bits());
                self.inline(n, &mut p.items, &Flags::default(), depth + 1)?;
                self.out.review.look = over;
                self.out.review.end(outer, depth == 0);
                if let Some(pr) = pr {
                    let ended = self.out.review.ended;
                    let gone = child(pr, "rPr").is_some_and(|r| child(r, "del").is_some());
                    self.out.review.joined = gone.then_some(ended);
                    self.out.review.section |= child(pr, "sectPr").is_some() && self.out.review.active.is_empty();
                }
                if self.out.review.source.is_some()
                    && !anchored
                    && before == self.out.review.records.len()
                    && depth == 0
                    && p.items.iter().any(|r| matches!(r,Item::Text(t,_) if !t.trim().is_empty()))
                {
                    self.out.review.unmapped += 1;
                }
                equations::numbered(&mut p);
                out.push(Block::Text(p));
            } else if w(n, "tbl") {
                self.out.review.table += 1;
                let table = self.out.review.table;
                self.out.review.tables.push(table);
                let mut rows = vec![];
                let mut header = 0;
                let widths = child(n, "tblGrid")
                    .into_iter()
                    .flat_map(|g| g.children())
                    .filter(|c| w(*c, "gridCol"))
                    .filter_map(|c| attr(c, "w")?.parse::<u32>().ok().filter(|v| *v > 0))
                    .collect();
                for tr in n.children().filter(|n| w(*n, "tr")) {
                    let mut row = vec![];
                    if header == rows.len() && child(tr, "trPr").is_some_and(|p| enabled(p, "tblHeader")) {
                        header += 1;
                    }
                    for tc in tr.children().filter(|n| w(*n, "tc")) {
                        let pr = child(tc, "tcPr");
                        let width = pr
                            .and_then(|n| val(n, "gridSpan"))
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(1)
                            .max(1);
                        let merge = pr.and_then(|n| child(n, "vMerge")).map(|v| attr(v, "val") == Some("restart"));
                        let background = pr
                            .and_then(|n| child(n, "shd"))
                            .and_then(|n| attr(n, "fill"))
                            .filter(|v| v.len() == 6 && v.bytes().all(|b| b.is_ascii_hexdigit()))
                            .map(|v| format!("#{}", v.to_ascii_lowercase()));
                        let mut paragraphs = vec![];
                        self.blocks(tc, &mut paragraphs, depth + 1)?;
                        row.push(Cell { paragraphs, width, background, merge });
                    }
                    rows.push(row);
                }
                self.out.review.tables.pop();
                out.push(Block::Table(Grid { rows, header, widths }));
            } else if w(n, "bookmarkStart") {
                self.out.review.hoist(n);
            } else if w(n, "bookmarkEnd") {
                self.out.review.boundary(n);
            } else if w(n, "sdt") || w(n, "sdtContent") || w(n, "customXml") || w(n, "ins") || w(n, "moveTo") {
                let start = out.len();
                self.blocks(n, out, depth + 1)?;
                // Deleting every paragraph in Word can leave the titled
                // control and its table in place. A cell with any content,
                // even an unrecognised paragraph, is not that evidence.
                if w(n, "sdt")
                    && let Some(kind) =
                        child(n, "sdtPr").and_then(|pr| val(pr, "tag")).and_then(|name| name.strip_prefix("ptx:box:"))
                    && let [Block::Table(table)] = &out[start..]
                    && let [row] = table.rows.as_slice()
                    && let [cell] = row.as_slice()
                    && cell.paragraphs.is_empty()
                {
                    self.out.review.empty_boxes.push(kind.to_owned());
                }
            }
        }
        self.out.review.joined = None;
        Ok(())
    }
    fn text(&mut self, items: &mut Vec<Item>, flags: &Flags, value: &str) {
        self.out.review.append(value, Some(flags), None);
        if let Some(Item::Text(last, f)) = items.last_mut()
            && f == flags
        {
            last.push_str(value);
        } else if !value.is_empty() {
            items.push(Item::Text(value.to_owned(), flags.clone()));
        }
    }
    fn inline(&mut self, parent: Node<'_, '_>, items: &mut Vec<Item>, f: &Flags, depth: usize) -> Result<()> {
        self.enter(depth)?;
        for n in parent.children().filter(Node::is_element) {
            if w(n, "r") {
                let p = child(n, "rPr");
                let mut flags = p.map(props::flags).unwrap_or_default();
                self.out.review.no_proof |= flags.no_proof;
                flags.href.clone_from(&f.href);
                let base = self.out.review.paragraph.as_ref().map(|p| p.look).unwrap_or_default();
                let look = self.out.run_look(base, p).bits();
                self.out.capitals |= look & CAPITALS != 0;
                self.out.review.look = look;
                if p.is_some_and(|pr| enabled(pr, "vanish")) {
                    // Inspection and visible conversion have separate
                    // requirements from source review. Reuse normal run
                    // decoding for mapped characters, fields and offsets
                    // without appending anything to the visible paragraph.
                    if !self.out.review.active.is_empty() {
                        self.inline(n, &mut Vec::new(), &flags, depth + 1)?;
                    }
                    let text: String = n.children().filter(|v| w(*v, "t")).filter_map(|v| v.text()).collect();
                    if !text.is_empty() {
                        items.push(Item::Hidden(text, flags));
                    }
                    continue;
                }
                self.inline(n, items, &flags, depth + 1)?;
            } else if w(n, "hyperlink") {
                let mut flags = f.clone();
                if let Some(link) = n.attribute((REL, "id")).and_then(|id| self.links.get(id))
                    && link.kind == "hyperlink"
                    && link.external
                    && {
                        self.parts.charge(link.target.len())?;
                        !link.target.chars().any(|c| c.is_control())
                    }
                    && link.target.split_once(':').is_some_and(|(k, _)| {
                        ["https", "http", "mailto", "tel"].iter().any(|s| k.eq_ignore_ascii_case(s))
                    })
                {
                    flags.href = link.target.as_str().into();
                }
                self.inline(n, items, &flags, depth + 1)?;
            } else if w(n, "t") {
                self.text(items, f, n.text().unwrap_or_default());
            } else if w(n, "fldChar") {
                self.out.review.field(attr(n, "fldCharType").unwrap_or_default())?;
            } else if w(n, "instrText") {
                if let Some(field) = self.out.review.fields.last_mut() {
                    field.code.push_str(n.text().unwrap_or_default());
                }
            } else if w(n, "fldSimple") {
                self.out.review.field("begin")?;
                if let Some(field) = self.out.review.fields.last_mut() {
                    field.code.push_str(attr(n, "instr").unwrap_or_default());
                }
                self.out.review.field("separate")?;
                self.inline(n, items, f, depth + 1)?;
                self.out.review.field("end")?;
            } else if w(n, "sym") {
                if let Some(symbol) =
                    attr(n, "char").and_then(|v| u32::from_str_radix(v, 16).ok()).and_then(char::from_u32)
                {
                    self.text(items, f, symbol.encode_utf8(&mut [0; 4]));
                }
            } else if w(n, "tab") || w(n, "ptab") {
                self.out.review.append("\t", Some(f), None);
                items.push(Item::Tab);
            } else if w(n, "noBreakHyphen") {
                self.text(items, f, "\u{2011}");
            } else if w(n, "softHyphen") {
                self.text(items, f, "\u{ad}");
            } else if w(n, "br") || w(n, "cr") {
                if matches!(attr(n, "type"), Some("page" | "column")) {
                    items.push(Item::Page);
                } else {
                    self.out.review.append("\n", Some(f), None);
                    items.push(Item::Break);
                }
            } else if w(n, "bookmarkStart") || w(n, "bookmarkEnd") {
                self.out.review.boundary(n);
            } else if w(n, "footnoteRef") || w(n, "endnoteRef") {
                if self.out.review.note.is_some()
                    && let Some(p) = &mut self.out.review.paragraph
                {
                    p.note_mark = true;
                }
            } else if w(n, "footnoteReference") || w(n, "endnoteReference") {
                if let Some(id) = attr(n, "id") {
                    let key = if w(n, "endnoteReference") { format!("end{id}") } else { id.to_owned() };
                    self.out.review.mark(&key);
                    items.push(Item::Note(key));
                }
            } else if n.has_tag_name((MATH, "oMath")) || n.has_tag_name((MATH, "oMathPara")) {
                let display = n.has_tag_name((MATH, "oMathPara"));
                let mut found = false;
                let siblings = n.children().filter(|c| display && c.has_tag_name((MATH, "oMath")));
                for eq in (!display).then_some(n).into_iter().chain(siblings) {
                    let (tex, hash) = equations::read(eq)?;
                    found = true;
                    self.out.review.append("\u{fffc}", None, Some((tex.clone(), hash)));
                    items.push(Item::Equation(tex, display));
                }
                if !found {
                    return Err(invalid("empty math paragraph"));
                }
            } else if w(n, "drawing") || w(n, "pict") || w(n, "object") {
                self.drawing(n, items, depth + 1)?;
            } else if n.has_tag_name((MC, "AlternateContent")) {
                if let Some(part) = n
                    .children()
                    .find(|c| c.has_tag_name((MC, "Choice")))
                    .or_else(|| n.children().find(|c| c.has_tag_name((MC, "Fallback"))))
                {
                    self.inline(part, items, f, depth + 1)?;
                }
            } else if w(n, "commentRangeStart") || w(n, "commentRangeEnd") {
                self.out.comment_count += usize::from(w(n, "commentRangeStart"));
                self.out.review.comment(n);
            } else if w(n, "ins") || w(n, "moveTo") || w(n, "del") || w(n, "moveFrom") {
                self.out.revisions += 1;
                let before = self.out.review.current();
                let beside = self.out.review.paragraph.as_ref().map(|p| p.loose.units);
                if w(n, "ins") || w(n, "moveTo") {
                    self.inline(n, items, f, depth + 1)?;
                }
                if let Some((name, start)) = before.clone()
                    && let Some((id, end)) = self.out.review.current()
                    && name == id
                    && let Some(record) = self.out.review.records.get_mut(&name)
                {
                    record.tracked.push((start, end));
                } else if before.is_none()
                    && self.out.review.active.is_empty()
                    && let (Some(p), Some(start)) = (self.out.review.paragraph.as_mut(), beside)
                    && p.loose.units > start
                {
                    p.loose.tracked.push((start, p.loose.units));
                }
            } else if ["sdt", "sdtContent", "smartTag", "customXml", "ruby", "rubyBase", "dir", "bdo"]
                .iter()
                .any(|k| w(n, k))
            {
                self.inline(n, items, f, depth + 1)?;
            }
        }
        Ok(())
    }
}
