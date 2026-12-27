//! Position editable DrawingML text boxes, native tables and images on a
//! page-sized section. Only the anchor paragraph participates in Word flow.
mod comic;
mod eastern;
mod equations;
mod exercise;
mod fit;
mod groups;
mod heading;
mod runs;
mod shape;
pub(super) mod styles;
mod substitution;
mod table;
mod tabs;
mod text;
mod written;
use super::{Result, Writer, twips};
use crate::paint::{Ink, outline};
use crate::utf16::Utf16 as _;
use crate::{
    Fragment, Page, PlacedLine, Rect, Snapshot, Stage, Transform,
    markup::Text,
    runtime::Job,
    vdt::{
        ComposedFrame, ContentsDesign, Decoration, DecorationSource, FramePanel, GeneratedKind, Image, Layer, LineRole,
        Object, PartContent, Role,
    },
};
pub(super) use exercise::Items;
use shape::Shape;
use std::{collections::BTreeMap, fmt::Write};

struct PageWriter<'s, 'o> {
    writer: &'s mut Writer<'o>,
    drawing: &'s mut usize,
    parts: &'s mut BTreeMap<String, usize>,
    view: &'s Snapshot,
    page: &'s Page,
    chapter_base: usize,
    /// Units of the drawing in one inch. In a frame whose text was made
    /// smaller to fit, more of them. See [PageWriter::sized].
    dpi: f64,
    tables: Vec<(Rect, String)>,
    foreground: Vec<Rect>,
    equations: equations::Pictures,
    /// Where the words of the next box come from, when they are not those
    /// of a paragraph.
    authored: Option<Authored>,
}

/// A value in the Markdown that a box prints as it is.
#[derive(Clone)]
struct Authored {
    text: Text,
    /// Units at its start that the page sets by itself.
    prefix: usize,
    offset: usize,
    chapter: usize,
    block: String,
    role: String,
}

use crate::publication::sheet_rect;

fn anchor(xml: &mut String, pitch: i64, section: &str) -> Result<()> {
    write!(
        xml,
        r#"<w:p><w:pPr><w:pStyle w:val="PostextAnchor"/><w:spacing w:before="0" w:after="0" w:line="{pitch}" w:lineRule="exact"/><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr>{section}</w:pPr>"#
    )?;
    Ok(())
}

impl Writer<'_> {
    pub(super) fn pages(&mut self, volumes: &[Snapshot], job: &mut Job<'_>) -> Result<()> {
        let mut drawing = 0;
        let mut parts = BTreeMap::new();
        let mut chapter_base = 0;
        let mut count = 0;
        let total = volumes.iter().map(Snapshot::page_count).sum();
        if total == 0 {
            return Err(crate::Error::Configuration("a Word facsimile needs a composed page".into()));
        }
        self.body.push_str("<w:body>");
        for view in volumes {
            let dpi = view.styles().page.dpi;
            for page in view.pages() {
                job.cancel.check()?;
                count += 1;
                PageWriter {
                    writer: self,
                    drawing: &mut drawing,
                    parts: &mut parts,
                    view,
                    page,
                    chapter_base,
                    dpi,
                    tables: vec![],
                    foreground: vec![],
                    equations: equations::Pictures::default(),
                    authored: None,
                }
                .place(count == total, job)?;
                job.send(Stage::Export, count, Some(total))?;
            }
            chapter_base += view.document().chapter_count();
        }
        Ok(())
    }
}
impl PageWriter<'_, '_> {
    fn place(&mut self, last: bool, job: &Job<'_>) -> Result<()> {
        let w = twips(self.page.bounds.width, self.dpi);
        let h = twips(self.page.bounds.height, self.dpi);
        if w.max(h) > 31680 && !self.writer.warnings.iter().any(|d| d.code == "docx.page-too-large") {
            let message = format!(
                "a {:.1} x {:.1} in page is larger than Word's 22 in limit, Word makes the page smaller and loses the drawings near its far edges",
                w as f64 / 1440.,
                h as f64 / 1440.
            );
            self.writer.warnings.push(crate::Diagnostic::warning("docx.page-too-large", message));
        }
        let landscape = if w > h { r#" w:orient="landscape""# } else { "" };
        let section = format!(
            r#"<w:sectPr><w:pgSz w:w="{w}" w:h="{h}"{landscape}/><w:pgMar w:top="0" w:right="0" w:bottom="0" w:left="0" w:header="0" w:footer="0" w:gutter="0"/><w:cols w:space="0"/><w:docGrid w:linePitch="20"/></w:sectPr>"#
        );
        let has_table = self
            .page
            .fragments
            .iter()
            .any(|f| matches!(f.object.as_deref(), Some(Object::Table(t)) if self.floating_table(f, t)));
        anchor(&mut self.writer.body, 20, if last || has_table { "" } else { &section })?;
        if self.page.background != crate::Color::WHITE && self.page.background.a > 0 {
            self.shape(self.page.bounds, 0., Shape::Box { color: self.page.background, border: None, radius: 0. })?;
        }
        let page = self.page;
        // The design of a part is under its title.
        for (i, source) in page.decoration_sources.iter().enumerate() {
            if matches!(source, DecorationSource::Part(_)) {
                self.decoration(i, "design")?;
            }
        }
        for layer in page.layers() {
            job.cancel.check()?;
            let i = match layer {
                Layer::Template(over) => {
                    self.template(over)?;
                    continue;
                }
                Layer::Panel(frame, panel) => {
                    self.frame(frame, panel)?;
                    continue;
                }
                Layer::Marks(frame) => {
                    self.sized(frame.content_transform, |w, axes| {
                        frame.marks.iter().try_for_each(|line| {
                            w.text_box(None, std::slice::from_ref(line), "label", line.bounds, None, axes)
                        })
                    })?;
                    continue;
                }
                Layer::Facing(frame) => {
                    self.facing(frame)?;
                    continue;
                }
                Layer::Fragment(i) => i,
            };
            let f = &page.fragments[i];
            let next = self.page.fragments.get(i + 1).filter(|n| n.column == f.column).map(|n| n.bounds.y);
            let band = self.page.heading_band(i).filter(|b| b.advanced);
            let part = self.page.part_band.as_deref().filter(|b| b.fragment == i);
            let place = |w: &mut Self, f: &Fragment| match (band, part) {
                (Some(band), _) => w.heading(f, band, next),
                (_, Some(part)) => w.part(f, part),
                _ => w.fragment(f, next),
            };
            if f.transform.factor() == 1. {
                place(self, f)?;
            } else {
                self.sized(f.transform, |w, transform| place(w, &Fragment { transform, ..f.clone() }))?;
            }
        }
        self.decorations()?;
        self.writer.body.push_str("</w:p>");
        if has_table {
            let mut cursor = 20;
            self.tables.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
            for (r, table) in &self.tables {
                let gap = twips(r.y, self.dpi) - cursor;
                if gap >= 20 {
                    anchor(&mut self.writer.body, gap, "")?;
                    self.writer.body.push_str("</w:p>");
                }
                self.writer.body.push_str(table);
                cursor = twips(r.bottom(), self.dpi);
            }
            anchor(&mut self.writer.body, 20, if last { "" } else { &section })?;
            self.writer.body.push_str("</w:p>");
        }
        if last {
            self.writer.body.push_str(&section);
        }
        Ok(())
    }

    /// The decoration of the page template under or over its frames.
    fn template(&mut self, over: bool) -> Result<()> {
        let page = self.page;
        for (i, source) in page.decoration_sources.iter().enumerate() {
            if source.is_template(over) {
                self.decoration(i, "design")?;
            }
        }
        Ok(())
    }

    /// The box of a frame of a composed page, its tab and its title.
    fn frame(&mut self, frame: &ComposedFrame, panel: &FramePanel) -> Result<()> {
        for surface in panel.surfaces.iter() {
            self.panel(surface.bounds, &surface.paint, frame.transform)?;
        }
        self.sized(frame.content_transform, |w, axes| {
            if let Some(line) = &panel.label {
                w.authored = w.frame_title(frame, std::slice::from_ref(line))?;
                let written = w.text_box(None, std::slice::from_ref(line), "label", line.bounds, None, axes);
                w.authored = None;
                written?;
            }
            let bounds = panel.title.iter().map(|l| l.bounds).reduce(Rect::union).unwrap_or_default();
            w.authored = w.frame_title(frame, &panel.title)?;
            let written = w.text_box(None, &panel.title, "callout", bounds, None, axes);
            w.authored = None;
            written
        })
    }

    /// The attribute of the fence that the title of a frame prints.
    fn frame_title(&self, frame: &ComposedFrame, lines: &[PlacedLine]) -> Result<Option<Authored>> {
        let printed: Vec<_> = lines.iter().map(|l| l.text().trim()).collect();
        for key in ["title", "label"] {
            let Some(at) = self.view.frame_attribute(self.page.index, &frame.name, key) else { continue };
            let Some(chapter) = self.view.document().chapter(at.chapter) else { continue };
            let raw = chapter.source.slice(at.bytes())?;
            if raw.split_whitespace().eq(printed.iter().flat_map(|l| l.split_whitespace())) {
                let chapter = at.chapter + self.chapter_base;
                let block = format!("c{chapter}:frame{}", at.start.utf16);
                let (text, role) = (Text::plain(&raw, 0), format!("attr:frame:{key}"));
                return Ok(Some(Authored { text, prefix: 0, offset: at.start.utf16, chapter, block, role }));
            }
        }
        Ok(None)
    }

    /// Write something that its place on the page makes smaller. Word has
    /// no scale for a text box, so sizes, leading and positions are all
    /// told in a unit of that size, and the rest of the map only moves
    /// and turns.
    fn sized(&mut self, axes: Transform, write: impl FnOnce(&mut Self, Transform) -> Result<()>) -> Result<()> {
        let factor = axes.factor();
        if factor == 1. {
            return write(self, axes);
        }
        let unit = |w: &mut Self, dpi: f64| {
            let k = dpi / w.dpi;
            for r in &mut w.foreground {
                *r = Rect::new(r.x * k, r.y * k, r.width * k, r.height * k);
            }
            w.dpi = dpi;
        };
        let dpi = self.dpi;
        unit(self, dpi / factor);
        let result = write(self, axes.then(Transform::scale(1. / factor, 1. / factor)));
        unit(self, dpi);
        result
    }

    /// The other half of a frame that crosses the spine. Its words are a
    /// picture: they can be edited, found and read aloud on one page only.
    fn facing(&mut self, frame: &ComposedFrame) -> Result<()> {
        for surface in frame.panel.iter().flat_map(|p| p.surfaces.iter()) {
            self.panel(surface.bounds, &surface.paint, frame.transform)?;
        }
        let max = self.writer.options.max_bytes;
        let copy = crate::publication::svg::facing::facing(self.view, self.page.index, frame, max)?;
        for (image, axes) in copy.pictures {
            let image = Image { decorative: true, ..image.clone() };
            self.sized(axes, |w, axes| w.placed_image(&image, false, axes))?;
        }
        if let Some((svg, bounds)) = copy.words {
            self.placed_image(&Image::drawing(svg.into(), bounds), false, Transform::IDENTITY)?;
        }
        Ok(())
    }

    fn decorations(&mut self) -> Result<()> {
        let page = self.page;
        for (i, (d, source)) in page.decorations.iter().zip(page.decoration_sources.iter()).enumerate() {
            if matches!(source, DecorationSource::NoteRule | DecorationSource::ColumnRule)
                && let Decoration::Fill(r, c) = d
            {
                self.rule(*r, *c)?;
            }
            if matches!(source, DecorationSource::LineNumber | DecorationSource::Onward) {
                self.decoration(i, "label")?;
            }
        }
        let styles = self.view.styles();
        let design_role = self.view.design_role(page.index).ok_or(crate::Error::InvalidPosition)?;
        for header in [true, false] {
            let role = if header { "header" } else { "footer" };
            let of = |s: &DecorationSource| {
                if header { matches!(s, DecorationSource::Header(_)) } else { matches!(s, DecorationSource::Footer(_)) }
            };
            let mut left: Vec<_> = (0..page.decorations.len()).filter(|&i| of(&page.decoration_sources[i])).collect();
            for slot in crate::layout::furniture::slots(styles, page, header, design_role) {
                let mut own = vec![];
                for e in page.running.iter().filter(|e| of(&e.source) && e.ordinal == slot.ordinal) {
                    own.extend(left.extract_if(.., |i| e.decorations.contains(i)));
                }
                let written = own.iter().any(|&i| matches!(page.decorations[i], Decoration::Text(_)));
                for i in own {
                    self.decoration(i, role)?;
                }
                if !written && slot.definition["kind"] == "text" && page.role != crate::vdt::PageRole::Blank {
                    let v = slot.definition;
                    let font = styles.body.overlay(v, &styles.page)?;
                    let height = font.text.size * v["lineHeight"].as_f64().unwrap_or(1.2).clamp(0.1, 10.);
                    let mut r = slot.bounds(0., height);
                    let slack = self.dpi / 36.;
                    r.x -= slack;
                    r.width = 2. * slack;
                    let pitch = twips(height, self.dpi).clamp(20, 31680);
                    r.height = (pitch + 60.min(pitch / 2 - 1)) as f64 * self.dpi / 1440.;
                    let mut xml = text::paragraph(
                        if header { "RunningHead" } else { "Folio" },
                        pitch,
                        false,
                        "left",
                        [40, 0, 0],
                        0,
                        "",
                    )?;
                    xml.push_str("</w:p>");
                    self.shape(r, 0., Shape::Text { role, xml: &xml, vertical: false })?;
                }
            }
            for i in left {
                self.decoration(i, role)?;
            }
        }
        Ok(())
    }
    // A table lowered from Markdown has stable facsimile handles
    // even though its model is absent from the resource catalog.
    // Never invent a writable project snapshot for those handles.
    fn review_resource(&mut self, f: &Fragment) -> Result<Option<std::sync::Arc<str>>> {
        let block = self.view.block(f.block);
        if let Some(b) = block
            && b.is_markdown_table()
            && let crate::BlockKind::Resource(id) = &b.kind
        {
            return Ok(Some(id.clone()));
        }
        let key = f.anchor.as_ref().or_else(|| match &block?.kind {
            crate::BlockKind::Resource(id) => Some(id),
            _ => None,
        });
        if let Some(id) = key
            && let Some(resource) = self.view.document().resource(id)
        {
            self.writer.review.resource(self.view.document(), resource)?;
            Ok(Some(id.clone()))
        } else {
            Ok(None)
        }
    }

    fn contents(&mut self, design: &ContentsDesign, axes: Transform) -> Result<()> {
        for e in design.elements.iter() {
            match &e.content {
                PartContent::Text { lines, .. } => {
                    if let Some(panel) = &e.panel {
                        self.panel(e.bounds, panel, axes)?;
                    }
                    for line in &design.lines[lines.clone()] {
                        self.text_box(None, std::slice::from_ref(line), "label", line.bounds, None, axes)?;
                    }
                }
                PartContent::Box(color) => self.block(e.bounds, *color, axes)?,
                PartContent::Rule(color) => self.rule(axes.bounds(e.bounds), *color)?,
                PartContent::Panel(panel) => self.panel(e.bounds, panel, axes)?,
                PartContent::Drawing(shapes) => {
                    let shapes = crate::paint::settled(shapes, e.effect.as_deref(), e.bounds);
                    self.drawing(&shapes.iter().map(|s| s.transformed(axes)).collect::<Vec<_>>())?
                }
                PartContent::Image(image) => self.placed_image(image, false, axes)?,
            }
        }
        Ok(())
    }

    fn decoration(&mut self, i: usize, role: &str) -> Result<()> {
        let page = self.page;
        let element = page.running_at(i);
        let plain = Transform::IDENTITY;
        match &page.decorations[i] {
            Decoration::Fill(r, c) => match element.and_then(|e| e.panel.as_deref()) {
                Some(paint) => self.panel(*r, paint, plain)?,
                None => self.rule(*r, *c)?,
            },
            Decoration::Text(l) => self.text_box(None, std::slice::from_ref(l), role, l.bounds, None, plain)?,
            Decoration::Image(img) => self.placed_image(img, false, plain)?,
            Decoration::Drawing(shapes) => {
                let bounds = element.map_or_else(|| crate::paint::area(shapes), |e| e.bounds);
                let effect = element.and_then(|e| e.effect.as_deref());
                self.drawing(&crate::paint::settled(shapes, effect, bounds))?
            }
        }
        Ok(())
    }
    pub(super) fn placed_image(&mut self, img: &Image, in_table: bool, transform: Transform) -> Result<()> {
        for part in img.parts() {
            self.picture(&part, in_table, transform)?;
        }
        Ok(())
    }
    fn picture(&mut self, img: &Image, in_table: bool, transform: Transform) -> Result<()> {
        let Some(picture) =
            self.writer.picture(self.view.document(), Some(self.view), img, self.dpi, Some(self.page.index))?
        else {
            return Ok(());
        };
        let alt = if img.decorative { "" } else { img.alternative(self.view.document()) };
        let (r, turn) = sheet_rect(img.bounds, transform);
        let dims = self.start_anchor("picture", r, alt, in_table, img.video_link())?;
        picture.graphic(
            &mut self.writer.body,
            *self.drawing,
            img.file.as_deref().unwrap_or(&img.id),
            Some(alt),
            super::media::PictureFrame { size: dims, turn, crop: img.crop.filter(|_| img.video.is_none()) },
        )?;
        self.end_anchor();
        Ok(())
    }
    fn over_picture(&mut self, shape: &crate::paint::Shape) -> Result<()> {
        self.foreground.extend(shape.bounds());
        self.layered(shape)
    }
    /// The words on a picture, each line in a box of its own at its place.
    fn picture_labels(&mut self, img: &Image, axes: Transform) -> Result<()> {
        let Some(labels) = &img.labels else { return Ok(()) };
        let origin = img.bounds.origin();
        let place = Transform::translation(origin).then(axes);
        for shape in labels.items.iter().flat_map(|l| l.leader.iter()) {
            self.over_picture(&shape.transformed(place))?;
        }
        for label in labels.items.iter() {
            let map = label.placement(origin).then(axes);
            if let Some((area, paint)) = &label.plate {
                for shape in paint.drawn(*area) {
                    self.over_picture(&shape.transformed(map))?;
                }
            }
            for line in label.lines.iter() {
                self.text_box(None, std::slice::from_ref(line), "label", line.bounds, None, map)?;
            }
        }
        Ok(())
    }
    fn fragment(&mut self, f: &Fragment, next: Option<f64>) -> Result<()> {
        if let Some(c) = &f.callout {
            let axes = f.transform;
            self.panel(c.backing, &c.paint, axes)?;
            for &(area, color) in c.highlights.iter().chain(c.column_rules()) {
                self.block(area, color, axes)?;
            }
            if let Some((r, paint)) = &c.stripe {
                self.panel(*r, paint, axes)?;
            }
            if let Some(tab) = &c.label {
                if let Some((rect, color)) = tab.rule {
                    self.block(rect, color, axes)?;
                }
                if let Some(paint) = &tab.paint {
                    self.panel(tab.bounds, paint, axes)?;
                }
            }
            if let Some(art) = &c.art {
                self.box_art(art, axes)?;
            }
            self.text_box(Some(f), &c.header, "callout", c.body, None, axes)?;
            if let Some(tab) = &c.label {
                // The fixed 1.x map only grants ownership to the title.
                self.text_box(None, std::slice::from_ref(&tab.line), "label", tab.bounds, None, axes)?;
            }
        }
        match f.object.as_deref() {
            Some(Object::Comic(board)) => self.comic(f, board)?,
            Some(Object::Table(t)) => self.table(f, t)?,
            Some(Object::Image(img)) => {
                self.placed_image(img, false, f.transform)?;
                self.picture_labels(img, f.transform)?;
            }
            Some(Object::Vector { bounds, svg, alt }) => {
                let image = Image { alt: alt.clone(), decorative: false, ..Image::drawing(svg.clone(), *bounds) };
                self.placed_image(&image, false, f.transform)?;
            }
            None => {}
        }
        if let Some(&(bounds, color)) = f.caption_background.as_deref()
            && color.a != 0
        {
            self.block(bounds, color, f.transform)?;
        }
        // The row of a contents with a design has no words of its own.
        if let Some(design) = f.contents_design() {
            return self.contents(design, f.transform);
        }
        let generated = f.generated.as_deref();
        if let Some(code) = generated.and_then(|g| g.code.as_deref()).filter(|_| f.first_line == 0) {
            let ink = code.ink(f.bounds.origin());
            let path = ink.rectangles().flat_map(outline::rectangle).collect();
            let shape = crate::paint::Shape::filled(path, Ink::Solid(ink.color), crate::paint::Winding::NonZero);
            self.drawing(&[shape.transformed(f.transform)])?;
        }
        let listed = generated.is_some_and(|g| matches!(g.kind, GeneratedKind::Contents(_) | GeneratedKind::Index(_)));
        // The numbers beside a code do not cut it.
        let sorted;
        let mut lines = f.lines.as_ref();
        if f.role == Role::Code && f.lines.iter().any(|l| l.role == LineRole::Marker) {
            let (numbers, code): (Vec<_>, Vec<_>) = lines.iter().cloned().partition(|l| l.role == LineRole::Marker);
            sorted = [code, numbers].concat();
            lines = &sorted;
        }
        while let Some(first) = lines.first() {
            let n = lines.iter().take_while(|l| l.role == first.role).count();
            let (group, rest) = lines.split_at(n);
            lines = rest;
            let role = match first.role {
                LineRole::Marker => "marker",
                LineRole::Caption => "caption",
                LineRole::ResourceNote => "note",
                LineRole::Cell(_, _) => continue,
                LineRole::Annotation => "label",
                _ => match f.role {
                    Role::Heading(_) => "heading",
                    Role::ListItem(_) => "list",
                    Role::Quote => "quote",
                    Role::Note(_) => "footnote",
                    Role::Code => "code",
                    Role::Callout => "callout",
                    _ if listed => "list",
                    _ => "body",
                },
            };
            let bounds = if role == "marker" {
                let size = first.line.runs.first().map_or(first.line.height, |r| r.size);
                Rect { width: 0.55 * size * first.text().utf16_len() as f64, ..first.bounds }
            } else if matches!(role, "caption" | "note") {
                group.iter().fold(first.bounds, |r, l| r.union(l.bounds))
            } else {
                f.bounds
            };
            self.text_box(Some(f), group, role, bounds, next, f.transform)?;
        }
        Ok(())
    }
}
