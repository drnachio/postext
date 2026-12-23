//! Traverse the visible Word stories in document order. Runs can split
//! an anchor arbitrarily. A field's instructions and deleted text do not
//! contribute characters to the accepted view.
use super::{
    Block, Cell, Diagnostic, Error, Flags, Grid, Item, MATH, Node, Paragraph, Picture, REL, Record, Result, Review,
    WordDocument, attr, child, enabled, equations, invalid,
    opc::{Links, Parts},
    props, val, w,
};
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

impl Review {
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
            if (!self.active.is_empty() && !shared)
                || self.records.contains_key(name)
                || name.is_empty()
                || name.len() > 40
            {
                self.damaged = true;
                return;
            }
            self.active.insert(id.into(), name.into());
            self.records.insert(name.into(), Record::default());
        } else if let Some(name) = self.active.remove(id)
            && let Some(r) = self.records.get_mut(&name)
        {
            r.complete = true;
        }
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
        if self.fields.iter().any(|f| !f.reading_result || f.skip) {
            return;
        }
        let Some(id) = self.active.values().next() else {
            return;
        };
        let Some(rec) = self.records.get_mut(id) else {
            return;
        };
        if let Some(eq) = eq {
            rec.equations.insert(rec.units, eq);
        }
        let start = rec.units;
        rec.units += text.encode_utf16().count();
        rec.text.push_str(text);
        if let Some(f) = flags {
            if let Some(last) = rec.runs.last_mut()
                && &last.2 == f
                && last.1 == start
            {
                last.1 = rec.units;
            } else if start != rec.units {
                rec.runs.push((start, rec.units, f.clone()));
            }
        }
    }
    pub(super) fn close(&mut self) {
        // A missing field end can otherwise turn the rest of the
        // manuscript into a cached result and propose its deletion.
        // Wait for the end of the story, not the end of an XML batch.
        self.damaged |= !self.fields.is_empty() || !self.active.is_empty();
        self.fields.clear();
        self.active.clear();
    }
}

struct Reader<'a, 'b> {
    parts: &'a mut Parts<'b>,
    links: &'a Links,
    out: &'a mut WordDocument,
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
        reader.blocks(n, &mut blocks, 0)?;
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
    fn blocks(&mut self, parent: Node<'_, '_>, out: &mut Vec<Block>, depth: usize) -> Result<()> {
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
                if anchored {
                    self.out.review.append("\u{2029}", None, None);
                }
                self.inline(n, &mut p.items, &Flags::default(), depth + 1)?;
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
                out.push(Block::Table(Grid { rows, header, widths }));
            } else if w(n, "bookmarkStart") || w(n, "bookmarkEnd") {
                self.out.review.boundary(n);
            } else if w(n, "sdt") || w(n, "sdtContent") || w(n, "customXml") || w(n, "ins") || w(n, "moveTo") {
                self.blocks(n, out, depth + 1)?;
            }
        }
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
                flags.href.clone_from(&f.href);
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
            } else if w(n, "footnoteReference") || w(n, "endnoteReference") {
                if let Some(id) = attr(n, "id") {
                    self.out.review.append("\u{fffc}", None, None);
                    items.push(Item::Note(if w(n, "endnoteReference") { format!("end{id}") } else { id.to_string() }));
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
                if w(n, "ins") || w(n, "moveTo") {
                    self.inline(n, items, f, depth + 1)?;
                }
                if let Some((name, start)) = before
                    && let Some((id, end)) = self.out.review.current()
                    && name == id
                    && let Some(record) = self.out.review.records.get_mut(&name)
                {
                    record.tracked.push((start, end));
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

    fn drawing(&mut self, n: Node<'_, '_>, items: &mut Vec<Item>, depth: usize) -> Result<()> {
        if let Some(boxes) = n.descendants().find(|c| w(*c, "txbxContent")) {
            let mut blocks = vec![];
            self.blocks(boxes, &mut blocks, depth + 1)?;
            items.push(Item::Box(blocks));
            return Ok(());
        }
        let Some(blip) = n.descendants().find(|c| c.has_tag_name((DRAWING, "blip"))) else {
            return Ok(());
        };
        let Some(link) = blip
            .attribute((REL, "embed"))
            .and_then(|id| self.links.get(id))
            .filter(|l| l.kind == "image" && !l.external)
        else {
            self.out.diagnostics.push(Diagnostic::warning("docxExternalImage", "no internal picture relationship"));
            return Ok(());
        };
        let props = n.descendants().find(|c| c.has_tag_name((WP, "docPr")));
        let ext = n.descendants().find(|c| c.has_tag_name((WP, "extent")));
        let dimension = |key: &str| ext.and_then(|e| e.attribute(key)).and_then(|v| v.parse::<u64>().ok());
        let index = self.out.pictures.len();
        let id = props.and_then(|p| p.attribute("name")).unwrap_or_default().into();
        let alt = props
            .and_then(|p| p.attribute("descr").or_else(|| p.attribute("title")))
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let bytes = self.parts.image(&link.target)?;
        self.out.pictures.push(Picture {
            id,
            path: link.target.clone(),
            alt,
            width: dimension("cx"),
            height: dimension("cy"),
            bytes,
            caption: None,
        });
        items.push(Item::Picture(index));
        Ok(())
    }
}
