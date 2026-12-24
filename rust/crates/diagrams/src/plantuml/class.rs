//! Class diagrams: classes and their kin with fields and methods, relations
//! with their ends and labels, packages and notes.
use crate::{
    mermaid::common::{SourceLine, label_text, unquote},
    model::{Direction, Edge, Graph, Group, Kind, Line, Model, Node, Note, Parsed, Row, Shape, Side, Skipped, Tip},
    pattern::re,
    text::trim,
};
use std::collections::HashMap;

fn tip(sign: &str) -> Tip {
    match sign {
        "<|" | "|>" | "^" => Tip::Triangle,
        "*" => Tip::Diamond,
        "o" => Tip::OpenDiamond,
        "<" | ">" => Tip::OpenArrow,
        "x" => Tip::Cross,
        "+" => Tip::Circle,
        "}" | "{" => Tip::Many,
        _ => Tip::None,
    }
}

/// A field or a method. `{static}` underlines it and `{abstract}` slants it.
fn member(raw: &str) -> Row {
    let still = re!(r"\{(static|classifier)\}\s*");
    let open = re!(r"\{abstract\}\s*");
    let (underline, italic) = (still.test(raw), open.test(raw));
    let text = open.replace_first(&still.replace_first(raw, ""), "");
    Row { text: trim(&text).into(), cells: None, italic, underline }
}

struct Reader {
    graph: Graph,
    nodes: HashMap<String, usize>,
    /// The packages open at this line, the innermost last.
    packages: Vec<String>,
    title: Option<String>,
    /// The class whose body is open, and whether it is an `enum`.
    open: Option<(usize, bool)>,
    /// The note that is open, with its lines.
    note: Option<(Note, Vec<String>)>,
}

pub(super) fn parse(lines: &[SourceLine]) -> Parsed {
    let mut reader = Reader {
        graph: Graph::new(Kind::Class),
        nodes: HashMap::new(),
        packages: vec![],
        title: None,
        open: None,
        note: None,
    };
    let mut skipped = Vec::new();
    for SourceLine { line, text } in lines {
        if !reader.line(text) {
            skipped.push(Skipped { line: *line, text: text.clone() });
        }
    }
    let title = reader.title.filter(|t| !t.is_empty());
    Parsed { title, skipped, ..Parsed::new(Model::Graph(reader.graph)) }
}

impl Reader {
    fn node(&mut self, raw: &str, label: Option<String>) -> usize {
        let id = unquote(raw);
        if let Some(&index) = self.nodes.get(id) {
            if let Some(label) = label {
                self.graph.nodes[index].label = label;
            }
            return index;
        }
        let order = self.graph.nodes.len();
        self.nodes.insert(id.into(), order);
        self.graph.nodes.push(Node {
            id: id.into(),
            label: label.unwrap_or_else(|| id.into()),
            shape: Shape::Compartments,
            compartments: Some(vec![vec![], vec![]]),
            group: self.packages.last().cloned(),
            order,
            ..Node::default()
        });
        order
    }

    fn id(&mut self, raw: &str) -> String {
        let index = self.node(raw, None);
        self.graph.nodes[index].id.clone()
    }

    fn member(&mut self, node: usize, raw: &str, values: bool) {
        let row = member(raw);
        let Some([fields, methods]) = self.graph.nodes[node].compartments.as_deref_mut() else { return };
        if values {
            let names = row.text.split(',').map(trim).filter(|t| !t.is_empty());
            fields.extend(names.map(|t| Row { text: t.into(), ..Row::default() }));
        } else if re!(r"\(.*\)").test(&row.text) {
            methods.push(row);
        } else if !row.text.is_empty() {
            fields.push(row);
        }
    }

    fn edge(&mut self, edge: Edge) {
        self.graph.edges.push(Edge { min_len: 1, order: self.graph.edges.len(), ..edge });
    }

    /// Read a line. False when it says nothing that is known.
    fn line(&mut self, text: &str) -> bool {
        if let Some((note, lines)) = &mut self.note {
            if re!(r"^end\s*note$", "i").test(text) {
                note.text = label_text(&lines.join("\n"));
                self.graph.notes.push(std::mem::take(note));
                self.note = None;
            } else {
                lines.push(text.into());
            }
            return true;
        }
        if let Some((node, values)) = self.open {
            if text == "}" {
                self.open = None;
            } else if !["--", "..", "==", "__"].iter().any(|rule| text.starts_with(rule)) {
                self.member(node, text, values);
            }
            return true;
        }
        if let Some(m) = re!(r"^title\s+(.+)$").find(text) {
            self.title = Some(label_text(m.at(1)));
        } else if text == "left to right direction" {
            self.graph.direction = Direction::Lr;
        } else if text == "top to bottom direction" {
            self.graph.direction = Direction::Tb;
        } else if re!(r"^(hide|show|set|remove|restore)\b").test(text) {
        } else if let Some(m) = re!(
            r#"^(package|namespace|folder|frame|rectangle)\s+("[^"]+"|[\w.:-]+)(?:\s+as\s+\w+)?(?:\s+<<[^>]*>>)?\s*(?:#\S+)?\s*\{$"#
        )
        .find(text)
        {
            let id = unquote(m.at(2)).to_owned();
            let parent = self.packages.last().cloned();
            self.graph.groups.push(Group { id: id.clone(), label: id.clone(), parent, ..Group::default() });
            self.packages.push(id);
        } else if text == "}" && !self.packages.is_empty() {
            self.packages.pop();
        } else if let Some(m) = re!(
            r"^(abstract\s+class|abstract|class|interface|enum|annotation|entity|struct|record|exception|metaclass|protocol|circle|diamond)\s+(.+)$"
        )
        .find(text)
        {
            return self.class(m.at(1), trim(m.at(2)));
        } else if let Some(m) =
            re!(r#"^note\s+(left|right|top|bottom)\s+of\s+("[^"]+"|[\w.]+)\s*(?::\s*(.*))?$"#).find(text)
        {
            let side = match m.at(1) {
                "left" => Side::Left,
                "right" => Side::Right,
                "top" => Side::Top,
                _ => Side::Bottom,
            };
            let note = Note { target: self.id(m.at(2)), side, text: String::new() };
            match m.get(3) {
                Some(words) => {
                    let text = label_text(&words.replace("\\n", "\n"));
                    self.graph.notes.push(Note { text, ..note });
                }
                None => self.note = Some((note, vec![])),
            }
        } else if !self.relation(text) {
            let Some(m) = re!(r#"^("[^"]+"|[\w.]+)\s*:\s*(.+)$"#).find(text) else { return false };
            let node = self.node(m.at(1), None);
            self.member(node, m.at(2), false);
        }
        true
    }

    /// `A "1" *-- "many" B : label`.
    fn relation(&mut self, text: &str) -> bool {
        let Some(m) = re!(
            r#"^("[^"]+"|[\w.$:]+)\s*(?:"([^"]*)"\s*)?(<\||\^|\*|o|<|#|x|\+|\})?(-+|\.+)(?:(?:up|down|left|right|u|d|l|r)(?:-+|\.+))?(\|>|\^|\*|o|>|#|x|\+|\{)?\s*(?:"([^"]*)"\s*)?("[^"]+"|[\w.$:]+)\s*(?::\s*(.+))?$"#
        )
        .find(text) else {
            return false;
        };
        let said = |s: &str| Some(s.to_owned()).filter(|s| !s.is_empty());
        // The mark that tells which way to read a label is dropped.
        let label = m.get(8).map(|label| {
            let label = re!(r"\s*[<>]\s*$").replace_first(label, "");
            label_text(&re!(r"^\s*[<>]\s*").replace_first(&label, ""))
        });
        let edge = Edge {
            from: self.id(m.at(1)),
            to: self.id(m.at(7)),
            label,
            line: if m.at(4).starts_with('.') { Line::Dotted } else { Line::Solid },
            start: tip(m.at(3)),
            end: tip(m.at(5)),
            start_label: said(m.at(2)),
            end_label: said(m.at(6)),
            ..Edge::default()
        };
        self.edge(edge);
        true
    }

    /// `class "Name" as N<T> <<mark>> extends A implements B, C {`.
    fn class(&mut self, kind: &str, rest: &str) -> bool {
        let values = kind == "enum";
        let body = rest.ends_with('{');
        let mut rest = trim(rest.strip_suffix('{').unwrap_or(rest));
        // A body on the same line: `enum Size { SMALL, LARGE }`.
        let inline = re!(r"\{([^{}]*)\}$").find(rest);
        if let Some(m) = &inline {
            rest = trim(&rest[..m.start()]);
        }
        let mark = re!(r"<<\s*([^>]+?)\s*>>").find(rest).map(|m| m.at(1).to_owned());
        let rest = re!(r"<<[^>]*>>").replace_first(rest, "");
        let rest = re!(r"\s+#\S+").replace(&rest, |_| String::new());
        let rest = trim(&rest);
        let (name, parents) = match re!(r"\s+(extends|implements)\s+").find(rest) {
            Some(m) => (trim(&rest[..m.start()]), &rest[m.start()..]),
            None => (rest, ""),
        };
        let Some(m) = re!(r#"^("[^"]+"|\S+?)(?:<([^>]+)>)?(?:\s+as\s+("[^"]+"|\S+))?$"#).find(name) else {
            return false;
        };
        let mut label = unquote(m.at(1)).to_owned();
        if let Some(of) = m.get(2) {
            label = format!("{label}<{of}>");
        }
        let node = self.node(m.get(3).unwrap_or(m.at(1)), Some(label));
        let usual = match kind {
            "interface" | "annotation" => Some(kind),
            "enum" => Some("enumeration"),
            kind if kind.starts_with("abstract") => Some("abstract"),
            _ => None,
        };
        if let Some(mark) = mark.or(usual.map(Into::into)) {
            self.graph.nodes[node].annotation = Some(mark);
        }
        for m in re!(r"(extends|implements)\s+(.+?)(?=\s+(?:extends|implements)\s|$)").all(parents) {
            for parent in m.at(2).split(',') {
                let edge = Edge {
                    from: self.id(parent),
                    to: self.graph.nodes[node].id.clone(),
                    line: if m.at(1) == "implements" { Line::Dotted } else { Line::Solid },
                    start: Tip::Triangle,
                    ..Edge::default()
                };
                self.edge(edge);
            }
        }
        if let Some(m) = inline {
            for part in m.at(1).split([';', ',']) {
                self.member(node, part, values);
            }
        }
        if body {
            self.open = Some((node, values));
        }
        true
    }
}
