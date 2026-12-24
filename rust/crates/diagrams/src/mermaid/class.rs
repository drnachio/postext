//! Class diagrams: classes with their members, namespaces and relations.
use super::{
    common::{SourceLine, label_text},
    draft::{Draft, read_lines, restyle, said, style_line},
    flowchart::read_direction,
};
use crate::{
    model::{Edge, Group, Kind, Line, Node, Note, Parsed, Row, Shape, Side, Tip},
    pattern::re,
    text::trim,
};

fn tip(sign: &str) -> Tip {
    match sign {
        "<|" | "|>" => Tip::Triangle,
        "*" => Tip::Diamond,
        "o" => Tip::OpenDiamond,
        "<" | ">" => Tip::OpenArrow,
        "()" => Tip::Circle,
        _ => Tip::None,
    }
}

/// `List~int~` as `List<int>`.
fn generic(s: &str) -> String {
    re!(r"~([^~]+)~").replace(s, |m| format!("<{}>", m.at(1))).replace('`', "")
}

/// Add a member. One with parentheses is a method.
fn add_member(node: &mut Node, member: &str) {
    let member = trim(member);
    let stem = member.strip_suffix('$');
    let underline = stem.is_some();
    let member = stem.unwrap_or(member);
    let stem = member.strip_suffix('*');
    let italic = stem.is_some();
    let text = generic(trim(stem.unwrap_or(member)));
    let method = re!(r"\(.*\)").test(&text);
    if let Some(rows) = node.compartments.as_mut().and_then(|c| c.get_mut(usize::from(method)))
        && !text.is_empty()
    {
        rows.push(Row { text, italic, underline, ..Row::default() });
    }
}

/// Read a line of the body of a class: its stereotype or a member.
fn add_line(node: &mut Node, text: &str) {
    match re!(r"^<<(.+)>>$").find(text) {
        Some(m) => node.annotation = Some(trim(m.at(1)).into()),
        None => add_member(node, text),
    }
}

#[derive(Default)]
struct Reader {
    /// Class whose body is open.
    open: Option<String>,
    namespace: Option<String>,
}

impl Reader {
    fn class<'d>(&self, draft: &'d mut Draft, name: &str) -> &'d mut Node {
        let id = name.split('~').next().unwrap_or_default().replace('`', "");
        draft.node(&id, || Node {
            label: generic(&name.replace('`', "")),
            shape: Shape::Compartments,
            compartments: Some(vec![vec![]; 2]),
            group: self.namespace.clone(),
            ..Node::default()
        })
    }

    fn read(&mut self, draft: &mut Draft, text: &str) -> bool {
        if let Some(open) = &self.open {
            if text == "}" {
                self.open = None;
            } else {
                add_line(self.class(draft, open), text);
            }
        } else if let Some(m) = re!(r"^direction\s+(\w+)$").find(text) {
            draft.graph.direction = read_direction(m.get(1)).unwrap_or(draft.graph.direction);
        } else if draft.class_def(text) {
        } else if let Some(m) = re!(r"^namespace\s+([\w.-]+)\s*\{$").find(text) {
            let id = m.at(1).to_owned();
            self.namespace = Some(id.clone());
            draft.graph.groups.push(Group { label: id.clone(), id, ..Group::default() });
        } else if text == "}" && self.namespace.is_some() {
            self.namespace = None;
        } else if let Some(m) =
            re!(r#"^class\s+([\w~`.-]+)(?:\s*\["([^"]*)"\])?\s*(?::::([\w-]+))?\s*(\{)?\s*(\})?$"#).find(text)
        {
            let node = self.class(draft, m.at(1));
            if let Some(label) = m.get(2) {
                node.label = label_text(label);
            }
            node.classes.extend(m.get(3).map(Into::into));
            if m.get(4).is_some() && m.get(5).is_none() {
                self.open = Some(node.id.clone());
            }
        } else if let Some(m) = re!(r#"^cssClass\s+"([^"]+)"\s+([\w-]+)$"#)
            .find(text)
            .or_else(|| re!(r"^class\s+([\w,\s]+?)\s+([\w-]+)$").find(text))
        {
            for id in m.at(1).split(',') {
                self.class(draft, trim(id)).classes.push(m.at(2).into());
            }
        } else if let Some((id, style)) = style_line(text) {
            restyle(&mut self.class(draft, id).style, style);
        } else if let Some(m) = re!(r"^<<(.+)>>\s+([\w-]+)$").find(text) {
            self.class(draft, m.at(2)).annotation = Some(trim(m.at(1)).into());
        } else if let Some(m) = re!(r#"^note\s+for\s+([\w-]+)\s+"(.*)"$"#).find(text) {
            self.class(draft, m.at(1));
            draft.graph.notes.push(Note {
                target: m.at(1).into(),
                side: Side::Right,
                text: label_text(m.at(2)),
            });
        } else if re!(r#"^note\s+""#).test(text) || re!(r"^(link|click|callback)\b").test(text) {
            // Known and not drawn.
        } else if let Some(m) = re!(
            r#"^([\w.~`-]+)\s*(?:"([^"]*)"\s*)?(<\||\*|o|<|\(\))?(--|\.\.)(\|>|\*|o|>|\(\))?\s*(?:"([^"]*)"\s*)?([\w.~`-]+)\s*(?::\s*(.+))?$"#
        )
        .find(text)
        {
            let from = self.class(draft, m.at(1)).id.clone();
            let to = self.class(draft, m.at(7)).id.clone();
            draft.connect(Edge {
                from,
                to,
                line: if m.at(4) == ".." { Line::Dotted } else { Line::Solid },
                start: tip(m.at(3)),
                end: tip(m.at(5)),
                min_len: 1,
                start_label: said(m.at(2)),
                end_label: said(m.at(6)),
                label: m.get(8).map(label_text),
                ..Edge::default()
            });
        } else if let Some(m) = re!(r"^([\w~`.-]+)\s*:\s*(.+)$").find(text) {
            add_line(self.class(draft, m.at(1)), trim(m.at(2)));
        } else {
            return false;
        }
        true
    }
}

pub(super) fn parse(lines: &[SourceLine]) -> Parsed {
    let mut draft = Draft::new(Kind::Class);
    let mut reader = Reader::default();
    read_lines(&mut draft, lines, |draft, text| reader.read(draft, text));
    draft.finish()
}
