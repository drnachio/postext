//! Neutral molecular formulae and reaction arrows. Keep phase expressions
//! separate from atom counts. Charges, bonds and tagged arrows need a
//! dedicated chemistry grammar and are rejected rather than approximated.
use super::{Node, parser::bad, symbols};
use crate::Result;

fn upright(s: &str) -> Node {
    let mut symbol = Node::token("mi", s);
    if s.len() == 1 {
        symbol = symbol.attr("mathvariant", "normal")
    }
    Node::row(vec![symbol])
}
fn subscript(s: &str) -> Node {
    // Match the source writer's zero-width strut. This leaves the
    // element's advance unchanged and aligns subscripts after groups.
    let phantom = Node::group("mphantom", vec![Node::token("mi", "A")]);
    let strut = Node::group("mpadded", vec![phantom]).attr("width", "0");
    let digits = Node::group("mpadded", vec![Node::token("mn", s)]).attr("height", "0");
    Node::group("msub", vec![Node::row(vec![Node::row(vec![strut])]), Node::row(vec![Node::row(vec![digits])])])
}
pub(super) fn molecule(mut source: &str) -> Result<Node> {
    let mut children = Vec::new();
    let mut coefficient = true;
    let mut depth = 0;
    while !source.is_empty() {
        if children.len() >= 4096 {
            return Err(crate::Error::Limit("formula chemistry"));
        }
        source = source.trim_start();
        let Some(&next) = source.as_bytes().first() else { break };
        let n = match next {
            b'+' | b'-' if source.starts_with("->") || source.starts_with('+') => {
                if coefficient || depth != 0 {
                    return Err(bad("reaction operator"));
                }
                coefficient = true;
                children.push(Node::row(vec![]));
                if next == b'+' {
                    children.push(Node::token("mo", "+"))
                } else {
                    children.push(Node::row(vec![Node::token("mo", "⟶").attr("stretchy", "false")]))
                }
                children.push(Node::row(vec![]));
                if next == b'+' { 1 } else { 2 }
            }
            b'(' => {
                depth += 1;
                if ["(aq)", "(s)", "(g)", "(l)"].iter().any(|tag| source.starts_with(tag)) {
                    children.push(Node::token("mspace", "").attr("width", "0.111em"));
                }
                children.push(symbols::simple('('));
                1
            }
            b')' if depth > 0 => {
                depth -= 1;
                children.push(symbols::simple(')'));
                1
            }
            c if c.is_ascii_alphabetic() => {
                let n = source.bytes().take_while(u8::is_ascii_alphabetic).count();
                children.push(upright(&source[..n]));
                coefficient = false;
                n
            }
            c if c.is_ascii_digit() => {
                let n = source.bytes().take_while(u8::is_ascii_digit).count();
                if coefficient {
                    children.push(Node::token("mn", &source[..n]));
                    children.push(symbols::space("0.167em"));
                } else {
                    children.push(subscript(&source[..n]))
                }
                n
            }
            _ => return Err(bad("chemistry syntax")),
        };
        source = &source[n..];
    }
    if coefficient || depth != 0 {
        return Err(bad("incomplete chemical formula"));
    }
    Ok(Node::row(children))
}
