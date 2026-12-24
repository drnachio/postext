//! Flowcharts: nodes and their shapes, chains of edges, fans, subgraphs,
//! classes, styles and links.
use super::{
    common::{SourceLine, label_text, read_style_list, safe_link, split_statements, unquote},
    draft::{Draft, restyle, said, style_line},
};
use crate::{
    model::{Direction, Edge, Graph, Group, Kind, Line, Node, Parsed, Shape, SourceStyle, Tip},
    pattern::re,
    text::{is_space, number, trim},
};

/// `TB`, `TD`, `BT`, `LR` or `RL`.
pub(crate) fn read_direction(word: Option<&str>) -> Option<Direction> {
    Some(match trim(word?).to_uppercase().as_str() {
        "TB" | "TD" => Direction::Tb,
        "BT" => Direction::Bt,
        "LR" => Direction::Lr,
        "RL" => Direction::Rl,
        _ => return None,
    })
}

/// Whether the group `inner` is `outer` or stands inside it.
pub(crate) fn member_of(groups: &[Group], inner: Option<&str>, outer: &str) -> bool {
    let mut group = inner;
    // Groups of one name may hold each other, hence the bound.
    for _ in 0..64 {
        match group {
            None => return false,
            Some(id) if id == outer => return true,
            Some(id) => group = groups.iter().find(|g| g.id == id).and_then(|g| g.parent.as_deref()),
        }
    }
    false
}

/// What opens a shape, what closes it and the shape for each end. The
/// longest openers come first.
const SHAPES: [(&str, &[(&str, Shape)]); 12] = [
    ("(((", &[(")))", Shape::DoubleCircle)]),
    ("((", &[("))", Shape::Circle)]),
    ("([", &[("])", Shape::Stadium)]),
    ("[[", &[("]]", Shape::Subroutine)]),
    ("[(", &[(")]", Shape::Cylinder)]),
    ("{{", &[("}}", Shape::Hexagon)]),
    ("[/", &[("/]", Shape::Parallelogram), ("\\]", Shape::Trapezoid)]),
    ("[\\", &[("\\]", Shape::ParallelogramAlt), ("/]", Shape::TrapezoidAlt)]),
    ("(", &[(")", Shape::Round)]),
    ("[", &[("]", Shape::Rect)]),
    ("{", &[("}", Shape::Diamond)]),
    (">", &[("]", Shape::Asymmetric)]),
];

/// Shapes by name, as in `A@{ shape: … }`.
fn named_shape(name: &str) -> Option<Shape> {
    Some(match name {
        "rect" | "proc" | "process" | "rectangle" => Shape::Rect,
        "rounded" | "event" => Shape::Round,
        "stadium" | "pill" | "terminal" => Shape::Stadium,
        "subproc" | "subprocess" | "fr-rect" | "subroutine" => Shape::Subroutine,
        "cyl" | "cylinder" | "database" | "db" => Shape::Cylinder,
        "circle" | "circ" => Shape::Circle,
        "sm-circ" | "start" | "f-circ" => Shape::Start,
        "dbl-circ" | "double-circle" => Shape::DoubleCircle,
        "fr-circ" | "stop" => Shape::End,
        "diam" | "diamond" | "decision" | "question" => Shape::Diamond,
        "hex" | "hexagon" | "prepare" => Shape::Hexagon,
        "lean-r" | "lean-right" | "in-out" => Shape::Parallelogram,
        "lean-l" | "lean-left" | "out-in" => Shape::ParallelogramAlt,
        "trap-b" | "trapezoid" | "priority" => Shape::Trapezoid,
        "trap-t" | "inv-trapezoid" | "manual" => Shape::TrapezoidAlt,
        "doc" | "document" => Shape::Document,
        "notch-rect" | "card" | "notched" => Shape::Note,
        "odd" | "flag" => Shape::Asymmetric,
        "fork" | "join" => Shape::Bar,
        _ => return None,
    })
}

/// A node as one place of the source names it.
#[derive(Default)]
struct Mention<'t> {
    id: &'t str,
    label: Option<String>,
    shape: Option<Shape>,
    classes: Vec<&'t str>,
    icon: Option<String>,
}

/// Where a label that starts at `from` ends, the length of what closes it
/// and its shape. Quoted words and nested brackets are passed over.
fn find_closer(s: &str, from: usize, closers: &[(&str, Shape)]) -> Option<(usize, usize, Shape)> {
    let last = closers[0].0.chars().next_back()?;
    let open = match last {
        ')' => '(',
        ']' => '[',
        _ => '{',
    };
    let mut quote = None;
    let mut depth = 0usize;
    for (i, c) in s[from..].char_indices() {
        let i = from + i;
        if quote.is_some() {
            quote = quote.filter(|q| *q != c);
        } else if matches!(c, '"' | '`') {
            quote = Some(c);
        } else if let Some((closer, shape)) = closers.iter().find(|(cl, _)| depth == 0 && s[i..].starts_with(cl)) {
            return Some((i, closer.len(), *shape));
        } else if c == open {
            depth += 1;
        } else if c == last {
            depth = depth.saturating_sub(1);
        }
    }
    None
}

/// Read `shape: …, label: "…", icon: "…"` into a mention.
fn read_data(body: &str, node: &mut Mention<'_>) {
    for m in re!(r#"([\w-]+)\s*:\s*("(?:[^"\\]|\\.)*"|[^,}]+)"#).all(body) {
        let value = unquote(m.at(2));
        match m.at(1).to_ascii_lowercase().as_str() {
            "shape" => node.shape = named_shape(&value.to_lowercase()).or(node.shape),
            "label" => node.label = Some(label_text(value)),
            "icon" => node.icon = Some(re!(r"^[\w-]+:").replace_first(value, "")),
            _ => {}
        }
    }
}

/// Read a node at `from`: its id, shape and label, `@{…}` and `:::class`.
fn read_node(s: &str, from: usize) -> Option<(Mention<'_>, usize)> {
    let id = re!(r#"^[^\s\-=.~&;:<>[\](){}|"'`,@]+(?:[-.](?![-.=>ox]|$)[^\s\-=.~&;:<>[\](){}|"'`,@]+)*"#);
    let id = id.find(&s[from..])?.at(0);
    let mut node = Mention { id, ..Mention::default() };
    let mut i = from + id.len();
    let shaped = SHAPES.iter().filter(|(opener, _)| s[i..].starts_with(opener));
    if let Some((label, (end, closer, shape))) =
        shaped.map(|(opener, closers)| (i + opener.len(), closers)).find_map(|(l, c)| Some((l, find_closer(s, l, c)?)))
    {
        node.label = Some(label_text(&s[label..end]));
        node.shape = Some(shape);
        i = end + closer;
    }
    if let Some(data) = s[i..].strip_prefix("@{")
        && let Some(close) = data.find('}')
    {
        read_data(&data[..close], &mut node);
        i += close + 3;
    }
    while let Some(m) = re!(r"^:::([\w-]+)").find(&s[i..]) {
        node.classes.push(m.at(1));
        i += m.end();
    }
    Some((node, i))
}

/// Read `A & B & C` at `from`.
fn read_fan(s: &str, from: usize) -> Option<(Vec<Mention<'_>>, usize)> {
    let mut nodes = Vec::new();
    let mut i = skip_space(s, from);
    while let Some((node, end)) = read_node(s, i) {
        nodes.push(node);
        i = skip_space(s, end);
        if !s[i..].starts_with('&') {
            break;
        }
        i = skip_space(s, i + 1);
    }
    (!nodes.is_empty()).then_some((nodes, i))
}

fn skip_space(s: &str, from: usize) -> usize {
    s.len() - s[from..].trim_start_matches(is_space).len()
}

fn tip(sign: &str) -> Tip {
    match sign {
        "<" | ">" => Tip::Arrow,
        "o" => Tip::Circle,
        "x" => Tip::Cross,
        _ => Tip::None,
    }
}

/// Read an edge at `from` with its length, its ends and its label, which
/// stands inside (`-- yes -->`) or after it (`-->|yes|`). The edge comes
/// without its nodes.
fn read_edge(s: &str, from: usize) -> Option<(Edge, usize)> {
    let rest = &s[from..];
    let ranks = |length: usize, head: &str| length.saturating_sub(if head.is_empty() { 2 } else { 1 }).max(1);
    if let Some(m) = re!(r"^([<ox])?(--|==|-\.)(?=\s)").find(rest) {
        let after = &rest[m.end()..];
        let (line, close) = match m.at(2) {
            "--" => (Line::Solid, re!(r#"(-{2,})([>ox])?(?=[\s\w"[(]|$)|(-{3,})"#)),
            "==" => (Line::Thick, re!(r#"(={2,})([>ox])?(?=[\s\w"[(]|$)|(={3,})"#)),
            _ => (Line::Dotted, re!(r"\.(-+)([>ox])?")),
        };
        if let Some(c) = close.find(after).filter(|c| !trim(&after[..c.start()]).is_empty()) {
            let (stroke, head) = (c.at(1), c.at(2));
            // A stroke that runs into other signs has no head.
            let length = if stroke.is_empty() { c.at(0).len() } else { stroke.len() };
            let edge = Edge {
                line,
                start: tip(m.at(1)),
                end: tip(head),
                min_len: if line == Line::Dotted { length } else { ranks(length, head) },
                label: said(&label_text(&after[..c.start()])),
                ..Edge::default()
            };
            return Some((edge, from + m.end() + c.end()));
        }
    }
    let m = re!(r"^([<ox])?(?:(-{2,})|(={2,})|-(\.+)-|(~{3,}))([>ox](?=[\s|]|$)|>)?").find(rest)?;
    let head = m.at(6);
    let strokes = [(2, Line::Solid), (3, Line::Thick), (4, Line::Dotted), (5, Line::Invisible)];
    let (length, line) = strokes.into_iter().find_map(|(group, line)| Some((m.get(group)?.len(), line)))?;
    if m.get(1).is_some() && (head.is_empty() || line == Line::Invisible) {
        return None;
    }
    let min_len = match line {
        Line::Dotted => length,
        Line::Invisible => ranks(length, ""),
        _ => ranks(length, head),
    };
    let mut edge = Edge { line, start: tip(m.at(1)), end: tip(head), min_len, ..Edge::default() };
    let mut end = from + m.end();
    if let Some(pipe) = re!(r"^\s*\|([^|]*)\|").find(&s[end..]) {
        edge.label = said(&label_text(pipe.at(1)));
        end += pipe.end();
    }
    Some((edge, end))
}

struct Reader {
    draft: Draft,
    /// Places of the open subgraphs, the innermost last.
    open: Vec<usize>,
    /// Styles of links by their number, all of them without one.
    link_styles: Vec<(Option<f64>, SourceStyle)>,
}

impl Reader {
    fn graph(&mut self) -> &mut Graph {
        &mut self.draft.graph
    }

    fn touch(&mut self, seen: Mention<'_>) -> &mut Node {
        let group = self.open.last().map(|g| self.draft.graph.groups[*g].id.clone());
        let node = self.draft.node(seen.id, || Node { label: seen.id.into(), group, ..Node::default() });
        if let Some(label) = seen.label {
            node.label = label;
        }
        node.shape = seen.shape.unwrap_or(node.shape);
        node.icon = seen.icon.filter(|i| !i.is_empty()).or(node.icon.take());
        for class in seen.classes {
            if !node.classes.iter().any(|c| c == class) {
                node.classes.push(class.into());
            }
        }
        node
    }

    fn mention(&mut self, id: &str) -> &mut Node {
        self.touch(Mention { id, ..Mention::default() })
    }

    fn group(&mut self, id: &str) -> Option<&mut Group> {
        self.graph().groups.iter_mut().find(|g| g.id == id)
    }

    fn open_group(&mut self, body: &str) {
        let numbered = format!("subgraph-{}", self.graph().groups.len() + 1);
        let (id, label) = if let Some(m) = re!(r"^([^\s[]+)\s*\[(.*)\]\s*$").find(body) {
            (m.at(1).into(), label_text(m.at(2)))
        } else if body.is_empty() || body.starts_with(['"', '`']) {
            (numbered, label_text(body))
        } else {
            (body.split(is_space).next().unwrap_or_default().into(), label_text(body))
        };
        let parent = self.open.last().map(|g| self.draft.graph.groups[*g].id.clone());
        self.open.push(self.draft.graph.groups.len());
        self.graph().groups.push(Group { id, label, parent, ..Group::default() });
    }

    fn statement(&mut self, text: &str, line: usize) {
        if let Some(m) = re!(r"^subgraph\b\s*(.*)$").find(text) {
            self.open_group(trim(m.at(1)));
        } else if text == "end" {
            self.open.pop();
        } else if let Some(m) = re!(r"^direction\s+(\w+)$").find(text) {
            if let Some(direction) = read_direction(m.get(1)) {
                match self.open.last().copied() {
                    Some(g) => self.graph().groups[g].direction = Some(direction),
                    None => self.graph().direction = direction,
                }
            }
        } else if self.draft.class_def(text) {
        } else if let Some(m) = re!(r"^class\s+([^\s]+)\s+([\w-]+)$").find(text) {
            for id in m.at(1).split(',') {
                if let Some(group) = self.group(id) {
                    group.classes.push(m.at(2).into());
                } else {
                    self.touch(Mention { id, classes: vec![m.at(2)], ..Mention::default() });
                }
            }
        } else if let Some((id, style)) = style_line(text) {
            let old = match self.group(id) {
                Some(group) => &mut group.style,
                None => &mut self.mention(id).style,
            };
            restyle(old, style);
        } else if let Some(m) = re!(r"^linkStyle\s+([\d,\s]+|default)\s+(.+)$").find(text) {
            let style = read_style_list(m.at(2));
            if m.at(1) == "default" {
                self.link_styles.push((None, style));
            } else {
                let links = m.at(1).split(',').filter_map(number);
                self.link_styles.extend(links.map(|n| (Some(n), style.clone())));
            }
        } else if let Some(m) = re!(r"^click\s+(\S+)\s+(.*)$").find(text) {
            read_click(self.mention(m.at(1)), trim(m.at(2)));
        } else {
            let read = self.chain(text);
            if read < text.len() {
                self.draft.skip(line, &text[read..]);
            }
        }
    }

    /// Read fans joined by edges. Gives back where the reading stopped.
    fn chain(&mut self, text: &str) -> usize {
        let Some((first, end)) = read_fan(text, 0) else { return 0 };
        let mut left = self.fan(first);
        let mut i = skip_space(text, end);
        while let Some((edge, end)) = read_edge(text, i) {
            let Some((next, end)) = read_fan(text, end) else { break };
            let right = self.fan(next);
            for from in &left {
                for to in &right {
                    self.draft.connect(Edge { from: from.clone(), to: to.clone(), ..edge.clone() });
                }
            }
            left = right;
            i = skip_space(text, end);
        }
        i
    }

    fn fan(&mut self, seen: Vec<Mention<'_>>) -> Vec<String> {
        seen.into_iter().map(|m| self.touch(m).id.clone()).collect()
    }

    fn style_links(&mut self) {
        for (link, style) in std::mem::take(&mut self.link_styles) {
            let edges = &mut self.graph().edges;
            match link {
                None => edges.iter_mut().for_each(|e| restyle(&mut e.style, style.clone())),
                Some(n) => {
                    if let Some(edge) = edges.get_mut(n as usize) {
                        restyle(&mut edge.style, style);
                    }
                }
            }
        }
    }
}

/// An edge to the name of a subgraph goes to its first member. The node that
/// stood for the subgraph is dropped unless it has a shape or a label.
fn enter_groups(graph: &mut Graph) {
    for group in &graph.groups {
        let id = group.id.as_str();
        let Some(at) = graph.nodes.iter().position(|n| n.id == id) else { continue };
        if graph.nodes[at].label != id || graph.nodes[at].shape != Shape::Rect {
            continue;
        }
        let inside = |n: &&Node| n.id != id && member_of(&graph.groups, n.group.as_deref(), id);
        let Some(member) = graph.nodes.iter().find(inside).map(|n| n.id.clone()) else { continue };
        for end in graph.edges.iter_mut().flat_map(|e| [&mut e.from, &mut e.to]).filter(|end| *end == id) {
            end.clone_from(&member);
        }
        graph.nodes.remove(at);
    }
}

/// What a `click` line gives its node: a link, a tooltip or both. A callback
/// gives its tooltip alone, as no script runs.
fn read_click(node: &mut Node, args: &str) {
    let strings = re!(r#""([^"]*)""#).all(args);
    let string = |i: usize| strings.get(i).map(|m| m.at(1));
    let linked = re!(r#"^(?:href\s+)?""#).test(args);
    if linked && let Some(url) = string(0).map(trim).filter(|url| safe_link(url)) {
        node.link = Some(url.into());
        if let Some(m) = re!(r"\b(_blank|_self|_parent|_top)\s*$").find(args) {
            node.link_target = Some(m.at(1).into());
        }
    }
    if let Some(tooltip) = string(usize::from(linked)) {
        node.tooltip = Some(tooltip.into());
    }
}

/// Read a flowchart. `rest` is what follows its type in the first line.
pub(super) fn parse(lines: &[SourceLine], rest: &str) -> Parsed {
    let mut reader = Reader { draft: Draft::new(Kind::Flowchart), open: vec![], link_styles: vec![] };
    reader.graph().direction = read_direction(rest.split(is_space).next()).unwrap_or_default();
    for SourceLine { line, text } in lines {
        for statement in split_statements(text) {
            reader.statement(statement, *line);
        }
    }
    reader.style_links();
    enter_groups(reader.graph());
    reader.draft.finish()
}
