use super::{
    Writer,
    frame::{Placement, prepared, style_name, turn},
    geometry::{Guides, Space},
    input::{Frame, Item, Rectangle, Sheet, Text},
    masters::FurniturePlan,
    parts::Page,
    shapes::frame_name,
    story::Entry,
    thread::Thread,
};
use crate::{Point, Rect, Result, Stage, runtime::Job};
use std::collections::{HashMap, HashSet};

fn chain<'a>(f: &'a Frame, frames: &HashMap<&str, &'a Frame>) -> Vec<&'a Frame> {
    let mut seen = HashSet::new();
    let mut head = f;
    while let Some(prev) = head.continued_from.as_deref().and_then(|id| frames.get(id))
        && seen.insert(head.id.as_str())
    {
        head = prev;
    }
    seen.clear();
    let mut list = vec![];
    while seen.insert(head.id.as_str()) {
        list.push(head);
        let Some(next) = head.continues_to.as_deref().and_then(|id| frames.get(id)) else { break };
        head = next;
    }
    list
}
fn frame_box<'a>(page: &Sheet, f: &'a Frame, entries: &[Entry<'_>]) -> Placement<'a> {
    let vertical = if entries.is_empty() {
        f.writing_mode.as_deref().map_or(page.vertical, |m| m == "vertical-rl")
    } else {
        entries.iter().any(|e| e.text.vertical())
    };
    let mut b = f.rect;
    let mut rotate = f.rotate;
    if vertical || page.vertical {
        let mut c = b.center();
        if page.vertical && !f.placed {
            c = Point::new(page.width - c.y, c.x);
            rotate += 90.
        }
        if vertical {
            c = Point::new(c.y, -c.x);
            rotate -= 90.
        }
        b.x = c.x - b.width / 2.;
        b.y = c.y - b.height / 2.;
        rotate = turn(rotate);
    }
    Placement { name: Some(frame_name(&f.name)), rect: Some(b), rotate: Some(rotate), vertical, ..Default::default() }
}

/// A capital in a designed frame precedes the lines it spans. InDesign
/// cannot step back up to their first baseline. Start the story on that
/// line, allowing the minimum leading of 0.1 pt before the following
/// paragraph, and lower just the glyphs of the initial.
fn place_initial(entries: &mut [Entry<'_>], frame: &Frame, k: f64) {
    let [initial, body, ..] = entries else { return };
    let t = &initial.text;
    if t.role != "dropCap"
        || t.key().is_none()
        || t.key() != body.text.key()
        || t.rotate != 0.
        || t.vertical()
        || t.lines.len() != 1
    {
        return;
    }
    let Some(first) = body.text.lines.first() else { return };
    let start = first.baseline - 0.1 / k;
    let drop = t.lines[0].baseline - start;
    if drop <= 0. || start < frame.rect.y {
        return;
    }
    let t = initial.text.to_mut();
    let line = &mut t.lines[0];
    line.baseline = start;
    for run in &mut line.runs {
        run.baseline_shift -= drop;
    }
    // A tall typeface's em box can start above the frame. The first
    // baseline offset is measured from the inset, never from that box.
    t.bbox.y = t.bbox.y.max(frame.rect.y);
}

impl Writer<'_> {
    pub(super) fn item_id(&mut self, target: Option<&super::sections::Target>) -> String {
        let frame = self.ids.next();
        if let Some(target) = target {
            let item = super::sections::Source::Frame { id: self.ids.next(), frame: frame.clone() };
            self.links.push((item, target.clone()));
        }
        frame
    }
    pub(super) fn graphic(&mut self, out: &mut String, it: &Item, index: usize) -> Result<()> {
        match it {
            Item::Text(_) => (),
            Item::Rect(r) => out.push_str(&self.rectangle(r, None)),
            Item::Rule(r) => out.push_str(&self.rule(r)),
            Item::Table(t) => out.push_str(&self.table(t, index)?),
            Item::Image(img) => self.image(out, img, index)?,
            Item::Path(path) => out.push_str(&self.path(path)?),
        }
        Ok(())
    }
    fn linked(&mut self, out: &mut String, page: &Sheet, frames: &[&Frame], members: &HashMap<&str, Vec<&Text>>) {
        let mut entries = Vec::<Entry>::new();
        let mut ranges = vec![];
        for f in frames {
            let from = entries.len();
            for &t in members.get(f.id.as_str()).into_iter().flatten() {
                let mut e = prepared(t, Some(f), page.vertical);
                // A chain is one story, with the paragraph styles of its first frame.
                e.style = Some(style_name(frames[0]));
                e.carry = from == entries.len()
                    && t.key().is_some()
                    && entries.last().is_some_and(|p| p.text.key() == t.key());
                self.chips(out, &e.text, false);
                entries.push(e);
            }
            if self.keep() && !page.vertical {
                place_initial(&mut entries[from..], f, self.k);
            }
            ranges.push(from..entries.len());
        }
        if frames.len() == 1 {
            out.push_str(&self.frame(&entries, frame_box(page, frames[0], &entries)));
        } else {
            let story = self.ids.next();
            let ids = frames.iter().map(|_| self.ids.next()).collect::<Vec<_>>();
            self.emit_story(&story, &entries, false);
            for (i, (f, range)) in frames.iter().zip(ranges).enumerate() {
                let mine = &entries[range];
                let spec = Placement {
                    id: Some(&ids[i]),
                    story: Some(&story),
                    prev: i.checked_sub(1).map(|p| ids[p].as_str()),
                    next: ids.get(i + 1).map(String::as_str),
                    ..frame_box(page, f, mine)
                };
                out.push_str(&self.frame(mine, spec));
            }
        }
        for item in &entries {
            self.chips(out, &item.text, true)
        }
    }
    /// Pages `n` and `other` lie side by side in one spread.
    fn paired(&self, pages: &[Sheet], n: usize, other: usize) -> bool {
        let recto = |n: usize| self.design.page.recto(pages[0].index + n);
        let (a, b) = (n.min(other), n.max(other));
        self.book.facing && b < pages.len() && b == a + 1 && !recto(a)
    }
    /// The items of a page, and the length of those below its frames.
    fn page_items(
        &mut self,
        pages: &[Sheet],
        n: usize,
        thread: &mut Thread<'_>,
        plan: &FurniturePlan,
    ) -> Result<(String, usize)> {
        let page = &pages[n];
        // The frame itself reaches across the spine of a spread.
        let whole = page.under.is_some() && (self.paired(pages, n, n + 1) || n > 0 && self.paired(pages, n, n - 1));
        let mut under = 0;
        self.threaded = !thread.routes[n].columns.is_empty();
        let mut placed = false;
        let mut out = String::new();
        if self.options.inline_objects
            && page
                .items
                .iter()
                .filter_map(Item::text)
                .flat_map(|t| &t.lines)
                .any(|l| l.vertical && l.runs.iter().any(|r| r.inline.as_deref().is_some_and(|i| i.kind != "chip")))
        {
            self.warn("text.vertical.inline","Inline maths, music and swatches in vertical text are written as inline objects: check how they stand in their line");
        }
        let frames = page.frames.iter().flatten().map(|f| (f.id.as_str(), f)).collect::<HashMap<_, _>>();
        let mut members = HashMap::<&str, Vec<&Text>>::new();
        let mut held = HashMap::new();
        let mut markers = HashSet::new();
        let mut previous = None;
        for (i, it) in page.items.iter().enumerate() {
            let Some(t) = it.text() else { continue };
            let marker = previous.take();
            if let Some(id) = t.frame.as_deref().filter(|id| frames.contains_key(id)) {
                members.entry(id).or_default().push(t);
            } else if t.role == "marker" {
                previous = Some((i, t))
            } else if let Some((j, p)) = marker
                && p.key() == t.key()
            {
                held.insert(i, p);
                markers.insert(j);
            }
        }
        if let Some(background) = &page.background
            && !matches!(background.trim().to_ascii_lowercase().as_str(), "#fff" | "#ffffff")
        {
            let r = Rectangle {
                rect: Rect::new(0., 0., page.width, page.height),
                fill: Some(background.clone()),
                ..Default::default()
            };
            out.push_str(&self.rectangle(&r, Some("Paper")));
        }
        let mut done = HashSet::new();
        let mut anchors = self.answer_marks(page, &thread.routes[n].taken, &plan.taken);
        for (i, it) in page.items.iter().enumerate() {
            if i.is_multiple_of(128) {
                self.cancel.check()?
            }
            if whole && page.under == Some(i) {
                under = out.len();
            }
            if plan.taken[i] || whole && page.copies.iter().any(|r| r.contains(&i)) {
                continue;
            }
            if thread.routes[n].taken[i] {
                if !placed && matches!(it, Item::Text(_)) {
                    thread.frames(self, n, &mut out);
                    placed = true
                }
                continue;
            }
            let Item::Text(t) = it else {
                self.graphic(&mut out, it, page.index)?;
                continue;
            };
            if let Some(f) = t.frame.as_deref().and_then(|id| frames.get(id)) {
                if done.contains(&f.id) {
                    continue;
                }
                let links = chain(f, &frames);
                done.extend(links.iter().map(|f| &f.id));
                self.linked(&mut out, page, &links, &members);
                continue;
            }
            if markers.contains(&i) {
                continue;
            }
            let mut item = prepared(t, None, page.vertical);
            self.edition_label(&mut item);
            if let Some(xml) = anchors.remove(&i) {
                item.anchors = xml;
            }
            item.callout = t.key().and_then(|s| thread.routes[n].callouts.get(s)).cloned();
            if let Some(h) = t.halo.as_ref().filter(|h| h.width_px > 0.)
                && let Some(paint) = self.colors.paint(&h.color)
            {
                self.halo = Some((paint.id, h.width_px * 2. * self.k, paint.overprint));
                out.push_str(&self.frame(std::slice::from_ref(&item), Placement::default()));
                self.halo = None;
            }
            self.chips(&mut out, &item.text, false);
            if let Some(marker) = held.get(&i) {
                let entries = [prepared(marker, None, page.vertical), item];
                out.push_str(&self.frame(&entries, Placement::default()));
                self.chips(&mut out, &entries[1].text, true);
            } else {
                out.push_str(&self.frame(std::slice::from_ref(&item), Placement::default()));
                self.chips(&mut out, &item.text, true);
            }
        }
        if !placed {
            thread.frames(self, n, &mut out)
        }
        Ok((out, under))
    }
    pub(super) fn pages(&mut self, pages: &[Sheet], job: &mut Job<'_>) -> Result<()> {
        let mut thread = Thread::plan(pages, &mut self.ids, !self.options.frames(), self.options.keep());
        let mut furniture = Vec::with_capacity(pages.len());
        for page in pages {
            self.cancel.check()?;
            furniture.push(FurniturePlan::new(page, self.config, thread.active(), &mut self.titles));
        }
        self.switching = self.keep()
            && !self.options.frames()
            && self.plan.is_some_and(|p| p.alternatives > 0)
            && pages.iter().enumerate().all(|(n, p)| {
                p.items.iter().enumerate().all(|(i, item)| {
                    let Some(alt) = item.text().and_then(|t| t.alternate.as_deref()) else { return true };
                    alt.shapes.is_empty() || (!thread.routes[n].taken[i] && !furniture[n].taken[i])
                })
            });
        for (n, page) in pages.iter().enumerate() {
            job.send(Stage::Export, n, Some(pages.len()))?;
            let recto = self.design.page.recto(pages[0].index + n);
            let left = self.book.facing && (self.book.right_bound == recto);
            let s = Space::new(page, left);
            self.k = s.k;
            self.space = s;
            if let Some(first) = self.book.pages.first()
                && ((s.width - first.space.width).abs() > 0.5 || (s.height - first.space.height).abs() > 0.5)
            {
                self.warn(
                    "page.size",
                    format!(
                        "Page {} has its own size; IDML pages keep it, the document setup shows the first page's",
                        n + 1
                    ),
                );
            }
            let (mut items, under) = self.page_items(pages, n, &mut thread, &furniture[n])?;
            items.push_str(&self.dies(page));
            let guides = if self.threaded { Guides::new(page, s.k) } else { Guides::default() };
            self.book.pages.push(Page {
                space: s,
                label: page.label.clone(),
                recto,
                guides,
                master: None,
                items,
                under,
            });
        }
        if thread.active() {
            self.k = self.book.pages[0].space.k;
            thread.finish(self)
        }
        self.masters(&furniture, pages)?;
        job.send(Stage::Export, pages.len(), Some(pages.len()))
    }
}
