//! What the author has to look at in the exercises of a book.
use crate::{
    BlockId, BlockKind, Offset, Rect, Snapshot, SourceRange,
    exercises::{Issue, Kind, Pen},
    vdt::Object,
};
use std::sync::Arc;

/// What is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExerciseConcern {
    /// The exercise is inside another one and is set as a part of it.
    Nested,
    /// The book has no such type. The content tells the kind.
    UnknownType(Arc<str>),
    /// The settings have no such style of exercises.
    UnknownStyle(Arc<str>),
    /// A list item that the exercise cannot use, by its text.
    UnreadItem(Arc<str>),
    /// Nothing says which answer is right. This is the kind of exercise.
    NoAnswer(&'static str),
    /// A word that found no place in the grid.
    WordUnplaced(Arc<str>),
    /// A solution or a hint that belongs to no exercise.
    SolutionOutside,
    /// A drawn part that is larger than the room it has.
    Overflow(ExerciseOverflow),
}

/// How far a drawn part of an exercise runs past its room.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExerciseOverflow {
    /// Kind of the exercise.
    pub kind: &'static str,
    /// Index of the exercise within its chapter, starting at zero.
    pub ordinal: usize,
    /// Its printed number. Empty if it has none.
    pub number: Arc<str>,
    /// An area to write in, and otherwise a grid or the columns to join.
    pub area: bool,
    /// The largest excess on any side, in tenths of a point.
    pub tenths: u64,
}

impl ExerciseConcern {
    /// The name of the finding in the 1.x report.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Nested => "exerciseNested",
            Self::UnknownType(_) => "exerciseUnknownType",
            Self::UnknownStyle(_) => "exerciseUnknownStyle",
            Self::UnreadItem(_) => "exerciseUnreadItem",
            Self::NoAnswer(_) => "exerciseNoAnswer",
            Self::WordUnplaced(_) => "exerciseWordUnplaced",
            Self::SolutionOutside => "solutionOutside",
            Self::Overflow(_) => "exerciseOverflow",
        }
    }
}

/// One exercise, or a part of it, to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExerciseNotice {
    /// What is wrong.
    pub concern: ExerciseConcern,
    /// The opening fence, the item, or the whole exercise for a word
    /// without a place. Empty for a style.
    pub source: SourceRange,
    /// Zero-based physical page.
    pub page: Option<usize>,
}

impl Snapshot {
    /// The page of a block, or of the container around it when the block
    /// itself is on none, or of the text after it.
    pub(crate) fn page_around(&self, id: BlockId, at: Offset) -> Option<usize> {
        if self.locations(id).is_empty() {
            let chapter = self.chapter(id.chapter)?;
            let mut open = vec![];
            for (index, b) in chapter.blocks().enumerate().take(id.index) {
                match b.kind {
                    BlockKind::Begin(_) => open.push(index),
                    BlockKind::End(_) => _ = open.pop(),
                    _ => (),
                }
            }
            for start in open.into_iter().rev() {
                let mut depth = 0;
                for index in start..chapter.len() {
                    match chapter.block(index).map(|b| &b.kind) {
                        Some(BlockKind::Begin(_)) => depth += 1,
                        Some(BlockKind::End(_)) => depth -= 1,
                        _ => (),
                    }
                    if let Some(place) = self.locations(BlockId { index, ..id }).first() {
                        return Some(place.page);
                    }
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
        self.page_with(id, at.utf16)
    }

    /// Exercises, items and answers that the book cannot use as they are
    /// written, in the order of the text.
    pub fn exercise_notices(&self) -> Vec<ExerciseNotice> {
        let exercises = self.exercises();
        let mut out = vec![];
        let mut tell = |concern, id: BlockId, whole: Option<SourceRange>| {
            let Some(source) = whole.or_else(|| self.chapter(id.chapter)?.range(id.index)) else { return };
            out.push(ExerciseNotice { concern, source, page: self.page_around(id, source.start) });
        };
        for &id in &exercises.outside {
            tell(ExerciseConcern::SolutionOutside, id, None);
        }
        for ex in exercises.all() {
            let Some(chapter) = self.chapter(ex.start.chapter) else { continue };
            for (id, issue) in &ex.issues {
                let concern = match issue {
                    Issue::Nested => ExerciseConcern::Nested,
                    Issue::UnknownType(name) => ExerciseConcern::UnknownType(name.as_str().into()),
                    Issue::UnreadItem(text) => ExerciseConcern::UnreadItem(text.clone()),
                    Issue::NoAnswer => ExerciseConcern::NoAnswer(ex.kind.name()),
                    Issue::UnknownStyle(name) => ExerciseConcern::UnknownStyle(name.as_str().into()),
                };
                let place = matches!(issue, Issue::UnknownStyle(_)).then(|| chapter.range(id.index)).flatten();
                tell(concern, *id, place.map(|r| SourceRange { end: r.start, ..r }));
            }
            for word in ex.grids.iter().flat_map(|g| &g.unplaced) {
                tell(ExerciseConcern::WordUnplaced(word.as_str().into()), ex.start, ex.source(chapter));
            }
        }
        self.exercise_overflow(&mut out);
        out.sort_by_key(|n| (n.source.chapter, n.source.start.utf16));
        out
    }

    /// The drawn parts whose lines or letters leave their room.
    fn exercise_overflow(&self, out: &mut Vec<ExerciseNotice>) {
        if self.exercises().all().is_empty() {
            return;
        }
        for page in self.pages() {
            for f in page.fragments.iter() {
                let Some(Object::Table(t)) = f.object.as_deref() else { continue };
                let Some(answer) = t.answer.as_deref() else { continue };
                let Some(ex) = self.exercises().at(answer.exercise) else { continue };
                let (room, at) = (f.bounds, t.bounds.origin());
                let paths = answer.layers.iter().filter_map(|l| {
                    let r = crate::paint::outline::hull(&l.path)?;
                    let half = match l.pen {
                        Pen::Fill => 0.,
                        Pen::Stroke(w) | Pen::Dashed(w, _) => w / 2.,
                    };
                    Some(Rect::new(r.x + at.x - half, r.y + at.y - half, r.width + 2. * half, r.height + 2. * half))
                });
                let ink = paths.chain(f.lines.iter().map(|l| l.bounds)).reduce(Rect::union);
                let Some(ink) = ink else { continue };
                let past = [room.x - ink.x, ink.right() - room.right(), room.y - ink.y, ink.bottom() - room.bottom()];
                let past = past.into_iter().fold(0., f64::max) * 72. / self.styles().page.dpi;
                // Half the width of a line stands on the edge.
                if past <= 0.5 {
                    continue;
                }
                let Some(source) = self.source(ex.start) else { continue };
                let concern = ExerciseConcern::Overflow(ExerciseOverflow {
                    kind: ex.kind.name(),
                    ordinal: ex.ordinal,
                    number: ex.number.as_str().into(),
                    area: ex.kind == Kind::Open,
                    tenths: (past * 10.).round() as u64,
                });
                out.push(ExerciseNotice { concern, source, page: Some(page.index) });
            }
        }
    }
}
