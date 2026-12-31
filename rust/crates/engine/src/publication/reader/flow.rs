use super::{N, Reader, Xml, assets::Picture, lists::List};
use crate::{
    BlockKind, Result,
    markup::ListKind,
    vdt::{Object, Role, Table},
};
use std::fmt::Write;

// Match the printed marker in a reader's own em. The containing
// element names the image once, independently of SVG support.
fn task_box(out: &mut String, task: crate::TaskMark) -> Result<()> {
    use crate::TaskMark;
    let side = N(TaskMark::SIDE_EM);
    let width = task.stroke(100.);
    let start = N(width / 2.);
    let inner = N(100. - width);
    write!(
        out,
        r#"<span class="pt-lbl" role="img" aria-label="{}"><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="{side}em" height="{side}em" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" stroke-width="{}"><rect x="{start}" y="{start}" width="{inner}" height="{inner}"/>"#,
        task.text(),
        N(width)
    )?;
    if task.checked {
        let [a, b, c] = TaskMark::TICK;
        write!(
            out,
            r#"<path d="M{} {}L{} {}L{} {}" stroke-linecap="round" stroke-linejoin="round"/>"#,
            N(a.x),
            N(a.y),
            N(b.x),
            N(b.y),
            N(c.x),
            N(c.y)
        )?;
    }
    out.push_str("</svg></span> ");
    Ok(())
}

pub(super) fn close(out: &mut String, stack: &mut Vec<&'static str>, depth: usize) {
    while stack.len() > depth {
        let tag = stack.pop().unwrap();
        out.push_str(if tag == "ol" { "</li></ol>" } else { "</li></ul>" });
    }
}
fn list(
    out: &mut String,
    stack: &mut Vec<&'static str>,
    kind: &ListKind,
    level: u8,
    number: Option<u32>,
) -> Result<()> {
    let tag = if matches!(kind, ListKind::Ordered) { "ol" } else { "ul" };
    let wanted = usize::from(level.max(1)).min(stack.len() + 1);
    close(out, stack, wanted);
    if stack.len() == wanted && stack.last() != Some(&tag) {
        close(out, stack, wanted - 1)
    }
    if stack.len() < wanted {
        write!(out, "<{tag}")?;
        if tag == "ol"
            && let Some(n) = number
            && n != 1
        {
            write!(out, " start=\"{n}\"")?
        }
        out.push('>');
        stack.push(tag)
    } else {
        out.push_str("</li>")
    }
    Ok(())
}
impl Reader<'_> {
    pub(super) fn table(&self, out: &mut String, i: usize, t: &Table) -> Result<()> {
        let item = &self.book.items[i];
        out.push_str("<div");
        self.assets.directives.at(i).attribute(out, "pt-wide")?;
        out.push('>');
        write!(out, "<table id=\"{}\"", item.key)?;
        self.table_class(out, i)?;
        out.push('>');
        if let Some(c) = &item.read.first.caption {
            out.push_str("<caption>");
            self.inline(out, i, c, &[], true)?;
            out.push_str("</caption>")
        }
        self.columns(out, i, t)?;
        let mut cells = t.cells.iter().peekable();
        for row in 0..t.rows {
            if row == 0 && t.header_rows > 0 && t.header_rows < t.rows {
                out.push_str("<thead>")
            }
            if row == t.header_rows && row > 0 {
                out.push_str("</thead>")
            }
            if row == t.header_rows || row == 0 && t.header_rows == t.rows {
                out.push_str("<tbody>")
            }
            let place = t.cells.partition_point(|c| c.row < row);
            let count = t.cells[place..].partition_point(|c| c.row == row);
            let whole = t.cells[place..place + count].iter().collect::<Vec<_>>();
            self.row(out, t, row, &whole);
            while let Some(&c) = cells.peek()
                && c.row == row
            {
                cells.next();
                let tag = if c.header { "th" } else { "td" };
                write!(out, "<{tag}")?;
                if c.header {
                    out.push_str(super::figures::scope(t, c));
                }
                if c.column_span > 1 {
                    write!(out, " colspan=\"{}\"", c.column_span)?
                }
                if c.row_span > 1 {
                    write!(out, " rowspan=\"{}\"", c.row_span)?
                }
                self.cell(out, i, t, c)?;
                out.push('>');
                if let Some(img) = c.image.as_deref() {
                    let ratio = img.bounds.width / c.bounds.width.max(1.);
                    let margin = (img.bounds.x - c.bounds.x).max(0.) / c.bounds.width.max(1.);
                    write!(
                        out,
                        r#"<div style="width:{}%;margin-left:{}%">"#,
                        super::N(100. * ratio),
                        super::N(100. * margin)
                    )?;
                    let link = self.book.picture_link(None, img).and_then(|d| self.resolve(d));
                    if let Some(url) = &link {
                        write!(out, r#"<a href="{}">"#, Xml(url))?;
                    }
                    self.picture(
                        out,
                        Picture::Cell(i, c.row, c.column),
                        self.book.alternative(img),
                        img.decorative,
                        img.crop.map(|r| (r, img.bounds)),
                    )?;
                    if link.is_some() {
                        out.push_str("</a>");
                    }
                    out.push_str("</div>");
                }
                if let Some(rich) = &c.rich_text {
                    self.inline(out, i, rich, &[], true)?;
                } else {
                    write!(out, "{}", Xml(&c.content))?;
                }
                write!(out, "</{tag}>")?
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</tbody></table></div>\n");
        self.resource_note(out, i)
    }
    pub(super) fn resource_note(&self, out: &mut String, i: usize) -> Result<()> {
        if let Some(note) = &self.book.items[i].read.first.resource_note {
            out.push_str("<p");
            self.kind_class(out, i, "resource-note", Default::default())?;
            out.push('>');
            self.inline(out, i, note, &[], true)?;
            out.push_str("</p>\n");
        }
        Ok(())
    }
    fn object(&self, out: &mut String, i: usize, obj: &Object) -> Result<()> {
        let item = &self.book.items[i];
        if let Object::Comic(board) = obj {
            return self.comic(out, i, board);
        }
        for &(_, page) in &item.breaks {
            self.page_mark(out, page)?
        }
        if let Object::Table(t) = obj {
            if self.answers()
                && let Some(a) = &t.answer
            {
                return self.exercise_table(out, i, t, a);
            }
            return self.table(out, i, t.entire());
        }
        let (alt, decorative, crop) = match obj {
            Object::Image(img) => (
                self.book.alternative(img),
                img.decorative,
                img.crop.filter(|_| img.video.is_none()).map(|r| (r, img.bounds)),
            ),
            Object::Vector { alt, .. } => (alt.as_ref(), false, None),
            _ => unreachable!(),
        };
        write!(out, "<figure id=\"{}\"", item.key)?;
        self.kind_class(out, i, "", self.assets.directives.at(i))?;
        out.push('>');
        let above = self.caption_above(i);
        if above {
            self.figcaption(out, i, false)?;
        }
        let doc = self.book.view.document();
        let film = matches!(obj, Object::Image(img) if super::video::address(doc, img, self.medium).is_some());
        let link = match obj {
            Object::Image(img) if !film => self.book.picture_link(Some(item.read.block), img),
            _ => None,
        }
        .and_then(|d| self.resolve(d));
        if let Some(url) = &link {
            write!(out, r#"<a href="{}">"#, Xml(url))?;
        }
        self.picture_width(out, i)?;
        let labelled = match obj {
            Object::Image(img) if super::labels::drawn(Some(obj)) => Some(img),
            _ => None,
        };
        if let Some(img) = labelled {
            self.open_labels(out, img);
        }
        match obj {
            Object::Image(img) if film => {
                let still = self.assets.images.get(&Picture::Block(i)).map(|&n| &self.assets.files[n].path);
                self.film(out, img, still.map(|path| format!("../{path}")).as_deref(), "width:100%;height:auto")?;
            }
            Object::Image(img) if super::diagrams::stepped(img, Some(self.medium)) => self.steps(out, i, img, None)?,
            Object::Image(img) if self.has_node_links(img) => {
                // A picture that is cut is a block, as wide as its figure.
                let tag = if crop.is_some() { "div" } else { "span" };
                write!(out, r#"<{tag} class="pt-diagram">"#)?;
                self.picture(out, Picture::Block(i), alt, decorative, crop)?;
                self.flow_links(out, img)?;
                write!(out, "</{tag}>")?;
            }
            _ => self.picture(out, Picture::Block(i), alt, decorative, crop)?,
        }
        if let Some(img) = labelled {
            self.close_labels(out, i, img)?;
        }
        if self.has_width(i) {
            out.push_str("</div>");
        }
        if link.is_some() {
            out.push_str("</a>");
        }
        if let Some(img) = labelled {
            self.label_list(out, img)?;
        }
        if !above {
            self.figcaption(out, i, true)?;
        } else {
            self.resource_note(out, i)?;
        }
        out.push_str("</figure>\n");
        Ok(())
    }
    pub(super) fn figcaption(&self, out: &mut String, i: usize, note: bool) -> Result<()> {
        let f = self.book.items[i].read.first;
        if f.caption.is_none() && !(note && f.resource_note.is_some()) {
            return Ok(());
        }
        out.push_str("<figcaption>");
        if let Some(c) = &f.caption {
            self.inline(out, i, c, &[], true)?;
        }
        if note {
            self.resource_note(out, i)?;
        }
        out.push_str("</figcaption>");
        Ok(())
    }
    /// Alternative text and address that end an open image tag.
    pub(super) fn source(&self, out: &mut String, file: usize, alt: &str) -> Result<()> {
        let resource = &self.assets.files[file];
        write!(out, "alt=\"{}\" src=\"", Xml(alt))?;
        if self.epub {
            write!(out, "../{}", resource.path)?
        } else {
            resource.asset.append_url(out)
        }
        out.push_str("\"/>");
        Ok(())
    }
    pub(super) fn picture(
        &self,
        out: &mut String,
        slot: Picture,
        alt: &str,
        decorative: bool,
        crop: Option<(crate::Rect, crate::Rect)>,
    ) -> Result<()> {
        if let Some((c, r)) = crop {
            write!(
                out,
                "<div style=\"position:relative;overflow:hidden;padding-bottom:{}%\">",
                super::N(100. * r.height / r.width)
            )?;
            write!(
                out,
                "<img style=\"position:absolute;max-width:none;width:{}%;left:{}%;top:{}%\" ",
                super::N(100. / c.width),
                super::N(-100. * c.x / c.width),
                super::N(-100. * c.y / c.height)
            )?;
        } else {
            out.push_str("<img ")
        }
        if decorative {
            out.push_str("role=\"presentation\" ")
        }
        self.source(out, self.assets.images[&slot], alt)?;
        if crop.is_some() {
            out.push_str("</div>")
        }
        Ok(())
    }
    pub(super) fn attributes(&self, out: &mut String, i: usize) -> Result<()> {
        self.text_attributes(out, i, self.assets.directives.at(i))
    }

    pub(super) fn text_attributes(
        &self,
        out: &mut String,
        i: usize,
        classes: super::directives::Classes,
    ) -> Result<()> {
        let item = &self.book.items[i];
        write!(out, " id=\"{}\"", item.key)?;
        let b = item.read.block;
        if let Some(lang) = &b.language {
            write!(out, " lang=\"{}\" xml:lang=\"{}\"", Xml(lang), Xml(lang))?
        }
        if let Some(dir) = b.direction.as_deref().filter(|s| matches!(*s, "rtl" | "ltr" | "auto")) {
            write!(out, " dir=\"{dir}\"")?
        }
        let heading = self.assets.outline.classes(i, &self.book);
        let cap = item.read.initial();
        let frame = item.read.first.callout.as_ref();
        let text = !self.fixed && super::text::any(&self.book, i);
        if b.verse || cap.is_some() || classes.any() || heading.any() || frame.is_some() || text {
            out.push_str(" class=\"");
            if let Some(frame) = frame {
                super::boxes::classes(out, &self.book, i, frame)?;
            }
            if b.verse {
                out.push_str(if self.assets.verse.any(i) { "verse pt-numbered" } else { "verse" });
            } else if let Some(cap) = cap {
                out.push_str("pt-has-dropcap");
                if cap.lines > cap.sink {
                    write!(out, " pt-rise-{}-{}", cap.lines, cap.sink)?;
                }
            }
            let more = b.verse || cap.is_some() || frame.is_some();
            heading.write(out, more)?;
            classes.write(out, more || heading.any())?;
            if text {
                super::text::classes(out, &self.book, i, more || heading.any() || classes.any())?;
            }
            out.push('"');
        }
        if !self.fixed
            && let Some(css) = super::text::fenced(&self.book, i)
        {
            write!(out, " style=\"{css}\"")?;
        }
        Ok(())
    }
    pub(super) fn chapter(&self, n: usize, out: &mut String, job: &mut crate::runtime::Job<'_>) -> Result<()> {
        writeln!(
            out,
            "<section id=\"chapter-{}\" role=\"doc-chapter\"{} aria-label=\"{}\" class=\"chapter\">",
            n + 1,
            self.kind("chapter"),
            Xml(&self.book.titles[n])
        )?;
        if n == 0 && self.book.items.is_empty() {
            for page in 0..self.book.view.page_count() {
                self.page_mark(out, page)?
            }
        }
        let mut stack = vec![];
        let mut frames = Vec::new();
        let mut written: Option<(crate::BlockId, List)> = None;
        let mut previous = None;
        // The notes go after the text, wherever they are defined in it.
        let note = |&i: &usize| matches!(self.book.items[i].read.first.role, Role::Note(_));
        let chapter = self.book.chapters[n].clone();
        let mut parts = self.part_titles(n);
        let (mut titled, mut made, boxes) = (Default::default(), None, self.boxes(n));
        for i in chapter.clone().filter(|i| !note(i)).chain(chapter.filter(note)) {
            if !self.included(i) || self.spread_half(out, i)? {
                continue;
            }
            job.cancel.check()?;
            self.book.validate_size(out.len(), self.options)?;
            let item = &self.book.items[i];
            let f = item.read.first;
            let block = item.read.block;
            let around = self.list_of(i).map(|list| (item.read.id, list));
            if let Some((_, last)) = written.filter(|_| written != around) {
                out.push_str(last.close());
                written = None;
            }
            self.leave_made(out, &mut stack, &mut made, Some(i));
            while frames.last().is_some_and(|id| Some(*id) != item.read.parent) {
                close(out, &mut stack, 0);
                frames.pop();
                out.push_str("</aside>\n");
            }
            for part in parts.remove(&i).into_iter().flatten() {
                close(out, &mut stack, 0);
                self.part_title(out, &part)?;
            }
            let from = out.len();
            self.frame_title(out, item.read.location, &mut titled)?;
            if out.len() > from {
                let title = out.split_off(from);
                close(out, &mut stack, 0);
                out.push_str(&title);
            }
            if self.answers() {
                let current = self.book.view.exercises().at(item.read.id);
                if previous.map(|e: &crate::exercises::Exercise| e.id) != current.map(|e| e.id) {
                    close(out, &mut stack, 0);
                    if let Some(e) = previous {
                        self.exercise_end(out, e)?
                    }
                    if let Some(e) = current {
                        self.exercise_group(out, e, "")?
                    }
                    previous = current;
                }
            }
            self.enter_made(out, &mut stack, &mut made, i)?;
            let is_list = f.object.is_none() && matches!(f.role, Role::ListItem(_));
            if !is_list {
                close(out, &mut stack, 0)
            }
            if let Some(page) = self.book.section_page(i) {
                self.section(out, i, page, None)?;
                continue;
            }
            if let Some(o) = f.object.as_deref() {
                self.object(out, i, o)?;
                continue;
            }
            let Some(t) = item.read.text else { continue };
            if let Some((_, list)) = around.filter(|_| written.is_none()) {
                self.list_start(out, list)?;
                written = around;
            }
            if self.listed(out, i, t)? {
                continue;
            }
            if let Some(frame) = &f.callout {
                write!(out, "<aside{}", boxes.get(&i).map_or(r#" role="note""#, |b| b.role()))?;
                self.attributes(out, i)?;
                out.push('>');
                // These are plain fields on the opening directive. Use
                // the first frame's spelling, including style capitals.
                // The logical item never contains a continuation suffix.
                let drawn = self.drawn_box(out, i)?;
                self.box_icon(out, frame)?;
                let mut pages = Some(&item.breaks);
                let mut open = |out: &mut String, class: &str| -> Result<()> {
                    write!(out, "<p class=\"pt-callout-{class}\">")?;
                    pages.take().into_iter().flatten().try_for_each(|&(_, page)| self.page_mark(out, page))
                };
                if !frame.header.is_empty() && !drawn {
                    open(out, "title")?;
                    for (j, row) in frame.header.iter().enumerate() {
                        if j > 0 {
                            let prev = &frame.header[j - 1];
                            if prev.line.last {
                                out.push_str("<br/>");
                            } else if prev.title_separator(row) {
                                out.push(' ');
                            }
                        }
                        write!(out, "{}", Xml(super::opening::copy_text(row)))?;
                        if super::opening::replaced_dot(row) {
                            out.push('·');
                        }
                    }
                    out.push_str("</p>\n");
                }
                if let Some(tab) = frame.label.as_ref().filter(|_| !drawn) {
                    open(out, "label")?;
                    writeln!(out, "{}</p>", Xml(tab.line.text()))?;
                }
                for &(_, page) in pages.into_iter().flatten() {
                    self.page_mark(out, page)?;
                }
                for text in frame.art.iter().filter(|_| !drawn).flat_map(|art| art.printed.lines()) {
                    writeln!(out, "<p>{}</p>", Xml(text))?;
                }
                frames.push(item.read.id);
                continue;
            }
            let mut end = "";
            let mut boundary = self.assets.directives.at(i);
            let tag = match f.role {
                Role::Heading(level) => self.assets.outline.tag(i, level, &t.value),
                Role::Quote => {
                    out.push_str("<blockquote");
                    std::mem::take(&mut boundary).attribute(out, "")?;
                    out.push('>');
                    end = "</blockquote>";
                    "p"
                }
                Role::ListItem(_) => match block.kind {
                    BlockKind::ListItem(ref kind, level, number) => {
                        list(out, &mut stack, kind, level, number)?;
                        "li"
                    }
                    _ => "p",
                },
                Role::Code => {
                    self.listing(out, i, block, &item.breaks)?;
                    continue;
                }
                Role::Note(_) => {
                    write!(out, "<aside role=\"doc-footnote\"{} class=\"footnote\"", self.kind("footnote"))?;
                    write!(out, " id=\"{}\"><p>", item.key)?;
                    // Both authored and generated notes already own their
                    // resolved number and gap. Backlinks only locate calls.
                    self.inline(out, i, t, &item.breaks, true)?;
                    self.backlinks(out, i)?;
                    out.push_str("</p></aside>\n");
                    continue;
                }
                Role::Navigation | Role::Formula => "div",
                _ => "p",
            };
            write!(out, "<{tag}")?;
            self.text_attributes(out, i, boundary)?;
            out.push('>');
            if let Some(tex) = super::formulas::source(&self.book, i) {
                item.breaks.iter().try_for_each(|&(_, page)| self.page_mark(out, page))?;
                writeln!(out, "<code>{}</code></{tag}>", Xml(tex))?;
                continue;
            }
            let has_control = f.generated.is_none() && self.answers() && self.exercise_marker(out, item.read.id, t)?;
            let mut decorated = false;
            if is_list
                && !has_control
                && let BlockKind::ListItem(ListKind::Task(done), ..) = block.kind
            {
                if let Some(label) =
                    self.book.view.exercises().blocks.get(&item.read.id).and_then(|b| b.marker.as_deref())
                {
                    write!(out, r#"<span class="pt-lbl">{}</span> "#, Xml(label))?
                } else if let Some(marker) = f.lines.iter().find(|line| line.role == crate::vdt::LineRole::Marker) {
                    if let Some(task) = marker.line.task {
                        task_box(out, task)?;
                    } else {
                        write!(out, r#"<span class="pt-lbl">{}</span> "#, Xml(&marker.line.accessible_text()))?;
                    }
                } else {
                    write!(out, r#"<span class="pt-lbl">{}</span> "#, if done { '☑' } else { '☐' })?
                }
                if done {
                    let (strike, color) = self.book.view.styles().completed_task();
                    if strike || color.is_some() {
                        decorated = true;
                        out.push_str(r#"<span style=""#);
                        if strike {
                            out.push_str("text-decoration:line-through;")
                        }
                        if let Some(c) = color {
                            write!(out, "color:{};", c.hex())?;
                        }
                        out.push_str("\">");
                    }
                }
            }
            if is_list
                && !has_control
                && !matches!(block.kind, BlockKind::ListItem(ListKind::Task(_), ..))
                && let Some(marker) = f.lines.iter().find(|line| line.role == crate::vdt::LineRole::Marker)
            {
                let words = marker.line.accessible_text();
                // The mark of an item can be a chip of its text.
                if !words.trim().is_empty() {
                    write!(out, r#"<span class="pt-lbl">{}</span> "#, Xml(&words))?;
                }
            }
            if !self.verse(out, i, t)? {
                self.inline(out, i, t, &item.breaks, true)?;
            }
            if decorated {
                out.push_str("</span>");
            }
            if !is_list {
                writeln!(out, "</{tag}>{end}")?;
                if let Some(band) = self.book.heading(i) {
                    self.heading_details(out, i, &t.value, band)?;
                }
            }
        }
        if let Some((_, last)) = written {
            out.push_str(last.close());
        }
        self.leave_made(out, &mut stack, &mut made, None);
        close(out, &mut stack, 0);
        for _ in frames {
            out.push_str("</aside>\n");
        }
        if let Some(e) = previous {
            self.exercise_end(out, e)?
        }
        out.push_str("</section>\n");
        Ok(())
    }
}
