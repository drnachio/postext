//! Values of the placeholders in running heads, folios and the decoration
//! of a page template.
use super::RunningChapter;
use crate::{
    BlockId, Part, Styles,
    article::Front,
    layout::{
        design::{Label, art::Source},
        scopes::Palette,
    },
    markup::Attributes,
    vdt::Backdrop,
};
use std::{borrow::Cow, collections::BTreeMap, ops::Range, sync::Arc};

/// The counters of the titles that the frames of a page open with.
#[derive(Default)]
pub(super) struct Numbers {
    first: Option<Arc<str>>,
    frames: BTreeMap<Arc<str>, Arc<str>>,
}

impl Numbers {
    pub fn new(styles: &Styles, back: &Backdrop, values: &BTreeMap<BlockId, u32>) -> Self {
        let mut out = Self::default();
        for (frame, id) in &back.headings {
            if let Some(&n) = values.get(id) {
                let text: Arc<str> = styles.numerals.format(n.into(), "decimal").into();
                out.first.get_or_insert_with(|| text.clone());
                out.frames.entry(frame.clone()).or_insert(text);
            }
        }
        out
    }
    #[cfg(feature = "publication")]
    pub fn only(number: Option<&str>) -> Self {
        Self { first: number.map(Arc::from), ..Self::default() }
    }
    fn get(&self, name: &str) -> Option<&str> {
        match name.strip_prefix("headingNumber")? {
            "" => self.first.as_deref(),
            frame => self.frames.get(frame.strip_prefix('.')?).map(AsRef::as_ref),
        }
    }
}

/// What a page knows of the publication round it.
#[derive(Clone, Copy)]
pub(super) struct Fields<'a> {
    pub styles: &'a Styles,
    pub label: &'a str,
    pub total: &'a super::PageTotals,
    pub front: &'a Front<'a>,
    pub chapter: &'a RunningChapter,
    /// The chapter in force where the page begins.
    pub top: &'a RunningChapter,
    pub part: Option<&'a Part>,
    /// Attributes of the module an element belongs to, read first.
    pub module: Option<&'a Attributes>,
    /// Attributes of the fence of a composed page.
    pub attrs: Option<&'a Attributes>,
    pub words: &'a super::marks::Words,
    pub numbers: Option<&'a Numbers>,
    /// Colours of the page, for a design that was read without them.
    pub palette: Option<&'a Palette>,
}

pub(super) enum Field<'a> {
    Value(Cow<'a, str>),
    /// An attribute, where the two characters of `\n` start a line.
    Attribute(&'a str),
}

impl<'a> Fields<'a> {
    fn attribute(&self, name: &str) -> Option<&'a String> {
        self.module.and_then(|a| a.get(name)).or_else(|| self.attrs?.get(name))
    }

    pub fn field(&self, name: &str) -> Field<'_> {
        if let Some(key) = name.strip_prefix("attr.") {
            return Field::Attribute(
                self.attribute(key).or_else(|| self.chapter.attrs.get(key)).map_or("", String::as_str),
            );
        }
        if let Some(key) = name.strip_prefix("var.") {
            let scope = crate::markup::EditionScope::new(&self.styles.settings);
            return Field::Value(scope.variable(key).unwrap_or_default().to_string().into());
        }
        if let Some(word) = self.words.field(name).or_else(|| self.numbers?.get(name)) {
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
        wanted(element, |name| self.attribute(name))
    }
}

pub(super) fn wanted<'a>(element: &serde_json::Value, attribute: impl Fn(&str) -> Option<&'a String>) -> bool {
    let set = |key: &str| {
        element[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|name| attribute(name).is_some_and(|v| v.trim() != "false"))
    };
    set("when") != Some(false) && set("unless") != Some(true)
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

    fn palette(&self, color: &serde_json::Value) -> Option<Arc<str>> {
        self.palette?.get(color["paletteId"].as_str()?).cloned()
    }
}
