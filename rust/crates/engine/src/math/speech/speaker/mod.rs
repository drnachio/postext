//! Reading the tree aloud: each node is said by the rule that suits it best.
mod adjust;
mod lists;
mod nesting;
mod queries;
mod strings;

use super::data::Base;
use super::grammar::{Grammar, Said};
use super::language::Language;
use super::numbers::Agreement;
use super::rules::{Content, Kind, Part};
use super::text;
use super::xml::{At, Xml};
use super::xpath::{Asks, Expression, Found};

/// Deeper trees are named by their TeX.
const DEEPEST: usize = 400;

/// Some words with what stands before them and how they join the next ones.
#[derive(Clone, Debug, Default)]
pub(super) struct Words {
    context: String,
    text: String,
    join: Option<&'static str>,
    /// Nothing at all before the next words.
    tight: bool,
    /// A voice or a pause of its own.
    apart: bool,
}
impl Words {
    fn said(&self) -> String {
        let space = if self.context.is_empty() || self.text.is_empty() { "" } else { " " };
        format!("{}{space}{}", self.context, self.text)
    }
}

/// How a text is taken: as it stands, turned into words, or both that and
/// adjusted to what the rules said.
#[derive(Clone, Copy, PartialEq)]
enum Take {
    Plain,
    Translated,
    Adjusted,
    All,
}

pub(super) struct Speaker<'a> {
    language: &'static Language,
    base: &'static Base,
    xml: Xml<'a>,
    grammar: Grammar,
    depth: usize,
    fault: bool,
}

impl<'a> Speaker<'a> {
    pub fn new(language: &'static Language, base: &'static Base, xml: Xml<'a>) -> Self {
        Self { language, base, xml, grammar: Grammar::default(), depth: 0, fault: false }
    }
    pub fn say(mut self) -> Option<String> {
        let list = self.node(0);
        if self.fault {
            return None;
        }
        let mut said = String::new();
        let mut last: Option<Words> = None;
        for words in list {
            let now = words.said();
            if now.is_empty() {
                continue;
            }
            if let Some(last) = last {
                said += last.join.unwrap_or(if last.tight { "" } else { " " })
            }
            said += &now;
            last = Some(words)
        }
        Some(text::trim(&said).to_owned()).filter(|s| !s.is_empty())
    }
    fn agreement(&self) -> Agreement<'_> {
        Agreement { gender: self.grammar.text("gender"), fraction: self.grammar.is("fraction") }
    }
    fn asked<T>(&self, ask: impl FnOnce(&Asks<'_, 'a>) -> T) -> T {
        let grammar = |name: &str| self.grammar.is(name);
        let category = |sign: &str, class: &str| {
            let list = self.base.categories.iter().find(|c| c[0] == class);
            list.is_some_and(|l| l[1..].contains(&sign))
        };
        ask(&Asks { xml: &self.xml, grammar: &grammar, category: &category })
    }
    fn nodes(&mut self, content: &Content, at: At) -> Vec<At> {
        let Content::Asked(expression) = content else { return vec![] };
        match expression {
            Expression::Custom("CQFspaceoutNumber") => self.apart(at, true),
            Expression::Custom("CQFspaceoutIdentifier") => self.apart(at, false),
            Expression::Custom(name) => {
                if self.query(name, at) {
                    vec![at]
                } else {
                    vec![]
                }
            }
            _ => {
                let found = self.asked(|a| a.nodes(expression, at));
                let node = |f| match f {
                    Found::Node(at) => Some(at),
                    Found::Attribute(..) => None,
                };
                found.into_iter().filter_map(node).collect()
            }
        }
    }
    fn string(&self, content: &Content, at: At) -> String {
        match content {
            Content::None => String::new(),
            Content::Text(text) => (*text).into(),
            Content::Asked(Expression::Custom(name)) => self.custom(name, at).into_iter().map(|w| w.0).collect(),
            Content::Asked(expression) => self.asked(|a| a.text(expression, at).into_owned()),
        }
    }
    fn words(&mut self, text: &str, take: Take) -> Words {
        Words { text: self.adjusted(text, take), ..Words::default() }
    }
    fn node(&mut self, at: At) -> Vec<Words> {
        if self.depth >= DEEPEST {
            self.fault = true
        }
        if self.fault {
            return vec![];
        }
        if self.xml.is_text(at) {
            return self.plain(at);
        }
        let state = self.grammar.state();
        if !state.is_empty() {
            self.xml.items[at].grammar = state
        }
        let rule = self.language.rules.find(|e| match e {
            Expression::Custom(name) => self.query(name, at),
            _ => self.asked(|a| a.truth(e, at)),
        });
        let Some(rule) = rule else { return self.plain(at) };
        self.grammar.push_once();
        self.depth += 1;
        let mut said = vec![];
        for part in &rule.parts {
            said.extend(self.part(part, at))
        }
        self.depth -= 1;
        self.grammar.pop();
        said
    }
    fn part(&mut self, part: &'static Part, at: At) -> Vec<Words> {
        if let Some(list) = &part.grammar {
            let said = |s: &Self, asked: &Option<&'static Expression>, said: &Option<Said>| match asked {
                Some(e) => Some(Said::Text(s.asked(|a| a.text(e, at).into_owned()))),
                None => said.clone(),
            };
            let changes = list.iter().map(|(name, value, asked)| (*name, said(self, asked, value))).collect();
            self.grammar.push(changes)
        }
        let mut list = match part.kind {
            Kind::Node => match self.nodes(&part.content, at).first() {
                Some(chosen) => self.node(*chosen),
                None => vec![],
            },
            Kind::Multi => {
                let nodes = self.nodes(&part.content, at);
                self.list(part, nodes, at)
            }
            Kind::Text => {
                let texts = match part.content {
                    Content::Asked(Expression::Custom(name)) => self.custom(name, at),
                    _ => vec![(self.string(&part.content, at), false)],
                };
                let mut list = vec![];
                for (text, tight) in texts {
                    list.push(Words { tight, ..self.words(&text, Take::Adjusted) })
                }
                list
            }
            Kind::Pause => {
                let text = self.string(&part.content, at);
                vec![self.words(&text, Take::Plain)]
            }
        };
        let many = part.kind == Kind::Multi;
        if !matches!(part.context, Content::None) && !many && !list.is_empty() {
            let context = self.string(&part.context, at);
            list[0].context.insert_str(0, &context)
        }
        if part.grammar.is_some() {
            self.grammar.pop()
        }
        for words in &mut list {
            words.join = words.join.filter(|j| !j.is_empty()).or(part.join).or(words.join);
            words.apart |= part.voice
        }
        if let Some(last) = list.last_mut() {
            if many {
                last.join = None
            }
            if part.pause {
                if last.text.is_empty() && !last.apart && last.join.is_none() {
                    last.apart = true
                } else {
                    list.push(Words { apart: true, ..self.words("", Take::Plain) })
                }
            }
        }
        list
    }
    /// A text that no rule reads: its numbers, its words and its signs.
    fn plain(&mut self, at: At) -> Vec<Words> {
        let said = self.xml.text(at).into_owned();
        let mut list = vec![];
        if said.chars().all(text::space) {
            return list;
        }
        if let Some((number, length)) = self.language.number(&said)
            && length == said.len()
        {
            return vec![self.words(&number, Take::All)];
        }
        for word in said.split(text::space).filter(|w| !w.is_empty()) {
            let mut rest = word;
            if text::length(rest) == 1 {
                list.push(self.words(rest, Take::All));
                continue;
            }
            while let Some(first) = rest.chars().next() {
                let letters = self.language.letters(rest);
                let number = if letters == rest.len() { None } else { self.language.number(rest) };
                let (now, length) = match number {
                    Some(number) => number,
                    None if letters > 0 => (rest[..letters].to_owned(), letters),
                    None => (first.to_string(), first.len_utf8()),
                };
                list.push(self.words(&now, Take::All));
                rest = &rest[length..]
            }
        }
        list
    }
}
