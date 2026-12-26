//! Infer a cell only for a stack of text beside another text column.
//! Rows of independent labels stay paragraphs. Estimates here are for
//! reading order in a story which has no composed glyphs.
use super::{Content, Element, Rect};
use std::collections::BTreeMap;

pub(crate) struct Columns {
    pub start: usize,
    /// Relative width and paragraph group count, in logical order.
    pub cells: Vec<(f64, usize)>,
}

struct Stack {
    ids: Vec<usize>,
    last: Rect,
    bounds: Rect,
}

fn apart(a: Rect, b: Rect) -> bool {
    a.right() <= b.x || b.right() <= a.x
}

impl Stack {
    fn accepts(&self, b: Rect, mm: f64) -> bool {
        let gap = b.y - self.last.bottom();
        !apart(b, self.last) && (-mm..=4. * mm).contains(&gap)
    }

    fn beside(&self, other: &Self) -> bool {
        let (a, b) = (self.bounds, other.bounds);
        let overlap = a.bottom().min(b.bottom()) - a.y.max(b.y);
        apart(a, b) && overlap >= 0.3 * a.height.min(b.height)
    }
}

/// Words printed on a colour stay in the table of that colour.
fn ink(e: &Element) -> Option<Rect> {
    if e.on.is_some() {
        return None;
    }
    let (Content::Title { label, .. } | Content::Label(label)) = &e.content else { return None };
    let length = label.text.lines().map(|line| line.chars().count()).max().unwrap_or(1).max(1);
    let face = &label.style.text;
    let measure = (face.size * 0.5 + face.tracking).max(0.) * length as f64;
    let b = e.bounds;
    let w = measure.min(if label.align == "center" { b.width * 0.6 } else { b.width });
    let x = match label.align {
        "center" => b.x + (b.width - w) * 0.5,
        "right" => b.right() - w,
        _ => b.x,
    };
    Some(Rect::new(x, b.y, w, b.height))
}

fn stacks(items: &[Element], mm: f64) -> Vec<Stack> {
    let mut groups = Vec::<Stack>::new();
    for (i, element) in items.iter().enumerate() {
        let Some(b) = ink(element) else { continue };
        if let Some(column) = groups.iter_mut().find(|c| c.accepts(b, mm)) {
            column.last = b;
            column.bounds = column.bounds.union(b);
            column.ids.push(i);
        } else {
            groups.push(Stack { ids: vec![i], last: b, bounds: b });
        }
    }
    groups
}

fn widths(set: &[&Stack], area: Rect) -> Vec<(f64, usize)> {
    let mut left = area.x.min(set[0].bounds.x);
    let mut cells = Vec::with_capacity(set.len());
    let mut sum = 0.;
    for (i, column) in set.iter().enumerate() {
        let edge = column.bounds.right();
        let right = set.get(i + 1).map_or_else(|| edge.max(area.right()), |c| (edge + c.bounds.x) / 2.);
        let width = (right - left).max(1.);
        cells.push((width, column.ids.len()));
        sum += width;
        left = right;
    }
    for (width, _) in &mut cells {
        *width /= sum;
    }
    cells
}

/// Move the complete set to the position of its first member, then
/// flatten each column without copying text, pictures or source maps.
pub(super) fn arrange(items: &mut Vec<Element>, area: Rect, mm: f64) -> Vec<Columns> {
    if items.len() < 3 {
        return Vec::new();
    }
    let columns = stacks(items, mm);
    if columns.len() < 2 || !columns.iter().any(|c| c.ids.len() > 1) {
        return Vec::new();
    }
    let mut groups = BTreeMap::new();
    let mut used = vec![false; items.len()];
    for column in &columns {
        let first = column.ids[0];
        if used[first] {
            continue;
        }
        let mut set = vec![column];
        for other in &columns {
            let at = other.ids[0];
            if at != first && !used[at] && set.iter().all(|c| c.beside(other)) {
                set.push(other);
            }
        }
        if set.len() < 2 || !set.iter().any(|c| c.ids.len() > 1) {
            continue;
        }
        set.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
        let at = set.iter().map(|c| c.ids[0]).min().unwrap();
        for c in &set {
            for &i in &c.ids {
                used[i] = true;
            }
        }
        groups.insert(at, set);
    }
    if groups.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::with_capacity(groups.len());
    let mut original: Vec<_> = items.drain(..).map(Some).collect();
    for (i, taken) in used.into_iter().enumerate() {
        if let Some(columns) = groups.remove(&i) {
            spans.push(Columns { start: items.len(), cells: widths(&columns, area) });
            for column in columns {
                for &j in &column.ids {
                    items.push(original[j].take().unwrap());
                }
            }
        } else if !taken {
            items.push(original[i].take().unwrap());
        }
    }
    spans
}
