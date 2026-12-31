//! A crease can split a line of type or crack a relief die. Measure
//! in physical page coordinates even when the host rotates the text.
use super::{Check, Level, Limits, PreflightIssue, Scan, page::excerpt};
use crate::{Page, Rect, SourceRange, paint::outline};

/// In millimetres. A plate touching the edge of a fold already crosses it.
const CLEARANCE: f64 = 3.;

struct Nearest<S> {
    distance: f64,
    rect: Rect,
    text: String,
    source: S,
}

struct Fold<S> {
    x: f64,
    nearest: Option<Nearest<S>>,
}

pub(super) struct Folds<S> {
    positions: Vec<Fold<S>>,
    limits: Limits,
}

impl<S: Copy + Default> Folds<S> {
    pub(super) fn new(page: &Page, limits: Limits) -> Self {
        let positions = page
            .cut_lines
            .iter()
            .flat_map(|m| m.folds.iter())
            .map(|&x| Fold { x: page.trim.x + x, nearest: None })
            .collect();
        Self { positions, limits }
    }

    pub(super) fn empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub(super) fn line(&mut self, rect: Rect, text: &str, source: S) {
        if text.trim().is_empty() {
            return;
        }
        for fold in &mut self.positions {
            let distance = (rect.x - fold.x).max(fold.x - rect.right()).max(0.);
            if (distance >= self.limits.safe && distance > 0.)
                || fold.nearest.as_ref().is_some_and(|n| n.distance <= distance)
            {
                continue;
            }
            fold.nearest = Some(Nearest { distance, rect, text: excerpt(text), source });
        }
    }

    pub(super) fn finish(self, page: &Page, number: usize, mut emit: impl FnMut(PreflightIssue, S)) {
        let clearance = CLEARANCE / 25.4 * self.limits.dpi;
        for plate in page.plates.iter() {
            let Some(rect) = outline::hull(&plate.path) else { continue };
            let process = plate.relief;
            let source = || plate.source.to_string();
            let mut add = |check, crosses| {
                let severity = if crosses { Level::Critical } else { Level::Warning };
                emit(PreflightIssue::new(check, severity, number).at(Some(rect), None), S::default());
            };
            let trim = page.trim;
            let d = (rect.x - trim.x)
                .min(trim.right() - rect.right())
                .min(rect.y - trim.y)
                .min(trim.bottom() - rect.bottom());
            if d < clearance {
                add(Check::ReliefTrim { process, source: source(), distance: self.limits.mm(d) }, d < 0.);
            }
            for fold in &self.positions {
                let d = (rect.x - fold.x).max(fold.x - rect.right());
                if d < clearance {
                    add(Check::ReliefFold { process, source: source(), distance: self.limits.mm(d.max(0.)) }, d <= 0.);
                }
            }
        }
        for line in self.positions.into_iter().filter_map(|f| f.nearest) {
            let check = Check::FoldText { text: line.text, distance: self.limits.mm(line.distance) };
            emit(PreflightIssue::new(check, Level::Warning, number).at(Some(line.rect), None), line.source);
        }
    }
}

impl Scan<'_> {
    pub(super) fn folds(&mut self, page: &Page) {
        let mut folds = Folds::<Option<SourceRange>>::new(page, self.limits);
        if !folds.empty() {
            for fragment in page.fragments.iter() {
                let source = self.view.source(fragment.block);
                for line in fragment.painted_lines() {
                    folds.line(line.bounds, line.text(), source);
                }
            }
        }
        folds.finish(page, page.index + self.options.page_offset, |mut issue, source| {
            issue.source = source;
            self.report.issues.push(issue);
        });
    }
}
