use super::*;
use crate::{
    Alignment,
    vdt::{self, Image, TableRules},
};

// Some merged cells hide a whole row or column boundary. Fill only those
// coordinates between known endpoints, without changing either endpoint.
fn complete(edge: &mut [f64]) {
    let mut left = 0;
    for right in 1..edge.len() {
        if !edge[right].is_finite() {
            continue;
        }
        let step = (edge[right] - edge[left]) / (right - left) as f64;
        for i in left + 1..right {
            edge[i] = edge[left] + step * (i - left) as f64;
        }
        left = right;
    }
}

/// The description that the author wrote. The caption is no substitute here:
/// it has a frame of its own.
fn authored(image: &Image) -> &str {
    let labels = image.labels.as_ref().filter(|_| !image.decorative);
    labels.and_then(|l| l.alternative.as_deref()).unwrap_or(&image.alt)
}

impl Projection<'_> {
    fn companion(&mut self, key: Option<&str>) -> Option<String> {
        let id = key?;
        if !self.assets.contains_key(id) {
            let data = self.view.document().file(id).ok()?;
            self.assets.insert(id.into(), data);
        }
        Some(id.into())
    }
    pub(super) fn vector(&mut self, svg: &str, alt: &str, bounds: Rect, transform: Transform) -> Picture {
        let mut serial = self.assets.len() + 1;
        let file_id = loop {
            let name = format!("postext-vector-{serial}.svg");
            if !self.assets.contains_key(&name) {
                break name;
            }
            serial += 1
        };
        self.assets.insert(file_id.clone(), Arc::from(svg.as_bytes()));
        let (rect, rotate) = sheet_rect(bounds, transform);
        Picture { file_id, rect, rotate, image_kind: "svg".into(), alt: alt.into(), ..Default::default() }
    }
    pub(super) fn image(&mut self, image: &Image, transform: Transform) -> Result<Picture> {
        let doc = self.view.document();
        if let Some(video) = &image.video {
            let alt = authored(image);
            let mut out = if image.file.is_some() && !image.absent(doc) {
                let id = image.artwork_file(doc)?;
                let still = crate::publication::media::Asset::poster(doc, image)?;
                if still.bytes.len() > self.limit {
                    return Err(crate::Error::Limit("IDML image bytes"));
                }
                self.assets.entry(id.into()).or_insert(still.bytes);
                let (rect, rotate) = sheet_rect(image.bounds, transform);
                Picture {
                    file_id: id.into(),
                    rect,
                    rotate,
                    image_kind: "bitmap".into(),
                    alt: alt.into(),
                    crop: image.crop,
                    ..Default::default()
                }
            } else {
                let svg = crate::publication::svg::still(doc, image, video, self.limit)?;
                self.vector(&svg, alt, image.bounds, transform)
            };
            out.alt_is_label = image.decorative;
            out.link = image.video_link().map(|href| Target::Url(href.to_owned()));
            if image.file.is_some() && (video.play_mark.is_some() || video.qr.is_some()) {
                out.controls = Some(Box::new((video.clone(), image.control_transform(transform).then(transform))));
            }
            return Ok(out);
        }
        let resource = doc.resource(&image.id);
        let spec = resource.map(|r| r.editorial(doc));
        let spec = spec.as_deref();
        let pdf_file_id = self.companion(spec.and_then(|m| m["svg"]["pdfFileId"].as_str()));
        let alt = authored(image);
        let original = self.companion(spec.and_then(|m| m["bitmap"]["printFileId"].as_str()));
        let mut out = if let Some(svg) = &image.svg {
            self.vector(svg, alt, image.bounds, transform)
        } else {
            // The writer leaves an empty frame for a file without bytes.
            let absent = image.absent(doc);
            let id = if absent { image.artwork_file(doc).unwrap_or(&image.id) } else { image.artwork_file(doc)? };
            if !absent && !self.assets.contains_key(id) {
                self.assets.insert(id.into(), doc.file(id)?);
            }
            let svg = match self.assets.get(id) {
                Some(data) => crate::publication::media::identify(data) == Some("image/svg+xml"),
                None => id.to_ascii_lowercase().ends_with(".svg"),
            };
            let (rect, rotate) = sheet_rect(image.bounds, transform);
            Picture {
                file_id: id.into(),
                rect,
                rotate,
                image_kind: if svg { "svg" } else { "bitmap" }.into(),
                alt: alt.to_string(),
                ..Default::default()
            }
        };
        out.alt_is_label = image.decorative;
        out.crop = image.crop;
        out.pdf_file_id = pdf_file_id;
        out.original = original;
        Ok(out)
    }
    /// The words on a picture: a text frame each, over its plate, and the
    /// lines that join them to their points.
    fn labels(&mut self, items: &mut Vec<Item>, image: &Image, axes: Transform) -> Result<()> {
        let Some(labels) = &image.labels else { return Ok(()) };
        let origin = image.bounds.origin();
        let place = Transform::translation(origin).then(axes);
        for shape in labels.items.iter().flat_map(|l| l.leader.iter()) {
            items.push(super::heading::drawn(&shape.transformed(place), None));
        }
        for label in labels.items.iter() {
            let map = label.placement(origin).then(axes);
            if let Some((area, paint)) = &label.plate {
                super::heading::panel(items, *area, paint, None, map);
            }
            // Another program can measure the widest line a little wider.
            let mut room = label.bounds;
            let slack = 0.15 * label.face.text.size;
            if label.vertical() {
                (room.y, room.height) = (room.y - slack, room.height + 2. * slack);
            } else {
                (room.x, room.width) = match label.align {
                    Alignment::Left => (room.x, room.width + slack),
                    Alignment::Right => (room.x - slack, room.width + slack),
                    _ => (room.x - slack, room.width + 2. * slack),
                };
            }
            let area = super::text::Area::Design(room);
            let mut text = self.framed_text(&label.lines, Some(&label.text), "label", map, Some(label.align), area)?;
            // The lines share the measure of the frame.
            for line in &mut text.lines {
                (line.x, line.width) = (text.bbox.x, text.bbox.width);
            }
            text.halo =
                label.halo.map(|(color, width)| super::super::input::Halo { color: ink(color), width_px: width });
            items.push(Item::Text(text));
        }
        Ok(())
    }
    pub(super) fn object(&mut self, items: &mut Vec<Item>, f: &Fragment, obj: &Object) -> Result<()> {
        match obj {
            Object::Comic(board) => self.comic(items, f, board)?,
            Object::Image(img) => {
                items.push(Item::Image(self.image(img, f.transform)?));
                self.labels(items, img, f.transform)?;
            }
            Object::Vector { bounds, svg, alt } => items.push(Item::Image(self.vector(svg, alt, *bounds, f.transform))),
            Object::Table(table) => {
                items.push(Item::Table(self.table(f, table)?));
                if let TableRules::Booktabs(bands) = &table.rules {
                    for &b in bands.iter() {
                        let (rect, rotate) = sheet_rect(b, f.transform);
                        items.push(Item::Rect(Rectangle {
                            rect,
                            rotate,
                            fill: Some(ink(table.stroke)),
                            ..Default::default()
                        }))
                    }
                }
            }
        }
        Ok(())
    }
    fn table(&mut self, f: &Fragment, t: &vdt::Table) -> Result<Table> {
        let t = &*t.compact();
        let (rect, rotate) = sheet_rect(t.bounds, f.transform);
        let rules = match t.rules {
            TableRules::None | TableRules::Booktabs(_) => "none",
            TableRules::Grid => "grid",
            TableRules::Outer => "outer",
            TableRules::Horizontal => "horizontal",
        };
        let mut out = Table {
            rect,
            rotate,
            rules: Some(rules.into()),
            border_color: Some(ink(t.stroke)),
            border_width_px: t.stroke_width,
            frame_radii: t.frame.as_ref().map(|f| f.radii.to_vec()).unwrap_or_default(),
            row_edges: vec![f64::NAN; t.rows + 1],
            column_edges: vec![f64::NAN; t.columns + 1],
            ..Default::default()
        };
        out.row_edges[0] = t.bounds.y;
        out.row_edges[t.rows] = t.bounds.bottom();
        out.column_edges[0] = t.bounds.x;
        out.column_edges[t.columns] = t.bounds.right();
        for c in t.cells.iter() {
            self.cancel.check()?;
            out.row_edges[c.row] = c.bounds.y;
            out.row_edges[c.row + c.row_span] = c.bounds.bottom();
            out.column_edges[c.column] = c.bounds.x;
            out.column_edges[c.column + c.column_span] = c.bounds.right();
            let lines = &f.lines[c.lines.clone()];
            let item = if lines.is_empty() {
                None
            } else {
                Some(self.text(lines, c.rich_text.as_deref(), "cell", Transform::IDENTITY, Some(c.alignment))?)
            };
            let image = if let Some(img) = c.image.as_deref() {
                let mut picture = self.image(img, f.transform)?;
                // A table cell can use the caption as a fallback display label.
                if let Some(resource) = self.view.document().resource(&img.id) {
                    let spec = resource.metadata();
                    picture.alt_is_label |= spec["altText"].is_null() && spec["alt"].is_null();
                }
                Some(picture)
            } else {
                None
            };
            out.cells.push(Cell {
                row: c.row,
                col: c.column,
                row_span: c.row_span,
                col_span: c.column_span,
                rect: c.bounds,
                item,
                image,
                background: (c.fill.a != 0).then(|| ink(c.fill)),
            });
        }
        complete(&mut out.row_edges);
        complete(&mut out.column_edges);
        Ok(out)
    }
}
