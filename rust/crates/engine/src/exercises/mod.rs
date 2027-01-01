//! Native assessment records. The engine can inspect and grade a document
//! without a player, browser, or learning management system.
//!
//! The authoring API retains answers. Use [AnswerPolicy::Omit] at a
//! distribution boundary when the recipient must not receive the key.
mod areas;
mod build;
mod grading;
mod grid;
mod looks;
pub(crate) mod overlay;
pub(crate) mod print;
mod random;
mod settings;
pub(crate) mod wire;

use crate::{BlockId, ParsedChapter, Snapshot, SourceRange};
use std::collections::BTreeMap;

pub use areas::{AnswerBox, Field, Paper};
pub(crate) use areas::{Layer, Pen};
pub(crate) use build::{pair, resolve, visible_text};
pub use grading::{Answer, Verdict, normalize};
pub(crate) use looks::{Inks, Looks, ems};
pub use settings::DigitalSettings;
pub(crate) use settings::dressed;
#[cfg(feature = "publication")]
pub(crate) use settings::words;

/// Plain text for a gap when the format cannot carry the exercise controls.
pub(crate) fn gap_label(s: &str, teacher: bool) -> String {
    let (words, right, choice) = build::options(s);
    build::gap_text(&words, right[0], choice, teacher)
}

macro_rules! names {
    ($name:ident, $doc:literal, $( $variant:ident => $text:literal, $description:literal; )*) => {
        #[doc=$doc]
        #[derive(Clone,Copy,Debug,Eq,PartialEq)]
        #[non_exhaustive]
        pub enum $name {
            $( #[doc=$description] $variant, )*
        }
        impl $name {
            /// Name in the publication interchange format.
            pub const fn name(self)->&'static str {
                match self { $(Self::$variant=>$text,)* }
            }
        }
    };
}
names! { Kind, "Authoring and grading model for an exercise.",
    Choice=>"choice","Select one or more options.";
    TrueFalse=>"truefalse","Decide whether each statement is true.";
    Gaps=>"gaps","Complete missing words.";
    Match=>"match","Connect pairs.";
    Order=>"order","Assign a rank in an ordered sequence.";
    Scramble=>"scramble","Reconstruct a sentence.";
    Sort=>"sort","Assign items to categories.";
    Mark=>"mark","Find relevant words in a text.";
    Open=>"open","Write a free response, without automated grading.";
    WordSearch=>"wordsearch","Locate words in a letter grid.";
    Crossword=>"crossword","Complete interlocking words from clues.";
    Arithmetic=>"arithmetic","Complete an arithmetic operation.";
}
names! { SlotKind, "How a single response is interpreted.",
    Gap=>"gap","Text entered in a blank.";
    Choice=>"choice","A set of one-based option numbers.";
    TrueFalse=>"truefalse","A binary answer.";
    Mark=>"mark","A marked word.";
    Pair=>"pair","Index or label on the right side.";
    Rank=>"rank","Position in the original sequence.";
    Category=>"category","Category label in a sort activity.";
    Text=>"text","Text area.";
    Cell=>"cell","A grid cell.";
    Word=>"word","Start and end cells in a word search.";
}

/// Whether a consumer is entitled to receive grading data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnswerPolicy {
    /// Include solutions and accepted responses for local grading.
    Include,
    /// Strip keys, solutions and correct answers. Capture responses only.
    Omit,
}

/// A position on an assessment sheet. Text positions address the
/// original parsed chapter, independent of the current page boundaries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Source block.
    pub block: BlockId,
    /// Index into the block's spans, where applicable.
    pub span: Option<usize>,
    /// Runtime control name, e.g. q2o3 for question two, option three.
    pub key: String,
    /// Visible control label.
    pub label: String,
}

/// A typed response within an exercise. Multiple physical controls can
/// contribute to one graded slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// Stable key relative to this exercise.
    pub key: String,
    /// Answer interpretation.
    pub kind: SlotKind,
    /// One-based correct option positions, if applicable.
    pub correct: Vec<usize>,
    /// Accepted spellings, cell ranges or sample answers.
    pub accept: Vec<String>,
    /// Number of displayed options.
    pub options: usize,
    /// Allow a set of options rather than a single option.
    pub multiple: bool,
    /// Physical controls that provide this response.
    pub places: Vec<Place>,
    /// Identifier of a generated answer area or grid.
    pub area: Option<usize>,
    /// Row and column within the grid, zero based.
    pub cell: Option<[usize; 2]>,
    /// Line advance of a written answer, in points.
    pub line_pt: Option<f64>,
    /// The author asked for an unruled response area.
    pub bare: bool,
    /// Number of response lines or square writing rows.
    pub rows: usize,
    /// Writing guide used in print and the native display list.
    pub paper: Paper,
}
impl Slot {
    fn new(kind: SlotKind, key: String) -> Self {
        Self {
            kind,
            key,
            correct: vec![],
            accept: vec![],
            options: 0,
            multiple: false,
            places: vec![],
            area: None,
            cell: None,
            line_pt: None,
            bare: false,
            rows: 0,
            paper: Paper::Plain,
        }
    }
    fn place(&mut self, block: BlockId, span: Option<usize>, key: String, label: String) {
        self.places.push(Place { block, span, key, label });
    }
}
/// An authored or generated matrix in typographic points.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// Matching, word search, crossword or arithmetic.
    pub kind: Kind,
    /// Generated physical box.
    pub area: usize,
    /// Number of rows.
    pub rows: usize,
    /// Number of columns.
    pub columns: usize,
    /// Side of a square cell in points. Zero for variable-height pairs.
    pub cell_pt: f64,
    /// Horizontal and vertical inset in the box.
    pub origin_pt: [f64; 2],
    /// Row baselines for a matching grid.
    pub rows_pt: Vec<f64>,
    /// Horizontal centers of both sets of matching dots.
    pub dots_pt: Option<[f64; 2]>,
    /// A right-to-left grid.
    pub rtl: bool,
    /// Printable content in row-major order. Answer cells are empty.
    pub cells: Vec<String>,
    /// Physical grid width in points, including the space between pairs.
    pub width_pt: f64,
    /// Words that the bounded generator could not place.
    pub unplaced: Vec<String>,
    /// Clues of a crossword in printed order.
    pub clues: Vec<Clue>,
    // Rules of the operations and arcs of long divisions, in cells.
    pub(crate) rules: Vec<[f64; 4]>,
    pub(crate) arcs: Vec<[f64; 3]>,
    // First row, first column, end row and end column of each operation.
    pub(crate) operations: Vec<[usize; 4]>,
    // Original items of the two independently ordered matching columns.
    // The printed labels need not be unique.
    pub(crate) pairs: Vec<[Option<BlockId>; 2]>,
}
impl Grid {
    /// The operation that a cell belongs to. A page can have several side by
    /// side, and each one is read whole.
    pub(crate) fn operation(&self, row: usize, column: usize) -> usize {
        let holds = |b: &[usize; 4]| (b[0]..b[2]).contains(&row) && (b[1]..b[3]).contains(&column);
        self.operations.iter().position(holds).unwrap_or(self.operations.len())
    }
}
/// One numbered clue of a crossword.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clue {
    /// Whether the word reads across the grid.
    pub across: bool,
    /// Number of its first cell, in the digits of the publication.
    pub number: String,
    /// List item that holds the word and its clue.
    pub block: BlockId,
    /// Row and column of the first cell, zero based.
    pub cell: [usize; 2],
}

/// One assessment, independent of its layout in physical pages.
#[derive(Clone, Debug, PartialEq)]
pub struct Exercise {
    /// Opening fence.
    pub start: BlockId,
    /// One past the closing block.
    pub end: usize,
    /// Container number within the chapter.
    pub id: usize,
    /// Exercise index within the chapter, starting at zero.
    pub ordinal: usize,
    /// Formatted number.
    pub number: String,
    /// Type of activity.
    pub kind: Kind,
    /// Effective exercise style.
    pub style: String,
    /// Ordered set of responses.
    pub slots: Vec<Slot>,
    /// Concise solution text.
    pub key: String,
    /// Author-provided worked solution.
    pub solution: Vec<String>,
    /// Hints suitable for the student edition.
    pub hints: Vec<String>,
    /// Explicit cross-reference anchor.
    pub anchor: Option<String>,
    /// Printed reference.
    pub anchor_text: Option<String>,
    /// Authored title.
    pub title: Option<String>,
    /// Appearance of the selection in a marking exercise.
    pub mark: Option<String>,
    /// Names of buckets in a sort activity.
    pub categories: Vec<String>,
    /// Answer matrices and their geometry.
    pub grids: Vec<Grid>,
    /// Localized true and false labels.
    pub truth: [String; 2],
    // The 1.x player expects a second set of box identifiers for
    // ungraded areas emitted again by a worked solution.
    legacy_areas: Vec<(usize, usize)>,
    // Set for an exercise laid over a composed page, which prints nothing.
    pub(crate) overlay: Option<overlay::Overlay>,
    // One entry of the key per item, before they are joined.
    keys: Vec<String>,
    pub(crate) issues: Vec<(BlockId, Issue)>,
}
impl Exercise {
    /// One that asks nothing, for what a style prints without any.
    pub(crate) fn blank(start: BlockId) -> Self {
        Self {
            start,
            end: start.index + 1,
            id: 0,
            ordinal: 0,
            number: String::new(),
            kind: Kind::Open,
            style: String::new(),
            slots: vec![],
            key: String::new(),
            solution: vec![],
            hints: vec![],
            anchor: None,
            anchor_text: None,
            title: None,
            mark: None,
            categories: vec![],
            grids: vec![],
            truth: Default::default(),
            legacy_areas: vec![],
            overlay: None,
            keys: vec![],
            issues: vec![],
        }
    }
}
/// What the author has to look at in an exercise.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Issue {
    Nested,
    UnknownType(String),
    UnreadItem(std::sync::Arc<str>),
    NoAnswer,
    UnknownStyle(String),
}
impl Exercise {
    /// Source interval, including the opening and closing directives.
    pub fn source(&self, chapter: &ParsedChapter) -> Option<SourceRange> {
        if self.start.chapter != chapter.number {
            return None;
        }
        let first = chapter.range(self.start.index)?;
        let last = chapter.range(self.end.checked_sub(1)?)?;
        Some(SourceRange { end: last.end, ..first })
    }
    /// Maximum score. A distracting word is only counted when marked.
    pub fn points(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.graded(self.kind) && (s.kind != SlotKind::Mark || s.correct.contains(&1)))
            .count()
    }
    /// The cells of an answer box in the order in which they are read.
    pub(crate) fn read<'t>(&self, area: usize, cells: &'t [crate::vdt::Cell]) -> Vec<(usize, &'t crate::vdt::Cell)> {
        let grid = self.grids.iter().find(|g| g.area == area);
        let place = |c: &crate::vdt::Cell| grid.map_or(0, |g| g.operation(c.row, c.column));
        let mut out: Vec<_> = cells.iter().map(|c| (place(c), c)).collect();
        out.sort_by_key(|(place, _)| *place);
        // The digits of a number run from left to right in Arabic too.
        if grid.is_some_and(|g| g.rtl && g.kind == Kind::Arithmetic) {
            out.sort_by(|(p, a), (q, b)| (p, a.row).cmp(&(q, b.row)).then(a.bounds.x.total_cmp(&b.bounds.x)));
        }
        out
    }
    /// Exercise-local part of the answer storage key.
    pub fn storage_key(&self, scope: &str) -> String {
        match &self.anchor {
            Some(a) => format!("{scope}:{a}"),
            None => format!("{scope}:#{}.{}", self.ordinal, self.id),
        }
    }
}

/// Frozen assessment state for the lifetime of a composition.
#[derive(Clone, Debug)]
pub struct Exercises {
    pub(crate) values: Vec<Exercise>,
    pub(crate) blocks: BTreeMap<BlockId, BlockSettings>,
    /// Solutions and hints that belong to no exercise.
    pub(crate) outside: Vec<BlockId>,
    /// Solutions directives, with the scope of each. These can introduce
    /// a style even in a chapter with no exercise of its own.
    solutions: Vec<(BlockId, bool)>,
    /// Effective student-facing policy.
    pub digital: DigitalSettings,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct BlockSettings {
    pub hidden: bool,
    pub marker: Option<String>,
    pub prefix: String,
    pub changes: BTreeMap<usize, String>,
    pub replacement: Option<String>,
    pub grid: Option<usize>,
    pub answer: Option<usize>,
}
impl Exercises {
    /// All exercises in document order.
    pub fn all(&self) -> &[Exercise] {
        &self.values
    }
    /// Exercise records in one chapter.
    pub fn chapter(&self, index: usize) -> &[Exercise] {
        let from = self.values.partition_point(|e| e.start.chapter < index);
        let to = self.values.partition_point(|e| e.start.chapter <= index);
        &self.values[from..to]
    }
    /// Resolve a source block to its owning assessment.
    pub fn at(&self, id: BlockId) -> Option<&Exercise> {
        let chapter = self.chapter(id.chapter);
        let past = chapter.partition_point(|e| e.start.index <= id.index);
        chapter.get(past.checked_sub(1)?).filter(|e| id.index < e.end)
    }
}
impl Snapshot {
    /// Style ids needed by the printed exercises and whole-book solutions,
    /// in first-use order. A solutions directive alone still introduces
    /// the default boxes (an empty list). Overlays have no printed boxes.
    /// Returns `None` when no exercise styles need adding to a viewer.
    pub fn printed_exercise_styles(&self) -> Option<Vec<&str>> {
        let ex = self.exercises();
        let mut ids = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut add = |id| {
            if seen.insert(id) {
                ids.push(id);
            }
        };
        let mut book = ex
            .solutions
            .iter()
            .find(|(_, whole)| *whole)
            .filter(|_| {
                self.document()
                    .context()
                    .and_then(|b| b.outline.as_ref())
                    .map_or(!ex.values.is_empty(), |listed| !listed.solved.is_empty())
            })
            .map(|(at, _)| *at);
        let default = || ex.digital.style(None)["id"].as_str().unwrap_or("exercise");
        for e in ex.all().iter().filter(|e| e.overlay.is_none()) {
            if book.is_some_and(|at| at < e.start) {
                add(default());
                book = None;
            }
            add(e.style.as_str());
        }
        if book.is_some() {
            add(default());
        }
        (!ids.is_empty() || !ex.solutions.is_empty()).then_some(ids)
    }

    /// Assessment records and control locations in logical order.
    pub fn exercises(&self) -> &Exercises {
        &self.exercises
    }
}
