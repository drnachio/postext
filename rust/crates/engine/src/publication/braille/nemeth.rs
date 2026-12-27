//! Structural Nemeth transcription. Keep the intermediate six-dot notation
//! readable as Braille ASCII. Never emit a partial or unrecognised symbol.
//! Rule numbers are those of The Nemeth Braille Code, 2022 edition (BANA).
use super::unicode;
use crate::{
    Error, Result,
    math::{Formula, Node},
};
mod modifiers;
mod sequence;
mod shapes;
mod signs;
mod text;
mod writer;
use shapes::{is_shape, shape};
use signs::{function, relation, sign};
use writer::{Last, Writer};

/// Transcribe an already parsed expression without surrounding literary
/// switch indicators. Unsupported notation returns an error. The caller
/// can then offer the original TeX to a transcriber.
pub fn nemeth(expression: &Formula) -> Result<String> {
    // The code has no form for the lines of a proof. As a table of tables
    // the premises could not be told from the conclusion.
    if any(expression.root(), &Node::inference) {
        return Err(Error::Unsupported("proof tree in Nemeth".into()));
    }
    let mut w = Writer::new(expression.root());
    // Every byte must have a cell. A letter with no sign never passes.
    if w.visit(expression.root()).is_none()
        || w.out.trim().is_empty()
        || !w.out.bytes().all(|c| (b' '..=b'_').contains(&c))
    {
        return Err(Error::Unsupported("Nemeth expression".into()));
    }
    Ok(unicode(w.out.trim_end()))
}
pub(super) fn transcribe(tex: &str) -> Option<String> {
    nemeth(&Formula::parse(tex, false).ok()?).ok()
}

/// Two parts one above the other, without a bar between them.
fn barless(n: &Node) -> bool {
    n.name() == "mfrac"
        && n.attribute("linethickness").is_some_and(|v| v.trim_end_matches(char::is_alphabetic).parse() == Ok(0.))
}
fn alone(mut node: &Node) -> &Node {
    while node.name() == "mrow" && node.children().len() == 1 {
        node = &node.children()[0]
    }
    node
}
fn any(node: &Node, test: &impl Fn(&Node) -> bool) -> bool {
    test(node) || node.children().iter().any(|n| any(n, test))
}
