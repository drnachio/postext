//! Entity-relationship diagrams: entities with their attributes, and the
//! relations between them with their cardinalities.
use super::{
    common::{SourceLine, label_text, unquote},
    draft::{Draft, read_lines, restyle, style_line},
    flowchart::read_direction,
};
use crate::{
    model::{Edge, Kind, Line, Node, Parsed, Row, Shape, Tip},
    pattern::re,
    text::is_space,
};

/// Cardinality by its two signs, whichever side they stand on.
fn tip(signs: &str) -> Tip {
    match signs {
        "|o" | "o|" => Tip::ZeroOne,
        "||" => Tip::One,
        "}o" | "o{" => Tip::ZeroMany,
        "}|" | "|{" => Tip::OneMany,
        _ => Tip::None,
    }
}

/// The entity that some words name, with an alias or without.
fn entity<'d>(draft: &'d mut Draft, words: &str) -> &'d mut Node {
    let words = unquote(words);
    let alias = re!(r#"^([\w-]+)\s*\[\s*"?([^"\]]*)"?\s*\]$"#).find(words);
    let name = alias.as_ref().map_or(words, |m| m.at(1));
    let node = draft.node(name, || Node {
        label: name.into(),
        shape: Shape::Compartments,
        compartments: Some(vec![vec![]]),
        ..Node::default()
    });
    if let Some(m) = alias {
        node.label = m.at(2).into();
    }
    node
}

/// An attribute: its type, name, keys and comment.
fn attribute(text: &str) -> Row {
    let keyed = re!(r#"^([\w()[\],.-]+)\s+([\w*-]+)\s*((?:PK|FK|UK)(?:\s*,\s*(?:PK|FK|UK))*)?\s*("([^"]*)")?$"#);
    let Some(m) = keyed.find(text) else {
        let cells = vec![text.into(), String::new(), String::new(), String::new()];
        return Row { text: text.into(), cells: Some(cells), ..Row::default() };
    };
    let cells = [m.at(1).into(), m.at(2).into(), m.at(3).replace(is_space, ""), m.at(5).into()];
    let said: Vec<&str> = cells.iter().map(String::as_str).filter(|c| !c.is_empty()).collect();
    Row { text: said.join(" "), cells: Some(cells.into()), ..Row::default() }
}

/// Read a line. `open` is the entity whose attributes are being listed.
fn read(draft: &mut Draft, open: &mut Option<String>, text: &str) -> bool {
    if let Some(name) = open {
        if text == "}" {
            *open = None;
        } else if let Some(rows) = draft.node(name, Node::default).compartments.as_mut().and_then(|c| c.first_mut()) {
            rows.push(attribute(text));
        }
    } else if let Some(m) = re!(r"^direction\s+(\w+)$").find(text) {
        draft.graph.direction = read_direction(m.get(1)).unwrap_or(draft.graph.direction);
    } else if draft.class_def(text) {
    } else if let Some(m) = re!(r"^(.+?)\s*\{$").find(text) {
        *open = Some(entity(draft, m.at(1)).id.clone());
    } else if let Some(m) =
        re!(r#"^([\w"-][\w\s"-]*?)\s*(\|o|\|\||\}o|\}\|)(--|\.\.)(o\||\|\||o\{|\|\{)\s*([\w"-][\w\s"-]*?)\s*:\s*(.+)$"#)
            .find(text)
    {
        let from = entity(draft, m.at(1)).id.clone();
        let to = entity(draft, m.at(5)).id.clone();
        draft.connect(Edge {
            from,
            to,
            line: if m.at(3) == ".." { Line::Dotted } else { Line::Solid },
            start: tip(m.at(2)),
            end: tip(m.at(4)),
            min_len: 1,
            label: Some(label_text(m.at(6))),
            ..Edge::default()
        });
    } else if let Some(m) = re!(r"^class\s+([\w,\s]+?)\s+([\w-]+)$").find(text) {
        for id in m.at(1).split(',') {
            entity(draft, id).classes.push(m.at(2).into());
        }
    } else if let Some((id, style)) = style_line(text) {
        restyle(&mut entity(draft, id).style, style);
    } else if re!(r#"^([\w"-]+)$"#).test(text) {
        entity(draft, text);
    } else {
        return false;
    }
    true
}

pub(super) fn parse(lines: &[SourceLine]) -> Parsed {
    // Cardinalities in words stand for their signs.
    let words = re!(r"\bonly one\b|\bexactly one\b");
    let lines: Vec<SourceLine> =
        lines.iter().map(|l| SourceLine { text: words.replace(&l.text, |_| "||".into()), ..*l }).collect();
    let mut draft = Draft::new(Kind::Er);
    let mut open = None;
    read_lines(&mut draft, &lines, |draft, text| read(draft, &mut open, text));
    draft.finish()
}
