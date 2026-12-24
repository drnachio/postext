//! State diagrams: states, starts and ends, composites, choices, forks,
//! descriptions and notes.
use super::{
    common::{SourceLine, label_text},
    draft::{Draft, read_lines, restyle, style_line},
    flowchart::{member_of, read_direction},
};
use crate::{
    model::{Edge, Graph, Group, Kind, Node, Note, Parsed, Shape, Side, Tip},
    pattern::re,
    text::trim,
};

/// The open composites by their place in the graph, the innermost last.
#[derive(Default)]
struct Scope(Vec<usize>);

impl Scope {
    fn id(&self, draft: &Draft) -> Option<String> {
        self.0.last().map(|g| draft.graph.groups[*g].id.clone())
    }

    fn open(&mut self, draft: &mut Draft, id: &str, label: String) {
        let parent = self.id(draft);
        self.0.push(draft.graph.groups.len());
        draft.graph.groups.push(Group { id: id.into(), label, parent, ..Group::default() });
    }

    /// The state that some words name. Each composite has a start and an end
    /// of its own: `[*]` is the start where a transition leaves it.
    fn state<'d>(&self, draft: &'d mut Draft, name: &str, leaves: bool) -> &'d mut Node {
        let mut id = trim(name);
        let mut class = None;
        if let Some(m) = re!(r":::([\w-]+)$").find(id) {
            class = Some(m.at(1));
            id = trim(&id[..m.start()]);
        }
        let group = self.id(draft);
        if id == "[*]" {
            let (word, shape) = if leaves { ("start", Shape::Start) } else { ("end", Shape::End) };
            let id = format!("{}__{word}", group.as_deref().unwrap_or_default());
            return draft.node(&id, || Node { shape, group, ..Node::default() });
        }
        let node = draft.node(id, || Node { label: id.into(), shape: Shape::Round, group, ..Node::default() });
        if let Some(class) = class.filter(|class| !node.classes.iter().any(|c| c == class)) {
            node.classes.push(class.into());
        }
        node
    }

    fn read(&mut self, draft: &mut Draft, text: &str) -> bool {
        if let Some(m) = re!(r"^direction\s+(\w+)$").find(text) {
            if let Some(direction) = read_direction(m.get(1)) {
                match self.0.last() {
                    Some(g) => draft.graph.groups[*g].direction = Some(direction),
                    None => draft.graph.direction = direction,
                }
            }
        } else if draft.class_def(text) {
        } else if let Some(m) = re!(r"^class\s+([^\s]+)\s+([\w-]+)$").find(text) {
            for id in m.at(1).split(',') {
                self.state(draft, id, false).classes.push(m.at(2).into());
            }
        } else if let Some((id, style)) = style_line(text) {
            restyle(&mut self.state(draft, id, false).style, style);
        } else if let Some(m) = re!(r#"^state\s+"([^"]*)"\s+as\s+([\w-]+)\s*(\{)?$"#)
            .find(text)
            .or_else(|| re!(r#"^state\s+([\w-]+)\s+as\s+"([^"]*)"\s*(\{)?$"#).find(text))
        {
            // The words come first only right after `state` and one space.
            let (id, words) = if text.starts_with("state \"") { (m.at(2), m.at(1)) } else { (m.at(1), m.at(2)) };
            let label = label_text(words);
            if m.get(3).is_some() {
                self.open(draft, id, label);
            } else {
                self.state(draft, id, false).label = label;
            }
        } else if let Some(m) = re!(r"^state\s+([\w-]+)\s*(<<(choice|fork|join)>>)?\s*(\{)?$").find(text) {
            let id = m.at(1);
            if m.get(4).is_some() {
                self.open(draft, id, id.into());
            } else {
                let state = self.state(draft, id, false);
                if let Some(form) = m.get(3) {
                    state.shape = if form == "choice" { Shape::Diamond } else { Shape::Bar };
                    state.label.clear();
                }
            }
        } else if text == "}" {
            self.0.pop();
        } else if text == "--" || re!(r"^end\s+note$", "i").test(text) {
        } else if let Some(m) = re!(r"^note\s+(left|right)\s+of\s+([\w-]+)\s*(?::\s*(.*))?$", "i").find(text) {
            // Without words the next line that is no statement gives them.
            self.state(draft, m.at(2), false);
            let side = if m.at(1).eq_ignore_ascii_case("left") { Side::Left } else { Side::Right };
            draft.graph.notes.push(Note { target: m.at(2).into(), side, text: label_text(m.at(3)) });
        } else if let Some(m) = re!(r"^(.+?)\s*-->\s*(.+?)(?:\s*:\s*(.*))?$").find(text) {
            let from = self.state(draft, m.at(1), true).id.clone();
            let to = self.state(draft, m.at(2), false).id.clone();
            let label = m.get(3).filter(|l| !l.is_empty()).map(label_text);
            draft.connect(Edge { from, to, label, end: Tip::Arrow, min_len: 1, ..Edge::default() });
        } else if let Some(m) = re!(r"^([\w-]+)\s*:\s*(.+)$").find(text) {
            // Descriptions go under the name.
            let state = self.state(draft, m.at(1), false);
            state.label = format!("{}\n{}", state.label, label_text(m.at(2)));
        } else if re!(r"^([\w-]+)$").test(text) {
            self.state(draft, text, false);
        } else if let Some(note) = draft.graph.notes.last_mut().filter(|n| n.text.is_empty()) {
            note.text = label_text(text);
        } else {
            return false;
        }
        true
    }
}

/// A transition into a composite goes to its first state and one out of it
/// leaves its last. The node that stood for it is dropped.
fn enter_composites(graph: &mut Graph) {
    for g in 0..graph.groups.len() {
        let id = graph.groups[g].id.clone();
        let stands = |n: &Node| n.id == id && n.group.as_ref() != Some(&id);
        let Some(at) = graph.nodes.iter().position(stands) else { continue };
        let inside: Vec<&Node> =
            graph.nodes.iter().filter(|n| n.id != id && member_of(&graph.groups, n.group.as_deref(), &id)).collect();
        let own = || inside.iter().filter(|n| !matches!(n.shape, Shape::Start | Shape::End));
        let first = own().next().or(inside.first()).map(|n| n.id.clone());
        let last = own().next_back().or(inside.last()).map(|n| n.id.clone());
        let Some((first, last)) = first.zip(last) else { continue };
        for edge in &mut graph.edges {
            if edge.to == id {
                edge.to.clone_from(&first);
            }
            if edge.from == id {
                edge.from.clone_from(&last);
            }
        }
        let node = graph.nodes.remove(at);
        let group = &mut graph.groups[g];
        if node.label != id && group.label == id {
            group.label = node.label;
        }
    }
}

pub(super) fn parse(lines: &[SourceLine]) -> Parsed {
    let mut draft = Draft::new(Kind::State);
    let mut scope = Scope::default();
    read_lines(&mut draft, lines, |draft, text| scope.read(draft, text));
    enter_composites(&mut draft.graph);
    draft.finish()
}
