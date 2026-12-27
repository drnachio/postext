//! The part of XPath in which the rules are written.
mod eval;
mod parse;

pub(super) use eval::{Asks, Found};
pub(super) use parse::parse;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Compare {
    Same,
    Other,
    Less,
    More,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Axis {
    Child,
    This,
    Parent,
    Inside,
    ThisAndInside,
    Around,
    Before,
    After,
    Attribute,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Test {
    Name(&'static str),
    Any,
    Text,
    Node,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Call {
    Name,
    Count,
    Contains,
    Not,
    Translate,
    Length,
    Last,
    Position,
    /// What the rules said on the way to this node, as it stands now.
    Grammar,
    /// Class of a sign or a unit.
    Category,
    /// Length of a text in whole characters.
    Characters,
}
#[derive(Debug)]
pub(super) struct Step {
    pub axis: Axis,
    pub test: Test,
    pub only: Vec<Expression>,
}
#[derive(Debug)]
pub(super) enum Expression {
    Any(Vec<Expression>),
    All(Vec<Expression>),
    Compare(Compare, Box<[Expression; 2]>),
    Less(Box<[Expression; 2]>),
    Union(Vec<Expression>),
    /// Nodes found in one way and the steps from them.
    From(Box<Expression>, Vec<Expression>, Vec<Step>),
    Path(Vec<Step>),
    Number(f64),
    Text(&'static str),
    Call(Call, Vec<Expression>),
    /// Asked in code, not in XPath.
    Custom(&'static str),
}
