//! The rules of a language: conditions one under another, and what is said
//! of a node that meets them.
use super::data::Base;
use super::grammar::Said;
use super::order;
use super::xpath::{Expression, parse};

#[derive(Debug)]
pub(super) enum Content {
    None,
    Text(&'static str),
    Asked(&'static Expression),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Node,
    Multi,
    Text,
    Pause,
}
/// A name, what is said of it, and the question that says it.
type Told = (&'static str, Option<Said>, Option<&'static Expression>);
#[derive(Debug)]
pub(super) struct Part {
    pub kind: Kind,
    pub content: Content,
    pub context: Content,
    pub separator: Content,
    pub before_each: Option<&'static str>,
    pub between: Option<&'static str>,
    pub join: Option<&'static str>,
    /// Pitch or rate, which part the words as a pause does.
    pub voice: bool,
    pub pause: bool,
    /// What the nodes inside are told.
    pub grammar: Option<Vec<Told>>,
}
#[derive(Debug)]
pub(super) struct Rule {
    priority: f64,
    count: f64,
    rank: f64,
    pub parts: Vec<Part>,
}
struct Condition {
    asked: &'static Expression,
    rule: Option<Rule>,
    under: Vec<usize>,
}
pub(super) struct Rules {
    conditions: Vec<Condition>,
    first: Vec<usize>,
}

/// Text in quotes, or a question.
fn content(text: &'static str) -> Option<Content> {
    Some(match (text, text.strip_prefix('#'), text.strip_prefix('"')) {
        ("", ..) => Content::None,
        (_, Some(at), _) => Content::Asked(expression(at)?),
        (_, _, Some(text)) => Content::Text(text.strip_suffix('"')?),
        _ => Content::Asked(custom(text)?),
    })
}
/// Expressions are shared by all the languages.
fn expression(at: &str) -> Option<&'static Expression> {
    use std::sync::OnceLock;
    static ALL: OnceLock<Vec<OnceLock<Option<Expression>>>> = OnceLock::new();
    let base = Base::get()?;
    let all = ALL.get_or_init(|| base.expressions.iter().map(|_| OnceLock::new()).collect());
    let at: usize = at.parse().ok()?;
    all.get(at)?.get_or_init(|| parse(base.expressions[at])).as_ref()
}
fn custom(text: &'static str) -> Option<&'static Expression> {
    parse(text).map(|e| &*Box::leak(Box::new(e)))
}
fn part(text: &'static str) -> Option<Part> {
    let mut fields = text.split('\x1f');
    let first = fields.next()?;
    let mut part = Part {
        kind: match first.as_bytes().first()? {
            b'N' => Kind::Node,
            b'M' => Kind::Multi,
            b'T' => Kind::Text,
            _ => Kind::Pause,
        },
        content: content(&first[1..])?,
        context: Content::None,
        separator: Content::None,
        before_each: None,
        between: None,
        join: None,
        voice: false,
        pause: false,
        grammar: None,
    };
    for field in fields {
        if let Some(said) = field.strip_prefix(':') {
            let grammar = part.grammar.get_or_insert_default();
            grammar.push(match said.split_once('=') {
                Some((name, "@font")) => (name, None, Some(custom("@font")?)),
                Some((name, text)) => (name, Some(Said::Text(text.trim_matches('"').into())), None),
                None => match said.strip_prefix('!') {
                    Some(name) => (name, None, None),
                    None => (said, Some(Said::Yes), None),
                },
            });
            continue;
        }
        let (name, value) = field.split_once('=')?;
        match name {
            "context" => part.context = content(value)?,
            "separator" => part.separator = content(value)?,
            "ctxtFunc" => part.before_each = Some(value),
            "sepFunc" => part.between = Some(value),
            "join" => part.join = Some(value.trim_matches('"')),
            "pause" => part.pause = true,
            "pitch" | "rate" => part.voice = true,
            _ => return None,
        }
    }
    Some(part)
}

impl Rules {
    pub fn new(lines: &'static str) -> Option<Self> {
        let mut rules = Self { conditions: vec![], first: vec![] };
        let mut path: Vec<usize> = vec![];
        for line in lines.lines() {
            let mut fields = line.split('\t');
            let depth: usize = fields.next()?.parse().ok()?;
            let asked = expression(fields.next()?)?;
            let number = |text: &str, none: f64| if text.is_empty() { Some(none) } else { text.parse().ok() };
            let rule = match fields.next() {
                None => None,
                Some(priority) => Some(Rule {
                    priority: number(priority, f64::INFINITY)?,
                    count: number(fields.next()?, 0.)?,
                    rank: number(fields.next()?, f64::NAN)?,
                    parts: fields.map(part).collect::<Option<_>>()?,
                }),
            };
            let at = rules.conditions.len();
            rules.conditions.push(Condition { asked, rule, under: vec![] });
            path.truncate(depth);
            match path.last() {
                Some(parent) => rules.conditions[*parent].under.push(at),
                None => rules.first.push(at),
            }
            path.push(at)
        }
        Some(rules)
    }
    /// The rule with the most to say of a node.
    pub fn find(&self, met: impl Fn(&Expression) -> bool) -> Option<&Rule> {
        let mut open: Vec<usize> = self.first.iter().copied().filter(|c| met(self.conditions[*c].asked)).collect();
        let mut found = vec![];
        let mut at = 0;
        while let Some(condition) = open.get(at).map(|c| &self.conditions[*c]) {
            at += 1;
            found.extend(&condition.rule);
            open.extend(condition.under.iter().filter(|c| met(self.conditions[**c].asked)))
        }
        let next = |difference: f64| Some(difference).filter(|d| *d != 0. && !d.is_nan());
        order::sort(&mut found, |a, b| {
            next(b.priority - a.priority)
                .or_else(|| next(b.count - a.count))
                .or_else(|| next(b.rank - a.rank))
                .unwrap_or(0.)
        });
        found.into_iter().next()
    }
}
