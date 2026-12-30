//! The columns of an open band, as the text left them.
use super::super::{Content, Flow, Geometry, Item, Pagination, Slice, balance::End};

/// The columns of the open band as the text left them, from the head of
/// the page.
pub(in crate::layout::flow) struct Edges {
    pub(super) tops: Vec<f64>,
    pub(super) bottoms: Vec<f64>,
    /// The same without the space that belongs to no line or box.
    pub(super) ink: Vec<f64>,
    pub(super) filled: Vec<bool>,
    /// Where the page ends in each column.
    pub(super) floors: Vec<f64>,
    /// The part of each foot that holds notes.
    pub(super) notes: Vec<f64>,
}

impl Edges {
    pub(super) fn low(&self) -> f64 {
        self.bottoms.iter().copied().fold(0., f64::max)
    }
    pub(super) fn spread(&self) -> f64 {
        self.low() - self.bottoms.iter().copied().fold(f64::INFINITY, f64::min)
    }
    pub(super) fn top(&self) -> f64 {
        self.tops.iter().copied().fold(f64::INFINITY, f64::min)
    }
    pub(super) fn floor(&self) -> f64 {
        self.floors.iter().copied().fold(f64::INFINITY, f64::min)
    }
    pub(super) fn open(&self, cut: f64) -> impl Iterator<Item = usize> {
        (0..self.tops.len()).filter(move |&c| self.floors[c].min(cut) - self.tops[c] > 0.5)
    }
}

fn ink(out: &Pagination, item: &Item, s: &Slice) -> f64 {
    match &item.content {
        Content::Inset(frame) => out.stream(s).map_or_else(|| frame.depth(s.lines.clone()), |span| frame.depth(*span)),
        Content::Text { paragraph, .. } if item.style.band.is_none() => {
            // Broken for a narrower column it can have more lines than here.
            let last = paragraph.lines.last().map_or(s.depth, |l| l.height);
            let line = |i: usize| paragraph.lines.get(i).map_or(last, |l| l.height);
            s.lines.clone().map(line).sum::<f64>().min(s.depth)
        }
        _ => s.depth.min(item.height()),
    }
}

impl Flow {
    pub(super) fn edges(&self, plan: &Geometry<'_>, items: &[Item], out: &Pagination, columns: usize) -> Edges {
        let page = self.cursor.page_index;
        let style = &plan.styles.page;
        let height = style.writing.depth(style.content_area(page as usize));
        let group = self.group(page);
        let tops = (0..columns as u32).map(|c| self.top + group.top(page, c)).collect::<Vec<_>>();
        let floors = (0..columns as u32).map(|c| height - group.foot(page, c)).collect();
        let notes = (0..columns as u32).map(|c| group.notes(page, c)).collect();
        let mut e =
            Edges { bottoms: tops.clone(), ink: tops.clone(), filled: vec![false; columns], tops, floors, notes };
        if self.opener_above && self.cursor.col_index == 0 && self.cursor.blocks_in_col > 0 {
            e.bottoms[0] = e.bottoms[0].max(self.top + self.cursor.used_height);
        }
        for s in self.open_band_of(out) {
            let c = s.column;
            e.bottoms[c] = e.bottoms[c].max(s.y + s.depth + out.gap(s));
            e.ink[c] = e.ink[c].max(s.y + ink(out, out.shown(items, s), s));
            e.filled[c] = true;
        }
        // The space over titles that went on to the next column.
        for (c, bottom) in e.bottoms.iter_mut().enumerate() {
            *bottom += out.heading_space.get(&(page as usize, self.band, c)).copied().unwrap_or(0.);
        }
        e
    }

    pub(super) fn short(&self, e: &Edges, items: &[Item], out: &Pagination, grid: f64) -> bool {
        let mut columns = vec![End::default(); e.tops.len()];
        for s in self.open_band_of(out).filter(|s| !s.floating) {
            let boxed = matches!(items[s.item].content, Content::Inset(_));
            columns[s.column] = End { text: true, boxed, room: e.floors[s.column] - e.ink[s.column] };
        }
        super::super::balance::short(&columns, grid)
    }

    /// The room that balancing added in the open band. It is not content.
    pub(super) fn added(&self, plan: &Geometry<'_>, out: &Pagination, columns: usize) -> Vec<f64> {
        let mut added = vec![0.; columns];
        if !plan.levers.idle() {
            for s in self.open_band_of(out).filter(|s| !s.floating) {
                added[s.column] += plan.levers.added(s.item, out.before(s), s.before);
            }
        }
        added
    }

    /// Where the lines of a cut are counted from. Lines of another leading
    /// than the text count from the title that opened the page.
    pub(super) fn counted(&self, e: &Edges, pitch: f64, grid: f64) -> f64 {
        if self.opener_above && (pitch - grid).abs() > 0.01 { 0. } else { e.top() }
    }

    /// The least lines that hold what the columns hold, shared out evenly.
    /// Columns of different widths count by area.
    pub(super) fn level_lines(&self, plan: &Geometry<'_>, e: &Edges, feet: bool, pitch: f64) -> usize {
        let style = &plan.styles.page;
        let top = e.top();
        let used = e.bottoms.iter().map(|b| b - top);
        // Feet that only some columns have count as text. Notes do not:
        // they stand under the cut.
        let floors = || e.floors.iter().zip(&e.notes).map(|(f, n)| f + n);
        let shared = floors().fold(0., f64::max);
        let extra = if feet { floors().map(|f| shared - f).sum::<f64>() } else { 0. };
        let widths = style
            .frames(self.cursor.page_index as usize, plan.styles.body.rtl)
            .iter()
            .map(|f| style.writing.measure(*f))
            .collect::<Vec<_>>();
        let n = e.bottoms.len() as f64;
        let mean = if widths.len() == e.bottoms.len() && widths.iter().any(|w| (w - widths[0]).abs() > 0.5) {
            used.zip(&widths).map(|(u, w)| u * w).sum::<f64>() / widths.iter().sum::<f64>() + extra / n
        } else {
            (used.sum::<f64>() + extra) / n
        };
        let heads = (0..e.tops.len()).filter(|&c| !e.filled[c] && e.tops[c] > top).map(|c| e.tops[c] - top);
        let head = heads.fold(0., f64::max);
        let above = top - self.counted(e, pitch, plan.styles.body.text.leading);
        ((above + mean.max(head) - 0.01) / pitch).ceil().max(1.) as usize
    }
}
