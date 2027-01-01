//! Plan linked text frames once. Frame neighbors and item membership
//! are addressed by index even in books with thousands of pages.
use super::{
    Ids, Writer,
    conditions::Mark,
    frame::{LABEL_SLOT, Placement},
    geometry::inside,
    input::{Item, Rectangle, Sheet, Text},
    markup::N,
    runs::NO_CHARACTER,
    story::{Entry, label, story},
};
use crate::Rect;
use std::{collections::HashMap, fmt::Write, ops::Range};

pub(super) fn callouts(page: &Sheet) -> HashMap<String, String> {
    let blocks = page.columns.iter().flat_map(|c| &c.blocks).chain(&page.floats);
    let mut names = HashMap::new();
    for b in blocks.clone() {
        if b.kind == "callout"
            && let Some(id) = b.callout_path.last().copied().or(b.container_id)
            && let Some(style) = &b.style_id
        {
            names.insert(id, style);
        }
    }
    let mut map = HashMap::new();
    if !names.is_empty() {
        for b in blocks {
            if let Some(id) = b.callout_path.last().copied().or(b.container_id)
                && let Some(style) = names.get(&id)
            {
                let key = if let Some(n) = &b.footnote_note {
                    format!("fn{n}")
                } else if let Some(n) = b.content_index {
                    format!("b{n}")
                } else {
                    b.id.clone()
                };
                map.insert(key, (*style).clone());
            }
        }
    }
    map
}
struct Column {
    id: String,
    rect: Rect,
    items: Range<usize>,
    forced: bool,
}
struct Anchor<'a> {
    rect: Rect,
    background: Option<&'a Rectangle>,
    column: usize,
    items: Vec<&'a Text>,
    host: usize,
    /// The condition of every word in this frame, if there is one.
    condition: Option<&'a Mark>,
}
impl<'a> Anchor<'a> {
    fn common(items: &[&'a Text]) -> Option<&'a Mark> {
        let mut runs = items.iter().flat_map(|t| &t.lines).flat_map(|l| &l.runs).filter(|r| !r.text.trim().is_empty());
        let mark = runs.clone().next()?.cuts.first()?.mark.as_deref()?;
        runs.all(|r| !r.cuts.is_empty() && r.cuts.iter().all(|c| c.mark.as_deref() == Some(mark))).then_some(mark)
    }
    fn append(&self, out: &mut String, xml: &str) {
        object(self.condition, out, xml);
    }
}

pub(super) fn object(condition: Option<&Mark>, out: &mut String, xml: &str) {
    let hidden = condition.is_some_and(|c| c.hidden);
    if hidden {
        out.push_str("<HiddenText>");
    }
    write!(out, r#"<CharacterStyleRange AppliedCharacterStyle="{NO_CHARACTER}""#).expect("String writer");
    if let Some(c) = condition {
        c.attr(out);
    }
    out.push('>');
    out.push_str(xml);
    out.push_str("</CharacterStyleRange>");
    if hidden {
        out.push_str("</HiddenText>");
    }
}

pub(super) fn setting(above: bool, x: f64, y: f64, k: f64) -> String {
    let mode = if above { "AboveLine" } else { "Anchored" };
    let align = if above { "LeftAlign" } else { "CenterAlign" };
    format!(
        r#"<AnchoredObjectSetting AnchoredPosition="{mode}" SpineRelative="false" LockPosition="false" PinPosition="{above}" AnchorPoint="TopLeftAnchor" HorizontalAlignment="{align}" HorizontalReferencePoint="ColumnEdge" VerticalAlignment="TopAlign" VerticalReferencePoint="LineBaseline" AnchorXoffset="{}" AnchorYoffset="{}" AnchorSpaceAbove="0"/>"#,
        N(x * k),
        N(y * k)
    )
}

#[derive(Default)]
pub(super) struct Route<'a> {
    pub taken: Vec<bool>,
    pub columns: Range<usize>,
    pub callouts: HashMap<String, String>,
    anchors: Vec<Anchor<'a>>,
}
pub(super) struct Thread<'a> {
    pub routes: Vec<Route<'a>>,
    frames: Vec<Column>,
    entries: Vec<Entry<'a>>,
    story: Option<String>,
    first: usize,
    first_anchor: Option<usize>,
}
fn eligible(t: &Text) -> bool {
    t.frame.is_none() && t.rotate == 0. && t.halo.is_none() && !t.lines.is_empty()
}

impl<'a> Thread<'a> {
    pub fn plan(pages: &'a [Sheet], ids: &mut Ids, enabled: bool, keep: bool) -> Self {
        let mut frames = Vec::<Column>::new();
        let mut entries = Vec::<Entry>::new();
        let mut routes = Vec::with_capacity(pages.len());
        let mut first = 0;
        for (page_index, page) in pages.iter().enumerate() {
            let mut route =
                Route { taken: vec![false; page.items.len()], callouts: callouts(page), ..Default::default() };
            if enabled && !page.vertical && !page.rtl && page.frames.is_none() {
                let mut columns =
                    page.columns.iter().filter(|c| c.kind != "side").map(|c| (c, Vec::new())).collect::<Vec<_>>();
                for (n, item) in page.items.iter().enumerate() {
                    let Some(t) = item.text().filter(|t| eligible(t)) else { continue };
                    let Some(clip) = t.clip else { continue };
                    if !matches!(t.role.as_str(), "body" | "heading" | "list" | "quote" | "code" | "marker")
                        || t.key().is_some_and(|k| route.callouts.contains_key(k))
                    {
                        continue;
                    }
                    let p = clip.center();
                    if let Some((_, items)) = columns.iter_mut().find(|(c, _)| {
                        p.x >= c.bbox.x && p.x <= c.bbox.right() && p.y >= c.bbox.y - 1. && p.y <= c.bbox.bottom() + 1.
                    }) {
                        items.push(t);
                        route.taken[n] = true;
                    }
                }
                let begin = frames.len();
                for (c, items) in columns {
                    if items.is_empty() {
                        continue;
                    }
                    if frames.is_empty() {
                        first = page_index
                    }
                    let id = ids.next();
                    let from = entries.len();
                    for t in items {
                        let mut e = Entry::new(t);
                        e.frame = id.clone();
                        if entries.len() == from
                            && let Some(previous) = entries.last()
                        {
                            e.carry = t.role != "marker" && t.key().is_some() && t.key() == previous.text.key();
                            e.forced = !e.carry && frames.last().is_some_and(|f| f.forced);
                        }
                        entries.push(e);
                    }
                    frames.push(Column { id, rect: c.bbox, items: from..entries.len(), forced: c.forced_break })
                }
                route.columns = begin..frames.len();
            }
            routes.push(route);
        }
        let story = (!frames.is_empty()).then(|| ids.next());
        let mut out = Self { routes, frames, entries, story, first, first_anchor: None };
        for (page, r) in pages.iter().zip(&mut out.routes) {
            if !r.columns.is_empty() {
                r.find_anchors(page, &out.frames, &out.entries, keep)
            }
        }
        out
    }
    pub fn active(&self) -> bool {
        self.story.is_some()
    }
    pub fn frames(&mut self, w: &mut Writer<'_>, page: usize, out: &mut String) {
        let Some(story) = &self.story else { return };
        let r = &self.routes[page];
        for i in r.columns.clone() {
            let f = &self.frames[i];
            let spec = Placement {
                name: Some("Text"),
                rect: Some(f.rect),
                id: Some(&f.id),
                story: Some(story),
                prev: i.checked_sub(1).map(|p| self.frames[p].id.as_str()),
                next: self.frames.get(i + 1).map(|n| n.id.as_str()),
                first: i == 0,
                thread: true,
                ..Default::default()
            };
            out.push_str(&w.frame(&self.entries[f.items.clone()], spec));
        }
        for a in &r.anchors {
            let host = &mut self.entries[a.host];
            // With measured lines the distance to this paragraph already
            // includes any intervening figures and boxes. An AboveLine
            // object would move below the entire gap. Leave reflow and a
            // box attached across a column boundary to the composer.
            let col = &self.frames[a.column];
            let above = a.background.is_some() && !(w.keep() && col.items.contains(&a.host));
            let paint = a.background.map(|rect| w.rect_paint(rect).0);
            let (x, y) = if above {
                host.anchor_height += a.rect.height;
                (a.rect.x - col.rect.x, 0.)
            } else {
                (a.rect.x - col.rect.center().x, a.rect.y - host.text.lines[0].baseline)
            };
            let anchor = setting(above, x, y, w.k);
            if a.items.is_empty()
                && let Some(rect) = a.background
            {
                let mut xml = w.rectangle(rect, None);
                if let Some(end) = xml.strip_suffix("</Rectangle>") {
                    xml.insert_str(end.len(), &anchor);
                    a.append(&mut host.anchors, &xml);
                }
                continue;
            }
            let entries = a
                .items
                .iter()
                .map(|t| {
                    let mut e = Entry::new(t);
                    e.callout = t.key().and_then(|k| r.callouts.get(k)).cloned();
                    e
                })
                .collect::<Vec<_>>();
            let spec = Placement {
                name: Some("Box"),
                rect: Some(a.rect),
                paint: paint.as_deref(),
                anchor: Some(&anchor),
                ..Default::default()
            };
            self.first_anchor.get_or_insert(w.book.stories.len());
            let xml = w.frame(&entries, spec);
            if !above
                && a.condition.is_none()
                && a.background.is_some()
                && let [text] = a.items.as_slice()
                && let Some(alt) = w.alternative(text)
                && let Some(rect) = &alt.background
            {
                object(Some(&alt.marks[0]), &mut host.anchors, &xml);
                let mut other = Entry::new(&alt.text);
                other.callout = entries[0].callout.clone();
                let paint = w.rect_paint(rect).0;
                let anchor =
                    setting(false, rect.rect.x - col.rect.center().x, rect.rect.y - host.text.lines[0].baseline, w.k);
                let replacement = w.frame(
                    &[other],
                    Placement {
                        name: Some("Box"),
                        rect: Some(rect.rect),
                        paint: Some(&paint),
                        anchor: Some(&anchor),
                        ..Default::default()
                    },
                );
                object(Some(&alt.marks[1]), &mut host.anchors, &replacement);
                w.paired.insert(alt.id);
            } else {
                a.append(&mut host.anchors, &xml);
            }
        }
    }
    pub fn finish(self, w: &mut Writer<'_>) {
        let Some(id) = self.story else { return };
        w.joins = Some(String::new());
        let paragraphs = w.paragraphs(&self.entries, false);
        let codes = w.joins.take().unwrap_or_default();
        if w.styles.ready {
            // InDesign loads the parts in design map order. Until the host
            // creates its anchored frames, it discards their stories (#2826).
            let at = self.first_anchor.unwrap_or(w.book.stories.len());
            w.book.stories.insert(at, story(&id, &paragraphs, false, false));
            // The first frame can share a page with several MiB of
            // embedded art. Only the deferred story label changes.
            let items = &mut w.book.pages[self.first].items;
            if let Some(at) = items.find(LABEL_SLOT) {
                items.replace_range(at..at + LABEL_SLOT.len(), &label(w.options.keep(), &codes));
            }
        }
    }
}
impl<'a> Route<'a> {
    fn collect(&mut self, page: &'a Sheet, rect: Rect) -> Vec<&'a Text> {
        let mut texts = vec![];
        for (i, it) in page.items.iter().enumerate() {
            if !self.taken[i]
                && let Some(t) = it.text().filter(|t| eligible(t))
                && inside(rect, t.bbox.center())
            {
                self.taken[i] = true;
                texts.push(t)
            }
        }
        texts
    }
    /// The fill of a label drawn on another panel must travel behind
    /// its own words. Left on the spread it covers the anchored text.
    fn nested(&mut self, n: usize, r: &'a Rectangle, i: usize, frames: &[Column]) {
        let parent = &mut self.anchors[n];
        let (column, host) = (parent.column, parent.host);
        if !frames[column].items.contains(&host)
            || r.link.is_some()
            || r.frame.is_some()
            || r.rect.x < parent.rect.x - 0.5
            || r.rect.right() > parent.rect.right() + 0.5
            || r.rect.y < parent.rect.y - 0.5
            || r.rect.bottom() > parent.rect.bottom() + 0.5
        {
            return;
        }
        let belongs = |t: &&Text| inside(r.rect, t.bbox.center());
        let items: Vec<_> = parent.items.iter().copied().filter(belongs).collect();
        let condition = if items.is_empty() {
            // Keep the side rule of a conditional box with that box.
            if parent.condition.is_none() || r.fill.is_none() || r.rect.width >= parent.rect.width * 0.1 {
                return;
            }
            parent.condition
        } else {
            if r.paint.is_none() || items.len() == parent.items.len() {
                return;
            }
            parent.items.retain(|t| !belongs(t));
            parent.condition = Anchor::common(&parent.items);
            Anchor::common(&items)
        };
        self.taken[i] = true;
        self.anchors.push(Anchor { rect: r.rect, background: Some(r), column, host, items, condition });
    }
    fn find_anchors(&mut self, page: &'a Sheet, frames: &[Column], entries: &[Entry<'_>], keep: bool) {
        for (i, it) in page.items.iter().enumerate() {
            let Item::Rect(r) = it else { continue };
            if r.rotate != 0. {
                continue;
            }
            if let Some(n) = self.anchors.iter().rposition(|a| inside(a.rect, r.rect.center())) {
                if keep {
                    self.nested(n, r, i, frames);
                }
                continue;
            }
            if r.paint.is_none() {
                continue;
            }
            let Some(frame) = self
                .columns
                .clone()
                .find(|&n| inside(frames[n].rect, r.rect.center()) && r.rect.width <= frames[n].rect.width + 1.)
            else {
                continue;
            };
            let f = &frames[frame];
            let host = f
                .items
                .clone()
                .find(|&n| entries[n].text.bbox.y >= r.rect.bottom() - 1.)
                .or_else(|| frames.get(frame + 1).map(|f| f.items.start));
            if let Some(host) = host {
                let items = self.collect(page, r.rect);
                if items.is_empty() {
                    continue;
                }
                let condition = Anchor::common(&items);
                self.taken[i] = true;
                self.anchors.push(Anchor { rect: r.rect, background: Some(r), column: frame, items, host, condition });
            }
        }
        for b in &page.floats {
            if b.kind != "callout" || b.hidden || b.callout_path.len() > 1 || b.style_id.is_none() {
                continue;
            }
            if !page.columns.iter().any(|c| c.kind == "side" && inside(c.bbox, b.bbox.center())) {
                continue;
            }
            let outer = b.callout_path.first().copied().or(b.container_id);
            let Some(after) = page
                .floats
                .iter()
                .filter(|f| outer.is_some() && f.callout_path.first().copied().or(f.container_id) == outer)
                .filter_map(|f| f.content_index)
                .chain(b.content_index)
                .max()
            else {
                continue;
            };
            let on = self.columns.clone().flat_map(|i| frames[i].items.clone().map(move |j| (i, j)));
            let Some((i, host)) = on
                .clone()
                .find(|&(_, j)| {
                    entries[j]
                        .text
                        .key()
                        .and_then(|s| s.strip_prefix('b')?.parse::<usize>().ok())
                        .is_some_and(|n| n > after)
                })
                .or_else(|| on.clone().find(|&(_, j)| entries[j].text.bbox.y + 1. >= b.bbox.y))
                .or_else(|| on.into_iter().next_back())
            else {
                continue;
            };
            let items = self.collect(page, b.bbox);
            if !items.is_empty() {
                self.anchors.push(Anchor {
                    rect: b.bbox,
                    background: None,
                    column: i,
                    condition: Anchor::common(&items),
                    items,
                    host,
                })
            }
        }
    }
}
