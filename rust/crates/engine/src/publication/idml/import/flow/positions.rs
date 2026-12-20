//! Approximate the paragraph (UTF-16 text plus one delimiter) associated
//! with a frame's area. Preserve thread order even across reversed pages.
use super::*;
#[derive(Clone, Copy)]
pub(super) enum Position {
    Before,
    After,
    At(isize),
}
#[derive(Clone, Copy)]
pub(super) struct Share {
    pub page: isize,
    pub b: Bounds,
    pub from: f64,
    pub to: f64,
}
#[derive(Default)]
pub(super) struct Shares {
    ends: Vec<usize>,
    pub all: Vec<Share>,
    by_page: HashMap<isize, Vec<usize>>,
    // Last preceding thread frame, indexed by page boundary.
    earlier: BTreeMap<isize, usize>,
}
impl Shares {
    pub fn new(main: Option<&Thread<'_>>) -> Self {
        let mut this = Self::default();
        let Some(t) = main else { return this };
        let mut total = 0;
        for p in t.paragraphs.iter() {
            total += own_text(p).encode_utf16().count() + 1;
            this.ends.push(total);
        }
        let frames = t.frames.iter().filter(|f| f.page_index >= 0).filter_map(|f| f.bounds.map(|b| (f.page_index, b)));
        let area = frames.clone().map(|(_, b)| b.width() * b.height()).sum::<f64>();
        let area = if area == 0. { 1. } else { area };
        let mut from = 0.;
        for (i, (page, b)) in frames.enumerate() {
            let to = from + (b.width() * b.height() / area) * total as f64;
            this.all.push(Share { page, b, from, to });
            this.by_page.entry(page).or_default().push(i);
            this.earlier.insert(page, i);
            from = to;
        }
        let mut last = 0;
        for i in this.earlier.values_mut() {
            last = last.max(*i);
            *i = last
        }
        this
    }
    pub fn paragraph(&self, offset: f64) -> isize {
        let i = self.ends.partition_point(|&e| e as f64 <= offset);
        (i as isize).min(self.ends.len() as isize - 1)
    }
    pub fn first(&self, page: isize) -> Option<Share> {
        self.all.get(*self.by_page.get(&page)?.first()?).copied()
    }
    pub fn beside(&self, page: isize, y: f64) -> Position {
        let Some(s) = self.all.first() else { return Position::After };
        let Some(indices) = self.by_page.get(&page) else {
            if page < s.page {
                return Position::Before;
            }
            if self.earlier.range(page..).next().is_none() {
                return Position::After;
            }
            if let Some((_, &prev)) = self.earlier.range(..page).next_back() {
                return Position::At(self.paragraph(self.all[prev].to - 1.));
            }
            return Position::After;
        };
        let s = indices
            .iter()
            .map(|&i| self.all[i])
            .find(|s| y >= s.b.top && y <= s.b.bottom)
            .unwrap_or(self.all[indices[0]]);
        let part = ((y - s.b.top) / s.b.height().max(1.)).clamp(0., 1.);
        Position::At(self.paragraph(s.from + part * (s.to - s.from)))
    }
    pub fn sequence(&self, page: isize, b: Option<Bounds>) -> Option<isize> {
        let b = b?;
        let on = self.by_page.get(&page)?;
        let boxes = on.iter().map(|&i| self.all[i].b);
        if boxes.clone().any(|s| s.bottom.min(b.bottom) - s.top.max(b.top) > 0.5 * b.height().max(1.)) {
            return None;
        }
        if boxes.into_iter().all(|s| s.center().y > b.center().y) {
            let from = self.all[on[0]].from;
            return Some(self.paragraph(from) - isize::from(from <= 0.));
        }
        Some(self.paragraph(self.all[*on.last()?].to - 1.))
    }
    pub fn opening(&self, body: &Thread<'_>, page: isize) -> Option<isize> {
        let start = self.first(page)?.from;
        if start <= 0. {
            return Some(-1);
        }
        let guess = self.paragraph(start);
        for d in [0, 1, -1, 2, -2, 3, -3] {
            let n = guess + d;
            if body
                .paragraphs
                .get(n as usize)
                .and_then(|p| p.break_after.as_deref())
                .is_some_and(|s| s.contains("Page") || s.contains("Frame"))
            {
                return Some(n);
            }
        }
        Some(guess)
    }
}
