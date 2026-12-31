//! Reads a Graphviz DOT source into the graph of a flowchart: nodes, edges
//! with their chains and `{a b}` sets, defaults of a scope and `cluster`
//! subgraphs. Colours are styles of the source. What the layout of the book
//! decides, such as `rank` or `splines`, is reported as left out.
mod attrs;
mod tokens;

use crate::{
    mermaid::common::lay_style,
    model::{Direction, Edge, Failure, Graph, Group, Kind, Line, Model, Node, Parsed, Reading, Shape, Skipped, Tip},
    pattern::re,
    text::{number, round, trim},
};
use attrs::{Attr, Attrs, is_look, is_read, plain, record, shape, tip, words};
use std::collections::HashMap;
use tokens::{Sign, Token, html_text, tokens};

/// Subgraphs nested deeper than this are passed over.
const DEEPEST: usize = 200;

pub(crate) fn parse(source: &str) -> Reading {
    let tokens = tokens(source);
    if tokens.is_empty() {
        return Err(Failure::empty());
    }
    let fail = |line| Err(Failure::header(None, line, false));
    let mut at = usize::from(tokens.first().is_some_and(|t| t.is_word("strict")));
    let Some(head) = tokens.get(at) else { return fail(None) };
    let directed = head.is_word("digraph");
    if !directed && !head.is_word("graph") {
        return fail(Some(head.line));
    }
    at += 1;
    let name = tokens.get(at).filter(|t| t.is_id()).map(|t| t.value.as_str());
    at += usize::from(name.is_some());
    let open = tokens.get(at);
    if open.is_none_or(|t| t.sign != Sign::Mark('{')) {
        return fail(Some(open.unwrap_or(head).line));
    }
    let mut reader = Reader {
        tokens: &tokens,
        at: at + 1,
        depth: 0,
        directed,
        name: name.unwrap_or_default(),
        graph: Graph::new(Kind::Flowchart),
        nodes: HashMap::new(),
        ids: vec![],
        title: None,
        skipped: vec![],
        ignored: vec![],
    };
    reader.statements(Attrs::default(), Attrs::default(), None);
    if let Some(rest) = tokens.get(reader.at..).filter(|r| !r.is_empty()) {
        let words: Vec<&str> = rest.iter().take(4).map(|t| t.value.as_str()).collect();
        reader.skip(rest[0].line, words.join(" "));
    }
    Ok(Parsed {
        title: reader.title.filter(|t| !t.is_empty()),
        skipped: reader.skipped,
        ignored_styles: (!reader.ignored.is_empty()).then_some(reader.ignored),
        ..Parsed::new(Model::Graph(reader.graph))
    })
}

struct Reader<'a> {
    tokens: &'a [Token],
    at: usize,
    depth: usize,
    directed: bool,
    name: &'a str,
    graph: Graph,
    nodes: HashMap<&'a str, usize>,
    /// Names of the nodes in their order.
    ids: Vec<&'a str>,
    title: Option<String>,
    skipped: Vec<Skipped>,
    ignored: Vec<String>,
}

impl<'a> Reader<'a> {
    fn peek(&self, ahead: usize) -> Option<&'a Token> {
        self.tokens.get(self.at + ahead)
    }
    fn is_mark(&self, ahead: usize, mark: char) -> bool {
        self.peek(ahead).is_some_and(|t| t.sign == Sign::Mark(mark))
    }
    fn skip(&mut self, line: usize, text: impl Into<String>) {
        let skipped = Skipped { line, text: text.into() };
        if !self.skipped.contains(&skipped) {
            self.skipped.push(skipped);
        }
    }
    fn ignore(&mut self, name: String) {
        if !self.ignored.contains(&name) {
            self.ignored.push(name);
        }
    }

    /// The `name = value` that stands here.
    fn assignment(&mut self) -> Option<(&'a str, Attr<'a>)> {
        let name = self.peek(0).filter(|t| t.is_id())?;
        let value = self.peek(2).filter(|t| t.is_id() && self.is_mark(1, '='))?;
        self.at += 3;
        Some((&name.value, Attr { value: &value.value, html: value.html, line: name.line }))
    }

    fn attributes(&mut self) -> Attrs<'a> {
        let mut out = Attrs::default();
        while self.is_mark(0, '[') {
            self.at += 1;
            while let Some(t) = self.peek(0).filter(|t| t.sign != Sign::Mark(']')) {
                if let Some((name, value)) = self.assignment() {
                    out.set(name, value);
                    continue;
                }
                self.at += 1;
                match t.sign {
                    Sign::Mark(',' | ';') => {}
                    Sign::Id => out.set(&t.value, Attr { value: "true", html: false, line: t.line }),
                    _ => self.skip(t.line, &t.value),
                }
            }
            self.at += 1;
        }
        out
    }

    /// Report the attributes that the drawing does not take.
    fn sort(&mut self, attrs: &Attrs<'_>) {
        for (name, attr) in attrs.all() {
            let key = name.to_lowercase();
            if is_look(&key) {
                self.ignore(key);
            } else if !is_read(&key) {
                self.skip(attr.line, format!("{name}={}", attr.value));
            }
        }
    }

    fn style_node(&mut self, index: usize, attrs: &Attrs<'_>) {
        self.sort(attrs);
        let styles = attrs.styles();
        let named = attrs.get("shape");
        let shape_name = named.map(|a| a.value.to_lowercase());
        let found = shape_name.as_deref().map(shape);
        if let Some((a, None)) = named.zip(found) {
            self.skip(a.line, format!("shape={}", a.value));
        }
        if let Some(a) = attrs.get("style").filter(|_| re!(r"\binvis\b").test(&styles)) {
            self.skip(a.line, format!("style={}", a.value));
        }
        let node = &mut self.graph.nodes[index];
        if let Some(found) = found {
            node.shape = found.unwrap_or_default();
        }
        if node.shape == Shape::Rect && re!(r"\brounded\b").test(&styles) {
            node.shape = Shape::Round;
        }
        if let Some(label) = attrs.get("label") {
            node.label = if label.html {
                html_text(label.value)
            } else {
                let mut text = label.value.replace("\\N", &node.id).replace("\\G", self.name);
                if matches!(shape_name.as_deref(), Some("record" | "mrecord")) {
                    text = record(&text);
                }
                trim(&plain(&text)).into()
            };
        } else if let Some(label) = attrs.value("xlabel") {
            node.label = label.into();
        } else if named.is_some() {
            node.label.clone_from(&node.id);
        }
        if let Some(look) = attrs.look(false) {
            lay_style(node.style.get_or_insert_default(), look);
        }
        if let Some(link) = ["URL", "url", "href"].iter().find_map(|k| attrs.value(k)) {
            node.link = Some(link.into());
        }
        if let Some(tooltip) = attrs.value("tooltip") {
            node.tooltip = Some(tooltip.into());
        }
        node.classes.extend(attrs.classes());
    }

    fn node(&mut self, id: &'a str, defaults: &Attrs<'_>, group: Option<usize>) -> usize {
        let group = group.map(|g| &self.graph.groups[g].id);
        if let Some(&index) = self.nodes.get(id) {
            let own = &mut self.graph.nodes[index].group;
            if own.is_none() {
                *own = group.cloned();
            }
            return index;
        }
        let order = self.graph.nodes.len();
        self.graph.nodes.push(Node {
            id: id.into(),
            label: id.into(),
            shape: Shape::Ellipse,
            group: group.cloned(),
            order,
            ..Node::default()
        });
        self.nodes.insert(id, order);
        self.ids.push(id);
        self.style_node(order, defaults);
        order
    }

    fn edge(&mut self, from: &str, to: &str, attrs: &Attrs<'_>) {
        self.sort(attrs);
        let styles = attrs.styles();
        let usual = if self.directed { "forward" } else { "none" };
        let dir = attrs.value("dir").unwrap_or(usual).to_lowercase();
        let end = |drawn: bool, name| {
            if drawn { attrs.value(name).map_or(Tip::Arrow, tip) } else { Tip::None }
        };
        let label = attrs.get("label").or(attrs.get("xlabel"));
        let ranks = attrs.value("minlen").and_then(number).map_or(1., round);
        self.graph.edges.push(Edge {
            from: from.into(),
            to: to.into(),
            label: label.map(words_of),
            line: if re!(r"\binvis\b").test(&styles) {
                Line::Invisible
            } else if re!(r"\b(dashed|dotted)\b").test(&styles) {
                Line::Dotted
            } else if re!(r"\bbold\b").test(&styles) {
                Line::Thick
            } else {
                Line::Solid
            },
            start: end(dir == "back" || dir == "both", "arrowtail"),
            end: end(dir == "forward" || dir == "both", "arrowhead"),
            min_len: ranks.clamp(1., 6.) as usize,
            start_label: attrs.value("taillabel").map(Into::into),
            end_label: attrs.value("headlabel").map(Into::into),
            classes: attrs.classes(),
            style: attrs.look(true),
            order: self.graph.edges.len(),
        });
    }

    /// An attribute of the graph or of the cluster `group`.
    fn graph_attribute(&mut self, name: &'a str, attr: Attr<'a>, group: Option<usize>) {
        let key = name.to_lowercase();
        let own = group.map(|g| &mut self.graph.groups[g]);
        match (key.as_str(), own) {
            ("label", Some(own)) => own.label = words_of(attr),
            ("label", None) => self.title = Some(words_of(attr)),
            ("rankdir", None) => match attr.value.to_uppercase().as_str() {
                "TB" => self.graph.direction = Direction::Tb,
                "LR" => self.graph.direction = Direction::Lr,
                "BT" => self.graph.direction = Direction::Bt,
                "RL" => self.graph.direction = Direction::Rl,
                _ => {}
            },
            ("color" | "fillcolor" | "style" | "fontcolor" | "pencolor", Some(own)) => {
                let mut one = Attrs::default();
                one.set(&key, attr);
                if let Some(look) = one.look(false) {
                    lay_style(own.style.get_or_insert_default(), look);
                }
            }
            ("class", Some(own)) => own.classes.extend(words(attr.value)),
            ("color" | "fillcolor" | "style" | "fontcolor", None) => self.ignore(key),
            (key, _) if is_look(key) => self.ignore(key.into()),
            _ => self.skip(attr.line, format!("{name}={}", attr.value)),
        }
    }

    /// The statements up to the `}` that closes them, with the defaults of
    /// their scope.
    fn statements(&mut self, mut nodes: Attrs<'a>, mut edges: Attrs<'a>, group: Option<usize>) {
        while let Some(t) = self.peek(0).filter(|t| t.sign != Sign::Mark('}')) {
            if matches!(t.sign, Sign::Mark(';' | ',')) {
                self.at += 1;
                continue;
            }
            let of_nodes = t.is_word("node");
            if of_nodes || t.is_word("edge") || t.is_word("graph") && self.is_mark(1, '[') {
                self.at += 1;
                let attrs = self.attributes();
                if of_nodes {
                    nodes = nodes.over(&attrs);
                } else if t.is_word("edge") {
                    edges = edges.over(&attrs);
                } else {
                    for (name, attr) in attrs.all() {
                        self.graph_attribute(name, attr, group);
                    }
                }
                continue;
            }
            if let Some((name, attr)) = self.assignment() {
                self.graph_attribute(name, attr, group);
                continue;
            }
            let Some(first) = self.operand(&nodes, &edges, group) else {
                self.skip(t.line, &t.value);
                self.at += 1;
                continue;
            };
            let mut chain = vec![first];
            while let Some(op) = self.peek(0).filter(|t| t.sign == Sign::Op) {
                self.at += 1;
                if (op.value == "->") != self.directed {
                    self.skip(op.line, &op.value);
                }
                let Some(next) = self.operand(&nodes, &edges, group) else { break };
                chain.push(next);
            }
            let attrs = self.attributes();
            if chain.len() == 1 {
                if t.is_id() && !t.is_word("subgraph") {
                    let index = self.node(&t.value, &nodes, group);
                    self.style_node(index, &attrs);
                }
                continue;
            }
            for id in chain.iter().flatten() {
                self.node(id, &nodes, group);
            }
            let attrs = edges.clone().over(&attrs);
            for pair in chain.windows(2) {
                for from in &pair[0] {
                    for to in &pair[1] {
                        self.edge(from, to, &attrs);
                    }
                }
            }
        }
        self.at += 1;
    }

    /// A side of an edge: a node or the nodes of a set.
    fn operand(&mut self, nodes: &Attrs<'a>, edges: &Attrs<'a>, group: Option<usize>) -> Option<Vec<&'a str>> {
        let t = self.peek(0)?;
        if t.is_word("subgraph") || t.sign == Sign::Mark('{') {
            return Some(self.subgraph(nodes, edges, group));
        }
        if !t.is_id() {
            return None;
        }
        self.at += 1;
        if self.is_mark(0, ':') {
            // A port names a side or a field. The edge meets the node.
            let port = self.peek(1).map_or("", |p| &p.value);
            self.skip(t.line, format!("{}:{port}", t.value));
            self.at += 2;
            if self.is_mark(0, ':') {
                self.at += 2;
            }
        }
        Some(vec![&t.value])
    }

    /// `subgraph name { … }` or a bare `{ … }`, as the nodes it names. One
    /// whose name begins with `cluster` is a group.
    fn subgraph(&mut self, nodes: &Attrs<'a>, edges: &Attrs<'a>, parent: Option<usize>) -> Vec<&'a str> {
        let mut name = "";
        if self.peek(0).is_some_and(|t| t.is_word("subgraph")) {
            self.at += 1;
            if let Some(t) = self.peek(0).filter(|t| t.is_id()) {
                name = &t.value;
                self.at += 1;
            }
        }
        let Some(open) = self.peek(0).filter(|t| t.sign == Sign::Mark('{')) else { return vec![] };
        self.at += 1;
        if self.depth >= DEEPEST {
            self.skip(open.line, "{");
            self.pass_block();
            return vec![];
        }
        let mut group = parent;
        if re!("^cluster", "i").test(name) {
            group = Some(self.graph.groups.len());
            let parent = parent.map(|p| self.graph.groups[p].id.clone());
            self.graph.groups.push(Group { id: format!("cluster:{name}"), parent, ..Group::default() });
        }
        let (known, start) = (self.graph.nodes.len(), self.at);
        self.depth += 1;
        self.statements(nodes.clone(), edges.clone(), group);
        self.depth -= 1;
        // New nodes first, then the ones that it mentions again.
        let end = self.at.min(self.tokens.len());
        let is_equals = |k: usize| self.tokens.get(k).is_some_and(|t| t.sign == Sign::Mark('='));
        let mut again: Vec<usize> = (start..end)
            .filter(|&k| self.tokens[k].is_id() && !is_equals(k + 1) && !is_equals(k - 1))
            .filter_map(|k| self.nodes.get(self.tokens[k].value.as_str()).copied())
            .filter(|index| *index < known)
            .collect();
        again.sort_unstable();
        again.dedup();
        (known..self.ids.len()).chain(again).map(|index| self.ids[index]).collect()
    }

    /// Go past the `}` of an open block.
    fn pass_block(&mut self) {
        let mut open = 1;
        while let Some(t) = self.peek(0).filter(|_| open > 0) {
            match t.sign {
                Sign::Mark('{') => open += 1,
                Sign::Mark('}') => open -= 1,
                _ => {}
            }
            self.at += 1;
        }
    }
}

/// The words of a label that belongs to no node.
fn words_of(label: Attr<'_>) -> String {
    if label.html { html_text(label.value) } else { plain(label.value) }
}

#[cfg(test)]
mod tests {
    use super::{Reading, parse};

    fn graph(read: Reading) -> crate::model::Graph {
        let Ok(crate::model::Parsed { model: crate::model::Model::Graph(graph), .. }) = read else { panic!() };
        graph
    }

    #[test]
    fn reads_broken_sources() {
        // A set without its end still names its nodes.
        assert_eq!(graph(parse("digraph { a; a -> { b; a")).edges.len(), 2);
        assert_eq!(
            graph(parse("digraph { a [label=<&#55296;&#99999999999;>]")).nodes[0].label,
            "&#55296;&#99999999999;"
        );
        let deep = graph(parse(&format!("digraph {{ {} z }}", "a -> {".repeat(50_000))));
        assert_eq!(deep.nodes.len(), 1);
    }
}
