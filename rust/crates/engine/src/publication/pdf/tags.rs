//! Structure order comes from the logical book. Marked-content ids are
//! assigned separately in each page's paint order. Entries in the reverse
//! index point to their direct owner, including annotation objects.
mod drawn;
mod write;

use super::{
    file::{File, Ref, string, utf16},
    metadata::{is_language, language, same_language},
    navigation::contents_target,
    settings::{FormulaMarkup, Target},
};
use crate::{
    BlockId, BlockKind, CancellationToken, Diagnostic, Result,
    markup::ListKind,
    math::{Formula, Names},
    paragraph::Equation,
    publication::book::Book,
    vdt::{LineRole, Object, Role},
};
use std::{collections::BTreeMap, fmt::Write};

enum Kid {
    Element(usize),
    Content(Ref, usize),
    Object(Ref, Ref),
}
struct Node {
    kind: &'static str,
    parent: Option<usize>,
    children: Vec<Kid>,
    attrs: String,
}
struct Figure {
    page: Ref,
    rect: crate::Rect,
    scale: f64,
    height: f64,
}
#[derive(Default)]
pub(super) struct Tags {
    figures: BTreeMap<usize, Option<Figure>>,
    heading_images: BTreeMap<(usize, usize), usize>,
    panels: BTreeMap<(usize, usize), usize>,
    balloons: BTreeMap<(usize, usize, usize), usize>,
    /// The words on a picture, by block, label and row of a key.
    picture_labels: BTreeMap<(usize, usize, usize), usize>,
    nodes: Vec<Node>,
    destinations: Vec<Ref>,
    items: Vec<Option<usize>>,
    sections: BTreeMap<(usize, usize), usize>,
    labels: BTreeMap<usize, usize>,
    cells: BTreeMap<(usize, usize, usize), usize>,
    cell_images: BTreeMap<(usize, usize, usize), usize>,
    captions: BTreeMap<usize, usize>,
    openings: BTreeMap<(usize, usize), usize>,
    resource_notes: BTreeMap<usize, usize>,
    links: BTreeMap<(usize, usize), usize>,
    ids: BTreeMap<String, usize>,
    content: Vec<Vec<usize>>,
    objects: Vec<usize>,
    /// The formulas whose MathML goes in the file.
    formulas: BTreeMap<usize, Formula>,
    markup: FormulaMarkup,
    names: Names,
}
/// The structure of a written file.
pub(super) struct Structure {
    pub catalog: String,
    /// The files of the formulas, by name.
    pub files: BTreeMap<String, Ref>,
}
impl Tags {
    fn child(&mut self, parent: Option<usize>, kind: &'static str) -> usize {
        let n = self.nodes.len();
        self.nodes.push(Node { kind, parent, children: vec![], attrs: String::new() });
        if let Some(p) = parent {
            self.nodes[p].children.push(Kid::Element(n))
        }
        n
    }
    pub fn new(
        file: &mut File,
        book: &Book<'_>,
        target: Target,
        log: &mut Vec<Diagnostic>,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        let names = Names::of(book.view);
        let mut t = Self { markup: target.mathml, names, ..Self::default() };
        if !target.tagged {
            return Ok(t);
        }
        let root = t.child(None, "Document");
        let mut frames = BTreeMap::<BlockId, usize>::new();
        let mut lists: Vec<(u8, usize, usize, bool)> = Vec::new();
        let mut previous = None;
        let mut contents = None;
        let mut targets = Vec::new();
        let mut level = 0;
        let normalize = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let mut title = (target.ua == 2).then(|| normalize(&book.meta.title));
        for (i, item) in book.items.iter().enumerate() {
            cancel.check()?;
            let read = item.read;
            let f = read.first;
            let parent = read.parent.and_then(|id| frames.get(&id).copied()).unwrap_or(root);
            if previous != Some((read.id.chapter, parent)) || !matches!(f.role, Role::ListItem(_)) {
                lists.clear()
            }
            previous = Some((read.id.chapter, parent));
            if f.contents_entry().is_some() {
                let list = match contents {
                    Some((owner, container, n)) if owner == read.id && parent == container => n,
                    _ => {
                        let n = t.child(Some(parent), "TOC");
                        contents = Some((read.id, parent, n));
                        n
                    }
                };
                let row = t.child(Some(list), "TOCI");
                if f.lines.iter().any(|l| l.role == LineRole::Marker) {
                    let label = t.child(Some(row), "Lbl");
                    t.labels.insert(i, label);
                }
                let reference = t.child(Some(row), "Reference");
                let node = if let Some(dest) = contents_target(book, i).filter(|_| target.press.is_none()) {
                    targets.push((row, dest));
                    t.child(Some(reference), "Link")
                } else {
                    reference
                };
                t.items.push(Some(node));
                continue;
            }
            contents = None;
            let kind = match &f.role {
                Role::Heading(h) => {
                    let h = (*h).clamp(1, 6);
                    if h > level + 1 {
                        log.push(Diagnostic::warning("pdfHeadingLevel", format!("heading level {h} follows {level}")));
                    }
                    let h = h.min(level + 1);
                    level = h;
                    if h == 1 && title.as_ref().is_some_and(|t| read.text.is_some_and(|s| normalize(&s.value) == *t)) {
                        title = None;
                        "Title"
                    } else {
                        ["H1", "H2", "H3", "H4", "H5", "H6"][usize::from(h) - 1]
                    }
                }
                Role::ListItem(depth) => {
                    let ordered = matches!(read.block.kind, BlockKind::ListItem(ListKind::Ordered, ..));
                    while lists.last().is_some_and(|(d, _, _, o)| *d > *depth || (*d == *depth && *o != ordered)) {
                        lists.pop();
                    }
                    let list = if let Some(&(_, l, _, _)) = lists.last().filter(|(d, ..)| d == depth) {
                        l
                    } else {
                        let p = lists.last().map_or(parent, |(_, _, body, _)| *body);
                        let list = t.child(Some(p), "L");
                        let numbering = if ordered { "Decimal" } else { "Disc" };
                        t.nodes[list].attrs = format!(" /A << /O /List /ListNumbering /{numbering} >>");
                        lists.push((*depth, list, 0, ordered));
                        list
                    };
                    let li = t.child(Some(list), "LI");
                    if f.lines.iter().any(|l| l.role == LineRole::Marker) {
                        let label = t.child(Some(li), "Lbl");
                        t.labels.insert(i, label);
                    }
                    let body = t.child(Some(li), "LBody");
                    lists.last_mut().unwrap().2 = body;
                    t.items.push(Some(body));
                    continue;
                }
                Role::Note(_) => {
                    if target.ua == 2 {
                        "FENote"
                    } else {
                        "Note"
                    }
                }
                Role::Table => "Table",
                // Div is transparent to the PDF 2.0 containment check.
                // Keep a strip caption with its own illustrated section.
                Role::Figure if f.comic().is_some() && f.caption.is_some() => "Sect",
                Role::Figure if f.comic().is_some() => "Div",
                Role::Figure | Role::Diagram | Role::Score => "Figure",
                Role::Formula => "Formula",
                Role::Quote => "BlockQuote",
                Role::Code => "Code",
                Role::Callout => "Div",
                _ => "P",
            };
            let mut alt = match f.object.as_deref() {
                Some(Object::Image(img)) if img.decorative => {
                    t.items.push(None);
                    t.picture(i, parent, img);
                    continue;
                }
                Some(Object::Image(img)) => book.alternative(img),
                Some(Object::Vector { alt, .. }) => alt.as_ref(),
                _ => "",
            };
            let first_node = t.nodes.len();
            let node = if let Some(page) = book.section_page(i) {
                t.section_nodes(page, parent, kind, log)?
            } else if target.press.is_none()
                && matches!(f.object.as_deref(),Some(Object::Image(img)) if img.video_link().is_some())
            {
                // One annotation owner for the linked illustration. The
                // Figure keeps its alternative, layout and marked content.
                let link = t.child(Some(parent), "Link");
                t.child(Some(link), kind)
            } else {
                t.child(Some(parent), kind)
            };
            // The structure order follows the heading, even when the picture
            // paints before its title. A linked figure keeps both its own
            // description and the outer annotation's structure parent.
            if let Some(band) = book.heading(i) {
                for (index, el) in band.elements.iter().enumerate() {
                    let crate::vdt::HeadingContent::Image(img) = &el.content else { continue };
                    if img.decorative {
                        continue;
                    }
                    let alt = book.alternative(img);
                    if alt.trim().is_empty() {
                        // A picture of a design is an ornament unless its
                        // author describes it.
                        log.push(Diagnostic::warning("pdfMissingAlt", format!("missing alternative for {}", img.id)));
                        continue;
                    }
                    let owner = if target.press.is_none() && book.heading_action(el).is_some() {
                        t.child(Some(parent), "Link")
                    } else {
                        parent
                    };
                    let figure = t.child(Some(owner), "Figure");
                    write!(t.nodes[figure].attrs, " /Alt <FEFF{}>", utf16(alt))?;
                    t.heading_images.insert((i, index), figure);
                }
            }
            // Register the title and tab before attaching any of the
            // nested block nodes. Their MCRs arrive later, during paint.
            // Appending them directly to the Div would read the children first.
            let text_node = if f.callout.as_ref().is_some_and(|frame| !frame.header.is_empty() || frame.label.is_some())
            {
                t.child(Some(node), "P")
            } else {
                node
            };
            let item_nodes = first_node..t.nodes.len();
            t.items.push(Some(text_node));
            if let Some(board) = f.comic() {
                if board.strip().is_some_and(|s| s.caption_above) {
                    t.line(i, LineRole::Caption);
                }
                t.comic(i, node, board, log)?;
            }
            if let Some(Object::Image(img)) = f.object.as_deref() {
                t.picture(i, parent, img);
            }
            if f.resource_note.is_some() {
                // A resource note follows the entire table or figure. It
                // is neither a row nor a numbered chapter footnote.
                let note = t.child(Some(parent), "P");
                t.resource_notes.insert(i, note);
            }
            if f.callout.is_some() {
                frames.insert(read.id, node);
            }
            if let Some(spoken) = spoken(book, i) {
                let lang = string(&language(spoken));
                for child in &mut t.nodes[item_nodes] {
                    write!(child.attrs, " /Lang {lang}")?;
                }
            }
            if matches!(kind, "Note" | "FENote") {
                let label = if let Role::Note(key) = &f.role { key.as_ref() } else { item.key.as_str() };
                let mut id = format!("note-{label}");
                if t.ids.contains_key(&id) {
                    id = format!("note-{}-{}", item.key, node)
                }
                write!(t.nodes[node].attrs, " /ID {}", string(&id))?;
                t.ids.insert(id, node);
                if kind == "FENote" {
                    let placement = &book.view.styles().settings["footnotes"]["placement"];
                    let ty = if placement == "chapterEnd" || placement == "bookEnd" { "Endnote" } else { "Footnote" };
                    write!(t.nodes[node].attrs, " /A << /O /FENote /NoteType /{ty} >>")?;
                }
            }
            if matches!(kind, "Figure" | "Formula") {
                let said;
                let mut unnamed = false;
                if alt.is_empty()
                    && let BlockKind::Math(tex) = &read.block.kind
                {
                    let equation = f.lines.iter().find_map(|line| line.line.display_equation());
                    said = equation.map_or(tex.as_ref().into(), |e| names.name(e));
                    alt = &said;
                    unnamed = matches!(names, Names::None) && equation.is_some();
                }
                if unnamed {
                    // The book asks for no names.
                    t.nodes[node].attrs.push_str(" /Alt <FEFF>")
                } else if alt.trim().is_empty() {
                    log.push(Diagnostic::warning("pdfMissingAlt", format!("missing alternative for {}", item.key)));
                    if kind == "Figure" {
                        // Its caption with the number, or its name.
                        alt = f.caption.as_ref().map_or("", |c| c.value.trim());
                        alt = if alt.is_empty() { &item.key } else { alt };
                    }
                }
                if !alt.trim().is_empty() {
                    write!(t.nodes[node].attrs, " /Alt <FEFF{}>", utf16(alt))?
                }
            }
            if let Some(Object::Table(table)) = f.object.as_deref() {
                let mut row = None;
                let table = table.entire();
                for c in table.cells.iter().filter(|c| c.row < item.rows) {
                    let r = match row {
                        Some((num, id)) if num == c.row => id,
                        _ => {
                            let id = t.child(Some(node), "TR");
                            row = Some((c.row, id));
                            id
                        }
                    };
                    let cell = t.child(Some(r), if c.header { "TH" } else { "TD" });
                    if c.header || c.row_span > 1 || c.column_span > 1 {
                        let a = &mut t.nodes[cell].attrs;
                        a.push_str(" /A << /O /Table");
                        if c.header {
                            a.push_str(if c.row < table.header_rows { " /Scope /Column" } else { " /Scope /Row" })
                        }
                        let row_span = c.row_span.min(item.rows - c.row);
                        if row_span > 1 {
                            write!(a, " /RowSpan {row_span}")?
                        }
                        if c.column_span > 1 {
                            write!(a, " /ColSpan {}", c.column_span)?
                        }
                        a.push_str(" >>")
                    }
                    if let Some(img) = c.image.as_deref()
                        && !img.decorative
                    {
                        let figure = t.child(Some(cell), "Figure");
                        let mut alt = book.alternative(img);
                        if alt.trim().is_empty() {
                            log.push(Diagnostic::warning(
                                "pdfMissingAlt",
                                format!("missing alternative for {}", img.id),
                            ));
                            alt = &img.id;
                        }
                        write!(t.nodes[figure].attrs, " /Alt <FEFF{}>", utf16(alt))?;
                        t.cell_images.insert((i, c.row, c.column), figure);
                    }
                    t.cells.insert((i, c.row, c.column), cell);
                }
            }
        }
        if target.ua == 2 {
            t.destinations = (0..t.nodes.len()).map(|_| file.reserve()).collect();
            for (row, item) in targets {
                if let Some(dest) = t.destination(item) {
                    write!(t.nodes[row].attrs, " /Ref [{dest}]")?;
                }
            }
        }
        t.content.resize_with(book.view.page_count(), Vec::new);
        Ok(t)
    }
    fn section_nodes(
        &mut self,
        page: &crate::Page,
        parent: usize,
        kind: &'static str,
        log: &mut Vec<Diagnostic>,
    ) -> Result<usize> {
        use crate::vdt::SectionContent;
        let mut heading = None;
        for (element, content) in page.section_content() {
            let node = match content {
                SectionContent::Heading(..) => {
                    let node = self.child(Some(parent), kind);
                    heading = Some(node);
                    node
                }
                SectionContent::Paragraph(_) => self.child(Some(parent), "P"),
                SectionContent::Figure(alt) => {
                    if alt.trim().is_empty() {
                        log.push(Diagnostic::warning(
                            "pdfMissingAlt",
                            format!("missing alternative for {}", element.config_path()),
                        ));
                        continue;
                    }
                    let node = self.child(Some(parent), "Figure");
                    write!(self.nodes[node].attrs, " /Alt <FEFF{}>", utf16(alt))?;
                    node
                }
            };
            self.sections.insert((page.index, element.decorations.start), node);
        }
        heading.ok_or(crate::Error::InvalidPosition)
    }
    pub fn section(&self, page: usize, start: usize) -> Option<usize> {
        self.sections.get(&(page, start)).copied()
    }
    pub fn destination(&self, item: usize) -> Option<Ref> {
        self.destinations.get(self.item(item).unwrap_or(0)).copied()
    }
    pub fn picture_label(&self, item: usize, label: &crate::PictureLabel, row: usize) -> Option<usize> {
        let row = if label.legend { row } else { 0 };
        self.picture_labels.get(&(item, label.index, row)).copied()
    }
    pub fn panel(&self, item: usize, panel: usize) -> Option<usize> {
        self.panels.get(&(item, panel)).copied()
    }
    pub fn balloon(&self, item: usize, panel: usize, index: usize) -> Option<usize> {
        self.balloons.get(&(item, panel, index)).copied()
    }
    pub fn item(&self, i: usize) -> Option<usize> {
        self.items.get(i).copied().flatten()
    }
    pub fn cell_image(&self, i: usize, row: usize, column: usize) -> Option<usize> {
        self.cell_images.get(&(i, row, column)).copied()
    }
    pub fn line(&mut self, i: usize, role: LineRole) -> Option<usize> {
        let node = self.item(i)?;
        match role {
            // The generated gutter of a code block is an artifact.
            LineRole::Marker => self.labels.get(&i).copied(),
            LineRole::Cell(row, col) => self.cells.get(&(i, row, col)).copied(),
            LineRole::ResourceNote => self.resource_notes.get(&i).copied(),
            LineRole::Caption => {
                if let Some(&child) = self.captions.get(&i) {
                    return Some(child);
                }
                let child = self.child(Some(node), "Caption");
                self.captions.insert(i, child);
                Some(child)
            }
            _ => Some(node),
        }
    }
    pub fn equation(&mut self, parent: Option<usize>, equation: &Equation) -> Result<Option<usize>> {
        let Some(parent) = parent else { return Ok(None) };
        let node = if self.nodes[parent].kind == "Formula" {
            parent
        } else {
            // A separate node for each occurrence, including repeated TeX on
            // a single line. Its sibling painted text stays in reading order.
            let node = self.child(Some(parent), "Formula");
            write!(self.nodes[node].attrs, " /Alt <FEFF{}>", utf16(&self.names.name(equation)))?;
            node
        };
        if self.markup != FormulaMarkup::None && equation.error.is_none() {
            self.formulas.entry(node).or_insert_with(|| equation.formula.clone());
        }
        Ok(Some(node))
    }
    /// One replacement per contiguous reading, possibly spanning several
    /// runs or lines. Record the end in block-local source units.
    pub fn opening(&mut self, parent: Option<usize>, item: usize, end: usize, word: &str, separator: &str) {
        let Some(node) = self.actual(parent, word, separator) else { return };
        self.openings.insert((item, end), node);
    }
    pub fn actual(&mut self, parent: Option<usize>, word: &str, separator: &str) -> Option<usize> {
        let node = self.child(Some(parent?), "Span");
        let text = if separator.is_empty() { string(word) } else { string(&format!("{word}{separator}")) };
        self.nodes[node].attrs = format!(" /ActualText {text}");
        Some(node)
    }
    /// Words in another language than their paragraph.
    pub fn tongue(&mut self, parent: usize, tag: &str) -> usize {
        let node = self.child(Some(parent), "Span");
        self.nodes[node].attrs = format!(" /Lang {}", string(&language(tag)));
        node
    }
    pub fn word_owner(&self, item: usize, unit: u32) -> Option<usize> {
        self.openings.range((item, unit as usize + 1)..=(item, usize::MAX)).next().map(|(_, n)| *n)
    }
    /// Reserve both children when the base is encountered. The RT ink
    /// paints later but must immediately follow its RB in reading order.
    pub fn ruby(&mut self, parent: Option<usize>, reading: &crate::Reading) -> (Option<usize>, Option<usize>) {
        let Some(parent) = parent else { return (None, None) };
        let ruby = self.child(Some(parent), "Ruby");
        let base = self.child(Some(ruby), "RB");
        let text = self.child(Some(ruby), "RT");
        self.nodes[text].attrs =
            format!(" /Lang {} /ActualText {}", string(&language(&reading.language)), string(&reading.text));
        (Some(base), Some(text))
    }

    /// One inline figure for an entire colour sample or symbol, or for the
    /// text of a box that its design prints.
    /// The caller has already mapped its border box to physical points.
    pub fn swatch(&mut self, parent: Option<usize>, page: Ref, area: &str, name: &str) -> Result<Option<usize>> {
        let Some(parent) = parent else { return Ok(None) };
        let figure = self.child(Some(parent), "Figure");
        write!(
            self.nodes[figure].attrs,
            " /Alt <FEFF{}> /Pg {page} /A << /O /Layout /BBox {area} /Placement /Inline >>",
            utf16(name)
        )?;
        Ok(Some(figure))
    }
    pub fn heading_image(&self, item: usize, index: usize) -> Option<usize> {
        self.heading_images.get(&(item, index)).copied()
    }
    pub fn heading_link(&mut self, item: usize) -> Option<usize> {
        let heading = self.item(item)?;
        Some(self.child(Some(heading), "Link"))
    }
    /// A link over the furniture of a page or over the content of an opener.
    pub fn page_link(&mut self, content: Option<usize>) -> Option<usize> {
        if self.nodes.is_empty() {
            return None;
        }
        let parent = match content {
            Some(i) if self.nodes[i].kind == "Figure" => self.nodes[i].parent,
            content => content,
        };
        Some(self.child(Some(parent.unwrap_or(0)), "Link"))
    }
    pub fn enclosing_link(&self, figure: Option<usize>) -> Option<usize> {
        self.nodes[figure?].parent.filter(|&i| self.nodes[i].kind == "Link")
    }
    pub fn inline(&mut self, parent: Option<usize>, span: usize, kind: &'static str) -> Option<usize> {
        let parent = parent?;
        if let Some(&node) = self.links.get(&(parent, span)) {
            return Some(node);
        }
        let node = self.child(Some(parent), kind);
        self.links.insert((parent, span), node);
        Some(node)
    }
    /// Geometry is known at paint time, after all the enclosing frame
    /// transforms. The figure's structure entry belongs to the occurrence,
    /// even if the same form is painted on other pages.
    pub fn place(&mut self, node: Option<usize>, page: Ref, rect: crate::Rect, scale: f64, height: f64) {
        let Some(i) = node.filter(|&i| self.nodes[i].kind == "Figure") else { return };
        self.figures
            .entry(i)
            .and_modify(|previous| {
                if let Some(first) = previous {
                    if first.page == page {
                        first.rect = first.rect.union(rect)
                    } else {
                        // A single BBox cannot describe two physical pages.
                        *previous = None
                    }
                }
            })
            .or_insert(Some(Figure { page, rect, scale, height }));
    }
    pub fn begin(&mut self, out: &mut String, node: Option<usize>, page: usize, id: Ref) -> Result<()> {
        if let Some(n) = node {
            let mcid = self.content[page].len();
            self.content[page].push(n);
            self.nodes[n].children.push(Kid::Content(id, mcid));
            writeln!(out, "/{} << /MCID {mcid} >> BDC", self.nodes[n].kind)?;
        } else if !self.nodes.is_empty() {
            out.push_str("/Artifact BMC\n")
        }
        Ok(())
    }
    pub fn object(&mut self, node: Option<usize>, page: Ref, object: Ref) -> String {
        let Some(n) = node else { return String::new() };
        let key = self.content.len() + self.objects.len();
        self.objects.push(n);
        self.nodes[n].children.push(Kid::Object(page, object));
        format!(" /StructParent {key}")
    }
}

/// The language that the elements of a block name. An implicit body language
/// can come from the line breaker's dictionary. Only an authored passage or a
/// change of style should override what the publication says to a reader.
pub(super) fn spoken<'a>(book: &Book<'a>, i: usize) -> Option<&'a str> {
    let read = book.items[i].read;
    let own = &*read.first.language;
    let authored = read.block.language.is_some() || !same_language(own, &book.view.styles().locale);
    (is_language(own) && authored && !same_language(own, &book.meta.language)).then_some(own)
}
