//! In-process Postext. Chapter and resource positions identify separate
//! original sources. Composition never starts a process.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
// Some helpers serve the writers only, which are left out of this build.
#![cfg_attr(not(feature = "publication"), allow(dead_code, unused_imports))]

mod article;
mod book_context;
pub mod citations;
mod utf16;
pub use postext_parse::code;
pub mod color;
pub mod comics;
pub mod composed;
pub mod config;
#[cfg(feature = "publication")]
pub mod cover;
pub mod designs;
pub mod diagrams;
mod engraving;
mod error;
pub mod exercises;
pub mod font;
pub mod forms;
pub mod geometry;
mod graphemes;
pub mod interactive;
mod isbn;
pub mod join;
pub mod language;
mod layout;
pub mod markup;
pub mod math;
pub mod media;
mod numerals;
pub mod paint;
pub mod paragraph;
mod parallel;
pub mod preflight;
mod project;
#[cfg(feature = "publication")]
pub mod publication;
pub mod quality;
mod runtime;
mod sequence;
pub mod shaping;
mod source;
pub mod style;
mod tree;
pub mod vdt;
mod xml;

pub use book_context::BookContext;
pub use engraving::{DrawnSystem, EngravedSystem, Engraving, ScoreRenderer, ScoreRequest};
pub use error::{Diagnostic, Error, Result, Severity};
pub use font::{FontDescriptor, FontFace, FontFallback, FontId, FontLibrary, FontMatching, FontMetrics};
pub use geometry::{Point, Rect, Transform};
pub use interactive::{
    Affinity, Caret, Highlight, HighlightRegion, Hit, LineId, Motion, Navigation, ResourceCaret, ResourceHighlight,
    ResourceRange, Selection, Target, WordStop,
};
pub use language::{Dictionary, Hyphenation, Languages};
pub use layout::edit::{Damage, Edit, Preview, Reflow, Update};
pub use markup::{Block, BlockId, BlockKind, Inline, ParsedChapter, Parser};
pub use numerals::{DigitSystem, format_numeral, parse_number_format};
pub use paint::{
    BalloonInk, Blend, Brush, Cap, Command, Dashed, DisplayList, Effect, EquationInk, GlyphCache, Gradient,
    GradientLine, GradientStop, Group, Ink, Join, LetterInk, Letters, Owner, Path, PathElement, Pen, QrInk, Shape,
    Winding,
};
pub use paragraph::{
    Chip, CodeBox, Composer, EmphasisRule, Equation, Glyph, GlyphRun, HangingSpaces, Initial, InitialNotice,
    InlineBoxKind, Kunten, Line, LineMark, LineMarkKind, LinkUnderline, ListingLine, MeasuredSegment, Measures,
    Opening, Paragraph, Reading, ReadingRun, RubyPosition, TabLeader, TabLeaderKind, TabPlacement, TaskMark,
    WordDivision,
};
pub use parallel::set_worker_limit;
pub use preflight::{PreflightIssue, PreflightOptions, PreflightReport};
pub use project::{
    CONFIG_VERSION, Chapter, Document, FontVariant, Limits, OpenOptions, ProjectReader, Resource, ResourceField,
    ResourceProvider, ResourceTarget, merge_config, picture_path,
};
#[cfg(feature = "publication")]
pub use publication::{Companion, ExportOptions, Format, Manuscript, Metadata, Publication};
pub use runtime::{CancellationToken, ContinuationPolicy, Engine, EngineOptions, Progress, Session, Stage, Workbench};
pub use serde_json::Value as Setting;
pub use shaping::{RunDirection, ShapeOptions, ShapedGlyph, Typesetter};
pub use source::{Offset, Position, Source, SourceRange};
pub use style::{
    Alignment, BookStart, CharacterGrid, CharacterStyle, Color, CropMark, CutLines, Emphasis, InlineCodeStyle, Medium,
    PageStyle, ParagraphStyle, StartCounter, StartNumber, StartPart, Styles, TabAlign, TabLength, TabPosition,
    TabSettings, TabStop, TextLength, TextStyle, WritingMode,
};
pub use tree::{ExchangeBlock, HeldTree};
pub use vdt::{
    Column, Comic, ComicReading, ComicText, ComposedFrame, ComposedModule, ComposedPage, ContinuationMark, DesignRole,
    DieCut, DieHole, FitChange, FitStep, Fragment, FrameText, HeadingSection, LineNumberMark, Location, Page, Paper,
    Part, PictureLabel, PictureLabels, PlacedLine, Plate, PlateArea, ProjectedFragment, ReadingItem, ReflowChange,
    ReflowEvent, Relief, ReliefPlate, Snapshot, Statistics, StripLine, StripNumber, StripPlacement, TaskBox,
    TextContour, TextExclusion, UndrawnLabel, VisualDocument,
};
