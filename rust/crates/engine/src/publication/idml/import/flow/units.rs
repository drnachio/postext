//! Distinguish standalone designs from running stories. Frame geometry
//! determines the unit. Reading order determines which words are editable.
use super::*;
#[derive(Default)]
pub(super) struct Units<'a> {
    pub items: HashSet<*const Item>,
    pub stories: HashSet<&'a str>,
    pub pages: Vec<(isize, Vec<Chunk>)>,
    pub openers: Vec<(isize, &'a Thread<'a>, Vec<Chunk>)>,
    pub templates: Templates,
    pub headings: Vec<Value>,
    styles: HashMap<Value, String>,
    taken: HashSet<String>,
}
fn source<'a>(ctx: &Context<'a>, item: &Item) -> Option<&'a Thread<'a>> {
    story(item).and_then(|id| ctx.plan.thread(id))
}
fn art(ctx: &mut Context<'_>, items: &[Leaf<'_>], only_graphics: bool, place: &str) -> Result<bool> {
    for leaf in items {
        if only_graphics && source(ctx, leaf.item).is_some() {
            continue;
        }
        if leaf.item.graphic.is_some() {
            return Ok(true);
        }
        let look = ctx.box_look(leaf.item, place)?;
        if look.fill.is_some() || look.stroke.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}
impl<'a> Flow<'a> {
    pub fn standalone(&mut self, ctx: &mut Context<'a>, leaves: &[Leaf<'a>]) -> Result<Units<'a>> {
        let mut units =
            Units { taken: ctx.looks.all.iter().filter_map(|l| l.id.clone()).collect(), ..Default::default() };
        let mut by_page = HashMap::<_, Vec<_>>::new();
        for &leaf in leaves {
            by_page.entry(leaf.page.index).or_default().push(leaf)
        }
        let mut running = HashMap::<_, Vec<_>>::new();
        for t in &ctx.plan.stories {
            checkpoint(ctx.cancel)?;
            let n = t.plain_text().trim().encode_utf16().count();
            if n < 200 && !self.main_is(t) {
                continue;
            }
            let mut seen = HashSet::new();
            for frame in &t.frames {
                if seen.insert(frame.page_index) {
                    running.entry(frame.page_index).or_default().push((t, n))
                }
            }
        }
        let mut composed = Vec::new();
        let mut openers = Vec::new();
        for page in ctx.doc.layout.pages() {
            checkpoint(ctx.cancel)?;
            let p = page.index;
            let Some(mut mine) = by_page.remove(&p) else { continue };
            mine.retain(|l| !units.items.contains(&from_ref(l.item)));
            if mine.is_empty()
                || mine.iter().any(|l| l.item.text_paths.iter().any(|path| ctx.plan.thread(&path.story).is_some()))
            {
                continue;
            }
            let here = running.get(&p).map(Vec::as_slice).unwrap_or_default();
            if here.is_empty() {
                if self.cover(ctx, &mut units, page, &mine)? {
                    composed.push(&page.name)
                }
                continue;
            }
            let body = here.iter().find(|(t, _)| self.main_is(t)).or_else(|| {
                here.iter()
                    .filter(|(t, _)| t.frames.first().is_some_and(|f| f.page_index == p))
                    .min_by_key(|(_, n)| std::cmp::Reverse(*n))
            });
            if let Some(&(t, _)) = body
                && self.opener(ctx, &mut units, page, &mine, t)?
            {
                openers.push(&page.name)
            }
        }
        for (pages, id, msg) in [
            (
                composed,
                "composedPagesInFlow",
                "Pages with no running text whose frames read together (a cover, a title page, a divider) are set as composed pages of the flowing book: each frame where InDesign has it, the shapes and pictures under them",
            ),
            (
                openers,
                "openerDesigns",
                "The frames above the running text of an opener page (its title, a kicker, a band, a tab) are drawn by the design of a heading that opens the page; the words of the frames other than the title travel as attributes of the heading",
            ),
        ] {
            if !pages.is_empty() {
                let names = pages.iter().take(8).map(|p| format!("page {p}")).collect::<Vec<_>>().join(", ");
                ctx.rep.count(id, Info, msg, Some(&names), pages.len())
            }
        }
        Ok(units)
    }
    fn skip(&self, ctx: &Context<'a>, units: &Units<'a>, thread: &Thread<'_>, page: isize) -> bool {
        self.main_is(thread)
            || units.stories.contains(thread.story.id.as_str())
            || Generated::kind(ctx.doc, thread).is_some()
            || thread.frames.is_empty()
            || thread.frames.iter().any(|f| f.page_index != page)
    }
    fn cover(
        &mut self,
        ctx: &mut Context<'a>,
        units: &mut Units<'a>,
        page: &'a Page,
        mine: &[Leaf<'a>],
    ) -> Result<bool> {
        let mut texts = Vec::new();
        for leaf in mine {
            let Some(t) = source(ctx, leaf.item) else { continue };
            if self.skip(ctx, units, t, page.index) || leaf.sized().is_none() {
                return Ok(false);
            }
            texts.push(t.story.id.as_str());
        }
        if texts.is_empty() {
            return Ok(false);
        }
        let art = art(ctx, mine, true, &format!("page {}", page.name))?;
        if texts.len() < 2 && !art {
            return Ok(false);
        }
        units.items.extend(mine.iter().map(|l| from_ref(l.item)));
        units.stories.extend(texts);
        let chunks = units.templates.cover(ctx, page, mine)?;
        if let Some(anchor) = ctx.page_anchor.get(page.id.as_str())
            && chunks.iter().any(|c| c.text.contains(&format!("{{#{anchor}}}")))
        {
            self.used.insert(anchor.clone());
        }
        units.pages.push((page.index, chunks));
        Ok(true)
    }
    fn opener(
        &self,
        ctx: &mut Context<'a>,
        units: &mut Units<'a>,
        page: &'a Page,
        mine: &[Leaf<'a>],
        body: &'a Thread<'a>,
    ) -> Result<bool> {
        let p = page.index;
        let mut top = f64::INFINITY;
        let mut bframes = HashMap::new();
        for f in &body.frames {
            if f.page_index == p
                && let Some(b) = f.bounds
            {
                top = top.min(b.top);
                bframes.insert(from_ref(f.item), b);
            }
        }
        if bframes.is_empty() {
            return Ok(false);
        }
        let unit = mine
            .iter()
            .copied()
            .filter(|l| {
                !bframes.contains_key(&from_ref(l.item))
                    && l.b.top < top - 1.
                    && (l.b.bottom <= top + 2.
                        || bframes.values().all(|b| b.right.min(l.b.right) - b.left.max(l.b.left) <= 1.))
            })
            .collect::<Vec<_>>();
        let texts = unit.iter().filter_map(|l| source(ctx, l.item).map(|t| (l, t))).collect::<Vec<_>>();
        let place = &format!("page {}", page.name);
        if texts.is_empty() || !art(ctx, &unit, false, place)? {
            return Ok(false);
        }
        if texts.iter().any(|&(_, t)| std::ptr::eq(t, body) || self.skip(ctx, units, t, p)) {
            return Ok(false);
        }
        let order = reading_order(&texts, |(l, _)| (l.b, l.z, None));
        let mut title = None;
        let mut best = (u8::MAX, 0.);
        for i in order {
            let (leaf, t) = texts[i];
            let Some(first) = t.paragraphs.iter().find(|p| !own_text(p).trim().is_empty()) else { continue };
            let idx = ctx.looks.ensure(first);
            let l = &ctx.looks.all[idx];
            if let Role::Heading(level) = l.role
                && (level < best.0 || level == best.0 && l.cf.point_size > best.1)
            {
                title = Some((leaf, t));
                best = (level, l.cf.point_size);
            }
        }
        let Some((leaf, t)) = title else { return Ok(false) };
        let mut env = BlockEnv { heading_attrs: self.attrs.clone(), page_name: Some(&page.name), ..Default::default() };
        let mut chunks = ctx.blocks(&t.paragraphs, &mut env)?;
        let Some(heading) = chunks.first_mut().filter(|c| c.kind == Kind::Heading) else { return Ok(false) };
        let mut elements = Vec::new();
        let mut words = Words::new();
        let mut n = 0;
        for l in &unit {
            units.items.insert(from_ref(l.item));
            let own = std::ptr::eq(l, leaf);
            let id = if own {
                "title".into()
            } else {
                n += 1;
                format!("u{n}")
            };
            let mut scratch = Words::new();
            ctx.master(
                l.item,
                Element::new(l.to_page, id, place),
                if own { &mut scratch } else { &mut words },
                &mut elements,
            )?;
        }
        if let Some(v) = elements.iter_mut().find(|v| v["kind"] == "text" && v["id"] == "title-text") {
            v["content"] = json!("{titleText}")
        }
        let room = top - page.margins.top;
        let mut design = json!({"span":"page","breakBefore":{"enabled":true},"marginTop":pt(0.),"marginBottom":pt(0.),"snapToGrid":false,"advancedDesign":{"enabled":true,"slot":{}}});
        design["advancedDesign"]["slot"]["elements"] = Value::Array(elements);
        if room > 0. {
            design["advancedDesign"]["minHeight"] = pt(room)
        }
        if let Some(parity) = ctx.parity(page) {
            design["breakBefore"]["parity"] = json!(parity)
        }
        let id = if let Some(id) = units.styles.get(&design) {
            id.clone()
        } else {
            let mut id = "opener".to_owned();
            let mut k = 2;
            while !units.taken.insert(id.clone()) {
                id = format!("opener-{k}");
                k += 1
            }
            units.styles.insert(design.clone(), id.clone());
            design["id"] = json!(id);
            design["name"] = json!(format!("Opener (page {})", page.name));
            units.headings.push(design);
            id
        };
        heading.text = restyle(&heading.text, &id, words);
        chunks.extend(env.pending.notes.into_iter().map(Chunk::block));
        for (_, t) in texts {
            if units.stories.insert(&t.story.id) {
                ctx.counts.stories += 1
            }
        }
        units.openers.push((p, body, chunks));
        Ok(true)
    }
}
fn restyle(text: &str, id: &str, words: Words) -> String {
    let (main, params) = text
        .strip_suffix('}')
        .and_then(|s| s.rsplit_once(" {"))
        .filter(|(_, s)| !s.contains(['{', '}']))
        .unwrap_or((text, ""));
    let mut attrs = vec![format!("style=\"{id}\"")];
    let mut quoted = false;
    for attr in params.split(|c: char| {
        if c == '"' {
            quoted = !quoted
        }
        c.is_whitespace() && !quoted
    }) {
        if !attr.is_empty() && !attr.starts_with("style=") {
            attrs.push(attr.to_owned())
        }
    }
    attrs.extend(words.into_iter().map(|(k, v)| format!("{k}=\"{v}\"")));
    format!("{main} {{{}}}", attrs.join(" "))
}
