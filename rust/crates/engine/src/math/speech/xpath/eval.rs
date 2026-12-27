use super::super::text;
use super::super::xml::{At, Xml};
use super::{Axis, Call, Compare, Expression, Step, Test};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) enum Found {
    Node(At),
    Attribute(At, &'static str),
}
enum Value<'x> {
    Nodes(Vec<Found>),
    Text(Cow<'x, str>),
    Number(f64),
    Truth(bool),
}
/// Where a question is asked.
#[derive(Clone, Copy)]
struct Place {
    at: Found,
    position: usize,
    last: usize,
}
/// What the questions need to know besides the tree.
pub(in super::super) struct Asks<'x, 'a> {
    pub xml: &'x Xml<'a>,
    pub grammar: &'x dyn Fn(&str) -> bool,
    pub category: &'x dyn Fn(&str, &str) -> bool,
}

impl<'x> Asks<'x, '_> {
    pub fn truth(&self, expression: &Expression, at: At) -> bool {
        self.is(expression, Self::place(at))
    }
    pub fn nodes(&self, expression: &Expression, at: At) -> Vec<Found> {
        match self.value(expression, Self::place(at)) {
            Value::Nodes(nodes) => nodes,
            _ => vec![],
        }
    }
    pub fn text(&self, expression: &Expression, at: At) -> Cow<'x, str> {
        self.words(self.value(expression, Self::place(at)))
    }
    fn place(at: At) -> Place {
        Place { at: Found::Node(at), position: 1, last: 1 }
    }
    fn is(&self, expression: &Expression, place: Place) -> bool {
        match expression {
            Expression::Any(list) => list.iter().any(|e| self.is(e, place)),
            Expression::All(list) => list.iter().all(|e| self.is(e, place)),
            Expression::Path(steps) => self.meets(steps, place.at),
            Expression::Union(list) => list.iter().any(|e| self.is(e, place)),
            _ => match self.value(expression, place) {
                Value::Nodes(nodes) => !nodes.is_empty(),
                Value::Text(text) => !text.is_empty(),
                Value::Number(number) => number != 0. && !number.is_nan(),
                Value::Truth(truth) => truth,
            },
        }
    }
    /// Whether a path leads anywhere. Most rules ask of the node itself.
    fn meets(&self, steps: &[Step], at: Found) -> bool {
        if let ([step], Found::Node(node)) = (steps, at)
            && step.axis == Axis::This
        {
            return self.passes(step, node)
                && step.only.iter().all(|only| self.only(only, Place { at, position: 1, last: 1 }));
        }
        !self.walk(vec![at], steps).is_empty()
    }
    fn only(&self, expression: &Expression, place: Place) -> bool {
        match expression {
            Expression::Number(number) => *number == place.position as f64,
            Expression::Call(Call::Last, _) => place.position == place.last,
            _ => self.is(expression, place),
        }
    }
    fn passes(&self, step: &Step, at: At) -> bool {
        let name = self.xml.items[at].name;
        match step.test {
            Test::Name(wanted) => name == wanted,
            Test::Any => !name.is_empty(),
            Test::Text => name.is_empty(),
            Test::Node => true,
        }
    }
    fn walk(&self, mut nodes: Vec<Found>, steps: &[Step]) -> Vec<Found> {
        for step in steps {
            let mut next = vec![];
            for node in &nodes {
                let Found::Node(at) = *node else { continue };
                next.extend(self.step(step, at))
            }
            if nodes.len() > 1 || matches!(step.axis, Axis::Around | Axis::Before) {
                next.sort_unstable();
                next.dedup()
            }
            nodes = next
        }
        nodes
    }
    fn step(&self, step: &Step, at: At) -> Vec<Found> {
        let items = &self.xml.items;
        let item = &items[at];
        let brothers = || item.parent.map_or(&[][..], |p| &items[p].kids);
        if let (Axis::Attribute, Test::Name(name)) = (step.axis, step.test) {
            return self.xml.attribute(at, name).map(|_| Found::Attribute(at, name)).into_iter().collect();
        }
        let found: Vec<At> = match step.axis {
            Axis::Child => item.kids.clone(),
            Axis::This => vec![at],
            Axis::Parent => item.parent.into_iter().collect(),
            Axis::Inside => (at + 1..item.end).collect(),
            Axis::ThisAndInside => (at..item.end).collect(),
            Axis::Around => std::iter::successors(item.parent, |p| items[*p].parent).collect(),
            Axis::Before => brothers().iter().take(item.place).rev().copied().collect(),
            Axis::After => brothers().iter().skip(item.place + 1).copied().collect(),
            Axis::Attribute => vec![],
        };
        let found = found.into_iter().filter(|a| self.passes(step, *a)).map(Found::Node).collect();
        self.filtered(found, &step.only)
    }
    fn filtered(&self, mut nodes: Vec<Found>, only: &[Expression]) -> Vec<Found> {
        for expression in only {
            let last = nodes.len();
            let mut position = 0;
            nodes.retain(|at| {
                position += 1;
                self.only(expression, Place { at: *at, position, last })
            })
        }
        nodes
    }
    pub fn string(&self, found: Found) -> Cow<'x, str> {
        match found {
            Found::Node(at) => self.xml.text(at),
            Found::Attribute(at, name) => self.xml.attribute(at, name).unwrap_or_default(),
        }
    }
    fn words(&self, value: Value<'x>) -> Cow<'x, str> {
        match value {
            Value::Nodes(nodes) => nodes.first().map_or("".into(), |n| self.string(*n)),
            Value::Text(text) => text,
            Value::Number(number) => number.to_string().into(),
            Value::Truth(truth) => truth.to_string().into(),
        }
    }
    fn number(text: &str) -> f64 {
        text::trim(text).parse().unwrap_or(f64::NAN)
    }
    fn value(&self, expression: &Expression, place: Place) -> Value<'x> {
        match expression {
            Expression::Any(_) | Expression::All(_) => Value::Truth(self.is(expression, place)),
            Expression::Compare(kind, sides) => {
                let [left, right] = &**sides;
                Value::Truth(self.compare(*kind, self.value(left, place), self.value(right, place)))
            }
            Expression::Less(sides) => {
                let [left, right] = &**sides;
                let number = |e: &Expression| match self.value(e, place) {
                    Value::Number(number) => number,
                    other => Self::number(&self.words(other)),
                };
                Value::Number(number(left) - number(right))
            }
            Expression::Union(list) => {
                let mut nodes: Vec<_> = list
                    .iter()
                    .flat_map(|e| match self.value(e, place) {
                        Value::Nodes(nodes) => nodes,
                        _ => vec![],
                    })
                    .collect();
                nodes.sort_unstable();
                nodes.dedup();
                Value::Nodes(nodes)
            }
            Expression::From(from, only, steps) => match self.value(from, place) {
                Value::Nodes(nodes) => Value::Nodes(self.walk(self.filtered(nodes, only), steps)),
                other => other,
            },
            Expression::Path(steps) => Value::Nodes(self.walk(vec![place.at], steps)),
            Expression::Number(number) => Value::Number(*number),
            Expression::Text(text) => Value::Text((*text).into()),
            Expression::Call(call, list) => self.call(*call, list, place),
            Expression::Custom(_) => Value::Truth(false),
        }
    }
    fn call(&self, call: Call, list: &[Expression], place: Place) -> Value<'x> {
        let text = |at: usize| list.get(at).map_or("".into(), |e| self.words(self.value(e, place)));
        let nodes = || match list.first().map(|e| self.value(e, place)) {
            Some(Value::Nodes(nodes)) => nodes,
            _ => vec![],
        };
        match call {
            Call::Name => match nodes().first() {
                Some(Found::Node(at)) => Value::Text(self.xml.items[*at].name.into()),
                _ => Value::Text("".into()),
            },
            Call::Count => Value::Number(nodes().len() as f64),
            Call::Contains => Value::Truth(text(0).contains(&*text(1))),
            Call::Not => Value::Truth(!list.first().is_some_and(|e| self.is(e, place))),
            Call::Translate => {
                let (from, to): (Vec<_>, Vec<_>) = (text(1).chars().collect(), text(2).chars().collect());
                let one = |c: char| match from.iter().position(|f| *f == c) {
                    Some(at) => to.get(at).copied(),
                    None => Some(c),
                };
                Value::Text(text(0).chars().filter_map(one).collect::<String>().into())
            }
            Call::Length => Value::Number(text::length(&text(0)) as f64),
            Call::Last => Value::Number(place.last as f64),
            Call::Position => Value::Number(place.position as f64),
            Call::Grammar => Value::Truth((self.grammar)(&text(0))),
            Call::Category => {
                let class = text(1);
                Value::Truth(nodes().first().is_some_and(|n| (self.category)(&self.string(*n), &class)))
            }
            // No text has no length, which is more and less than nothing.
            Call::Characters => match nodes().first() {
                Some(node) => Value::Number(self.string(*node).chars().count() as f64),
                None => Value::Number(f64::NAN),
            },
        }
    }
    fn compare(&self, kind: Compare, left: Value<'x>, right: Value<'x>) -> bool {
        let numbers = |a: f64, b: f64| match kind {
            Compare::Same => a == b,
            Compare::Other => a != b && !(a.is_nan() || b.is_nan()),
            Compare::Less => a < b,
            Compare::More => a > b,
        };
        let texts = |a: &str, b: &str| match kind {
            Compare::Same => a == b,
            Compare::Other => a != b,
            _ => numbers(Self::number(a), Self::number(b)),
        };
        match (left, right) {
            (Value::Truth(a), b) | (b, Value::Truth(a)) => {
                let b = match b {
                    Value::Nodes(nodes) => !nodes.is_empty(),
                    Value::Text(text) => !text.is_empty(),
                    Value::Number(number) => number != 0.,
                    Value::Truth(truth) => truth,
                };
                (a == b) == (kind == Compare::Same)
            }
            (Value::Nodes(a), Value::Nodes(b)) => {
                let b: Vec<_> = b.iter().map(|n| self.string(*n)).collect();
                a.iter().any(|a| b.iter().any(|b| texts(&self.string(*a), b)))
            }
            (Value::Nodes(a), Value::Number(b)) => a.iter().any(|a| numbers(Self::number(&self.string(*a)), b)),
            (Value::Number(a), Value::Nodes(b)) => b.iter().any(|b| numbers(a, Self::number(&self.string(*b)))),
            (Value::Nodes(a), b) => {
                let b = self.words(b);
                a.iter().any(|a| texts(&self.string(*a), &b))
            }
            (a, Value::Nodes(b)) => {
                let a = self.words(a);
                b.iter().any(|b| texts(&a, &self.string(*b)))
            }
            (Value::Number(a), b) => numbers(a, Self::number(&self.words(b))),
            (a, Value::Number(b)) => numbers(Self::number(&self.words(a)), b),
            (Value::Text(a), Value::Text(b)) => texts(&a, &b),
        }
    }
}
