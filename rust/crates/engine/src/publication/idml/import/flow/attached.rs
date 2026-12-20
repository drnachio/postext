//! Captions, floating pictures and secondary stories are placed against
//! the share of the main thread estimated to occupy each frame.
use super::*;
fn words(t: &Thread<'_>) -> String {
    t.paragraphs.iter().map(own_text).collect::<Vec<_>>().join(" ")
}
fn strip_lead<'a>(s: &'a str, lead: &str) -> Option<&'a str> {
    for mark in ["**", "*", "__", "_", ""] {
        if let Some(after) = s.strip_prefix(mark).and_then(|v| v.strip_prefix(lead)) {
            return Some(after.strip_prefix(mark).unwrap_or(after).trim());
        }
    }
    None
}
impl<'a> Flow<'a> {
    fn caption(&self, ctx: &mut Context<'a>, t: &'a Thread<'a>) -> Result<(Option<String>, &'static str)> {
        let mut lines = Vec::new();
        let mut carry = Vec::new();
        for p in t.paragraphs.iter() {
            let mut env = Env { look: ctx.looks.ensure(p), place: Place::Snippet, ..Default::default() };
            env.pending.carry = carry;
            let text = marks::line_breaks(ctx.inline(p, &mut env)?.text, true);
            if !text.trim().is_empty() {
                lines.push(text.trim().to_owned())
            }
            carry = env.pending.carry;
        }
        let mut text = lines.join(" ");
        let mut kind = "picture";
        let plain = words(t);
        if let Some(label) = caption_label(&plain)
            && let Some(lead) = plain.get(..plain.len() - label.rest.len())
            && let Some(rest) = strip_lead(&text, lead.trim())
        {
            text = rest.to_owned();
            kind = label.kind;
            ctx.labels.entry(kind).or_insert_with(|| label.word.trim_end_matches('.').into());
            ctx.rep.add(
                "captionLabels",
                Info,
                r#"A caption's typed label ("Figure 3.") is replaced by Postext's own numbering of the resource"#,
                Some(prefix(&plain, 40)),
            );
        }
        ctx.counts.stories += 1;
        Ok(((!text.is_empty()).then_some(text), kind))
    }
    pub fn pictures(
        &mut self,
        ctx: &mut Context<'a>,
        leaves: &[Leaf<'a>],
        units: &Units<'a>,
    ) -> Result<HashSet<&'a str>> {
        let mut pictures = Vec::new();
        let mut captions = HashSet::new();
        let mut shapes = 0;
        let mut shape_pages = IndexSet::new();
        for leaf in leaves {
            let item = leaf.item;
            if units.items.contains(&from_ref(item)) {
                continue;
            }
            if item.graphic.is_some() {
                pictures.push(leaf);
                continue;
            }
            let paint =
                ["FillColor", "StrokeColor"].iter().any(|k| item.props.attrs.get(*k).is_some_and(|s| !s.is_empty()));
            let drawn = usize::from(story(item).is_none() && (paint || item.kind == ItemKind::GraphicLine))
                + usize::from(!item.text_paths.is_empty());
            shapes += drawn;
            if drawn > 0 {
                shape_pages.insert(leaf.page.name.as_str());
            }
        }
        if shapes != 0 {
            let pages = shape_pages.into_iter().take(8).collect::<Vec<_>>().join(", ");
            ctx.rep.count("pageArtInFlow",Loss,r#"Shapes, rules and boxes drawn on the pages are left out of a flowing book, whose pages show its text, its pictures and its running heads only (layout: "pages" keeps them where they stand)"#,Some(&format!("page {pages}")),shapes);
        }
        let first = ctx.doc.layout.pages().next();
        let area = first.map_or(0., |p| p.bounds.width() - p.margins.left - p.margins.right);
        let columns = first.map_or(1, |p| p.margins.column_count);
        let mut short = HashMap::<_, Vec<_>>::new();
        for t in &ctx.plan.stories {
            let [f] = &t.frames[..] else { continue };
            if self.main_is(t) || units.stories.contains(t.story.id.as_str()) || t.paragraphs.len() > 4 {
                continue;
            }
            let Some(b) = f.bounds else { continue };
            let text = words(t);
            if !text.trim().is_empty() && text.trim().encode_utf16().count() <= 400 {
                short.entry(f.page_index).or_default().push((t, f.item, b))
            }
        }
        for leaf in pictures {
            checkpoint(ctx.cancel)?;
            let p = leaf.page.index;
            let mut caption = None;
            for &(t, item, b) in short.get(&p).into_iter().flatten() {
                if captions.contains(t.story.id.as_str()) {
                    continue;
                }
                let grouped = leaf.parent.is_some_and(|g| g.children.iter().any(|c| std::ptr::eq(c, item)));
                let shared = b.right.min(leaf.b.right) - b.left.max(leaf.b.left);
                let under = b.top >= leaf.b.bottom - 3.
                    && b.top <= leaf.b.bottom + 28.
                    && shared >= 0.6 * b.width().min(leaf.b.width());
                if grouped || under {
                    captions.insert(t.story.id.as_str());
                    caption = Some(t);
                    break;
                }
            }
            let (caption, kind) = if let Some(t) = caption { self.caption(ctx, t)? } else { (None, "picture") };
            let h = leaf.page.bounds.height();
            let w = leaf.b.width();
            let y = leaf.b.center().y;
            let position = if h != 0. && y < h / 3. {
                "top"
            } else if h != 0. && y > 2. * h / 3. {
                "bottom"
            } else {
                "auto"
            };
            let span = if columns > 1 && area != 0. && w > area * 0.8 { "page" } else { "column" };
            let placement = Some(json!({"position":position,"span":span,"width":pt(w),"align":"center"}));
            if let Some(id) =
                ctx.picture(leaf.item, Picture { caption, kind: Some(kind), placement, ..Default::default() })?
            {
                self.put(self.shares.beside(p, leaf.b.top), p, vec![Chunk::block(format!("::resource{{id=\"{id}\"}}"))])
            }
        }
        Ok(captions)
    }
    fn furniture(&self, t: &Thread<'_>) -> bool {
        let [f] = &t.frames[..] else { return false };
        let (Some(p), Some(b)) = (f.page, f.bounds) else { return false };
        if self.shares.first(f.page_index).is_none()
            || t.paragraphs.len() > 2
            || words(t).trim().encode_utf16().count() > 200
        {
            return false;
        }
        b.bottom <= p.margins.top + 2. || b.top >= p.bounds.height() - p.margins.bottom - 2.
    }
    pub fn sides(&mut self, ctx: &mut Context<'a>, units: &Units<'a>, captions: &HashSet<&str>) -> Result<()> {
        let (mut order, mut heads, mut sides) = (0, 0, 0);
        for t in &ctx.plan.stories {
            checkpoint(ctx.cancel)?;
            let key = t.story.id.as_str();
            if self.main_is(t) || captions.contains(key) || units.stories.contains(key) {
                continue;
            }
            if self.furniture(t) {
                heads += 1;
                continue;
            }
            let page = first_page(t);
            let b = t.frames.iter().find_map(|f| f.bounds);
            let where_ = self.shares.beside(page, b.map_or(0., |b| b.top));
            let mut lead = self.leads.remove(key).unwrap_or_default();
            if !matches!(where_, Position::At(_)) || t.frames.is_empty() {
                let chunks = self.emit(ctx, t, Target::Flow)?;
                let parts = if matches!(where_, Position::Before) { &mut self.front } else { &mut self.back };
                if !lead.is_empty() {
                    parts.push(Part { page, chunks: lead, lead: true })
                }
                parts.push(Part { page, chunks, lead: false });
                continue;
            }
            let item = t.frames[0].item;
            let dress = ctx.box_look(item, "side story")?;
            if dress.fill.is_none()
                && dress.stroke.is_none()
                && let Some(i) = self.shares.sequence(page, b)
            {
                order += 1;
                lead.extend(self.emit(ctx, t, Target::Flow)?);
                self.put(Position::At(i), page, lead);
                continue;
            }
            self.put(where_, page, lead);
            sides += 1;
            let style = ctx.callout(item, &dress, true);
            let inner = self.emit(ctx, t, Target::Box)?;
            let mut attrs = String::new();
            if let (Some(col), Some(b)) = (self.shares.first(page), b)
                && b.width() > 0.
                && b.width() < col.b.width() * 0.7
            {
                let side = if b.center().x < col.b.center().x { "left" } else { "right" };
                attrs = format!(" wrap=\"{side}\" width={}", rounded(b.width() / col.b.width(), 100.))
            }
            if !inner.is_empty() {
                self.put(
                    where_,
                    page,
                    vec![Chunk::block(format!(":::callout{{type=\"{style}\"{attrs}}}\n{}\n:::", join(&inner)))],
                )
            }
        }
        for (n, id, sev, msg) in [
            (
                sides,
                "sideStories",
                Info,
                "Stories that stand beside the main text (or in a filled or stroked frame of their own) are boxes set at the paragraph of the main story the page geometry suggests",
            ),
            (
                heads,
                "runningHeadsOnPages",
                Loss,
                "Running heads and page numbers set on the pages, in their head or foot margins, are left out of the running text: a flowing book draws its own from its design (set it in Design → Running heads)",
            ),
            (
                order,
                "storiesInSequence",
                Info,
                "Stories set in plain frames above or below the main text on its pages are part of the running text, in reading order",
            ),
        ] {
            if n != 0 {
                ctx.rep.count(id, sev, msg, None, n)
            }
        }
        Ok(())
    }
}
