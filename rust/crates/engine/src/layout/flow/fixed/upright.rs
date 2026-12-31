//! What stands upright in the vertical text of a frame. It goes across the
//! lines, and is as wide as the room that the frame has left there.
use super::{Content, Format, Item, Job, Prepared, Trials, fit::Cursor, remake::Limit};
use crate::{
    BlockId, Result,
    layout::{Display, inset::Frame, objects},
};
use std::sync::Arc;

/// Two widths that are this close are the same.
const SAME: f64 = 1e-6;

fn standing(d: &Display) -> bool {
    matches!(d.frame, Some(objects::Frame::Upright { .. }))
}

/// The room that each upright object of a box takes across its lines, by its
/// row, from the row `from` on.
fn stood(frame: &Frame, from: usize) -> Vec<(usize, f64)> {
    let (mut out, mut row) = (vec![], from);
    for piece in frame.pieces((from..frame.rows()).into()) {
        let lines = piece.rows.lines();
        match &piece.item.content {
            Content::Display(d) if standing(d) => out.push((row, d.depth)),
            Content::Inset(inner) => {
                out.extend(stood(inner, lines.start).iter().map(|&(n, w)| (row + n - lines.start, w)))
            }
            _ => (),
        }
        row += lines.len();
    }
    out
}

/// The same for a block of a story: one object, or a box with some.
fn objects(item: &Item, from: usize) -> Vec<(usize, f64)> {
    match &item.content {
        Content::Display(d) if standing(d) => vec![(0, d.depth)],
        Content::Inset(frame) if !frame.grouped() => stood(frame, from),
        _ => vec![],
    }
}

/// Whether something of a block stands upright, also in a group of columns.
pub(super) fn upright(item: &Item) -> bool {
    match &item.content {
        Content::Display(d) => standing(d),
        Content::Inset(frame) => frame.items().any(upright),
        _ => false,
    }
}

/// Whether the rest of a story has nothing else than pictures and tables that
/// stand upright, each by itself.
pub(super) fn only_objects(items: &[Item], from: Cursor) -> bool {
    let alone = |item: &Item| matches!(&item.content, Content::Display(d) if standing(d));
    items[from.item.min(items.len())..].iter().all(|item| super::fit::count(item) == 0 || alone(item))
}

/// Whether what stands upright in the rest of a story leaves room for the mark
/// at the foot when a frame of the chain takes nothing: in columns, and when
/// the first of it is in a group of them. In one column 1.x prints the rest
/// past the foot.
pub(super) fn makes_way(chain: &[&Format], items: &[Item], from: Cursor) -> bool {
    let rest = &items[from.item.min(items.len())..];
    let columns = chain.iter().any(|f| f.body.writing.vertical() && f.count > 1);
    let first = rest.iter().find(|item| upright(item));
    first.is_some_and(|item| columns || matches!(&item.content, Content::Inset(frame) if frame.is_group()))
}

/// The room of a frame for what stands upright in it.
#[derive(Clone, Copy)]
pub(super) struct Room {
    /// Across the lines, without the title and the mark at the head.
    pub whole: f64,
    /// How deep the mark at the head is.
    pub mark: f64,
    /// The room that is kept for the mark at the foot.
    pub foot: f64,
    /// Whether the story can go on in another frame.
    pub goes: bool,
    /// Whether one of the frames after it is deeper than this one, so a box
    /// that is too deep here goes on to it as it is.
    pub deeper: bool,
    /// Whether the story comes from another frame, or from another size of its
    /// text, so what was made smaller there can take more room here.
    pub fresh: bool,
    /// Whether this only looks for the height of a turned frame.
    pub search: bool,
}

impl Format {
    /// The room across the lines of a frame, or of one as deep as `area` when
    /// it takes the height of its text.
    pub(super) fn across(&self, area: f64, scale: f64) -> f64 {
        let depth = self.max_depth.unwrap_or(area - self.padding.top - self.padding.bottom);
        depth / scale - self.title_depth()
    }
    /// The same in the rectangle that the frame has on its page.
    pub(super) fn left(&self, r: crate::Rect, area: f64, scale: f64) -> f64 {
        if self.max_depth.is_none() {
            return self.across(area, scale);
        }
        self.held(r, scale)
    }
    /// The room across the lines in a rectangle, also in one that ends at the
    /// foot of the page.
    fn held(&self, r: crate::Rect, scale: f64) -> f64 {
        self.body.writing.depth(self.column_at(r, 0, scale))
    }
    /// Whether it is as deep as its text, up to the end of its place.
    fn open(&self) -> bool {
        self.body.writing.vertical() && self.max_depth.is_none()
    }
    /// The room of a frame whose content is `natural` deep. One that takes the
    /// height of its text has that of the page area, as in 1.x, and when its
    /// box ends before its text, what the box has.
    pub(super) fn limited(&self, r: crate::Rect, area: f64, scale: f64, natural: f64) -> f64 {
        if self.open() && passes(natural, self.body.writing.depth(r)) {
            return self.held(r, scale);
        }
        self.left(r, area, scale)
    }
}

/// Whether a text is too deep for a box.
fn passes(natural: f64, depth: f64) -> bool {
    natural - depth > 0.5
}

/// The most that a frame can take across its lines at its place on a page. The
/// other frames count without their text, which is not known for every page.
fn reach(
    (page, design): (&crate::PageStyle, &crate::composed::Template),
    formats: &[Format],
    (at, em): (usize, f64),
    k: usize,
) -> f64 {
    let area = page.writing.depth(page.content_area(at));
    let format = &formats[k];
    if !format.open() {
        return format.across(area, 1.);
    }
    let mut heights = vec![0.; formats.len()];
    heights[k] = area;
    let sizing = super::groups::Sizing { heights, ..Default::default() };
    let r = super::design::boxes(page, design, at, em, &sizing).rects[k];
    format.across(format.body.writing.depth(r), 1.)
}

/// The most that each object of a box can take, from the row `from` on: what
/// leaves room for the edges of the box in an empty frame, and at least a
/// `line`. 1.x has no such limit, and prints a deeper object past the foot of
/// every frame.
fn limit(frame: &Frame, from: usize, whole: f64, line: f64) -> f64 {
    let left = stood(frame, from).into_iter().map(|(row, w)| whole - (frame.depth(row..row + 1) - w));
    left.fold(f64::INFINITY, f64::min).max(line)
}

/// The room of an object that stands `y` below the head of its columns when
/// they are not cut yet. As in 1.x it is what is left of the frame, whose
/// title, mark and padding at the head count as room, but it is never deeper than a
/// column. The search of a height counts it as deep as 1.x does: with the limit
/// of a column every height would do. 1.x makes one that stands lower 1 px
/// wide. It is in one of the next columns, and has what is left there, also by
/// the `rest` of the story when it ends in the frame. One that opens the first
/// column and has less than a line there is for a deeper frame, when the story
/// comes to one.
/// Says also whether it stands in one of the next columns.
fn in_columns(room: Room, head: f64, y: f64, (below, rest): (f64, f64), line: f64, count: usize) -> (f64, bool) {
    let whole = room.whole;
    let left = whole + head - y - below;
    if left > 1. {
        let left = match room {
            Room { search: true, .. } => left,
            // Too deep for this frame, so it goes on.
            Room { deeper: true, .. } if left < line && y <= 0. => whole + line,
            _ => left.min(whole),
        };
        return (left, false);
    }
    let spare = |left: f64| if left - rest >= line { left - rest } else { left };
    let left = spare(whole - y % whole.max(1.) - below);
    if left >= line {
        return (left, true);
    }
    // It opens the next column. The last one holds the rest of the story too.
    let last = (y / whole.max(1.)) as usize + 2 >= count;
    let left = whole - below - rest;
    (if last && rest > 0. && left >= line { left } else { whole.max(line) }, true)
}

/// Objects of a story, or of a group in it, that stand in a later column of a
/// frame, where 1.x would make them 1 px wide.
struct Later {
    at: Cursor,
    ids: Vec<BlockId>,
    /// The room of each object of the group.
    rooms: Option<super::design::Rooms>,
}

/// How deep an object of a block stands.
fn stands(item: &Item, id: BlockId) -> Option<f64> {
    match &item.content {
        Content::Display(d) => (item.id == id).then_some(d.depth),
        Content::Inset(frame) => frame.items().find_map(|child| stands(child, id)),
        _ => None,
    }
}

/// Whether an object that stands upright has less than a line of room.
fn thin(item: &Item) -> bool {
    match &item.content {
        Content::Display(d) => standing(d) && d.depth < item.style.text.leading,
        Content::Inset(frame) => frame.items().any(thin),
        _ => false,
    }
}

/// The most that each of several objects can take so that all of them are no
/// deeper than `room`, when some are smaller than the others.
fn share(mut depths: Vec<f64>, room: f64) -> f64 {
    depths.sort_by(f64::total_cmp);
    let (mut left, mut n) = (room, depths.len() as f64);
    for depth in depths {
        if depth * n >= left {
            break;
        }
        (left, n) = (left - depth, n - 1.);
    }
    left / n.max(1.)
}

impl Trials<'_, '_> {
    /// Whether the story of a frame of vertical text can still come to one
    /// that is deeper: a later one of its chain or, if it may leave the page
    /// from here, one of the chain that takes it on the next.
    pub(super) fn deeper(&mut self, input: &Prepared, k: usize, away: bool, job: &Job<'_>) -> Result<bool> {
        if !input.formats[k].body.writing.vertical() {
            return Ok(false);
        }
        self.deeper_than(input, k, self.reach(input, k), away, job)
    }

    fn reach(&self, input: &Prepared, k: usize) -> f64 {
        let em = self.plan.styles.body.text.size;
        reach((&input.page, &input.plan.template), &input.formats, (input.at, em), k)
    }

    /// The same for frames that are deeper than `own`.
    fn deeper_than(&mut self, input: &Prepared, k: usize, own: f64, away: bool, job: &Job<'_>) -> Result<bool> {
        let design = &input.plan.template;
        let own = own + SAME;
        let name = |k: usize| design.frames()[k]["name"].as_str().unwrap_or_default();
        let em = self.plan.styles.body.text.size;
        let more = |k: usize| reach((&input.page, design), &input.formats, (input.at, em), k) > own;
        let chain = design.chain(name(k));
        if chain.iter().any(|&k| more(k)) {
            return Ok(true);
        }
        let Some(&tail) = chain.last().filter(|_| away) else { return Ok(false) };
        let rule = design.frames()[tail]["overflow"]["continueIn"].as_str();
        let whole = design.containing_chain(name(k));
        let head = whole.first().map_or("", |&k| name(k));
        let (next, frame) = match rule.and_then(|rule| input.source.jump(rule)) {
            Some((target, goal)) => match self.landing(input, (&target, goal.as_deref()), (head, name(tail)), job)? {
                Some(found) => found,
                None => return Ok(whole.iter().any(|&k| more(k))),
            },
            None => {
                let id = match rule.and_then(|rule| rule.strip_prefix("template:")) {
                    Some(id) => Some(id),
                    None if rule == Some("next-page") || input.formats[tail].onward => {
                        Some(design.settings()["overflowTemplate"].as_str().unwrap_or(design.id()))
                    }
                    None => None,
                };
                let Some(id) = id else { return Ok(false) };
                if id == design.id() {
                    return Ok(whole.iter().any(|&k| more(k)));
                }
                let Some(next) = self.plan.styles.templates().shared(id, crate::composed::Side::Base) else {
                    return Ok(false);
                };
                let flow = next.frames().iter().position(|f| f["flow"] == true);
                let first = next.frame_index(head).or(flow).or_else(|| next.frame_index(name(tail)));
                (next.clone(), first.unwrap_or(0))
            }
        };
        let (page, formats) = Prepared::design(self.plan.styles, &next, input.at + 1, std::iter::empty(), |_| None)?;
        let first = next.frames().get(frame).and_then(|f| f["name"].as_str()).unwrap_or_default();
        Ok(next.chain(first).iter().any(|&k| reach((&page, &next), &formats, (input.at + 1, em), k) > own))
    }

    /// Whether a frame that takes nothing of the story that it receives sends
    /// it on, and does not print it past its foot. As in 1.x this is so in
    /// vertical text when no frame before it took anything either, and when a
    /// column break of the author follows. The next page must have a frame that
    /// is deeper than all those of its chain, so the story does not go on for
    /// ever.
    pub(super) fn passes_on(
        &mut self,
        input: &Prepared,
        k: usize,
        (story, first): (&[Item], Cursor),
        job: &Job<'_>,
    ) -> Result<bool> {
        let whole = first == Cursor::default() && input.formats[k].body.writing.vertical();
        if !whole && !super::fit::parted(story, first) {
            return Ok(false);
        }
        let name = input.plan.template.frames()[k]["name"].as_str().unwrap_or_default();
        let chain = input.plan.template.containing_chain(name);
        let deepest = chain.iter().map(|&k| self.reach(input, k)).fold(0., f64::max);
        self.deeper_than(input, k, deepest, true, job)
    }

    /// Gives the pictures and the tables of a story the room that a frame of
    /// vertical text has left where they stand, as 1.x does. One in a box
    /// takes nothing from the text around it: it was measured with the depth
    /// that it has there in 1.x.
    pub(super) fn stand(
        &mut self,
        items: &mut [Item],
        from: Cursor,
        (format, measure, scale): (&Format, f64, f64),
        room: Room,
        job: &Job<'_>,
    ) -> Result<()> {
        if !format.body.writing.vertical() {
            return Ok(());
        }
        let kept = self.facing.replace(format.facing(scale));
        let head = format.title_depth() + room.mark + format.padding.top / scale;
        let done = self
            .stand_in(items, from, (measure, format.count, head), room, job)
            .and_then(|later| self.give_way(items, from, (format, measure), (room, later), job));
        self.facing = kept;
        done
    }

    /// A text that ends in its frame is seldom divided where the objects of
    /// the later columns were given all the room. When it then goes past the
    /// foot, they give up as much as it needs, down to a third of a column.
    /// It is not done for a text whose other objects have no room at this size.
    fn give_way(
        &mut self,
        items: &mut [Item],
        from: Cursor,
        (format, measure): (&Format, f64),
        (room, mut later): (Room, Vec<Later>),
        job: &Job<'_>,
    ) -> Result<()> {
        if later.is_empty() || room.goes || room.search || items[from.item..].iter().any(thin) {
            return Ok(());
        }
        let edges = format.padding.top + format.padding.bottom + format.title_depth();
        let over = |items: &[Item]| super::fit::tail_height(items, format, from, 1.) - edges - room.whole;
        let mut before = None;
        for _ in 0..8 {
            let more = over(items);
            if more <= SAME {
                return Ok(());
            }
            let kept = before.get_or_insert_with(|| items.to_vec());
            let mut less = false;
            for Later { at, ids, rooms } in &mut later {
                let mut all = f64::INFINITY;
                for id in ids.iter() {
                    let Some(now) = stands(&items[at.item], *id) else { continue };
                    let next = (now - more).max(room.whole / 3.).min(now);
                    less |= next < now - SAME;
                    all = next;
                    if let Some(rooms) = rooms {
                        Arc::make_mut(rooms).insert(*id, next);
                    }
                }
                job.cancel.check()?;
                let limit = rooms.as_ref().map_or(Limit::All(all), |rooms| Limit::Each(rooms.clone()));
                let i = at.item;
                self.remake_in(&mut items[i..=i], Cursor { item: 0, line: at.line }, measure, limit, job)?;
            }
            if !less {
                items.clone_from_slice(kept);
                return Ok(());
            }
        }
        if let Some(before) = before.filter(|_| over(items) > SAME) {
            items.clone_from_slice(&before);
        }
        Ok(())
    }

    fn stand_in(
        &mut self,
        items: &mut [Item],
        from: Cursor,
        (measure, frame_columns, head): (f64, usize, f64),
        room: Room,
        job: &Job<'_>,
    ) -> Result<Vec<Later>> {
        use super::fit::{count, depth, remaining};
        let columns = frame_columns > 1;
        let mut later = vec![];
        for i in from.item..items.len() {
            let row = if i == from.item { from.line } else { 0 };
            if matches!(&items[i].content, Content::Inset(frame) if frame.is_group()) {
                later.extend(self.stand_group(items, Cursor { item: i, line: row }, (measure, head), room, job)?);
                continue;
            }
            let objects = objects(&items[i], row);
            let Some(widest) = objects.iter().map(|&(_, w)| w).reduce(f64::max) else { continue };
            job.cancel.check()?;
            let above = remaining(&items[..=i], from) - depth(&items[i], row..count(&items[i]));
            // It is for one of the next frames, or for the next column.
            let beyond = above >= room.whole;
            if beyond && room.goes && !columns {
                break;
            }
            let last = !items[i + 1..].iter().any(|item| item.lines() > 0);
            let line = items[i].style.text.leading;
            let left = match &items[i].content {
                Content::Inset(_) if room.deeper => f64::INFINITY,
                Content::Inset(frame) => limit(frame, row, room.whole, line),
                _ => {
                    let below = if last || room.goes && !columns { 0. } else { items[i].style.after };
                    if columns {
                        let rest = if room.goes { 0. } else { remaining(&items[i + 1..], Cursor::default()) };
                        let room = Room { deeper: false, ..room };
                        let (left, next) = in_columns(room, head, above, (below, rest), line, frame_columns);
                        if next {
                            later.push(Later {
                                at: Cursor { item: i, line: row },
                                ids: vec![items[i].id],
                                rooms: None,
                            });
                        }
                        left
                    } else {
                        (room.whole - above - below).max(1.)
                    }
                }
            };
            if left < widest - SAME || room.fresh && left > widest + SAME {
                self.remake_in(&mut items[i..=i], Cursor { item: 0, line: row }, measure, Limit::All(left), job)?;
            }
            // Several objects of one box share the last frame. They are not
            // made small for the text of the box.
            if objects.len() > 1
                && !room.deeper
                && (!room.goes
                    || columns && super::fit::story_break(items, Cursor { item: i, line: row }, items.len()).is_some())
            {
                let stood = self::objects(&items[i], row);
                let all: f64 = stood.iter().map(|&(_, w)| w).sum();
                let over = depth(&items[i], row..count(&items[i])) - room.whole;
                let each = share(stood.iter().map(|&(_, w)| w).collect(), all - over);
                if over > SAME && each >= room.whole / 3. {
                    self.remake_in(&mut items[i..=i], Cursor { item: 0, line: row }, measure, Limit::All(each), job)?;
                }
            }
        }
        Ok(later)
    }

    /// The same in a group of columns. As in 1.x, each object has the room of
    /// the frame less what comes before it in the group. What stands above
    /// the group takes nothing.
    fn stand_group(
        &mut self,
        items: &mut [Item],
        at: Cursor,
        (measure, head): (f64, f64),
        room: Room,
        job: &Job<'_>,
    ) -> Result<Option<Later>> {
        let last = !items[at.item + 1..].iter().any(|item| item.lines() > 0);
        // A frame ends after a group only when the story does, so the group stays.
        let room = Room { deeper: room.deeper && !last, ..room };
        let after = if room.goes { 0. } else { super::fit::remaining(&items[at.item + 1..], Cursor::default()) };
        let mut rooms = super::design::Rooms::default();
        let mut ids = vec![];
        loop {
            let Content::Inset(frame) = &items[at.item].content else { return Ok(None) };
            let blocks: Vec<_> = frame.galley(at.line).collect();
            let next = blocks.iter().enumerate().find_map(|(n, (item, y, _))| {
                let Content::Display(d) = &item.content else { return None };
                if !standing(d) || rooms.contains_key(&item.id) {
                    return None;
                }
                let below = if last && n + 1 == blocks.len() { 0. } else { item.style.after };
                let deep = blocks.last().map_or(0., |(_, y, depth)| y + depth) - y - d.depth - below;
                let rest = if room.goes { 0. } else { deep.max(0.) + after };
                let left = in_columns(room, head, *y, (below, rest), item.style.text.leading, usize::MAX);
                Some((item.id, left, d.depth))
            });
            let Some((id, (left, later), now)) = next else {
                return Ok((!ids.is_empty()).then_some(Later { at, ids, rooms: Some(rooms) }));
            };
            if later {
                ids.push(id);
            }
            Arc::make_mut(&mut rooms).insert(id, left);
            if (left - now).abs() > SAME {
                job.cancel.check()?;
                let each = Limit::Each(rooms.clone());
                self.remake_in(&mut items[at.item..=at.item], Cursor { item: 0, line: at.line }, measure, each, job)?;
            }
        }
    }

    /// The same again when the text is then too deep for the rectangle that a
    /// frame has at its place: one that takes the height of its text can end
    /// at the foot of the page, at its greatest height or where its group cuts
    /// it. Says whether it is so.
    pub(super) fn stand_held(
        &mut self,
        items: &mut [Item],
        from: Cursor,
        (format, measure, scale): (&Format, f64, f64),
        (r, room): (crate::Rect, Room),
        job: &Job<'_>,
    ) -> Result<bool> {
        if !format.open() || !items.get(from.item..).is_some_and(|rest| rest.iter().any(upright)) {
            return Ok(false);
        }
        let natural = super::fit::tail_height(items, format, from, scale) + (room.mark + room.foot) * scale;
        let whole = format.held(r, scale) - room.mark - room.foot;
        if whole <= 1. || !passes(natural, format.body.writing.depth(r)) {
            return Ok(false);
        }
        let room = Room { whole, fresh: true, ..room };
        self.stand(items, from, (format, measure, scale), room, job)?;
        Ok(true)
    }

    /// What stands upright in the first frame of each story of a page is as
    /// wide as the room that the frame has at its place.
    pub(super) fn stand_heads(
        &mut self,
        input: &Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut super::groups::Sizing,
        boxes: &mut super::groups::Boxes,
        job: &Job<'_>,
    ) -> Result<()> {
        let em = self.plan.styles.body.text.size;
        // The frames in the order of the page: the height of one can move the
        // next.
        for k in 0..input.formats.len() {
            let format = &input.formats[k];
            if !format.open() || boxes.skip(k) || sizing.hidden(k) {
                continue;
            }
            let (s, from, mark, goes, away) = match &sizing.turn {
                Some(turn) => {
                    // The frames of a chain take their heights one by one.
                    let Some(s) = turn.story_at(k).filter(|_| !turn.linked(k)) else { continue };
                    let from = turn.start(k);
                    (s, from, turn.inset(k), turn.can_send(input, k), from == Cursor::default())
                }
                None => {
                    let head = |s: &crate::composed::Story| input.plan.template.frame_index(&s.head) == Some(k);
                    let Some(s) = input.plan.stories.iter().position(head) else { continue };
                    (s, input.start(s), 0., super::fit::goes_on(input, k), !input.received.contains_key(&s))
                }
            };
            let deeper = goes && self.deeper(input, k, away, job)?;
            let room = Room { whole: 0., mark, foot: 0., goes, deeper, fresh: true, search: false };
            let face = (format, format.measure, format.scale);
            if self.stand_held(&mut stories[s], from, face, (boxes.rects[k], room), job)? {
                sizing.heights[k] =
                    super::fit::tail_height(&stories[s], format, from, format.scale) + mark * format.scale;
                *boxes = sizing.resolve(input, em);
            }
        }
        Ok(())
    }
}

impl Prepared {
    /// How deep a frame with the height of its text can be.
    pub(super) fn area(&self) -> f64 {
        self.page.writing.depth(self.page.content_area(self.at))
    }
    /// Where a story goes on from when it comes to this page.
    pub(super) fn start(&self, s: usize) -> Cursor {
        self.received.get(&s).map_or_else(Cursor::default, |origin| origin.cursor)
    }
}
