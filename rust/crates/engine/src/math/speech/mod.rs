//! Names of formulas to be read aloud, for books that ask for them: what
//! Speech Rule Engine says in each of its languages.
mod data;
mod grammar;
mod language;
mod meaning;
mod numbers;
mod order;
mod rules;
mod semantic;
mod speaker;
mod text;
mod xml;
mod xpath;

use super::Formula;
use crate::{
    Equation, Snapshot,
    quality::{spoken, spoken_locale},
};
use std::borrow::Cow;

/// The rules a formula is read by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpeechStyle {
    /// Plain words, for lessons. Only English has them, and every other
    /// language takes MathSpeak.
    #[default]
    ClearSpeak,
    /// Closer to the signs, with the ends of fractions, roots and scripts.
    MathSpeak,
}

impl Formula {
    /// The formula in words of a language, or nothing when its rules cannot
    /// read it or there are none for that language.
    pub fn spoken(&self, locale: &str, style: SpeechStyle) -> Option<String> {
        speak(&self.mathml(), spoken(locale)?, style == SpeechStyle::ClearSpeak)
    }
}

/// What the formulas of a book are named by.
#[derive(Clone, Copy, Default)]
pub(crate) enum Names {
    #[default]
    Tex,
    Words(&'static str, SpeechStyle),
    None,
}
impl Names {
    pub fn of(view: &Snapshot) -> Self {
        let math = &view.styles().settings["math"];
        match math["altText"].as_str() {
            Some("none") => Self::None,
            Some("speech") => spoken(spoken_locale(view)).map_or(Self::Tex, |l| {
                let signs = math["speech"]["style"].as_str().is_some_and(|s| s != "clearspeak");
                Self::Words(l, if signs { SpeechStyle::MathSpeak } else { SpeechStyle::ClearSpeak })
            }),
            _ => Self::Tex,
        }
    }
    /// Empty for a formula that is to have no name. One that could not be
    /// read has no words either.
    pub fn name(self, equation: &Equation) -> Cow<'_, str> {
        let formula = &equation.formula;
        let words = match self {
            Self::None => return "".into(),
            Self::Words(locale, style) if equation.error.is_none() => formula.spoken(locale, style),
            _ => None,
        };
        words.map_or(formula.tex().into(), Cow::Owned)
    }
}

/// The words of a formula in MathML.
fn speak(mathml: &str, language: &str, clear: bool) -> Option<String> {
    let language = language::Language::get(language, clear)?;
    let source = prepared(mathml);
    let document = roxmltree::Document::parse(&source).ok()?;
    let (tree, root) = semantic::Tree::read(document.root_element(), &language.meanings, language.clear);
    if tree.fault {
        return None;
    }
    speaker::Speaker::new(language, data::Base::get()?, xml::Xml::new(tree, root)).say()
}
/// Upright letters as any other, and no element with only spaces.
fn prepared(mathml: &str) -> String {
    let mathml = mathml.replace("<mi mathvariant=\"normal\">", "<mi>");
    let mut out = String::with_capacity(mathml.len());
    for (at, part) in mathml.split_inclusive('>').enumerate() {
        match part.find('<').filter(|_| at > 0) {
            Some(tag) if text::trim_ascii(&part[..tag]).is_empty() => out += &part[tag..],
            _ => out += part,
        }
    }
    out
}
