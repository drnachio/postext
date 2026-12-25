//! Content that two editions of a document share.
//!
//! `Arc` compares its addresses before its contents only when the content is
//! `Eq`. Geometry in floating point cannot derive it. Coordinates placed on a
//! page are always finite, so each of these values equals itself, and a page
//! that kept its lines is compared without reading a single glyph.
use super::model::{
    Callout, Cell, Column, ContentsDesign, Decoration, Fragment, Image, NoteArea, Object, Page, PartBand, PartElement,
    PlacedLine, RunningElement, Table, TablePart,
};
use crate::paragraph::{Glyph, GlyphRun, Line, Opening, Paragraph};

macro_rules! shared {
    ($($kind:ty),* $(,)?) => { $(impl Eq for $kind {})* };
}
shared!(
    Callout,
    Cell,
    Column,
    ContentsDesign,
    Decoration,
    Fragment,
    Glyph,
    GlyphRun,
    Image,
    Line,
    NoteArea,
    Object,
    Opening,
    Page,
    Paragraph,
    PartBand,
    PartElement,
    PlacedLine,
    RunningElement,
    Table,
    TablePart,
);
shared!(super::BoxPaint, super::CalloutArt, super::ComposedPage, super::Diagram, super::HeadingBand, super::TableFrame);
shared!(crate::ParagraphStyle);
