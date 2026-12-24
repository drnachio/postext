use super::*;

pub(super) fn tag(f: &Fragment) -> &str {
    match &f.role {
        Role::Paragraph => "body",
        Role::Heading(_) => "heading",
        Role::Quote => "quote",
        Role::ListItem(_) => "list",
        Role::Code => "code",
        Role::Figure => "figure",
        Role::Table => "table",
        Role::Callout => "callout",
        Role::Note(_) => "footnote",
        Role::Formula => "math",
        Role::Score => "score",
        Role::Diagram => "diagram",
        Role::Navigation => "toc",
        Role::Other(name) => name,
    }
}
pub(super) fn key(f: &Fragment) -> String {
    format!("c{}b{}", f.block.chapter, f.block.index)
}
fn block(index: usize, f: &Fragment) -> Block {
    Block {
        id: key(f),
        bbox: f.page_bounds(),
        kind: tag(f).into(),
        container_id: if f.callout.is_some() { Some(index) } else { f.parent },
        style_id: f.callout.as_ref().map(|c| c.style.to_string()),
        ..Default::default()
    }
}
pub(super) fn fill(rect: Rect, color: Color) -> Item {
    Item::Rect(Rectangle { rect, fill: Some(ink(color)), ..Default::default() })
}
impl Projection<'_> {
    pub(super) fn sheet(&mut self, p: &Page) -> Result<Sheet> {
        let style = self.view.styles();
        let mut s = Sheet {
            index: p.index,
            width: p.bounds.width,
            height: p.bounds.height,
            dpi: style.page.dpi,
            label: Some(p.label.to_string()),
            area: Some(p.content),
            trim: Some(p.trim),
            die: p.die_cut.clone(),
            background: (p.background.a != 0).then(|| ink(p.background)),
            rtl: style.body.rtl,
            vertical: p.writing.vertical(),
            ..Default::default()
        };
        for c in p.columns.iter() {
            let blocks = c
                .fragments
                .iter()
                .copied()
                .filter_map(|i| {
                    let f = p.fragments.get(i)?;
                    (!f.floating).then(|| block(i, f))
                })
                .collect();
            s.columns.push(Column {
                // The final band can be balanced into a shorter frame.
                // The thread, its clipping test and the painted column
                // must use the same physical rectangle.
                bbox: c.flow_bounds,
                band: Some(c.band),
                kind: if c.spanning { "span" } else { "main" }.into(),
                blocks,
                ..Default::default()
            });
        }
        self.template(&mut s, p, false)?;
        for (i, f) in p.fragments.iter().enumerate() {
            self.cancel.check()?;
            if f.floating {
                s.floats.push(block(i, f))
            }
            if let Some(band) = p.heading_band(i).filter(|b| b.advanced) {
                self.heading(&mut s.items, f, band)?;
                continue;
            }
            if let Some(frame) = f.callout.as_ref() {
                let (rect, rotate) = sheet_rect(frame.backing, f.transform);
                s.items.push(Item::Rect(Rectangle {
                    rect,
                    rotate,
                    fill: (frame.background.a > 0).then(|| ink(frame.background)),
                    stroke: frame.border.map(|(c, _)| ink(c)),
                    stroke_width_px: frame.border.map_or(0., |(_, w)| w),
                    ..Default::default()
                }));
                for (r, c) in frame.stripe.into_iter().chain(frame.column_rules().copied()) {
                    let (rect, rotate) = sheet_rect(r, f.transform);
                    s.items.push(Item::Rect(Rectangle { rect, rotate, fill: Some(ink(c)), ..Default::default() }));
                }
                if let Some(tab) = &frame.label {
                    for (r, c) in tab.rule.into_iter().chain([(tab.bounds, tab.background)]) {
                        if c.a != 0 {
                            let (rect, rotate) = sheet_rect(r, f.transform);
                            s.items.push(Item::Rect(Rectangle {
                                rect,
                                rotate,
                                fill: Some(ink(c)),
                                ..Default::default()
                            }));
                        }
                    }
                }
                if let Some(art) = &frame.art {
                    self.box_art(&mut s.items, art, f.transform)?;
                }
                // Place both backgrounds first. The text frame order is
                // also the order of the stories in the design map.
                if !frame.header.is_empty() {
                    let mut t = self.text(&frame.header, Some(&frame.title), "calloutTitle", f.transform, None)?;
                    t.source = Some(Source { block_key: Some(format!("{}-title", key(f))) });
                    s.items.push(Item::Text(t));
                }
                if let Some(tab) = &frame.label {
                    let mut t =
                        self.text(std::slice::from_ref(&tab.line), Some(&tab.text), "calloutLabel", f.transform, None)?;
                    t.source = Some(Source { block_key: Some(format!("{}-label", key(f))) });
                    s.items.push(Item::Text(t));
                }
            }
            if let Some(obj) = f.object.as_deref() {
                self.object(&mut s.items, f, obj)?;
            }
            if let Some(&(bounds, color)) = f.caption_background.as_deref()
                && color.a != 0
            {
                let (rect, rotate) = sheet_rect(bounds, f.transform);
                s.items.push(Item::Rect(Rectangle { rect, rotate, fill: Some(ink(color)), ..Default::default() }));
            }
            let clip = (!f.floating && f.parent.is_none() && f.callout.is_none() && f.transform == Transform::IDENTITY)
                .then(|| p.columns.get(f.column).map(|c| c.flow_bounds))
                .flatten();
            self.fragment(&mut s.items, f, clip)?;
        }
        self.template(&mut s, p, true)?;
        s.start = Some(s.items.len());
        for (i, source) in p.decoration_sources.iter().enumerate() {
            if !matches!(source, DecorationSource::Template { .. }) {
                self.decoration(&mut s, p, i)?;
            }
        }
        Ok(s)
    }

    /// The decoration of the page template under or over its frames.
    fn template(&mut self, s: &mut Sheet, p: &Page, over: bool) -> Result<()> {
        for (i, source) in p.decoration_sources.iter().enumerate() {
            if source.is_template(over) {
                self.decoration(s, p, i)?;
            }
        }
        Ok(())
    }

    fn decoration(&mut self, s: &mut Sheet, p: &Page, i: usize) -> Result<()> {
        let style = self.view.styles();
        let d = &p.decorations[i];
        let (role, id) = match p.decoration_sources.get(i) {
            Some(DecorationSource::Header(id)) => ("header", id.as_deref()),
            Some(DecorationSource::Footer(id)) => ("footer", id.as_deref()),
            Some(DecorationSource::LineNumber | DecorationSource::Onward) => ("label", None),
            Some(DecorationSource::Part(id)) => ("part", id.as_deref()),
            Some(DecorationSource::Template { id, .. }) => ("decoration", id.as_deref()),
            _ => ("rule", None),
        };
        let config_path = id
            .and_then(|id| style.settings[role]["elements"].as_array()?.iter().position(|v| v["id"] == id))
            .map(|index| format!("/{role}/elements/{index}"));
        let furniture = |kind: &str, bbox| Furniture {
            kind: kind.into(),
            bbox,
            config_path: config_path.clone(),
            element_id: id.map(str::to_owned),
        };
        let mut place = |item, kind, bbox| {
            s.blocks.push(furniture(kind, bbox));
            s.items.push(item);
        };
        match d {
            Decoration::Fill(r, c) => place(fill(*r, *c), "rect", *r),
            Decoration::Text(l) => {
                let text = self.text(std::slice::from_ref(l), None, role, Transform::IDENTITY, None)?;
                place(Item::Text(text), "text", l.bounds)
            }
            Decoration::Image(image) => {
                place(Item::Image(self.image(image, Transform::IDENTITY)?), "image", image.bounds)
            }
            Decoration::Drawing(shapes) => {
                let element = p.running.iter().find(|e| e.decorations.contains(&i));
                let bounds = element.map_or_else(|| crate::paint::area(shapes), |e| e.bounds);
                let effect = element.and_then(|e| e.effect.as_deref());
                let link = element.and_then(|e| e.href.as_deref()).and_then(|href| self.destination(href));
                for shape in crate::paint::settled(shapes, effect, bounds) {
                    let bbox = shape.bounds().unwrap_or_default();
                    place(heading::drawn(&shape, link.clone()), "path", bbox);
                }
            }
        }
        Ok(())
    }
}
