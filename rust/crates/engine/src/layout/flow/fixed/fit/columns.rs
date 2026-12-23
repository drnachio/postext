//! Balance an isolated frame as one measured stack. A break has two
//! coordinates because space between paragraphs disappears at a column
//! boundary. The original items and their paragraph-local line ordinals
//! remain the source of every placement and continuation.
use super::{Content, Contents, Control, Cursor, EPS, Item, depth, range};
use crate::{layout::flow::fixed::Format, vdt::Role};

// A suffix can be arbitrarily long. For a monotone stack, no column
// fits more than (room + EPS) / floor lines, even when every gap at a
// break vanishes. Keep an extra row per column and enough lookahead
// for the final child minimum. The last, short sheet still goes through
// the complete balancing algorithm.
#[derive(Clone, Copy)]
pub(super) struct Story<'a> {
    pub(super) items: &'a [Item],
    pub(super) floor: Option<f64>,
}

impl<'a> Story<'a> {
    pub(super) fn new(items: &'a [Item], continuing: bool) -> Self {
        let floor = continuing.then(|| Self::minimum(items)).flatten();
        Self { items, floor }
    }

    pub(super) fn minimum(items: &[Item]) -> Option<f64> {
        let mut least = f64::INFINITY;
        for item in items {
            if item.style.before < 0. || item.style.after < 0. {
                return None;
            }
            match &item.content {
                Content::Text { paragraph, .. } => {
                    for line in paragraph.lines.iter() {
                        least = least.min(line.height);
                    }
                }
                Content::Display(object) => least = least.min(object.depth),
                Content::Control(Control::Skip(gap)) if *gap < 0. => return None,
                Content::Control(_) => (),
                // A zero-depth anchor invalidates the positive line floor.
                Content::HeadingAnchor | Content::Designed(_) => return None,
                // An inset can contain its own pulls and decorations.
                Content::Inset(_) => return None,
            }
        }
        (least > 0. && least.is_finite()).then_some(least)
    }

    pub(super) fn with_floor(items: &'a [Item], floor: Option<f64>) -> Self {
        Self { items, floor }
    }
    pub(super) fn row_limit(format: &Format, room: f64, floor: f64) -> usize {
        let rows = ((room.max(0.) + EPS) / floor).ceil() as usize;
        rows.saturating_add(1).saturating_mul(format.count).saturating_add(format.child_min)
    }
    pub(super) fn limit(self, start: Cursor, format: &Format, room: f64, force: bool) -> Cursor {
        let end = Cursor { item: self.items.len(), line: 0 };
        let Some(floor) = self.floor.filter(|_| !force) else { return end };
        let mut left = Self::row_limit(format, room, floor);
        for (i, item) in self.items.iter().enumerate().skip(start.item) {
            let from = if i == start.item { start.line } else { 0 };
            let n = item.lines().saturating_sub(from);
            if n > left {
                return Cursor { item: i, line: from + left };
            }
            left -= n;
            if left == 0 {
                return Cursor { item: i + 1, line: 0 };
            }
        }
        end
    }
}

#[derive(Clone, Copy)]
struct Cut {
    at: Cursor,
    bottom: f64,
    resume: f64,
}

struct Galley {
    allowed: Vec<Cut>,
    top: f64,
    bottom: f64,
}

impl Galley {
    fn new(story: &[Item], stack: &Contents, format: &Format, continuing: bool) -> Self {
        let (before, after) =
            if continuing { (format.child_min, format.child_min) } else { (format.body.widows, format.body.orphans) };
        let mut allowed = Vec::new();
        let top = stack.pieces.first().map_or(0., |p| p.y);
        let mut previous = None;
        for part in &stack.pieces {
            let item = &story[part.item];
            if let Some(bottom) = previous {
                let at = Cursor { item: part.item, line: part.lines.start };
                allowed.push(Cut { at, bottom, resume: part.y });
            }
            let heading = matches!(item.role, Role::Heading(_));
            previous = (!(heading && format.keep_heading)).then_some(part.y + part.height);
            if !item.splittable() || matches!(item.role, Role::Formula | Role::Score) {
                continue;
            }
            let mut bottom = part.y;
            for l in part.lines.clone() {
                bottom += depth(item, l..l + 1);
                if l + 1 - part.lines.start >= before && part.lines.end - (l + 1) >= after {
                    allowed.push(Cut { at: Cursor { item: part.item, line: l + 1 }, bottom, resume: bottom });
                }
            }
        }
        Self { allowed, top, bottom: stack.used }
    }

    // Fill each column up to the furthest permitted break. Keep one
    // short scratch vector across all probes. The last break is the
    // continuation cursor if this is only a prefix of the story.
    fn fill(&self, n: usize, room: f64, cuts: &mut Vec<Cursor>) -> Option<f64> {
        cuts.clear();
        let mut i = 0;
        let mut y = self.top;
        let mut used = 0.0_f64;
        for _ in 0..n {
            if self.bottom - y <= room + EPS {
                return Some(used.max(self.bottom - y));
            }
            let from = i;
            while i < self.allowed.len() && self.allowed[i].bottom - y <= room + EPS {
                i += 1;
            }
            if i == from {
                break;
            }
            let cut = self.allowed[i - 1];
            used = used.max(cut.bottom - y);
            cuts.push(cut.at);
            y = cut.resume;
        }
        None
    }

    fn balanced(&self, n: usize, cuts: &mut Vec<Cursor>) -> f64 {
        let mut upper = (self.bottom - self.top).max(0.);
        let mut lower = upper / n as f64 - EPS;
        for _ in 0..40 {
            if upper - lower <= EPS {
                break;
            }
            let mid = 0.5 * (lower + upper);
            if self.fill(n, mid, cuts).is_some() {
                upper = mid;
            } else {
                lower = mid;
            }
        }
        // Return the occupied extent, never the estimate or the probe.
        self.fill(n, upper, cuts).unwrap_or(upper)
    }
}

pub(super) fn height(story: &[Item], format: &Format, from: Cursor) -> f64 {
    let end = Cursor { item: story.len(), line: 0 };
    let stack = range(story, from, end);
    Galley::new(story, &stack, format, false).balanced(format.count, &mut Vec::with_capacity(format.count))
}

fn divide(input: Story<'_>, start: Cursor, format: &Format, room: f64, force: bool) -> Vec<Cursor> {
    let n = format.count;
    let story = input.items;
    let mut end = input.limit(start, format, room, force);
    let stack = range(story, start, end);
    let mut cuts = Vec::with_capacity(n);
    let partial = end.item < story.len();
    if partial || {
        let used = Galley::new(story, &stack, format, false).balanced(n, &mut cuts);
        !force && used > room + EPS
    } {
        if !format.split_columns {
            return vec![];
        }
        let fragments = Galley::new(story, &stack, format, true);
        if fragments.fill(n, room, &mut cuts).is_none() {
            let Some(&cut) = cuts.last() else { return vec![] };
            end = cut;
            let prefix = range(story, start, end);
            let galley = Galley::new(story, &prefix, format, true);
            if galley.balanced(n, &mut cuts) > room + EPS {
                // A prefix that looked possible using the entire paragraph
                // can lose its final legal cut when measured in isolation.
                return vec![];
            }
        }
    }
    cuts.push(end);
    cuts
}

pub(in crate::layout::flow::fixed) fn deferred(story: &[Item], format: &Format, room: f64) -> bool {
    divide(Story::new(story, true), Cursor::default(), format, room, false).is_empty()
}

pub(super) fn place(story: Story<'_>, at: &mut Cursor, format: &Format, room: f64, force: bool) -> Vec<Contents> {
    let cuts = divide(story, *at, format, room, force);
    let mut result = Vec::with_capacity(cuts.len());
    for to in cuts {
        result.push(range(story.items, *at, to));
        *at = to;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlockId, Composer, FontLibrary, Rect, Styles, vdt::LineRole};
    use serde_json::json;
    use std::sync::Arc;

    fn story(sizes: &[usize]) -> (Vec<Item>, Format) {
        // The registry package preserves this source tree but places
        // its manifest at the package root.
        const FONT: &[u8] = include_bytes!("../../../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
        let mut fonts = FontLibrary::default();
        fonts.register("EB Garamond", FONT).unwrap();
        let style = Styles::resolve(&json!({"bodyText":{"fontFamily":"EB Garamond"}}), "en").unwrap();
        let rules = Format::read(&style, &json!({"columns":2}), Rect::new(0., 0., 1200., 500.), false).unwrap();
        let base = Composer::new(fonts).plain("Paper", &rules.body, 400.).unwrap();
        let items = sizes
            .iter()
            .copied()
            .enumerate()
            .map(|(index, n)| {
                let mut paragraph = base.clone();
                paragraph.lines = (0..n)
                    .map(|i| {
                        let mut line = (*base.lines[0]).clone();
                        line.height = [24., 32., 31.3333, 51.25][(index + i) % 4];
                        Arc::new(line)
                    })
                    .collect();
                paragraph.depth = paragraph.lines.iter().map(|l| l.height).sum();
                let mut style = (*rules.body).clone();
                style.before = (index % 3) as f64 * 8.;
                style.after = (index % 4) as f64 * 7.;
                Item {
                    id: BlockId { chapter: 0, index },
                    style: Arc::new(style),
                    role: if n == 1 && index % 5 == 1 { Role::Heading(2) } else { Role::Paragraph },
                    anchor: None,
                    content: Content::Text { paragraph, kind: LineRole::Body, marker: None, generated: None },
                }
            })
            .collect();
        (items, rules)
    }

    #[test]
    fn bounded_windows_preserve_the_exact_cuts_of_complete_galleys() {
        for sizes in [vec![115], vec![1; 85], vec![7, 1, 2, 11, 2, 3, 1, 53, 4, 8]] {
            let (items, mut rules) = story(&sizes);
            let short = Story::new(&items, true);
            let full = Story::new(&items, false);
            assert_eq!(short.floor, Some(24.));
            for n in [2, 3, 6] {
                rules.count = n;
                for child in [1, 2, 4] {
                    rules.child_min = child;
                    for cap in [20., 56. - EPS, 56., 98.5, 160., 277., 900.] {
                        let mut start = Cursor::default();
                        for _ in 0..7 {
                            let expected = divide(full, start, &rules, cap, false);
                            assert_eq!(
                                divide(short, start, &rules, cap, false),
                                expected,
                                "n={n} min={child} cap={cap} from={start:?}"
                            );
                            let Some(&cut) = expected.last() else { break };
                            if cut.item == items.len() {
                                break;
                            }
                            start = cut;
                        }
                    }
                }
            }
            assert_eq!(
                divide(short, Cursor::default(), &rules, 42., true),
                divide(full, Cursor::default(), &rules, 42., true)
            );
            rules.split_columns = false;
            assert_eq!(divide(short, Cursor::default(), &rules, 42., false), Vec::<Cursor>::new());
        }
    }

    #[test]
    fn remeasured_windows_match_exhaustive_cuts_when_lines_grow_shrink_or_change_height() {
        use super::super::{BoxContent, linked::Window};
        let settings = json!({"headings":{"keepWithNext":true}});
        let (short, mut f) = story(&[1; 71]);
        let (mut tall, _) = story(&(0..71).map(|i| 2 + i % 4).collect::<Vec<_>>());
        for (i, item) in tall.iter_mut().enumerate() {
            item.role = short[i].role.clone();
            let Content::Text { paragraph, .. } = &mut item.content else { unreachable!() };
            for line in Arc::make_mut(&mut paragraph.lines) {
                Arc::make_mut(line).height = [7., 13., 19., 41.][i % 4];
            }
            paragraph.depth = paragraph.lines.iter().map(|l| l.height).sum();
        }
        for (before, after) in [(&short, &tall), (&tall, &short)] {
            for n in [1, 2, 4] {
                f.count = n;
                for min in [1, 3, 5] {
                    f.min_lines = min;
                    f.child_min = min.min(2);
                    for capacity in [19., 42. - EPS, 81., 159.5, 245., 511.] {
                        let mut local = before.clone();
                        let mut window = Window::new(&local, 500., n > 1, true);
                        let mut at = Cursor::default();
                        for _ in 0..15 {
                            window
                                .ensure(&mut local, at, 250., Some((&f, capacity)), |items, from| {
                                    let end = items.len();
                                    items[from.item..].clone_from_slice(&after[from.item..end]);
                                    Ok(())
                                })
                                .unwrap();
                            let start = at;
                            let mut other = start;
                            let mut full = BoxContent::default();
                            let mut part = BoxContent::default();
                            full.place(Story::new(after, false), &mut other, &f, capacity, false, &settings);
                            part.place(window.story(&local), &mut at, &f, capacity, false, &settings);
                            assert_eq!(
                                (at, part.used()),
                                (other, full.used()),
                                "n={n} min={min} cap={capacity} start={start:?}"
                            );
                            let cuts = |b: &BoxContent| {
                                b.columns
                                    .iter()
                                    .map(|c| {
                                        c.pieces
                                            .iter()
                                            .map(|p| (p.item, p.lines.clone(), p.y, p.height))
                                            .collect::<Vec<_>>()
                                    })
                                    .collect::<Vec<_>>()
                            };
                            assert_eq!(cuts(&part), cuts(&full));
                            if at == start || at.item == after.len() {
                                break;
                            }
                        }
                    }
                }
            }
        }
        let mut pending = short;
        Arc::make_mut(&mut pending[50].style).before = -2.;
        let mut window = Window::new(&pending, 500., true, true);
        let mut touched = 0;
        window
            .ensure(&mut pending, Cursor::default(), 250., Some((&f, 20.)), |items, from| {
                touched += items.len() - from.item;
                Ok(())
            })
            .unwrap();
        assert_eq!(touched, pending.len());
    }

    #[test]
    fn exact_remainders_track_full_cuts_including_partial_children_and_collapsed_margins() {
        use super::super::{BoxContent, remaining, unread::Unread};
        let settings = json!({"headings":{"keepWithNext":true}});
        for sizes in [vec![110], vec![1; 73], vec![2, 1, 7, 9, 17, 1, 2, 6, 9, 30]] {
            let (mut items, mut format) = story(&sizes);
            format.count = 1;
            for item in &mut items {
                let Content::Text { paragraph, .. } = &mut item.content else { unreachable!() };
                for line in Arc::make_mut(&mut paragraph.lines) {
                    if line.height == 31.3333 {
                        Arc::make_mut(line).height = 31.375;
                    }
                }
                paragraph.depth = paragraph.lines.iter().map(|l| l.height).sum();
            }
            for min in [1, 2, 4] {
                format.child_min = min;
                for cap in [23., 48. - EPS, 48., 96., 144.5, 251., 1400.] {
                    let mut at = Cursor::default();
                    let mut unread = Unread::measure(&items).unwrap();
                    for _ in 0..120 {
                        assert_eq!(unread.depth, remaining(&items, at));
                        let mut other = at;
                        let mut plain = BoxContent::default();
                        let mut fast = BoxContent::default();
                        plain.place(Story::new(&items, false), &mut other, &format, cap, false, &settings);
                        let from = at;
                        fast.place(
                            Story::with_floor(&items, Some(unread.floor)),
                            &mut at,
                            &format,
                            cap,
                            false,
                            &settings,
                        );
                        assert_eq!((at, fast.used()), (other, plain.used()));
                        if from == at {
                            break;
                        }
                        unread = unread.advance(&items, &fast);
                        assert_eq!(unread.depth, remaining(&items, at));
                        if at.item == items.len() {
                            assert_eq!(unread.depth, 0.);
                            break;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn inexact_or_unbounded_extents_never_enable_subtraction() {
        use super::super::unread::Unread;
        let (mut items, _) = story(&[1, 2, 3]);
        assert!(Unread::measure(&items).is_none());
        let (mut short, _) = story(&[1, 1]);
        assert!(Unread::measure(&short).is_some());
        Arc::make_mut(&mut short[1].style).before = 1. / 3.;
        assert!(Unread::measure(&short).is_none());
        Arc::make_mut(&mut short[1].style).before = 0.;
        Arc::make_mut(&mut short[0].style).after = -11.;
        assert!(Unread::measure(&short).is_none());
        Arc::make_mut(&mut short[0].style).after = (1u64 << 37) as f64;
        assert!(Unread::measure(&short).is_none());
        items[0].content = Content::Control(Control::Skip(1.));
        assert!(Unread::measure(&items[..1]).is_none());
    }

    #[test]
    fn pulls_disable_the_lower_bound() {
        let (mut items, _) = story(&[12, 3, 5]);
        Arc::make_mut(&mut items[1].style).after = -2.;
        assert!(Story::new(&items, true).floor.is_none());
        Arc::make_mut(&mut items[1].style).after = 0.;
        items[2].content = Content::Control(Control::Skip(-10.));
        assert!(Story::new(&items, true).floor.is_none());
    }
}
