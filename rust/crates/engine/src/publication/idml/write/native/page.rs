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
        s.floats.extend(p.fragments.iter().enumerate().filter(|(_, f)| f.floating).map(|(i, f)| block(i, f)));
        let stories = self.stories(p, &mut s);
        let shared = p.composed.as_ref().is_some_and(|c| {
            let facing = p.facing_page().and_then(|n| self.view.page(n)).and_then(|p| p.composed.as_ref());
            c.frames.iter().chain(facing.iter().flat_map(|c| c.frames.iter())).any(|f| f.facing.is_some())
        });
        for layer in p.layers() {
            self.cancel.check()?;
            self.place = match (&layer, self.plan) {
                (Layer::Fragment(i), Some(plan)) => plan.place(self.view, p.fragments[*i].block),
                _ => None,
            };
            let i = match layer {
                Layer::Template(over) => {
                    self.template(&mut s, p, over)?;
                    if shared && !over {
                        s.under = Some(s.items.len());
                    }
                    continue;
                }
                Layer::Panel(frame, panel) => {
                    self.frame(&mut s.items, frame, panel)?;
                    continue;
                }
                Layer::Marks(frame) => {
                    let from = s.items.len();
                    for line in frame.marks.iter() {
                        let lines = std::slice::from_ref(line);
                        s.items.push(Item::Text(self.text(lines, None, "label", frame.content_transform, None)?));
                    }
                    frames::shrink(&mut s.items[from..], frame.content_transform);
                    continue;
                }
                Layer::Facing(frame) => {
                    let from = s.items.len();
                    self.facing(&mut s.items, p.index, frame)?;
                    s.copies.push(from..s.items.len());
                    continue;
                }
                Layer::Fragment(i) => i,
            };
            let f = &p.fragments[i];
            let from = s.items.len();
            if let Some(band) = p.heading_band(i).filter(|b| b.advanced) {
                self.heading(&mut s.items, f, band)?;
                frames::shrink(&mut s.items[from..], f.transform);
                continue;
            }
            if let Some(frame) = f.callout.as_ref() {
                super::heading::panel(&mut s.items, frame.backing, &frame.paint, None, f.transform);
                if let Some((r, paint)) = &frame.stripe {
                    super::heading::panel(&mut s.items, *r, paint, None, f.transform);
                }
                for &(r, c) in frame.column_rules() {
                    let (rect, rotate) = sheet_rect(r, f.transform);
                    s.items.push(Item::Rect(Rectangle { rect, rotate, fill: Some(ink(c)), ..Default::default() }));
                }
                if let Some(tab) = &frame.label {
                    if let Some((r, c)) = tab.rule.filter(|(_, c)| c.a != 0) {
                        let (rect, rotate) = sheet_rect(r, f.transform);
                        s.items.push(Item::Rect(Rectangle { rect, rotate, fill: Some(ink(c)), ..Default::default() }));
                    }
                    if let Some(paint) = &tab.paint {
                        super::heading::panel(&mut s.items, tab.bounds, paint, None, f.transform);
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
            self.fragment(&mut s.items, f, clip, stories.get(&i).map(String::as_str))?;
            frames::shrink(&mut s.items[from..], f.transform);
        }
        self.place = None;
        s.start = Some(s.items.len());
        for (i, source) in p.decoration_sources.iter().enumerate() {
            if !matches!(source, DecorationSource::Template { .. }) {
                self.decoration(&mut s, p, i)?;
            }
        }
        Ok(s)
    }

    /// The box of a frame of a composed page, its tab and its title.
    fn frame(&mut self, out: &mut Vec<Item>, frame: &ComposedFrame, panel: &FramePanel) -> Result<()> {
        for surface in panel.surfaces.iter() {
            heading::panel(out, surface.bounds, &surface.paint, None, frame.transform);
        }
        let from = out.len();
        for (lines, role) in [(panel.label.as_slice(), "calloutLabel"), (&*panel.title, "calloutTitle")] {
            if !lines.is_empty() {
                out.push(Item::Text(self.text(lines, None, role, frame.content_transform, None)?));
            }
        }
        frames::shrink(&mut out[from..], frame.content_transform);
        Ok(())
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
        let d = &p.decorations[i];
        let (role, id) = match p.decoration_sources.get(i) {
            Some(DecorationSource::Header(id)) => ("header", id.as_deref()),
            Some(DecorationSource::Footer(id)) => ("footer", id.as_deref()),
            Some(DecorationSource::LineNumber | DecorationSource::Onward) => ("label", None),
            Some(DecorationSource::Part(id)) => ("part", id.as_deref()),
            Some(DecorationSource::Template { id, .. }) => ("decoration", id.as_deref()),
            _ => ("rule", None),
        };
        // Only page furniture goes to the masters. The decoration of a
        // template stays on its page, like the marks of the sheet.
        let master = matches!(role, "header" | "footer");
        let config_path = p.running_at(i).filter(|_| master).map(|e| e.config_path());
        let element_id = id.map(str::to_owned);
        let mut place = |item, kind, bbox| {
            if master {
                let (config_path, element_id) = (config_path.clone(), element_id.clone());
                s.blocks.push(Furniture { kind: String::from(kind), bbox, config_path, element_id });
            }
            s.items.push(item);
        };
        match d {
            Decoration::Fill(r, c) => {
                let element = p.running_at(i);
                let Some(paint) = element.and_then(|e| e.panel.as_deref()) else {
                    place(fill(*r, *c), "rect", *r);
                    return Ok(());
                };
                let link = element.and_then(|e| e.href.as_deref()).and_then(|href| self.destination(href));
                let mut items = vec![];
                heading::panel(&mut items, *r, paint, link, Transform::IDENTITY);
                for item in items {
                    place(item, "rect", *r);
                }
            }
            Decoration::Text(l) => {
                let text = self.text(std::slice::from_ref(l), None, role, Transform::IDENTITY, None)?;
                place(Item::Text(text), "text", l.bounds)
            }
            Decoration::Image(image) => {
                for part in image.parts() {
                    place(Item::Image(self.image(&part, Transform::IDENTITY)?), "image", part.bounds)
                }
            }
            Decoration::Drawing(shapes) => {
                let element = p.running_at(i);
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
