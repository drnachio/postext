//! Named character styles. A run keeps the line height of its paragraph.
//! Relative lengths depend on the size of the text around the run.
use super::{Color, TextLength, array, pixels};
use crate::markup::Text;
use serde_json::Value;
use std::sync::Arc;

/// A named style for a run of text, `:span[…]{style=id}` in Markdown.
/// Every omitted property comes from the surrounding text.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CharacterStyle {
    /// Identifier used in the manuscript.
    pub id: Arc<str>,
    /// Font family.
    pub family: Option<Arc<str>>,
    /// Font size.
    pub size: Option<TextLength>,
    /// Weight outside strong emphasis.
    pub weight: Option<u16>,
    /// Add the slant of emphasis.
    pub italic: bool,
    /// Fill, including emphasized words. It never moves a line.
    pub color: Option<Color>,
    /// Added between grapheme clusters, except in joining scripts.
    pub tracking: Option<TextLength>,
    /// Added to each word space.
    pub word_spacing: Option<TextLength>,
    /// Apply length-preserving capitalization.
    pub uppercase: bool,
    /// Synthesize reduced capitals for lowercase letters.
    pub small_caps: bool,
    /// Highlighter style that the text is marked with.
    pub mark: Option<Arc<str>>,
}

impl CharacterStyle {
    /// Font slots are one byte: the paragraph's own group and fifteen more.
    pub(crate) const MAX_GROUPS: usize = 15;

    /// A style that changes the size alone.
    pub(crate) fn sized(size: TextLength) -> Self {
        Self {
            id: "".into(),
            family: None,
            size: Some(size),
            weight: None,
            italic: false,
            color: None,
            tracking: None,
            word_spacing: None,
            uppercase: false,
            small_caps: false,
            mark: None,
        }
    }

    pub(super) fn read(list: &Value, dpi: f64) -> Arc<[Self]> {
        array(list)
            .iter()
            .filter_map(|v| {
                let id = match &v["id"] {
                    Value::String(s) if !s.is_empty() => s.as_str().into(),
                    Value::Number(n) => n.to_string().into(),
                    _ => return None,
                };
                // As in 1.x an invalid length counts as absent.
                let length = |key: &str| {
                    let value = &v[key];
                    let size = pixels(value, dpi, 1.).ok().filter(|_| value.is_object())?;
                    Some(match value["unit"].as_str() {
                        Some("em" | "rem") => TextLength::Em(size),
                        _ => TextLength::Pixels(size),
                    })
                };
                Some(Self {
                    id,
                    family: v["fontFamily"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(Arc::from),
                    size: length("fontSize"),
                    weight: v["fontWeight"].as_f64().map(|n| ((n / 100.).round() * 100.).clamp(100., 900.) as u16),
                    italic: v["italic"] == true,
                    color: v["color"]["hex"].as_str().and_then(Color::from_hex),
                    tracking: length("letterSpacing"),
                    word_spacing: length("wordSpacing"),
                    uppercase: v["textTransform"] == "uppercase",
                    small_caps: v["smallCaps"] == true,
                    mark: v["mark"].as_str().filter(|s| !s.is_empty()).map(Arc::from),
                })
            })
            .collect()
    }

    /// Whether its words need font slots of their own.
    fn sets_type(&self) -> bool {
        self.family.is_some()
            || self.size.is_some()
            || self.weight.is_some()
            || self.tracking.is_some()
            || self.word_spacing.is_some()
    }
}

/// A style and a language that need font slots of their own.
#[derive(Clone, Copy)]
pub(crate) struct Type<'a> {
    pub style: Option<&'a CharacterStyle>,
    pub language: Option<&'a str>,
}
impl PartialEq for Type<'_> {
    fn eq(&self, other: &Self) -> bool {
        let id = |t: &Self| t.style.map(std::ptr::from_ref);
        id(self) == id(other) && self.language == other.language
    }
}

impl super::ParagraphStyle {
    pub(crate) fn character(&self, span: &crate::markup::Span) -> Option<&CharacterStyle> {
        if let Some(marker) = &self.note_marker
            && matches!(span.role, crate::Inline::Footnote(_))
        {
            return Some(&marker.style);
        }
        let id = span.marks.character.as_deref().or_else(|| {
            if self.characters.is_empty() {
                return None;
            }
            span.attrs.get(super::annotations::RESOLVED_FACE).map(String::as_str)
        })?;
        self.characters.iter().find(|s| &*s.id == id)
    }

    /// A note can supply its own position in standalone measurements.
    /// Book calls inherit their page's resolved note style.
    pub(crate) fn call_position(&self, span: &crate::markup::Span) -> (bool, f64) {
        if let Some(place) = span.attrs.get(super::annotations::CALL_POSITION) {
            if place == "side" {
                return (true, 0.);
            }
            let size = self.text.size;
            let mark = self.character(span).and_then(|s| s.size).map_or(size, |s| s.pixels(size));
            return (false, (mark - size) * (crate::FontFace::DEFAULT_CENTRAL_BASELINE + 0.5));
        }
        self.note_marker.as_deref().map_or((false, 0.), |m| (m.over, m.shift))
    }

    /// The type of a note in two rows, for a run that belongs to one.
    pub(crate) fn fold(&self, span: &crate::markup::Span) -> Option<&CharacterStyle> {
        let rules = self.annotations.as_deref().filter(|_| !span.attrs.is_empty())?;
        if !span.attrs.contains_key(super::annotations::FOLD) {
            return None;
        }
        if span.attrs.contains_key(super::annotations::READING_FONT)
            && let Some(s) = self.character(span)
        {
            return Some(s);
        }
        Some(&rules.fold)
    }

    /// The styles that need their own type, by first use in the text. A
    /// run past the limit keeps the type of its paragraph.
    /// Notes in two rows count when `folds` is set.
    pub(crate) fn character_groups<'a>(&'a self, text: &'a Text, folds: bool) -> Vec<Type<'a>> {
        let mut found: Vec<Type<'a>> = vec![];
        let styled = !self.characters.is_empty() || self.note_marker.is_some() || folds;
        if !styled && !text.spans.iter().any(|s| self.passage(s).is_some()) {
            return found;
        }
        let own = |s| if folds { self.fold(s) } else { None };
        for span in text.spans.iter() {
            let kind = self.type_of(span, own(span).or_else(|| self.character(span)));
            if let Some(kind) = kind
                && found.len() < CharacterStyle::MAX_GROUPS
                && !found.contains(&kind)
            {
                found.push(kind);
            }
        }
        found
    }

    /// The language that a run is shaped in when it is not that of its
    /// paragraph. A text shaped in the language of the host has none.
    fn passage<'a>(&self, span: &'a crate::markup::Span) -> Option<&'a str> {
        let tag = span.passage_language().filter(|_| !self.text.host_shaping)?;
        (!tag.eq_ignore_ascii_case(self.text.language.trim())).then_some(tag)
    }

    /// The type of a run with a style, when it is not that of its paragraph.
    pub(crate) fn type_of<'a>(
        &self,
        span: &'a crate::markup::Span,
        style: Option<&'a CharacterStyle>,
    ) -> Option<Type<'a>> {
        let kind = Type { style: style.filter(|s| s.sets_type()), language: self.passage(span) };
        (kind.style.is_some() || kind.language.is_some()).then_some(kind)
    }
}

/// A note call at a size of its own on the line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NoteMarker {
    style: CharacterStyle,
    /// Distance across the line from the text, in document pixels.
    pub shift: f64,
    /// Whether it stands in the gap over the line, without an advance.
    pub over: bool,
}

impl NoteMarker {
    /// Size of the call, relative to the text.
    #[cfg(feature = "publication")]
    pub fn scale(&self) -> f64 {
        self.style.size.map_or(1., |s| s.pixels(1.))
    }
    /// The call as `footnotes.markerPosition` and `markerSize` ask for it.
    /// None for a superscript and for a call at the size of the text.
    pub(super) fn read(notes: &Value, dpi: f64, em: f64, vertical: bool) -> Option<Self> {
        let right = notes["markerPosition"] == "right" && vertical;
        let over = notes["markerPosition"] == "side";
        if !right && !over && notes["markerPosition"] != "inline" {
            return None;
        }
        let asked = &notes["markerSize"];
        let scale = pixels(asked, dpi, em).ok().filter(|px| asked.is_object() && *px > 0.);
        let scale = scale.map_or(
            if over {
                0.6
            } else if right {
                0.7
            } else {
                1.
            },
            |px| px / em,
        );
        if !over && (scale - 1.).abs() <= 1e-6 {
            return None;
        }
        // Down the page the call ends flush with the right side of the line.
        let half = crate::FontFace::DEFAULT_CENTRAL_BASELINE + 0.5;
        Some(Self {
            style: CharacterStyle::sized(TextLength::Em(scale)),
            shift: if right { (scale - 1.) * em * half } else { 0. },
            over,
        })
    }
}
