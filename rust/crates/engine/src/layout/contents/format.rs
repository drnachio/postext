//! Resolve an edition's contents style independently of the enclosing
//! paragraph. Columns use the local writing axes and the edition's faces.
use super::super::ListMarker;
use crate::{
    Alignment, Color, Line, ParagraphStyle, Result, Styles,
    style::{PageBreak, dim},
};
use serde_json::Value;
use std::sync::Arc;

pub(super) struct Format<'a> {
    pub settings: &'a Value,
    levels: &'a [Value],
    styles: &'a Styles,
    body: ParagraphStyle,
    pub label: ParagraphStyle,
    pub leader: ParagraphStyle,
    pub subtitle: ParagraphStyle,
    look: std::cell::OnceCell<usize>,
}

pub(super) struct Level {
    pub style: ParagraphStyle,
    pub marker: ParagraphStyle,
    pub width: f64,
    pub gap: f64,
    pub indent: f64,
}

impl Level {
    /// The style of a row beside its number, which stands at the end of
    /// the column shared by the numbers of the level.
    pub fn beside(&self, number: Option<&Arc<Line>>) -> (ParagraphStyle, Option<ListMarker>) {
        let mut style = self.style.clone();
        let mut indent = self.indent;
        let marker = number.map(|line| {
            let mut line = line.clone();
            let align = (self.width - line.natural).max(0.);
            Arc::make_mut(&mut line).offset = indent + align;
            indent += self.width + self.gap;
            ListMarker { shift: -line.alphabetic_baseline(), line, column: self.width, align }
        });
        style.first_indent = indent;
        style.indent = indent;
        (style, marker)
    }
}

fn prepare(body: &mut ParagraphStyle) {
    body.align = Alignment::Start;
    body.indent = 0.;
    body.first_indent = 0.;
    body.inset = 0.;
    body.end_inset = None;
    body.before = 0.;
    body.after = 0.;
    body.span = false;
    body.snap = false;
    body.snap_top = Some(false);
    body.hidden = false;
    body.keep_next = false;
    body.force_separator = false;
    body.break_before = PageBreak::Auto;
    body.hyphenate = false;
    body.runt.0 = 0.;
    body.strike = false;
    body.uppercase = false;
    body.small_caps = false;
    body.text.italic = false;
    body.text.tracking = 0.;
    body.text.word_spacing = 0.;
}

fn prepare_divider(style: &mut ParagraphStyle) {
    style.align = Alignment::Left;
    style.optimal = false;
    style.hyphenate = false;
    style.text.leading = 1.2 * style.text.size;
    style.text.bold_color = style.text.color;
    style.text.italic_color = style.text.color;
}

/// The face of the body for the rows of a generated list: ragged, whole
/// words, and no space around them.
pub(in crate::layout) fn base(styles: &Styles, at: &ParagraphStyle) -> ParagraphStyle {
    let mut body = (*styles.body).clone();
    body.emphasis = crate::Emphasis::Italic;
    prepare(&mut body);
    body.optimal = ParagraphStyle::weighs_edges(&styles.settings["bodyText"]);
    body.writing = at.writing;
    body.rtl = at.rtl;
    body
}

impl<'a> Format<'a> {
    pub fn new(settings: &'a Value, styles: &'a Styles, at: &ParagraphStyle) -> Result<Self> {
        let levels = settings["levels"].as_array().map(Vec::as_slice).unwrap_or_default();
        let body = base(styles, at);
        let first = levels.first().unwrap_or(&Value::Null);
        let mut base = body.overlay(first, &styles.page)?;
        base.text.weight = body.text.weight;
        base.text.color = body.text.color;
        base.text.italic = false;
        prepare(&mut base);
        let label = base.overlay(&settings["pageNumber"], &styles.page)?;
        let mut leader = label.overlay(&settings["leader"], &styles.page)?;
        if ["fontFamily", "fontSize", "fontWeight"].iter().any(|&k| !settings["leader"][k].is_null()) {
            leader.text.italic = false;
        }
        base.text.italic = true;
        let subtitle = base.overlay(&settings["subtitle"], &styles.page)?;
        Ok(Self { settings, levels, styles, body, label, leader, subtitle, look: Default::default() })
    }

    /// The name that the worker gives to what all rows share.
    pub fn look(&self, worker: &mut crate::Composer) -> usize {
        *self.look.get_or_init(|| {
            worker.contents_look(crate::paragraph::kept::Look {
                settings: self.settings.clone(),
                label: self.label.clone(),
                leader: self.leader.clone(),
                subtitle: self.subtitle.clone(),
            })
        })
    }

    pub fn lists(&self, level: u8) -> bool {
        if self.levels.is_empty() { level == 1 } else { self.levels.iter().any(|v| v["level"] == level) }
    }
    fn level(&self, n: u8) -> &Value {
        self.levels
            .iter()
            .find(|v| v["level"] == n)
            .or_else(|| {
                self.levels
                    .iter()
                    .filter(|v| v["level"].as_u64().is_some_and(|k| k < u64::from(n)))
                    .max_by_key(|v| v["level"].as_u64())
            })
            .or_else(|| self.levels.first())
            .unwrap_or(&Value::Null)
    }

    pub fn entry(&self, n: u8, numbered: bool) -> Result<Level> {
        let level = self.level(n);
        let extra = if numbered { &Value::Null } else { &self.settings["unnumbered"] };
        let field = |key: &str| extra.get(key).unwrap_or(&level[key]);
        let page = &self.styles.page;
        let mut style = self.body.overlay(level, page)?;
        if extra.is_object() {
            style = style.overlay(extra, page)?;
        }
        let em = style.text.size;
        let px = |key: &str, fallback| dim(field(key), page.dpi, em, fallback);
        let fallback = dim(&self.styles.settings["bodyText"]["lineHeight"], page.dpi, em, self.body.text.leading);
        style.text.leading = px("lineHeight", fallback);
        style.before = px("marginTop", 0.);
        style.after = px("marginBottom", 0.);
        style.text.bold_weight = style.text.bold_weight.max(style.text.weight);
        style.text.bold_color = style.text.color;
        style.text.italic_color = style.text.color;
        let mut marker = style.clone();
        let face = &mut marker.text;
        if let Some(f) = field("numberFontFamily").as_str() {
            face.set_family(f);
        }
        if !field("numberFontSize").is_null() {
            face.size = crate::style::pixels(field("numberFontSize"), page.dpi, em)?;
            if !(0.01..=1e6).contains(&face.size) {
                return Err(crate::Error::Configuration("contents number size out of range".into()));
            }
        }
        face.weight = field("numberFontWeight")
            .as_u64()
            .or_else(|| field("fontWeight").as_u64())
            .filter(|n| (1..=1000).contains(n))
            .map_or(self.body.text.bold_weight, |w| w as u16);
        face.italic = false;
        face.color = Color::read(field("numberColor"), face.color);
        marker.align = Alignment::Left;
        Ok(Level {
            style,
            marker,
            indent: px("indent", 0.),
            width: px("numberWidth", 2. * em),
            gap: px("numberGap", 0.5 * em),
        })
    }

    /// A list of figures or of tables follows the first entry, but its
    /// numbers have the weight of the captions and a wider column.
    pub fn list(&self, group: &str) -> Result<Level> {
        let own = &self.settings["lists"][group];
        let first = self.levels.first().unwrap_or(&Value::Null);
        let field = |key: &str| own.get(key).unwrap_or(&first[key]);
        let page = &self.styles.page;
        let mut style = self.body.overlay(first, page)?;
        if own.is_object() {
            style = style.overlay(own, page)?;
        }
        let em = style.text.size;
        let px = |value: &Value, fallback| dim(value, page.dpi, em, fallback);
        let fallback = dim(&self.styles.settings["bodyText"]["lineHeight"], page.dpi, em, self.body.text.leading);
        style.text.leading = px(field("lineHeight"), fallback);
        style.before = px(&own["marginTop"], 0.);
        style.after = px(&own["marginBottom"], 0.);
        style.text.bold_weight = style.text.bold_weight.max(style.text.weight);
        style.text.bold_color = style.text.color;
        style.text.italic_color = style.text.color;
        let mut marker = style.clone();
        let face = &mut marker.text;
        if let Some(f) = own["numberFontFamily"].as_str() {
            face.family = f.into();
        }
        if !own["numberFontSize"].is_null() {
            face.size = crate::style::pixels(&own["numberFontSize"], page.dpi, em)?;
            if !(0.01..=1e6).contains(&face.size) {
                return Err(crate::Error::Configuration("contents number size out of range".into()));
            }
        }
        if let Some(w) = own["numberFontWeight"].as_u64().filter(|n| (1..=1000).contains(n)) {
            face.weight = w as u16;
        }
        face.italic = false;
        face.color = Color::read(&own["numberColor"], face.color);
        marker.align = Alignment::Left;
        Ok(Level {
            style,
            marker,
            indent: px(field("indent"), 0.),
            width: px(&own["numberWidth"], 2.5 * em),
            gap: px(field("numberGap"), 0.5 * em),
        })
    }

    /// The folio borrows the first entry's family, size and italic.
    /// Only weight and color come from the page number style.
    pub fn divider_styles(&self) -> Result<[ParagraphStyle; 2]> {
        let mut title = self.body.overlay(self.levels.first().unwrap_or(&Value::Null), &self.styles.page)?;
        prepare_divider(&mut title);
        let mut folio = title.clone();
        folio.text.weight = self.label.text.weight;
        folio.text.color = self.label.text.color;
        prepare_divider(&mut folio);
        Ok([title, folio])
    }

    pub fn part(&self) -> Result<ParagraphStyle> {
        let part = &self.settings["parts"];
        let mut style = self.body.clone();
        let em = style.text.size;
        let px = |v, fallback| dim(v, self.styles.page.dpi, em, fallback);
        style.text.leading = px(&part["height"], 2. * em);
        if !(0.01..=1e6).contains(&style.text.leading) {
            return Err(crate::Error::Configuration("contents divider height out of range".into()));
        }
        style.before = px(&part["marginTop"], 0.);
        style.after = px(&part["marginBottom"], 0.);
        Ok(style)
    }
}
