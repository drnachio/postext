use super::{Color, PageStyle, WritingMode, array, dim, flag, number, pixels, string};
use crate::{Error, Hyphenation, Result, merge_config};
use serde_json::Value;
use std::sync::Arc;

/// What each step of `hyphenation.fewerHyphens` adds to the cost of a hyphen.
const HYPHEN_STEP: f64 = 50.;

/// Alignment in a line's available measure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alignment {
    /// Physical left (top in vertical setting).
    Left,
    /// Physical right (bottom in vertical setting).
    Right,
    /// Logical inline start.
    Start,
    /// Logical inline end.
    End,
    /// Center the line.
    Center,
    /// Use the available measure except on the final line.
    #[default]
    Justify,
}
impl Alignment {
    fn read(value: &Value) -> Self {
        // In edition data the two legacy names refer to flow edges.
        // A block can override the direction after its style was resolved.
        match value.as_str() {
            Some("left" | "start") => Self::Start,
            Some("right" | "end") => Self::End,
            Some("center") => Self::Center,
            _ => Self::Justify,
        }
    }
    /// Leading displacement for remaining space in a physical frame.
    pub fn offset(self, rtl: bool, remaining: f64) -> f64 {
        match self {
            Self::Right => remaining,
            Self::Center => remaining * 0.5,
            Self::Justify | Self::Start if rtl => remaining,
            Self::End if !rtl => remaining,
            _ => 0.0,
        }
    }
}

/// Requested starting page of a block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageBreak {
    /// Start at the current flow position.
    #[default]
    Auto,
    /// Start in the next available frame.
    Column,
    /// Start on a fresh page.
    Page,
    /// Start on an odd physical page.
    Odd,
    /// Start on an even physical page.
    Even,
}
impl PageBreak {
    fn read(value: &Value) -> (Self, bool) {
        if value.is_null() || value == false || value["enabled"] == false {
            return (Self::Auto, false);
        }
        match value.as_str().or_else(|| value["parity"].as_str()) {
            Some("column") => (Self::Column, false),
            Some("auto" | "none") => (Self::Auto, false),
            parity => Self::for_parity(parity),
        }
    }

    pub(crate) fn for_parity(parity: Option<&str>) -> (Self, bool) {
        match parity {
            Some("odd" | "recto") => (Self::Odd, false),
            Some("even" | "verso") => (Self::Even, false),
            Some("always-odd") => (Self::Odd, true),
            Some("always-even") => (Self::Even, true),
            _ => (Self::Page, false),
        }
    }
}

/// Text properties in document pixels, shared by runs of one paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Primary font family.
    pub family: Arc<str>,
    /// Additional families ranked before generic coverage fallback.
    pub fallback: Arc<[Arc<str>]>,
    /// CSS/OpenType weight.
    pub weight: u16,
    /// Alternate weight used for strong emphasis.
    pub bold_weight: u16,
    /// Italic by default.
    pub italic: bool,
    /// Em size.
    pub size: f64,
    /// Distance between consecutive baselines.
    pub leading: f64,
    /// Typographic language.
    pub language: Arc<str>,
    /// Use the pre-v14 host convention for shaping and plain word breaks.
    /// The document language still determines hyphenation and semantics.
    pub host_shaping: bool,
    /// Fill.
    pub color: Color,
    /// Fill for strong emphasis.
    pub bold_color: Color,
    /// Fill for italic emphasis.
    pub italic_color: Color,
    /// Fill for references.
    pub reference_color: Color,
    /// OpenType tags and feature values.
    pub features: Arc<[([u8; 4], u32)]>,
    /// Spacing applied between grapheme clusters, except in joining scripts.
    pub tracking: f64,
    /// Extra space applied to a word separator.
    pub word_spacing: f64,
}

pub(super) fn positive(v: &Value, dpi: f64, em: f64) -> Result<f64> {
    let n = pixels(v, dpi, em)?;
    extent(n).ok_or_else(|| Error::Configuration("text dimension out of range".into()))
}
/// A size of type or a depth of lines. A zero hides the text, as in 1.x, and
/// stands here as a size too small to be seen, since it divides others.
pub(crate) const UNSEEN: f64 = 1e-6;
pub(crate) fn extent(n: f64) -> Option<f64> {
    (0. ..=1e6).contains(&n).then_some(n.max(UNSEEN))
}
/// A zero asks for the lightest cut.
pub(crate) fn weight(v: &Value, default: u16) -> u16 {
    v.as_u64().filter(|n| *n <= 1000).map_or(default, |n| n.max(1) as u16)
}
fn features(v: &Value) -> Arc<[([u8; 4], u32)]> {
    let mut list = Vec::new();
    if let Some(fields) = v.as_object() {
        for (k, v) in fields {
            if let Ok(tag) = k.as_bytes().try_into() {
                let setting = v.as_u64().and_then(|n| n.try_into().ok()).unwrap_or(u32::from(v == true));
                list.push((tag, setting));
            }
        }
    }
    list.into()
}

impl TextStyle {
    /// OpenType language override. The empty string selects the font default.
    pub fn shaping_language(&self) -> &str {
        if self.host_shaping { "" } else { &self.language }
    }
    fn read(v: &Value, page: &PageStyle, locale: &str) -> Result<Self> {
        let dpi = page.dpi;
        let size = positive(&v["fontSize"], dpi, dpi * 8.0 / 72.0)?;
        let leading = positive(&v["lineHeight"], dpi, size)?;
        let color = Color::read(&v["color"], Color::BLACK);
        let mut text = Self {
            family: "".into(),
            fallback: array(&v["fallbackFonts"]).iter().filter_map(Value::as_str).map(Arc::from).collect(),
            weight: weight(&v["fontWeight"], 400),
            bold_weight: weight(&v["boldFontWeight"], 700),
            italic: v["italic"] == true,
            size,
            leading,
            language: string(&v["language"], locale).into(),
            host_shaping: v["shapingLanguage"] == "host",
            color,
            bold_color: Color::read(&v["boldColor"], color),
            italic_color: Color::read(&v["italicColor"], color),
            reference_color: Color::read(&v["referenceColor"], color),
            features: features(&v["fontFeatures"]),
            // The 1.x body accepts word spacing. Tracking is applied by
            // paragraph, heading and box overlays, or by the Rust caller.
            tracking: 0.,
            word_spacing: dim(&v["wordSpacing"], dpi, size, 0.0),
        };
        text.set_family(string(&v["fontFamily"], "EB Garamond"));
        Ok(text)
    }
}

/// How a Markdown emphasis span changes this paragraph's type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Emphasis {
    /// Switch the slant of the base face.
    #[default]
    Italic,
    /// Use the strong weight and ink.
    Bold,
    /// Use the emphasis ink in the base face.
    Color,
    /// Use the emphasis ink and draw a rule above the words.
    Overline,
}

impl Emphasis {
    fn read(value: &Value, script: &str) -> Self {
        match value.as_str() {
            Some("italic") => Self::Italic,
            Some("bold") => Self::Bold,
            Some("color") => Self::Color,
            Some("overline") => Self::Overline,
            _ if script == "arab" => Self::Bold,
            _ => Self::Italic,
        }
    }
}

/// Rules specific to one paragraph. All distances are in document pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphStyle {
    /// Name of a style that the engine makes, such as the ones of an exercise.
    pub(crate) name: Option<Arc<str>>,
    /// Depth of a column of its own section, where a title of it stands on
    /// the sheets of the one before.
    pub(crate) column: Option<f64>,
    /// Original measure of a horizontal stanza that can change columns.
    pub(crate) poem: Option<f64>,
    /// Text of a sub-column, with another stream beside it.
    pub(crate) subcolumn: bool,
    /// Font and shaping properties.
    pub text: TextStyle,
    /// Requested treatment of emphasis, resolved against the publication language.
    pub emphasis: Emphasis,
    /// Direction of the paragraph embedding level.
    pub rtl: bool,
    /// Treat the start of an RTL sequence as Arabic for European
    /// digits. Derived from the publication direction and script.
    pub arabic_numbers: bool,
    /// Use the surrounding script when shaping a neutral word in a
    /// face that draws punctuation or numbers differently by script.
    pub script_context: bool,
    /// ISO 15924 script considered in the absence of a local letter.
    /// Unsupported scripts leave a neutral word without a fallback. Han is
    /// only for the doubled ellipses and dashes of Chinese and Japanese.
    pub fallback_script: Option<[u8; 4]>,
    /// Bold and italic of the label of a reference, over its own marks.
    pub references: (bool, bool),
    /// Place note references on the baseline at normal size.
    pub note_inline: bool,
    pub(crate) note_marker: Option<Arc<super::character::NoteMarker>>,
    /// Writing axes.
    pub writing: WritingMode,
    /// Language-specific line breaking, grid and punctuation settings.
    pub cjk: Arc<Value>,
    /// Folded notes and the marks of book titles.
    pub(crate) annotations: Option<Arc<super::annotations::Annotations>>,
    /// Design resolution used for unit conversion in inline objects.
    pub dpi: f64,
    /// Equation presentation and book-specific macro definitions.
    pub math: Arc<super::MathStyle>,
    /// Named styles for runs of text.
    pub characters: Arc<[super::CharacterStyle]>,
    /// Shared style catalog for inline boxes. An empty array keeps bare text.
    pub chip_styles: Arc<Value>,
    /// Backtick span settings. Omission retains ordinary text styling.
    pub inline_code: Option<Arc<super::InlineCodeStyle>>,
    /// Look of the numbers of a listing's callouts.
    pub(crate) callout_numbers: Arc<super::CalloutNumbers>,
    /// Display colors keyed by palette ID. Press colors remain in the document.
    pub palette: Arc<std::collections::BTreeMap<Arc<str>, Color>>,
    /// Apply length-preserving capitalization before measuring.
    pub uppercase: bool,
    /// Synthesize reduced capitals for lowercase letters.
    pub small_caps: bool,
    /// A strike across the body runs, e.g. for a completed task.
    pub strike: bool,
    /// Line alignment.
    pub align: Alignment,
    /// Active tab stops and repeated interval.
    pub tabs: Option<Arc<super::TabSettings>>,
    /// Western-digit decimal separator of the publication.
    pub decimal: char,
    /// First line displacement.
    pub first_indent: f64,
    /// Following line displacement.
    pub indent: f64,
    /// Inline start inset. Used on both sides when no end inset is set.
    pub inset: f64,
    /// Independent inline end inset, e.g. for an asymmetric quotation.
    pub end_inset: Option<f64>,
    /// Space before a block away from the top of a frame.
    pub before: f64,
    /// Space following a block.
    pub after: f64,
    /// Space between paragraphs inside the same named container.
    pub between: f64,
    /// Preserve at least the enclosing paragraph gap after a named passage.
    pub collapse_containers: bool,
    /// Document grid snapping for total block height.
    pub snap: bool,
    /// Whether a container in this style returns the text to the grid.
    pub snap_container: bool,
    /// Open the block on a grid line. None follows the text around it.
    pub snap_top: Option<bool>,
    /// Snap under the text alone and owe the rest of `after` to the next
    /// block, instead of taking the whole margin into the snap.
    pub carry_after: bool,
    /// Added to the space above, before it collapses with `before`.
    pub pull: f64,
    /// Whole body lines a heading takes, its characters centred in them.
    pub line_span: Option<u32>,
    /// Spread a one-line heading over this many characters of its size.
    pub fill: Option<f64>,
    /// Depth of the lines of a heading with `line_span`, and the distance
    /// from its top to the first line.
    pub band: Option<(f64, f64)>,
    /// Layout constraint for the start.
    pub break_before: PageBreak,
    /// Insert a mandatory separator before applying the requested parity.
    /// The first heading of an empty publication is exempt.
    pub force_separator: bool,
    /// Keep a block with its successor.
    pub keep_next: bool,
    /// How a row of a generated list keeps with the rows around it.
    pub(crate) rows: Option<super::Rows>,
    /// Span the full available page width.
    pub span: bool,
    /// A title across the page opens one.
    pub(crate) span_opens: bool,
    /// The space around a hidden title that opens a band of the page.
    pub(crate) opens_band: Option<(f64, f64)>,
    /// Hidden blocks retain semantic information.
    pub hidden: bool,
    /// Minimum lines left at the bottom of a frame.
    pub orphans: usize,
    /// Minimum lines carried to the top of a frame.
    pub widows: usize,
    /// Dictionary language.
    pub dictionary: Arc<str>,
    /// Enable dictionary hyphenation.
    pub hyphenate: bool,
    /// Whether a hyphenated compound admits further divisions.
    pub compounds: bool,
    /// Hyphenation exceptions and limits.
    pub rules: Arc<Hyphenation>,
    /// Give an authored hyphen a break opportunity.
    pub hard_hyphen: bool,
    /// Open the line after a break at an authored hyphen with a hyphen too.
    pub repeat_hyphen: bool,
    /// Allow a break after a dash.
    pub dashes: bool,
    /// Justify the line before a forced break too.
    pub justify_breaks: bool,
    /// Offer slash joints to the rich word breaker.
    pub slashes: bool,
    /// Prefer Knuth–Plass to greedy packing.
    pub optimal: bool,
    /// Spaces at which a line should not end.
    pub(crate) spaces: crate::paragraph::spaces::Costs,
    pub(crate) stacks: Option<crate::paragraph::stacks::Stacks>,
    /// Smallest permitted space ratio.
    pub min_space: f64,
    /// Largest permitted space ratio.
    pub max_space: f64,
    /// Magnitude of additional justification tracking.
    pub justify_tracking: f64,
    /// Penalty and character threshold for a short final line.
    pub runt: (f64, f64, bool),
    /// Optional maximum tightening, in thousandths of an em.
    pub tighten: Option<f64>,
    /// Maximum run of consecutive hyphens and associated cost.
    pub ladder: (u32, f64),
    /// Cost of dividing the last word.
    pub last_word_cost: f64,
    /// Additional discretionary break penalty.
    pub hyphen_cost: f64,
    /// Ragged hyphenation zone.
    pub zone: Option<f64>,
    /// Kashida preset, count per word and maximum length in pixels.
    pub kashida: Option<(u32, u32, f64)>,
}

impl Hyphenation {
    /// Read the direct limits or nested `limits`, capital handling and
    /// exception lists of a `bodyText.hyphenation` settings object.
    pub fn from_settings(v: &Value) -> Self {
        let mut rules = Hyphenation::default();
        let limits = if v["limits"].is_object() { &v["limits"] } else { v };
        let limit = |k: &str| limits[k].as_u64().and_then(|n| n.try_into().ok());
        rules.minimum = limit("minWordLength");
        rules.left = limit("leftMin");
        rules.right = limit("rightMin");
        rules.protect_capitals = v["capitalized"] == false;
        for entry in array(&v["exceptions"]).iter().filter_map(Value::as_str) {
            rules.exception(None, entry)
        }
        if let Some(entries) = v["exceptionsByLanguage"].as_object() {
            for (lang, list) in entries {
                for entry in array(list).iter().filter_map(Value::as_str) {
                    rules.exception(Some(lang), entry)
                }
            }
        }
        rules
    }
}

// A named style and a box inherit the publication's permission to
// hyphenate. Whether to use it depends on their own alignment and em.
struct Breaks {
    optimal: bool,
    hyphenate: bool,
    zone: Option<f64>,
    kashida: Option<(u32, u32, f64)>,
    justify_tracking: f64,
}
impl Breaks {
    fn resolve(v: &Value, align: Alignment, text: &TextStyle, dpi: f64, enabled: bool, locale: &str) -> Self {
        let size = text.size;
        let hyp = &v["hyphenation"];
        let ragged = align != Alignment::Justify;
        let hyphenate = enabled && (!ragged || hyp["ragged"] == true);
        Self {
            optimal: flag(&v["optimalLineBreaking"], true)
                && (!ragged
                    || flag(&v["optimalRagged"], true)
                    || crate::paragraph::spaces::Costs::read(v).any()
                    || crate::paragraph::stacks::Stacks::read(v).is_some()),
            hyphenate,
            zone: (ragged && hyphenate).then(|| dim(&hyp["zone"], dpi, size, 3. * size).max(0.)),
            kashida: super::kashida::resolve(v, locale, text, align),
            justify_tracking: number(&v["maxJustifyTracking"], 0.) * size / 1000.,
        }
    }
}

/// The settings of a level of the headings.
fn level(v: &Value, n: u64) -> &Value {
    array(&v["levels"]).iter().find(|item| item["level"] == n).unwrap_or(&Value::Null)
}

/// Settings of headings without the other levels and the designs, which are
/// large and say nothing of the text.
fn typographic(v: &Value) -> Value {
    let Some(fields) = v.as_object() else { return v.clone() };
    let own = |(key, _): &(&String, &Value)| !matches!(key.as_str(), "levels" | "design");
    Value::Object(fields.iter().filter(own).map(|(k, v)| (k.clone(), v.clone())).collect())
}

impl ParagraphStyle {
    /// A column group can move to a wider or narrower frame. Decide at
    /// the receiving width whether the first indent leaves one em of text.
    pub(crate) fn line_indent(&self, first: bool, width: f64) -> f64 {
        if !first {
            return self.indent;
        }
        if self.subcolumn && self.first_indent > 0. && self.indent == 0. {
            let room = width - self.inset - self.end_inset.unwrap_or(self.inset);
            if room - self.first_indent < self.text.size {
                return 0.;
            }
        }
        self.first_indent
    }

    /// This style for the words that say a box or a frame goes on, as set
    /// in the style of the box.
    pub(crate) fn onward(&self, frame: &serde_json::Value) -> Self {
        let mut out = self.clone();
        out.first_indent = 0.;
        out.indent = 0.;
        out.hyphenate = false;
        out.optimal = false;
        out.tighten = None;
        out.text.italic = frame["continuesMarkerItalic"] != false;
        out.align = match frame["continuesMarkerAlign"].as_str() {
            None => Alignment::End,
            _ => Alignment::read(&frame["continuesMarkerAlign"]),
        };
        out
    }

    /// Kashidas of a poem, which is justified line by line whatever the
    /// alignment of its style.
    pub(crate) fn elongation(&self, body: &Value, locale: &str) -> Option<(u32, u32, f64)> {
        super::kashida::resolve(body, locale, &self.text, Alignment::Justify)
    }
    pub(crate) fn local_breaks(&mut self, body: &Value, local: &Value, locale: &str) {
        let override_hyp = &local["hyphenation"];
        let enabled = override_hyp
            .as_bool()
            .or_else(|| override_hyp["enabled"].as_bool())
            .or_else(|| local["bodyText"]["hyphenation"]["enabled"].as_bool())
            .unwrap_or(body["hyphenation"]["enabled"] != false);
        let b = Breaks::resolve(body, self.align, &self.text, self.dpi, enabled, locale);
        self.optimal = b.optimal;
        self.hyphenate = b.hyphenate;
        self.zone = b.zone;
        self.kashida = b.kashida;
        self.justify_tracking = b.justify_tracking;
    }
    /// Whether a rule about the ends of lines asks for whole paragraphs to
    /// be weighed, in text which otherwise fills one line after another.
    pub(crate) fn weighs_edges(body: &Value) -> bool {
        let avoid = |rule: &str, cost: &str| body[rule] == "avoid" && body[cost].as_f64().is_some_and(|n| n > 0.);
        body["optimalLineBreaking"] != false
            && (avoid("stacks", "stackPenalty")
                || avoid("operatorBreaks", "operatorBreakPenalty")
                || avoid("citationBreaks", "citationBreakPenalty")
                || (avoid("wordTies", "wordTiePenalty") && body["wordTieLanguage"].is_string()))
    }

    /// Line breaking of a caption, a closing note or a table cell. They
    /// fill one line after another unless they may divide words.
    pub(crate) fn snippet_breaks(&mut self, body: &Value, align: Alignment, hyphenate: bool) {
        let hyp = &body["hyphenation"];
        let ragged = align != Alignment::Justify;
        self.optimal = if hyphenate { body["optimalLineBreaking"] != false } else { Self::weighs_edges(body) };
        self.hyphenate = hyphenate && (!ragged || hyp["ragged"] == true);
        self.zone = (ragged && self.hyphenate)
            .then(|| dim(&hyp["zone"], self.dpi, self.text.size, 3. * self.text.size).max(0.));
        self.justify_tracking = 0.;
        self.tighten = None;
        self.fill = None;
        // Read as formatted text: a word wider than a cell is divided.
        self.rows = Some(super::Rows::Free);
    }

    /// The room a heading takes beside its margins. Its indents count in
    /// characters of the body, as the grid does.
    pub(super) fn heading_place(&mut self, v: &Value, body: f64) {
        if !v["lineSpan"].is_null() {
            self.line_span = v["lineSpan"].as_f64().filter(|n| *n >= 1. && *n < 1e6).map(|n| n.round() as u32);
        }
        if !v["jidori"].is_null() {
            self.fill = v["jidori"].as_f64().filter(|n| *n > 1. && n.is_finite());
        }
        if !v["indent"].is_null() {
            self.inset = dim(&v["indent"], self.dpi, body, 0.).max(0.);
            self.end_inset = Some(0.);
        }
        if !v["firstLineIndent"].is_null() {
            self.first_indent = dim(&v["firstLineIndent"], self.dpi, body, 0.).max(0.);
        }
    }
    pub(super) fn heading_breaks(&mut self, body: &Value) {
        self.optimal = self.align == Alignment::Justify && body["optimalLineBreaking"] != false;
        self.hyphenate = false;
        self.zone = None;
        self.justify_tracking = 0.;
    }

    pub(crate) fn box_spacing(&mut self, spacing: &Value, base: &Value) {
        let v = if spacing.is_null() { base } else { spacing };
        self.before = 0.;
        self.after = if v == true { self.text.leading } else { dim(v, self.dpi, self.text.size, 0.) };
    }

    pub(super) fn read(v: &Value, page: &PageStyle, locale: &str, base_rtl: bool) -> Result<Self> {
        let text = TextStyle::read(v, page, locale)?;
        // The pages of 1.x for a body without height have lines at infinity.
        if text.size.min(text.leading) < 0.01 {
            return Err(Error::Configuration("the body text has no size".into()));
        }
        let locale_tag = crate::language::tag::normalized(locale);
        let crate::language::tag::Parts { script, language, .. } = crate::language::tag::parts(&locale_tag);
        let px = |v: &Value| dim(v, page.dpi, text.size, 0.0);
        let align = Alignment::read(&v["textAlign"]);
        let (break_before, force_separator) = PageBreak::read(&v["breakBefore"]);
        let indent = px(&v["firstLineIndent"]);
        let hanging = v["hangingIndent"] == true;
        let hyp = &v["hyphenation"];
        let breaks = Breaks::resolve(v, align, &text, page.dpi, hyp["enabled"] != false, locale);
        let rule = |key: &str, penalty: &str| match hyp[key].as_str() {
            Some("avoid") => number(&hyp[penalty], 30000.0),
            Some("never" | "forbid") => 1.0e12,
            _ => 0.0,
        };
        Ok(Self {
            emphasis: Emphasis::read(&v["emphasis"], script),
            tabs: super::TabSettings::inherit(None, v, page.dpi),
            decimal: super::tabs::decimal(locale),
            references: (v["referenceBold"] != false, v["referenceItalic"] == true),
            note_inline: false,
            name: None,
            column: None,
            poem: None,
            subcolumn: false,
            note_marker: None,
            arabic_numbers: base_rtl && matches!(script, "arab" | "aran"),
            script_context: v["scriptContext"] != false,
            fallback_script: match script {
                "arab" | "aran" => Some(*b"Arab"),
                "latn" => Some(*b"Latn"),
                "grek" => Some(*b"Grek"),
                "cyrl" => Some(*b"Cyrl"),
                "hebr" => Some(*b"Hebr"),
                _ if matches!(language, "zh" | "ja") => Some(*b"Hani"),
                _ => None,
            },
            rtl: match v["direction"].as_str() {
                Some("rtl") => true,
                Some("ltr") => false,
                _ => base_rtl,
            },
            writing: page.writing,
            cjk: Arc::new(Value::Null),
            annotations: None,
            dpi: page.dpi,
            characters: Arc::default(),
            chip_styles: Arc::new(Value::Null),
            inline_code: None,
            callout_numbers: super::CalloutNumbers::standard(),
            palette: Arc::default(),
            math: Arc::default(),
            uppercase: v["textTransform"] == "uppercase",
            small_caps: v["smallCaps"] == true,
            strike: false,
            align,
            first_indent: if hanging { 0.0 } else { indent },
            indent: if hanging { indent } else { 0.0 },
            inset: 0.0,
            end_inset: None,
            between: 0.,
            collapse_containers: v["paragraphContainerSpacing"] != "add",
            // Body text has paragraphSpacing. Only a style overlay
            // accepts marginTop. Unknown body keys retain their diagnostic.
            before: 0.,
            after: if v["paragraphSpacing"] == true { text.leading } else { px(&v["paragraphSpacing"]) },
            snap: false,
            snap_container: true,
            snap_top: None,
            carry_after: false,
            pull: 0.,
            line_span: None,
            fill: None,
            band: None,
            break_before,
            force_separator,
            keep_next: v["keepWithNext"] == true,
            rows: None,
            span: v["span"] == "page",
            hidden: v["hidden"] == true,
            span_opens: v["spanBreak"] != false,
            opens_band: None,
            orphans: if v["avoidOrphans"] == false {
                1
            } else {
                number(&v["orphanMinLines"], 2.0).clamp(1.0, 1e4) as usize
            },
            widows: if v["avoidWidows"] == false {
                1
            } else {
                number(&v["widowMinLines"], 2.0).clamp(1.0, 1e4) as usize
            },
            dictionary: string(&hyp["locale"], locale).into(),
            hyphenate: breaks.hyphenate,
            compounds: flag(&hyp["compounds"], true),
            rules: Arc::new(Hyphenation::from_settings(hyp)),
            hard_hyphen: flag(&v["breakAfterHyphens"], true),
            repeat_hyphen: v["repeatHyphen"] == true,
            dashes: flag(&v["breakAfterDashes"], true),
            justify_breaks: v["justifyHardBreaks"] == true,
            slashes: flag(&v["breakAfterSlashes"], true),
            optimal: breaks.optimal,
            spaces: crate::paragraph::spaces::Costs::read(v),
            stacks: crate::paragraph::stacks::Stacks::read(v),
            min_space: number(&v["minWordSpacing"], 0.6).clamp(0.0, 1.0),
            max_space: number(&v["maxWordSpacing"], 2.0),
            justify_tracking: breaks.justify_tracking,
            tighten: flag(&v["tightenRunts"], true).then(|| number(&v["maxRuntTracking"], 10.0).clamp(0.0, 100.0)),
            runt: (
                if v["avoidRunts"] == false { 0.0 } else { number(&v["runtPenalty"], 1000.0) },
                number(&v["runtMinCharacters"], 20.0),
                flag(&v["gradedRuntPenalty"], false),
            ),
            ladder: (number(&hyp["maxConsecutive"], 1.0).clamp(1.0, 8.0) as u32, rule("ladders", "ladderPenalty")),
            last_word_cost: rule("lastWord", "lastWordPenalty"),
            hyphen_cost: number(&hyp["fewerHyphens"], 0.0).round().clamp(0., 10.) * HYPHEN_STEP,
            zone: breaks.zone,
            kashida: breaks.kashida,
            text,
        })
    }

    // A marker level inherits its em from the body of this box. A local
    // bullet size replaces the level size instead of scaling it twice.
    pub(crate) fn list_face(&self, level: &Value, bullet: &Value, page: &PageStyle, document: &Self) -> Result<Self> {
        let mut marker = self.overlay(level, page)?;
        let t = &mut marker.text;
        if !bullet["bulletFontSize"].is_null() {
            t.size = positive(&bullet["bulletFontSize"], page.dpi, self.text.size)?;
            t.leading = self.text.leading * t.size / self.text.size;
            if t.family == document.text.family {
                t.same_family(&self.text);
            }
        }
        if let Some(name) = bullet["bulletFontFamily"].as_str() {
            t.set_family(name);
        }
        t.weight = weight(&bullet["bulletFontWeight"], t.weight);
        // The letters of a mark stand as the face has them.
        (marker.text.tracking, marker.text.word_spacing) = (0., 0.);
        marker.first_indent = 0.;
        marker.indent = 0.;
        marker.inset = 0.;
        marker.end_inset = None;
        marker.align = Alignment::Left;
        marker.hyphenate = false;
        marker.runt.0 = 0.;
        Ok(marker)
    }

    /// A declared paragraph style over the text of the publication.
    pub(crate) fn named(&self, style: &Value, body: &Value, page: &PageStyle, locale: &str) -> Result<Self> {
        let mut p = self.overlay(style, page)?;
        if style["bodyText"].is_object() {
            p = p.overlay(&style["bodyText"], page)?
        }
        // Every size of the body counts at the size of the style:
        // an em is an em of this text. What only the body sets is
        // not a property of the style.
        if style["lineHeight"].is_null() && style["bodyText"]["lineHeight"].is_null() {
            p.text.leading = positive(&body["lineHeight"], page.dpi, p.text.size)?;
        }
        let own_first = !style["firstLineIndent"].is_null();
        if !own_first && style["bodyText"]["firstLineIndent"].is_null() {
            p.first_indent = dim(&body["firstLineIndent"], page.dpi, p.text.size, 0.);
        }
        p.indent = 0.;
        p.text.bold_color = Color::read(&style["boldColor"], p.text.bold_color);
        p.text.italic_color = Color::read(&style["italicColor"], p.text.italic_color);
        p.text.italic = style["italic"] == true;
        p.small_caps = style["smallCaps"] == true;
        p.uppercase = style["textTransform"] == "uppercase";
        if style["letterSpacing"].is_null() {
            p.text.tracking = 0.;
        }
        // Without spaces of its own, those of the body, at this size.
        let spaces = dim(&style["wordSpacing"], page.dpi, p.text.size, 0.);
        if spaces == 0. && style["bodyText"]["wordSpacing"].is_null() {
            p.text.word_spacing = dim(&body["wordSpacing"], page.dpi, p.text.size, 0.);
        }
        p.word_break(&style["wordBreak"]);
        p.local_breaks(body, style, locale);
        let px = |name: &str| dim(&style[name], page.dpi, p.text.size, 0.).max(0.);
        p.inset = px("indent");
        p.end_inset = Some(px("endIndent"));
        p.between = px("spaceBetween");
        p.before = dim(&style["marginTop"], page.dpi, p.text.size, 0.);
        p.after = dim(&style["marginBottom"], page.dpi, p.text.size, 0.);
        p.snap = false;
        p.snap_container = style["snapToGrid"] != false;
        p.snap_top = Some(style["snapTopToGrid"] == true);
        let hang = px("hangingIndent");
        if hang > 0. {
            p.indent = hang;
            if !own_first {
                p.first_indent = 0.;
            }
        }
        Ok(p)
    }

    /// A rule of its own for where words of Chinese, Japanese or Korean
    /// divide.
    pub(super) fn word_break(&mut self, rule: &Value) {
        let Some(rule @ ("normal" | "keep-all")) = rule.as_str() else { return };
        if (self.cjk["wordBreak"] == "keep-all") != (rule == "keep-all") && self.cjk.is_object() {
            Arc::make_mut(&mut self.cjk)["wordBreak"] = rule.into();
        }
    }

    /// Apply a paragraph style or a local typographic override.
    pub fn overlay(&self, v: &Value, page: &PageStyle) -> Result<Self> {
        let mut p = self.clone();
        let dpi = page.dpi;
        let t = &mut p.text;
        if let Some(f) = v["fontFamily"].as_str() {
            t.set_family(f)
        }
        t.set_figures(&v["figureStyle"]);
        if v["fontSize"].is_object() || v["fontSize"].is_number() {
            let size = positive(&v["fontSize"], dpi, t.size)?;
            t.leading *= size / t.size;
            if let Some((_, _, limit)) = p.kashida.as_mut() {
                *limit *= size / t.size;
            }
            t.size = size;
        }
        if v["lineHeight"].is_object() || v["lineHeight"].is_number() {
            t.leading = positive(&v["lineHeight"], dpi, t.size)?
        }
        t.weight = weight(&v["fontWeight"], t.weight);
        t.bold_weight = weight(&v["boldFontWeight"], t.bold_weight);
        t.italic = flag(&v["italic"], t.italic);
        t.color = Color::read(&v["color"], t.color);
        t.tracking = dim(&v["letterSpacing"], dpi, t.size, t.tracking);
        t.word_spacing = dim(&v["wordSpacing"], dpi, t.size, t.word_spacing);
        let space = |key: &str| v[key].as_f64().filter(|n| *n > 0.);
        p.min_space = space("minWordSpacing").map_or(p.min_space, |n| n.min(1.));
        p.max_space = space("maxWordSpacing").unwrap_or(p.max_space);
        if v["fontFeatures"].is_object() {
            t.features = features(&v["fontFeatures"])
        }
        if v["textTransform"].is_string() {
            p.uppercase = v["textTransform"] == "uppercase";
        }
        p.small_caps = flag(&v["smallCaps"], p.small_caps);
        if v["textAlign"].is_string() {
            p.align = Alignment::read(&v["textAlign"])
        }
        p.tabs = super::TabSettings::inherit(self.tabs.as_ref(), v, dpi);
        p.first_indent = dim(&v["firstLineIndent"], dpi, t.size, p.first_indent);
        p.collapse_containers = match v["containerSpacing"].as_str() {
            Some("add") => false,
            Some("collapse") => true,
            _ => p.collapse_containers,
        };
        p.before = dim(&v["marginTop"], dpi, t.size, p.before);
        p.after = dim(&v["marginBottom"], dpi, t.size, p.after);
        if !v["breakBefore"].is_null() {
            (p.break_before, p.force_separator) = PageBreak::read(&v["breakBefore"])
        }
        p.keep_next = flag(&v["keepWithNext"], p.keep_next);
        p.snap = flag(&v["snapToGrid"], p.snap);
        p.hidden = flag(&v["hidden"], p.hidden);
        if let Some(span) = v["span"].as_str() {
            p.span = matches!(span, "page" | "all" | "full")
        }
        p.span_opens = flag(&v["spanBreak"], p.span_opens);
        if let Some(b) = v["hyphenation"]["enabled"].as_bool() {
            p.hyphenate = b
        }
        Ok(p)
    }

    pub(super) fn heading(
        &self,
        (n, style): (u64, Option<&Value>),
        full: &Value,
        page: &PageStyle,
        config: &Value,
        locale: &str,
    ) -> Result<(Self, super::HeadingGrid)> {
        let base = &full["headings"];
        let level = |v| level(v, n);
        let mut resolved = merge_config(&typographic(base), &typographic(level(base)));
        // The space between the words of the text is not that of a title.
        if level(base)["wordSpacing"].is_null() {
            resolved["wordSpacing"] = 0.into();
        }
        let own = &config["headings"];
        let local = level(own);
        for key in [
            "fontFamily",
            "color",
            "fontWeight",
            "textAlign",
            "lineHeight",
            "marginTop",
            "marginBottom",
            "snapToGrid",
            "regainGrid",
            "snapTopToGrid",
        ] {
            if !own[key].is_null() && local[key].is_null() {
                resolved[key] = own[key].clone()
            }
        }
        // An em of the level that a style leaves as it is counts at the size
        // of the style.
        if let Some(style) = style {
            // A style with a family of its own takes no figures from here.
            super::figures::write(&mut resolved, "fontFamily");
            resolved["figureStyle"] = Value::Null;
            resolved = merge_config(&resolved, &typographic(style));
        }
        let mut p = self.overlay(&resolved, page)?;
        // Heading levels accept textTransform. Small capitals come
        // from explicit inline marks, not the paragraph style field.
        p.small_caps = false;
        p.first_indent = 0.0;
        p.indent = 0.0;
        p.heading_place(&resolved, self.text.size);
        p.orphans = 1;
        p.widows = 1;
        p.heading_breaks(&full["bodyText"]);
        p.kashida = super::kashida::resolve(&full["bodyText"], locale, &p.text, p.align);
        p.runt.0 = 0.0;
        p.text.italic_color = p.text.color;
        p.text.bold_color = p.text.color;
        p.text.bold_weight = p.text.weight.max(700);
        Ok((p, super::HeadingGrid::default().overlay(&resolved)))
    }
}

impl super::Styles {
    /// Resolve a box body against this publication. An omitted first
    /// indent or line height can be in em, so resolve it again at the
    /// local type size. A physical dimension keeps its absolute length.
    /// A paragraph style inside a box. The type it leaves open is that of
    /// the box, whose `body` settings are given.
    pub(crate) fn styled_in(&self, style: &Value, frame: &Value) -> Result<super::ParagraphStyle> {
        let body = &self.settings["bodyText"];
        let open = ["fontFamily", "fontSize", "lineHeight", "fontWeight", "boldFontWeight", "color"]
            .iter()
            .any(|field| style[field].is_null());
        if !open || !frame.is_object() || body["paragraphStylesInBoxes"] == "document" {
            return self.body.named(style, body, &self.page, &self.locale);
        }
        let boxed = self.callout_body(frame)?;
        let mut base = self.body.as_ref().clone();
        let text = &mut base.text;
        text.same_family(&boxed.text);
        text.size = boxed.text.size;
        text.leading = boxed.text.leading;
        text.weight = boxed.text.weight;
        text.bold_weight = boxed.text.bold_weight;
        text.color = boxed.text.color;
        text.bold_color = boxed.text.bold_color;
        text.italic_color = boxed.text.italic_color;
        text.word_spacing = boxed.text.word_spacing;
        base.tabs = boxed.tabs;
        if frame["lineHeight"].is_null() {
            return base.named(style, body, &self.page, &self.locale);
        }
        let mut body = body.clone();
        body["lineHeight"] = frame["lineHeight"].clone();
        base.named(style, &body, &self.page, &self.locale)
    }
    /// The same for a declared style.
    pub(crate) fn named_in(&self, key: &str, frame: Option<&Value>) -> Result<Option<Arc<super::ParagraphStyle>>> {
        let Some(own) = self.named.get(key) else { return Ok(None) };
        let declared = |v: &&Value| super::string(&v["id"], super::string(&v["name"], "")) == key;
        match (frame, super::array(&self.settings["paragraphStyles"]).iter().rfind(declared)) {
            (Some(frame), Some(style)) if frame.is_object() => Ok(Some(Arc::new(self.styled_in(style, frame)?))),
            _ => Ok(Some(own.clone())),
        }
    }

    pub(crate) fn callout_body(&self, v: &Value) -> Result<super::ParagraphStyle> {
        let base = &self.settings["bodyText"];
        let mut p = self.body.overlay(v, &self.page)?;
        if v["lineHeight"].is_null() && !v["fontSize"].is_null() {
            p.text.leading = positive(&base["lineHeight"], self.page.dpi, p.text.size)?;
        }
        p.first_indent = dim(
            v.get("firstLineIndent").unwrap_or(&base["firstLineIndent"]),
            self.page.dpi,
            p.text.size,
            p.first_indent,
        );
        // A length hangs the turnovers at the size of the box. The first
        // line keeps an indent only when the box writes one.
        match &v["hangingIndent"] {
            Value::Bool(true) => (p.indent, p.first_indent) = (p.first_indent.max(p.indent), 0.),
            Value::Bool(false) => {
                if p.indent != 0. {
                    (p.first_indent, p.indent) = (p.indent, 0.);
                }
            }
            length => {
                let px = dim(length, self.page.dpi, p.text.size, 0.);
                if px > 0. {
                    p.indent = px;
                    if v["firstLineIndent"].is_null() {
                        p.first_indent = 0.;
                    }
                } else if base["hangingIndent"] == true {
                    (p.indent, p.first_indent) = (p.first_indent, 0.);
                }
            }
        }
        if v["textAlign"].is_null() && p.align != Alignment::Justify || v["textAlign"] == "start" {
            p.align = Alignment::Start;
        }
        p.local_breaks(base, v, &self.locale);
        // A missing emphasis color inherits the publication override.
        // Where neither level specifies one, use the local text fill.
        let ink = |field: &str| Color::read(&v[field], Color::read(&base[field], p.text.color));
        p.text.bold_color = ink("boldColor");
        p.text.italic_color = ink("italicColor");
        p.box_spacing(&v["paragraphSpacing"], &base["paragraphSpacing"]);
        p.snap = false;
        Ok(p)
    }
}
