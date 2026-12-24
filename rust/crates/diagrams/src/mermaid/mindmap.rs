//! Mind maps: a tree written by indentation.
use super::common::{SourceLine, label_text};
use crate::{
    model::{Mindmap, Model, Parsed, Skipped, Topic, TopicShape},
    pattern::re,
    text::{is_space, trim},
};

/// What opens and closes each shape, the longest first.
const SHAPES: [(&str, &str, TopicShape); 6] = [
    ("((", "))", TopicShape::Circle),
    ("))", "((", TopicShape::Bang),
    ("{{", "}}", TopicShape::Hexagon),
    (")", "(", TopicShape::Cloud),
    ("(", ")", TopicShape::Round),
    ("[", "]", TopicShape::Rect),
];

fn read_topic(text: &str) -> Topic {
    let shaped = SHAPES.iter().find_map(|&(open, close, shape)| {
        // An id may stand before the shape. It holds no space: `a (b)` is
        // a plain label.
        let (id, rest) = text.split_once(open)?;
        let inner = rest.strip_suffix(close)?;
        (!trim(inner).is_empty() && !id.contains(is_space)).then_some((inner, shape))
    });
    let (label, shape) = shaped.unwrap_or((text, TopicShape::Default));
    Topic { label: label_text(label), shape, ..Topic::default() }
}

/// The columns before a line, a tab being four.
fn indent(line: &str) -> usize {
    line.chars().map_while(|c| [(' ', 1), ('\t', 4)].iter().find(|(s, _)| *s == c)).map(|(_, n)| n).sum()
}

/// The topics from the root to the last one read, with their indentation.
#[derive(Default)]
struct Path {
    open: Vec<(usize, Topic)>,
    root: Option<Topic>,
}

impl Path {
    /// End the topics that `indent` is not inside of.
    fn close(&mut self, indent: usize) {
        while let Some((_, topic)) = self.open.pop_if(|(own, _)| *own >= indent) {
            match self.open.last_mut() {
                Some((_, parent)) => parent.children.push(topic),
                None => self.root = Some(topic),
            }
        }
    }
}

/// Lines come without their indentation, which is read from `source`.
pub(super) fn parse(lines: &[SourceLine], source: &str) -> Parsed {
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let raw: Vec<&str> = source.split('\n').collect();
    let mut path = Path::default();
    let mut skipped = Vec::new();
    for SourceLine { line, text } in lines {
        let last = path.open.last_mut().map(|(_, topic)| topic);
        if let Some(m) = re!(r"^::icon\((.*)\)$").find(text) {
            if let Some(topic) = last {
                topic.icon = Some(trim(m.at(1)).into());
            }
        } else if let Some(m) = re!(r"^:::\s*(.+)$").find(text) {
            if let Some(topic) = last {
                topic.classes.extend(m.at(1).split(is_space).filter(|c| !c.is_empty()).map(Into::into));
            }
        } else {
            let indent = raw.get(line - 1).map_or(0, |l| indent(l));
            path.close(indent);
            // A map has one root.
            if path.open.is_empty() && path.root.is_some() {
                skipped.push(Skipped { line: *line, text: text.clone() });
            } else {
                path.open.push((indent, read_topic(text)));
            }
        }
    }
    path.close(0);
    Parsed { skipped, ..Parsed::new(Model::Mindmap(Mindmap { root: path.root })) }
}
