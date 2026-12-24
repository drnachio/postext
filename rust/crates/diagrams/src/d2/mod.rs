//! Reads a D2 source into the graph of a flowchart: shapes, connections,
//! containers, `direction`, the keys of a look, and tables and classes as
//! boxes of rows. The rest of the language is reported line by line.
mod read;

use crate::{
    model::{
        Direction, Edge, Failure, Graph, Group, Kind, Line, Model, Node, Parsed, Reading, Row, Shape, Skipped,
        SourceStyle, Tip,
    },
    text::{is_space, number, trim},
};
use read::{DEEPEST, Statement, read};
use std::collections::{HashMap, HashSet};

/// Stands between the names of a path, as a name may hold a full stop.
const JOINT: char = '\0';

fn shape(name: &str) -> Option<Shape> {
    Some(match name {
        "rectangle" | "square" | "text" | "code" | "image" => Shape::Rect,
        "page" | "document" => Shape::Document,
        "parallelogram" => Shape::Parallelogram,
        "cylinder" | "stored_data" => Shape::Cylinder,
        "queue" => Shape::Stadium,
        "package" => Shape::Subroutine,
        "step" => Shape::Asymmetric,
        "callout" => Shape::Note,
        "person" | "circle" | "c4_person" => Shape::Circle,
        "diamond" => Shape::Diamond,
        "oval" => Shape::Ellipse,
        "hexagon" => Shape::Hexagon,
        "cloud" => Shape::Round,
        "sql_table" | "class" => Shape::Compartments,
        _ => return None,
    })
}

fn tip(name: &str) -> Option<Tip> {
    Some(match name {
        "triangle" | "box" => Tip::Arrow,
        "arrow" => Tip::OpenArrow,
        "diamond" => Tip::OpenDiamond,
        "circle" => Tip::Circle,
        "cross" => Tip::Cross,
        "cf-one" | "cf-one-required" => Tip::One,
        "cf-many" => Tip::Many,
        "cf-many-required" => Tip::OneMany,
        "none" => Tip::None,
        _ => return None,
    })
}

/// Keys that set something of what they stand in.
fn is_reserved(key: &str) -> bool {
    matches!(key, "shape" | "label" | "style" | "class") || is_quiet(key)
}

/// Keys that change nothing in the drawing, or only the words around it.
fn is_quiet(key: &str) -> bool {
    matches!(key, "near" | "width" | "height" | "top" | "left" | "tooltip" | "link" | "icon" | "constraint")
}

fn is_unsupported(key: &str) -> bool {
    matches!(
        key,
        "layers"
            | "scenarios"
            | "steps"
            | "vars"
            | "classes"
            | "grid-rows"
            | "grid-columns"
            | "grid-gap"
            | "vertical-gap"
            | "horizontal-gap"
            | "label.near"
            | "icon.near"
    )
}

/// Looks that the style of the book sets.
fn is_look(key: &str) -> bool {
    matches!(
        key,
        "font-size"
            | "font"
            | "opacity"
            | "border-radius"
            | "shadow"
            | "italic"
            | "underline"
            | "animated"
            | "double-border"
            | "multiple"
            | "3d"
            | "text-transform"
            | "fill-pattern"
    )
}

fn said(value: Option<&str>) -> Option<String> {
    value.filter(|v| !v.is_empty()).map(Into::into)
}

fn unbracketed(list: &str) -> &str {
    let list = list.strip_prefix('[').unwrap_or(list);
    list.strip_suffix(']').unwrap_or(list)
}

/// `primary_key` and the other constraints in short.
fn constraint(list: &str) -> String {
    let short = |name| match name {
        "primary_key" => "PK",
        "foreign_key" => "FK",
        "unique" => "UNQ",
        name => name,
    };
    unbracketed(list).split([';', ',']).map(|name| short(trim(name))).collect::<Vec<_>>().join(", ")
}

/// A shape or a container.
#[derive(Default)]
struct Entity {
    path: String,
    label: Option<String>,
    shape: Option<String>,
    style: SourceStyle,
    classes: Vec<String>,
    link: Option<String>,
    tooltip: Option<String>,
    holds: bool,
    rows: Vec<Row>,
}

impl Entity {
    fn is_table(&self) -> bool {
        matches!(self.shape.as_deref(), Some("sql_table" | "class"))
    }
    fn is_group(&self) -> bool {
        self.holds && !self.is_table()
    }
    fn parent(&self) -> Option<String> {
        parent(&self.path).map(shown)
    }
    fn title(&mut self) -> String {
        let name = || self.path.rsplit(JOINT).next().unwrap_or_default().into();
        self.label.take().unwrap_or_else(name)
    }
}

fn parent(path: &str) -> Option<&str> {
    path.rfind(JOINT).filter(|i| *i > 0).map(|i| &path[..i])
}

/// A path as the model names it.
fn shown(path: &str) -> String {
    path.replace(JOINT, ".")
}

struct Connection {
    from: String,
    to: String,
    op: &'static str,
    label: Option<String>,
    style: SourceStyle,
    start: Option<Tip>,
    end: Option<Tip>,
    classes: Vec<String>,
}

#[derive(Default)]
struct Reader {
    direction: Direction,
    entities: Vec<Entity>,
    index: HashMap<String, usize>,
    connections: Vec<Connection>,
    skipped: Vec<Skipped>,
    ignored: Vec<String>,
}

pub(crate) fn parse(source: &str) -> Reading {
    let (statements, skipped) = read(source);
    if statements.is_empty() && skipped.is_empty() {
        return Err(Failure { unsupported: false, name: None, line: None });
    }
    let mut reader = Reader { skipped, ..Reader::default() };
    reader.walk(&statements, &mut Vec::new());
    reader.skipped.sort_by_key(|s| s.line);
    let (skipped, ignored) = (std::mem::take(&mut reader.skipped), std::mem::take(&mut reader.ignored));
    Ok(Parsed {
        skipped,
        ignored_styles: (!ignored.is_empty()).then_some(ignored),
        ..Parsed::new(Model::Graph(reader.graph()))
    })
}

impl Reader {
    fn skip(&mut self, line: usize, text: impl Into<String>) {
        self.skipped.push(Skipped { line, text: text.into() });
    }

    /// The entity at `path`, made with the containers around it when new.
    fn entity(&mut self, path: &str) -> usize {
        if let Some(&index) = self.index.get(path) {
            return index;
        }
        let first = self.entities.len();
        let mut inner = None;
        let mut at = Some(path);
        while let Some(path) = at {
            let known = self.index.get(path).copied();
            let index = known.unwrap_or(self.entities.len());
            if known.is_none() {
                self.index.insert(path.into(), index);
                self.entities.push(Entity { path: path.into(), ..Entity::default() });
            }
            self.entities[index].holds |= inner.is_some();
            inner = Some(index);
            at = parent(path).filter(|_| known.is_none());
        }
        first
    }

    fn style_key(&mut self, style: &mut SourceStyle, key: &str, value: Option<&str>, line: usize) {
        if is_look(key) {
            let name = format!("style.{key}");
            if !self.ignored.contains(&name) {
                self.ignored.push(name);
            }
            return;
        }
        let own = value.map(str::to_owned);
        let amount = value.and_then(number).filter(|n| n.is_finite());
        match (key, value) {
            ("fill", Some(_)) => style.fill = own,
            ("stroke", Some(_)) => style.stroke = own,
            ("stroke-width", Some(_)) => style.stroke_width = Some(amount.filter(|n| *n != 0.).unwrap_or(1.)),
            ("stroke-dash", Some(_)) => style.dash |= amount.is_some_and(|n| n > 0.),
            ("font-color", Some(_)) => style.color = own,
            ("bold", Some(value)) => {
                if value == "true" {
                    style.font_weight = Some("bold".into());
                }
            }
            _ => self.skip(line, format!("style.{key}")),
        }
    }

    fn style_block(&mut self, style: &mut SourceStyle, st: &Statement) {
        for (key, inner) in st.keys() {
            self.style_key(style, &key[0], inner.value.as_deref(), inner.line);
        }
    }

    /// Set what `key` names in an entity. False when it names nothing.
    fn attribute(&mut self, index: usize, key: &[String], st: &Statement) -> bool {
        let value = st.value.as_deref();
        let entity = &mut self.entities[index];
        match key[0].as_str() {
            "shape" => {
                let name = value.unwrap_or_default().to_lowercase();
                let known = shape(&name).is_some();
                entity.shape = Some(name);
                if !known {
                    self.skip(st.line, format!("shape: {}", value.unwrap_or("undefined")));
                }
            }
            "label" => entity.label = value.map(Into::into).or(entity.label.take()),
            "link" => entity.link = said(value).or(entity.link.take()),
            "tooltip" => entity.tooltip = said(value).or(entity.tooltip.take()),
            "class" => {
                let names = unbracketed(value.unwrap_or_default()).split(|c| c == ';' || c == ',' || is_space(c));
                entity.classes.extend(names.filter(|n| !n.is_empty()).map(String::from));
            }
            "style" => {
                let mut style = std::mem::take(&mut entity.style);
                if let Some(name) = key.get(1).filter(|k| !k.is_empty()) {
                    self.style_key(&mut style, name, value, st.line);
                }
                self.style_block(&mut style, st);
                self.entities[index].style = style;
            }
            "direction" => {}
            name if is_quiet(name) => {}
            name if is_unsupported(name) => self.skip(st.line, key.join(".")),
            _ => return false,
        }
        true
    }

    fn connect(&mut self, st: &Statement, scope: &[String]) {
        let ends: Vec<String> = st.chain.iter().map(|p| [scope, p].concat().join("\0")).collect();
        for end in &ends {
            self.entity(end);
        }
        for (k, op) in st.ops.iter().enumerate() {
            let mut c = Connection {
                from: ends[k].clone(),
                to: ends[k + 1].clone(),
                op,
                label: st.value.clone().filter(|_| k + 1 == st.ops.len()),
                style: SourceStyle::default(),
                start: None,
                end: None,
                classes: vec![],
            };
            for inner in st.block.iter().flatten() {
                self.set_connection(&mut c, inner);
            }
            self.connections.push(c);
        }
    }

    fn set_connection(&mut self, c: &mut Connection, st: &Statement) {
        let Some(key) = st.key() else { return self.skip(st.line, "connection") };
        let next = key.get(1).filter(|k| !k.is_empty());
        let value = st.value.as_deref();
        match (key[0].as_str(), value) {
            ("label", Some(label)) => c.label = Some(label.into()),
            ("style", _) if next.is_some() || st.block.is_some() => match next {
                Some(name) => self.style_key(&mut c.style, name, value, st.line),
                None => self.style_block(&mut c.style, st),
            },
            ("class", Some(name)) if !name.is_empty() => c.classes.push(name.into()),
            (side @ ("source-arrowhead" | "target-arrowhead"), _) => {
                let direct = key.get(1).is_some_and(|k| k == "shape");
                let name = if direct { value } else { st.setting("shape") };
                let Some(name) = name.filter(|n| !n.is_empty()) else { return };
                match tip(name) {
                    None => self.skip(st.line, format!("{side}.shape: {name}")),
                    found if side == "source-arrowhead" => c.start = found,
                    found => c.end = found,
                }
            }
            _ => self.skip(st.line, key.join(".")),
        }
    }

    /// A field of a table: `id: int {constraint: primary_key}`.
    fn row(&mut self, table: usize, key: &[String], st: &Statement) {
        let name = key.join(".");
        let value = st.value.as_deref().unwrap_or_default();
        let parts: Vec<&str> = [name.as_str(), value].into_iter().filter(|s| !s.is_empty()).collect();
        let mut row = Row { text: parts.join(": "), ..Row::default() };
        if let Some(list) = st.setting("constraint").filter(|c| !c.is_empty()) {
            let mark = constraint(list);
            row.text = format!("{}  {mark}", row.text);
            row.cells = Some(vec![name, value.into(), mark]);
        }
        self.entities[table].rows.push(row);
    }

    fn walk(&mut self, list: &[Statement], scope: &mut Vec<String>) {
        for st in list {
            let longest = st.chain.iter().map(Vec::len).max().unwrap_or_default();
            if scope.len() + longest > DEEPEST {
                self.skip(st.line, st.chain[0].join("."));
                continue;
            }
            let Some(key) = st.key() else {
                self.connect(st, scope);
                continue;
            };
            let value = st.value.as_deref();
            if key == ["direction"] && scope.is_empty() {
                self.direction = match value.unwrap_or_default().to_lowercase().as_str() {
                    "right" => Direction::Lr,
                    "left" => Direction::Rl,
                    "down" => Direction::Tb,
                    "up" => Direction::Bt,
                    _ => self.direction,
                };
                continue;
            }
            if is_unsupported(&key[0]) {
                self.skip(st.line, key.join("."));
                continue;
            }
            let around = (!scope.is_empty()).then(|| self.entity(&scope.join("\0")));
            if around.is_some_and(|index| self.attribute(index, key, st)) {
                continue;
            }
            // `a.b.shape: circle` sets the shape of `a.b`.
            if let Some(at) = key.iter().position(|k| is_reserved(k)).filter(|at| *at > 0) {
                let index = self.entity(&[scope, &key[..at]].concat().join("\0"));
                self.attribute(index, &key[at..], st);
                continue;
            }
            if let Some(table) = around.filter(|index| self.entities[*index].is_table()) {
                self.row(table, key, st);
                continue;
            }
            let depth = scope.len();
            scope.extend_from_slice(key);
            let index = self.entity(&scope.join("\0"));
            if let Some(label) = value.filter(|v| !trim(v).is_empty()) {
                self.entities[index].label = Some(label.into());
            }
            if let Some(block) = &st.block {
                self.walk(block, scope);
            }
            scope.truncate(depth);
        }
    }

    /// Containers are groups and the other entities nodes.
    fn graph(self) -> Graph {
        let mut graph = Graph { direction: self.direction, ..Graph::new(Kind::Flowchart) };
        for mut e in self.entities {
            let (id, label, parent) = (shown(&e.path), e.title(), e.parent());
            let group = e.is_group();
            let style = Some(e.style).filter(|s| !s.is_empty());
            if group {
                graph.groups.push(Group { id, label, parent, direction: None, classes: e.classes, style });
                continue;
            }
            let compartments = match e.shape.as_deref() {
                Some("class") => {
                    let (methods, fields) = e.rows.into_iter().partition(|r| r.text.contains('('));
                    Some(vec![fields, methods])
                }
                Some("sql_table") => {
                    let mut rows = e.rows;
                    for row in &mut rows {
                        row.cells.get_or_insert_with(|| row.text.split(": ").map(Into::into).collect());
                    }
                    Some(vec![rows])
                }
                _ => None,
            };
            graph.nodes.push(Node {
                id,
                label,
                shape: e.shape.as_deref().and_then(shape).unwrap_or_default(),
                classes: e.classes,
                style,
                compartments,
                link: e.link,
                tooltip: e.tooltip,
                group: parent,
                order: graph.nodes.len(),
                ..Node::default()
            });
        }
        let ids: HashSet<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
        for c in self.connections {
            let (from, to) = (first_member(&graph, &c.from), first_member(&graph, &c.to));
            if !ids.contains(from.as_str()) || !ids.contains(to.as_str()) {
                continue;
            }
            let arrow = |drawn| if drawn { Tip::Arrow } else { Tip::None };
            let style = SourceStyle { dash: false, ..c.style };
            graph.edges.push(Edge {
                from,
                to,
                label: c.label.filter(|l| !l.is_empty()),
                line: if c.style.dash { Line::Dotted } else { Line::Solid },
                start: c.start.unwrap_or(arrow(matches!(c.op, "<-" | "<->"))),
                end: c.end.unwrap_or(arrow(matches!(c.op, "->" | "<->"))),
                min_len: 1,
                classes: c.classes,
                style: (!style.is_empty()).then_some(style),
                order: graph.edges.len(),
                ..Edge::default()
            });
        }
        graph
    }
}

/// A connection to a container meets the first node in it.
fn first_member(graph: &Graph, path: &str) -> String {
    let id = shown(path);
    if !graph.groups.iter().any(|g| g.id == id) {
        return id;
    }
    let inside = |group: &str| group.strip_prefix(&id).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
    let node = graph.nodes.iter().find(|n| n.group.as_deref().is_some_and(inside));
    node.map_or(id.clone(), |n| n.id.clone())
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn bounds_deep_sources() {
        for source in ["a: {".repeat(50_000), "a.".repeat(50_000), format!("x -> {}", "a.".repeat(50_000))] {
            assert!(parse(&source).is_ok());
        }
        let passed = parse(&format!("{}{}\nb -> c", "a: {".repeat(300), "}".repeat(300))).unwrap();
        assert!(matches!(passed.model, crate::model::Model::Graph(g) if g.edges.len() == 1));
    }
}
