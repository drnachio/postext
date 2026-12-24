//! Values of the placeholders in running heads and folios.
use super::RunningChapter;
use crate::{
    Part, Styles,
    article::Front,
    layout::design::{Label, art::Source},
};
use std::{borrow::Cow, collections::BTreeMap, ops::Range};

/// What a page knows of the publication round it.
pub(super) struct Fields<'a> {
    pub styles: &'a Styles,
    pub label: &'a str,
    pub total: &'a str,
    pub front: &'a Front<'a>,
    pub chapter: &'a RunningChapter,
    /// The chapter in force where the page begins.
    pub top: &'a RunningChapter,
    pub part: Option<&'a Part>,
    /// Attributes of the fence of a composed page.
    pub attrs: Option<&'a BTreeMap<String, String>>,
    pub words: &'a super::marks::Words,
}

pub(super) enum Field<'a> {
    Value(Cow<'a, str>),
    /// An attribute, where the two characters of `\n` start a line.
    Attribute(&'a str),
}

impl Fields<'_> {
    pub fn field(&self, name: &str) -> Field<'_> {
        if let Some(key) = name.strip_prefix("attr.") {
            let own = self.attrs.and_then(|a| a.get(key));
            return Field::Attribute(own.or_else(|| self.chapter.attrs.get(key)).map_or("", String::as_str));
        }
        if let Some(key) = name.strip_prefix("var.") {
            let scope = crate::markup::EditionScope::new(&self.styles.settings);
            return Field::Value(scope.variable(key).unwrap_or_default().to_string().into());
        }
        if let Some(word) = self.words.field(name) {
            return Field::Value(word.into());
        }
        Field::Value(match name {
            "chapterTitleAtTop" => self.top.title.as_ref().into(),
            "chapterNumberAtTop" => self.top.number.as_ref().into(),
            _ => super::running_field(name, self.label, self.total, self.front, self.chapter, self.part)
                .unwrap_or_default(),
        })
    }

    /// An element that asks for an attribute of the page's fence, or for
    /// its absence. `false` counts as absent.
    pub fn wanted(&self, element: &serde_json::Value) -> bool {
        let set = |key: &str| {
            element[key]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|name| self.attrs.and_then(|a| a.get(name)).is_some_and(|v| v.trim() != "false"))
        };
        set("when") != Some(false) && set("unless") != Some(true)
    }
}

impl Source for Fields<'_> {
    fn label(&self, template: &str, _: bool, rich: bool) -> (Label, Option<Range<usize>>) {
        let mut label = Label::default();
        super::pieces(template, |piece| match piece {
            super::Piece::Text(text) => label.escaped(text, None),
            super::Piece::Field(name) => match self.field(name) {
                Field::Value(text) => label.literal(&text),
                Field::Attribute(text) => label.escaped(text, None),
            },
        });
        if rich {
            label.rich();
        }
        (label, None)
    }
}
