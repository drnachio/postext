//! Book-level lettering from Postext project settings. Style lengths
//! are in page pixels at the effective density of the destination.
mod resolve;

use super::{
    Style,
    panel::{JoinMode, PanelPolicy},
};
use crate::{
    Error, Result, Styles,
    comics::{
        Role, Utterance,
        settings::{ink, palette},
    },
    language::tag,
    style::pixels,
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// One cast declaration. A label used as the name of a character
/// can have a different font, fill, ink and default speech style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Character {
    /// Display name, when supplied.
    pub name: Option<Arc<str>>,
    /// Style requested by default for this actor's speech.
    pub style: Option<Arc<str>>,
    /// Optional face override.
    pub family: Option<Arc<str>>,
    /// Optional text color.
    pub color: Option<Arc<str>>,
    /// Optional background color.
    pub fill: Option<Arc<str>>,
}

impl Character {
    fn read(value: &Value) -> Self {
        Self {
            name: value["name"].as_str().map(Into::into),
            style: value["balloonStyle"].as_str().map(Into::into),
            family: value["fontFamily"].as_str().filter(|s| !s.is_empty()).map(Into::into),
            color: value["color"]["hex"].as_str().map(Into::into),
            fill: value["fill"]["hex"].as_str().map(Into::into),
        }
    }
}

/// A style selection independent of text content and page position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleRequest<'a> {
    /// The utterance kind.
    pub role: Role,
    /// Optional speaker id.
    pub speaker: Option<&'a str>,
    /// Style requested by the author.
    pub style: Option<&'a str>,
    /// Typeface explicitly requested on the utterance.
    pub family: Option<&'a str>,
    /// Named palette entry or color set on the utterance.
    pub color: Option<&'a str>,
}

impl<'a> From<&'a Utterance> for StyleRequest<'a> {
    fn from(item: &'a Utterance) -> Self {
        Self {
            role: item.role,
            speaker: item.speaker(),
            style: item.style(),
            family: item.properties.get("font"),
            color: item.properties.get("color"),
        }
    }
}

/// Effective book styles, independent of any loaded font files. Reuse
/// across pages with the same settings, language and pixel density.
#[derive(Clone, Debug, PartialEq)]
pub struct Catalogue {
    locale: Arc<str>,
    dpi: f64,
    vertical: bool,
    em: f64,
    inset: f64,
    policy: PanelPolicy,
    styles: Vec<Style>,
    cast: BTreeMap<Arc<str>, Character>,
    palette: BTreeMap<Arc<str>, Arc<str>>,
}

fn ids(array: &Value) -> impl Iterator<Item = (&str, &Value)> {
    array.as_array().into_iter().flatten().filter_map(|v| Some((v["id"].as_str().filter(|s| !s.is_empty())?, v)))
}

// Base dimensions have no enclosing font. Relative units only
// become meaningful after the lettering em has been established.
fn absolute(v: &Value, dpi: f64, default: f64) -> Result<f64> {
    if v.is_null() {
        return Ok(default);
    }
    if matches!(v["unit"].as_str(), Some("em" | "rem")) {
        return Err(Error::Configuration("comic lettering needs an absolute base dimension".into()));
    }
    pixels(v, dpi, 1.)
}

impl Catalogue {
    /// The styles that every book has.
    pub const BUILT_IN: [&'static str; 9] = resolve::ROLES;

    /// Resolve directly from document styles at a sheet's effective DPI.
    pub fn from_styles(styles: &Styles, dpi: f64) -> Result<Self> {
        let mut book = Self::resolve(&styles.settings, &styles.locale, dpi)?;
        let body = &styles.body;
        book.policy.language = (!body.text.host_shaping).then(|| styles.locale.clone());
        book.policy.composition = Some(crate::paragraph::cjk::composition(body, false));
        book.policy.upright_digits = crate::paragraph::cjk::upright_digits(body);
        Ok(book)
    }
    /// Read the `comics`, `layout` and `colorPalette` sections of a
    /// configuration. Supply the resolved language, including any chapter
    /// override. This operation never opens a font or reads a file.
    pub fn resolve(config: &Value, locale: &str, dpi: f64) -> Result<Self> {
        if dpi <= 0. || dpi > 1e7 || !dpi.is_finite() {
            return Err(Error::Layout("invalid lettering density".into()));
        }
        let c = &config["comics"];
        let own = &c["lettering"];
        let locale = if locale.trim().is_empty() { "en" } else { locale.trim() };
        let normalized = tag::normalized(locale);
        let tag = tag::parts(&normalized);
        let vertical = match own["writingMode"].as_str() {
            Some("vertical") => true,
            Some("horizontal") => false,
            _ => {
                tag.language == "ja"
                    || tag.language == "zh" && tag.script == "hant"
                    || config["layout"]["writingMode"] == "vertical-rl"
            }
        };
        let em = absolute(&own["fontSize"], dpi, 7.5 / 72. * dpi)?;
        let inset = absolute(&own["inset"], dpi, 1.5 / 25.4 * dpi)?;
        if em <= 0. || inset < 0. {
            return Err(Error::Configuration("invalid comic lettering size or inset".into()));
        }
        let join = match own["joinSameSpeaker"].as_str() {
            Some("connector") => JoinMode::Connector,
            Some("none") => JoinMode::Separate,
            _ => JoinMode::Butt,
        };
        let policy =
            PanelPolicy { join, strict: own["strictPlacement"].as_bool().unwrap_or(true), ..Default::default() };
        let styles = resolve::styles(c, tag, vertical, em, dpi)?;
        let cast = ids(&c["cast"]).map(|(id, v)| (id.into(), Character::read(v))).collect();
        Ok(Self { locale: locale.into(), dpi, vertical, em, inset, policy, styles, cast, palette: palette(config) })
    }
    /// Resolved document language.
    pub fn locale(&self) -> &str {
        &self.locale
    }
    /// Effective resolution, including viewer sizing.
    pub fn dpi(&self) -> f64 {
        self.dpi
    }
    /// Whether CJK dialogue defaults to vertical columns.
    pub fn vertical(&self) -> bool {
        self.vertical
    }
    /// Base font size before individual style scaling.
    pub fn em(&self) -> f64 {
        self.em
    }
    /// Clearance in pixels between dialogue and the edge of a panel.
    pub fn inset(&self) -> f64 {
        self.inset
    }
    /// Default placement and joining rules for a panel.
    pub fn policy(&self) -> &PanelPolicy {
        &self.policy
    }
    /// Built-in styles in specification order followed by any additions
    /// in declaration order. The first entry is always speech.
    pub fn styles(&self) -> &[Style] {
        &self.styles
    }
    /// A named style before any speaker or item overrides.
    pub fn style(&self, id: &str) -> Option<&Style> {
        self.styles.iter().find(|s| s.id.as_ref() == id)
    }
    /// Look up the last definition of a speaker.
    pub fn character(&self, id: &str) -> Option<&Character> {
        self.cast.get(id)
    }
    /// Apply the named style or speaker preference, then the role's
    /// defaults. A line's face and color have final precedence.
    pub fn select(&self, request: StyleRequest<'_>) -> Style {
        let cast = request.speaker.and_then(|id| self.character(id));
        let style = request
            .style
            .and_then(|s| self.style(s.trim()))
            .or_else(|| {
                if request.role == Role::Speech { cast?.style.as_deref().and_then(|id| self.style(id)) } else { None }
            })
            .or_else(|| {
                self.style(match request.role {
                    Role::Speech => "speech",
                    Role::Caption => "caption",
                    Role::Sound => "sfx",
                    Role::Note => "note",
                })
            })
            .unwrap_or(&self.styles[0]);
        let mut out = style.clone();
        if let Some(v) = cast.and_then(|c| c.fill.as_ref()) {
            out.fill = v.clone()
        }
        if let Some(f) = request.family.map(str::trim).filter(|s| !s.is_empty()) {
            out.family = f.into()
        } else if let Some(f) = cast.and_then(|c| c.family.as_ref()) {
            out.family = f.clone()
        }
        if let Some(c) = request.color.and_then(|v| ink(&self.palette, v.trim())) {
            out.color = c
        } else if let Some(c) = cast.and_then(|c| c.color.as_ref()) {
            out.color = c.clone()
        }
        out
    }
}
