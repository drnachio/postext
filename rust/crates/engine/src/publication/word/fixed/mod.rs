//! Position editable DrawingML text boxes, native tables and images on a
//! page-sized section. Only the anchor paragraph participates in Word flow.
mod equations;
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
use super::{Result, Writer, twips};
use crate::{
    Fragment, Page, Rect, Snapshot, Stage, Transform,
    runtime::Job,
    vdt::{ComposedFrame, Decoration, DecorationSource, FramePanel, Image, Layer, LineRole, Object, Role},
};
use shape::Shape;
use std::{collections::BTreeMap, fmt::Write};

struct PageWriter<'s, 'o> {
    writer: &'s mut Writer<'o>,
    drawing: &'s mut usize,
    parts: &'s mut BTreeMap<String, usize>,
    view: &'s Snapshot,
    page: &'s Page,
    chapter_base: usize,
    dpi: f64,
    tables: Vec<(Rect, String)>,
    foreground: Vec<Rect>,
    equations: equations::Pictures,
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
        if !(1..=31680).contains(&w) || !(1..=31680).contains(&h) {
            return Err(crate::Error::Unsupported("page dimensions outside Word's 22 inch limit".into()));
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
                Layer::Fragment(i) => i,
            };
            let f = &page.fragments[i];
            let next = self.page.fragments.get(i + 1).filter(|n| n.column == f.column).map(|n| n.bounds.y);
            if let Some(band) = self.page.heading_band(i).filter(|b| b.advanced) {
                self.heading(f, band, next)?;
            } else {
                self.fragment(f, next)?;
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
                self.decoration(i, "decoration")?;
            }
        }
        Ok(())
    }

    /// The box of a frame of a composed page, its tab and its title.
    fn frame(&mut self, frame: &ComposedFrame, panel: &FramePanel) -> Result<()> {
        for surface in panel.surfaces.iter() {
            self.panel(surface.bounds, &surface.paint, frame.transform)?;
        }
        let axes = frame.content_transform;
        if let Some(line) = &panel.label {
            self.text_box(None, std::slice::from_ref(line), "label", line.bounds, None, axes)?;
        }
        let bounds = panel.title.iter().map(|l| l.bounds).reduce(Rect::union).unwrap_or_default();
        self.text_box(None, &panel.title, "callout", bounds, None, axes)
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
        let alt = if img.decorative { "" } else { &img.alt };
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
            Some(Object::Comic(_)) => return Err(crate::Error::Unsupported("comic page in fixed Word".into())),
            Some(Object::Table(t)) => self.table(f, t)?,
            Some(Object::Image(img)) => self.placed_image(img, false, f.transform)?,
            Some(Object::Vector { bounds, svg, alt }) => self.placed_image(
                &Image {
                    id: "illustration".into(),
                    file: None,
                    svg: Some(svg.clone()),
                    bounds: *bounds,
                    alt: alt.clone(),
                    decorative: false,
                    crop: None,
                    video: None,
                    diagram: None,
                    intrinsic: None,
                    slices: None,
                    tint: None,
                },
                false,
                f.transform,
            )?,
            None => {}
        }
        if let Some(&(bounds, color)) = f.caption_background.as_deref()
            && color.a != 0
        {
            self.block(bounds, color, f.transform)?;
        }
        let mut lines = f.lines.as_ref();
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
                    _ => "body",
                },
            };
            let bounds = if role == "marker" {
                let size = first.line.runs.first().map_or(first.line.height, |r| r.size);
                Rect { width: 0.55 * size * first.text().encode_utf16().count() as f64, ..first.bounds }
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
