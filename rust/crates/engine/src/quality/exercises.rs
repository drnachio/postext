//! What the author has to look at in the exercises of a book.
use crate::{BlockId, BlockKind, Offset, Snapshot, SourceRange, exercises::Issue};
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
        out.sort_by_key(|n| (n.source.chapter, n.source.start.utf16));
        out
    }
}
