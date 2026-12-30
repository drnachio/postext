//! Resolve dimensions, type and page geometry once per publication.
pub(crate) mod annotations;
mod callouts;
mod css;
#[cfg(feature = "publication")]
pub(crate) use callouts::CalloutLabel;
mod caption;
mod character;
pub use character::CharacterStyle;
pub(crate) use character::Type as SlotType;
mod conum;
pub(crate) mod figures;
mod grid;
pub(crate) use conum::{CalloutNumbers, Explain, Glyph};
pub(crate) mod highlight;
mod inline_code;
mod kashida;
pub(crate) mod links;
pub use inline_code::InlineCodeStyle;
pub use links::Medium;
pub use tabs::TabLength as TextLength;
pub(crate) mod listing;
mod lists;
pub(crate) use lists::ListSettings;
mod marks;
mod math;
pub use math::MathStyle;
mod regional;
mod start;
pub(crate) use regional::text_locale;
pub use start::{BookStart, StartCounter, StartNumber, StartPart};
mod rows;
pub(crate) use rows::{ContentsRow, Rows};
mod tabs;
pub use marks::{CropMark, CutLines};
pub use tabs::{TabAlign, TabLength, TabPosition, TabSettings, TabStop};
mod page;
mod parts;
pub(crate) mod trim;
pub use grid::CharacterGrid;
mod palette;
pub(crate) use palette::{Palette, ground};
mod paragraph;
use crate::{Block, BlockKind, Document, Error, Rect, Result, merge_config};
pub(crate) use page::column_count;
pub use page::{Insets, PageStyle};
pub use paragraph::{Alignment, Emphasis, PageBreak, ParagraphStyle, TextStyle};
pub(crate) use paragraph::{UNSEEN, extent, weight};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// Direction of the block and inline axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WritingMode {
    /// Lines run horizontally and stack from top to bottom.
    #[default]
    Horizontal,
    /// Lines run vertically and stack from right to left.
    VerticalRl,
    /// Lines run vertically and stack from left to right.
    VerticalLr,
}

impl WritingMode {
    /// Whether the inline axis is vertical.
    pub fn vertical(self) -> bool {
        self != Self::Horizontal
    }
    /// Space along the line.
    pub fn measure(self, r: Rect) -> f64 {
        if self.vertical() { r.height } else { r.width }
    }
    /// Space available for stacking lines.
    pub fn depth(self, r: Rect) -> f64 {
        if self.vertical() { r.width } else { r.height }
    }
    /// Map an inline start, block start, advance and thickness into a frame.
    pub fn physical(self, r: Rect, inline: f64, block: f64, advance: f64, depth: f64) -> Rect {
        match self {
            Self::Horizontal => Rect::new(r.x + inline, r.y + block, advance, depth),
            Self::VerticalRl => Rect::new(r.right() - block - depth, r.y + inline, depth, advance),
            Self::VerticalLr => Rect::new(r.x + block, r.y + inline, depth, advance),
        }
    }
    /// The same mapping, for points along the text and across its lines.
    pub(crate) fn onto(self, r: Rect) -> crate::Transform {
        crate::Transform(match self {
            Self::Horizontal => [1., 0., 0., 1., r.x, r.y],
            Self::VerticalRl => [0., 1., -1., 0., r.right(), r.y],
            Self::VerticalLr => [0., 1., 1., 0., r.x, r.y],
        })
    }
}

/// A resolved display color. The source settings retain the original color
/// space, palette, ink and profile for print consumers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Opacity, 255 is opaque.
    pub a: u8,
}
impl Color {
    /// Opaque black.
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// Opaque white.
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    /// Transparent black.
    pub const CLEAR: Self = Self { r: 0, g: 0, b: 0, a: 0 };
    /// Opaque sRGB display value.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    /// Parse a #RGB, #RGBA, #RRGGBB or #RRGGBBAA color.
    pub fn from_hex(text: &str) -> Option<Self> {
        let s = text.trim();
        if s == "transparent" {
            return Some(Self::CLEAR);
        }
        let s = s.strip_prefix('#')?;
        if !s.is_ascii() {
            return None;
        }
        let mut v = [255; 4];
        let stride = match s.len() {
            3 | 4 => 1,
            6 | 8 => 2,
            _ => return None,
        };
        for (i, p) in s.as_bytes().chunks_exact(stride).enumerate() {
            let n = u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()?;
            v[i] = if stride == 1 { n * 17 } else { n };
        }
        Some(Self { r: v[0], g: v[1], b: v[2], a: v[3] })
    }
    pub(crate) fn read(value: &Value, fallback: Self) -> Self {
        value.as_str().or_else(|| value["hex"].as_str()).and_then(Self::css).unwrap_or(fallback)
    }
}

/// Convert a Postext dimension to document pixels. Numeric values are
/// already in pixels. Relative units use the supplied resolved em size.
pub fn pixels(dimension: &Value, dpi: f64, em: f64) -> Result<f64> {
    let n = dimension
        .as_f64()
        .or_else(|| dimension["value"].as_f64())
        .ok_or_else(|| Error::Configuration("dimension needs a number".into()))?;
    length_px(n, dimension["unit"].as_str().unwrap_or("px"), dpi, em)
}

pub(crate) fn length_px(n: f64, unit: &str, dpi: f64, em: f64) -> Result<f64> {
    let result = match unit {
        "px" => n,
        "pt" => n / 72.0 * dpi,
        "in" => n * dpi,
        "cm" => n / 2.54 * dpi,
        "mm" => n / 25.4 * dpi,
        "em" | "rem" => n * em,
        unit => return Err(Error::Configuration(format!("unknown dimension unit {unit}"))),
    };
    if result.is_finite() && result.abs() <= 1.0e8 { Ok(result) } else { Err(Error::Limit("dimension")) }
}
pub(crate) fn dim(v: &Value, dpi: f64, em: f64, otherwise: f64) -> f64 {
    if v.is_null() || v.is_boolean() { otherwise } else { pixels(v, dpi, em).unwrap_or(otherwise) }
}
fn number(v: &Value, default: f64) -> f64 {
    v.as_f64().filter(|n| n.is_finite() && n.abs() < 1e8).unwrap_or(default)
}
fn flag(v: &Value, default: bool) -> bool {
    v.as_bool().unwrap_or(default)
}
fn string<'a>(v: &'a Value, default: &'a str) -> &'a str {
    v.as_str().filter(|s| !s.trim().is_empty()).unwrap_or(default)
}
pub(crate) fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
pub(crate) use crate::language::right_to_left as rtl;

/// Versioned editorial defaults used by native readers and the migration
/// differential. The returned settings are immutable.
pub fn defaults() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/defaults.json")).expect("embedded layout defaults")
    })
}

/// The style of a quotation in `main`, from the settings of the body.
fn quotation(main: &ParagraphStyle, body: &Value, dpi: f64) -> ParagraphStyle {
    let mut quote = main.clone();
    let q = &body["blockquote"];
    quote.text.italic = flag(&q["italic"], true);
    quote.text.color = Color::read(&q["color"], main.text.color);
    quote.text.bold_color = Color::read(&q["boldColor"], quote.text.color);
    quote.text.italic_color = Color::read(&q["italicColor"], quote.text.color);
    quote.inset = dim(&q["indent"], dpi, main.text.size, 0.0).max(0.);
    quote.end_inset = Some(0.);
    // The text is set apart by letter and by word, and a quotation is not.
    quote.text.tracking = 0.;
    quote.text.word_spacing = 0.;
    quote.before = 0.;
    quote.after = 0.;
    if !q["firstLineIndent"].is_null() {
        let first = dim(&q["firstLineIndent"], dpi, main.text.size, 0.);
        if body["hangingIndent"] == true { quote.indent = first } else { quote.first_indent = first }
    }
    quote
}

/// Resolved configuration shared by the pages of a publication.
#[derive(Debug, Clone)]
pub struct Styles {
    /// Physical page and column geometry.
    pub page: PageStyle,
    /// Language tag used to resolve document-wide numbering and text defaults.
    pub locale: Arc<str>,
    /// Effective digits for generated decimal text.
    pub numerals: crate::DigitSystem,
    /// Effective character grid after fitting the page and its columns.
    pub grid: Option<CharacterGrid>,
    /// Default body style.
    pub body: Arc<ParagraphStyle>,
    /// Heading styles in order from level one to six.
    pub headings: Vec<Arc<ParagraphStyle>>,
    /// Default quotation style.
    pub quote: Arc<ParagraphStyle>,
    /// Default footnote style.
    pub note: Arc<ParagraphStyle>,
    /// Default verbatim style.
    pub code: Arc<ParagraphStyle>,
    /// Registered paragraph styles, keyed by their name.
    pub named: BTreeMap<String, Arc<ParagraphStyle>>,
    /// Named heading overrides by base heading level, separate from paragraph styles.
    pub named_headings: BTreeMap<String, Vec<Arc<ParagraphStyle>>>,
    /// Resolved settings including specialized sections and extensions.
    pub settings: Arc<Value>,
    /// Where the book starts, when it continues a longer one.
    pub start: Arc<BookStart>,
    heading_grid: [HeadingGrid; 6],
    part_lists: Option<Arc<[Value; 2]>>,
    callout_issues: Vec<crate::composed::Issue>,
    // The box style of the defaults, in the colours of this palette.
    factory: Value,
    footnote_fallback: Option<Box<crate::composed::Issue>>,
    side_issues: Box<[crate::composed::Issue]>,
    hyphenation_fallback: Option<Arc<str>>,
    print: OnceLock<crate::color::PrintPolicy>,
    templates: OnceLock<Arc<crate::composed::Catalog>>,
}

// Start and following-edge rules remain independent of full-height
// snapping. Resolve them with the same precedence as the heading font.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct HeadingGrid {
    pub top: bool,
    pub regain: bool,
}
impl HeadingGrid {
    fn overlay(self, settings: &Value) -> Self {
        Self {
            top: settings["snapTopToGrid"].as_bool().unwrap_or(self.top),
            regain: settings["regainGrid"].as_bool().unwrap_or(self.regain),
        }
    }
}

impl Styles {
    /// The ink of every SVG figure, when they all print in one.
    pub(crate) fn figure_ink(&self) -> Option<Color> {
        let look = &self.settings["diagramStyle"];
        (look["singleInk"] == true).then(|| Color::read(&look["inkColor"], self.body.text.color).opaque())
    }

    pub(crate) fn heading_grid(&self, n: u8, b: Option<&Block>) -> HeadingGrid {
        let base = self.heading_grid.get(n.wrapping_sub(1) as usize).copied().unwrap_or_default();
        b.and_then(|b| crate::math::numbering::heading_style(b, &self.settings))
            .map_or(base, |(_, named)| base.overlay(named))
    }

    // Shared by native measurement and reflowable reading formats. Applies
    // to the body only. The checkbox retains its own level's color.
    pub(crate) fn completed_task(&self) -> (bool, Option<Color>) {
        let v = self.list(false);
        let color = &v["taskCompletedColor"];
        let muted = color.as_str().or_else(|| color["hex"].as_str()).and_then(Color::from_hex);
        (v["taskCompletedStrikethrough"] != false, muted)
    }

    /// Missing parents and cycles in the box declarations, in source
    /// order. Paths point into the unexpanded edition configuration.
    /// The effective styles are in `settings["calloutStyles"]`.
    pub fn callout_issues(&self) -> &[crate::composed::Issue] {
        &self.callout_issues
    }

    /// Clamped side shares on the document and its named section styles.
    /// Each issue retains the original value and the percentage printed in the warning.
    pub fn side_column_issues(&self) -> &[crate::composed::Issue] {
        &self.side_issues
    }

    /// The language asked for whose words are divided with the rules of
    /// English, for want of its own. Languages that do not divide words at
    /// all fall back on nothing.
    pub fn hyphenation_fallback(&self) -> Option<&str> {
        self.hyphenation_fallback.as_deref()
    }

    pub(crate) fn side_warnings(&self) -> impl Iterator<Item = crate::Diagnostic> + '_ {
        self.side_issues.iter().map(page::side::warning)
    }

    /// A spread requested on a horizontal page resolves to column notes.
    /// The issue retains the written value and its dotted configuration path.
    /// The effective placement and numbering are in `settings["footnotes"]`.
    pub fn footnote_placement_issue(&self) -> Option<&crate::composed::Issue> {
        self.footnote_fallback.as_deref()
    }

    /// The page designs of this edition. Both the index and individual variants are lazy.
    pub fn templates(&self) -> &crate::composed::Catalog {
        self.templates.get_or_init(|| Arc::new(crate::composed::Catalog::new(self.settings.clone())))
    }
    /// Resolve output inks and ICC policy at most once per style sheet.
    pub fn print(&self) -> &crate::color::PrintPolicy {
        self.print.get_or_init(|| crate::color::PrintPolicy::resolved(&self.settings, self.page.dpi))
    }
    /// Resolve a project without measuring or opening fonts. Edition
    /// selection chooses content. In the absence of an editorial locale or
    /// an explicit dictionary, the factory text language governs layout.
    pub fn for_document(doc: &Document) -> Result<Self> {
        let styles = Self::resolve(doc.config(), doc.default_text_language())?;
        Ok(styles.starting(BookStart::read(&doc.metadata()["start"]).unwrap_or_default().into()))
    }
    /// The same styles in a book that starts there.
    pub(crate) fn starting(mut self, start: Arc<BookStart>) -> Self {
        self.page.before = start.pages.unwrap_or(0);
        self.start = start;
        self
    }
    /// Resolve raw editorial settings and a default content language.
    pub fn resolve(config: &Value, locale: &str) -> Result<Self> {
        Self::coloured(config, locale, &BTreeMap::new())
    }
    /// The same, where some entries of the palette have another colour.
    pub(crate) fn coloured(config: &Value, locale: &str, own: &BTreeMap<Arc<str>, Arc<str>>) -> Result<Self> {
        if !config.is_object() {
            return Err(Error::Configuration("expected editorial settings".into()));
        }
        let review = crate::markup::review::asked(config);
        let marked = review.then(|| {
            // The marks of a review follow the styles of the book.
            let mut config = config.clone();
            for list in ["markStyles", "chipStyles"] {
                let mut styles = array(&config[list]).to_vec();
                styles.extend(crate::markup::review::styles(&config, list));
                config[list] = styles.into();
            }
            config
        });
        let config = marked.as_ref().unwrap_or(config);
        let varied = crate::font::instances::named(config);
        let varied = crate::color::separate(&varied);
        let palette = palette::Palette::read(&varied, own);
        let config = &*palette.over(&varied);
        let mut full = crate::project::with_defaults(config);
        regional::sections(&mut full)?;
        palette::name(&mut full["colorPalette"], own);
        // References follow the ink of bold words unless they have their own.
        if config["bodyText"]["referenceColor"].is_null() && !config["bodyText"]["boldColor"].is_null() {
            full["bodyText"]["referenceColor"] = full["bodyText"]["boldColor"].clone();
        }
        if let Some(size) = config["page"]["sizePreset"].as_str().and_then(trim::preset) {
            size.supply(&config["page"], &mut full["page"]);
        }
        crate::vdt::reference::resolve(&mut full, config, locale);
        // Edition overlays are keyed. Once the edition is resolved the
        // supplied master replaces the factory list, including an empty one.
        for section in ["header", "footer"] {
            if config[section]["elements"].is_array() {
                full[section]["elements"] = config[section]["elements"].clone()
            }
        }
        unnamed_designs(&mut full["headings"]["levels"], &config["headings"]["levels"], "level");
        unnamed_designs(&mut full["headingStyles"], &config["headingStyles"], "id");
        figures::write(&mut full["bodyText"], "fontFamily");
        figures::write(&mut full["headings"], "fontFamily");
        // The serialized Note is an example resolved for the factory
        // edition. The default declaration inherits the current book's
        // typography. A supplied catalog, including [], is authoritative.
        if config["calloutStyles"].is_null() {
            let family = full["headings"]["fontFamily"].clone();
            let size = full["bodyText"]["fontSize"].clone();
            if full["calloutStyles"].is_null() {
                full["calloutStyles"] = defaults()["calloutStyles"].clone();
            }
            if let Some(note) = full["calloutStyles"][0].as_object_mut() {
                note.shift_remove("body");
                note.shift_remove("lists");
                if let Some(title) = note.get_mut("titleStyle") {
                    title["fontFamily"] = family;
                    title["fontSize"] = size;
                }
            }
        }
        if review && let Some(styles) = full["calloutStyles"].as_array_mut() {
            styles.extend(crate::markup::review::styles(config, "calloutStyles"));
        }
        let callout_issues =
            if let Some(styles) = full.get_mut("calloutStyles") { callouts::resolve(styles)? } else { Vec::new() };
        // The defaults follow the palette of the book as well.
        palette.apply(&mut full);
        let mut factory = defaults()["calloutStyles"][0].clone();
        palette.apply(&mut factory);
        if let Some(styles) = full.get_mut("calloutStyles") {
            callouts::complete(styles, &factory);
        }
        // Part openers inherit this edition's margins and body style.
        // Factory values are examples for the default page size only.
        let part_margins = |full: &mut Value| {
            if full["parts"]["margins"].is_object() {
                for side in ["top", "bottom", "left", "right", "mirror"] {
                    if config["parts"]["margins"][side].is_null() {
                        full["parts"]["margins"][side] = full["page"]["margins"][side].clone();
                    }
                }
            }
        };
        part_margins(&mut full);
        if full["parts"]["bodyStyle"].is_object() {
            for (key, section, source) in [
                ("fontFamily", "bodyText", "fontFamily"),
                ("fontSize", "bodyText", "fontSize"),
                ("lineHeight", "bodyText", "lineHeight"),
                ("color", "bodyText", "color"),
                ("textAlign", "bodyText", "textAlign"),
                ("bulletColor", "unorderedLists", "color"),
                ("numberColor", "orderedLists", "color"),
            ] {
                if config["parts"]["bodyStyle"][key].is_null() {
                    full["parts"]["bodyStyle"][key] = full[section][source].clone();
                }
            }
            let align = &mut full["parts"]["bodyStyle"]["textAlign"];
            match align.as_str() {
                Some("start") => *align = "left".into(),
                Some("end") => *align = "right".into(),
                _ => {}
            }
        }
        // Resource styles follow the resolved body until explicitly set.
        for (target, key, source) in [
            ("tableStyle", "bodyFontFamily", "fontFamily"),
            ("tableStyle", "headerFontFamily", "fontFamily"),
            ("tableStyle", "bodyFontSize", "fontSize"),
            ("tableStyle", "headerFontSize", "fontSize"),
            ("tableStyle", "bodyColor", "color"),
            ("tableStyle", "headerColor", "color"),
            ("tableStyle", "borderColor", "color"),
            ("captionStyle", "fontFamily", "fontFamily"),
            ("captionStyle", "fontSize", "fontSize"),
            ("captionStyle", "color", "color"),
            ("scoreStyle", "textFont", "fontFamily"),
            ("scoreStyle", "color", "color"),
        ] {
            if config[target][key].is_null() {
                full[target][key] = full["bodyText"][source].clone();
            }
        }
        if full["tableStyles"].as_array().is_some_and(|s| !s.is_empty()) {
            let base = full["tableStyle"].clone();
            for entry in full["tableStyles"].as_array_mut().unwrap() {
                let mut resolved = merge_config(&base, entry);
                if let Some(id) = entry["id"].as_str()
                    && entry["name"].is_null()
                {
                    resolved["name"] = id.into();
                }
                figures::write(&mut resolved, "bodyFontFamily");
                figures::write(&mut resolved, "headerFontFamily");
                *entry = resolved;
            }
        }
        figures::write(&mut full["tableStyle"], "bodyFontFamily");
        figures::write(&mut full["tableStyle"], "headerFontFamily");
        caption::resolve(&mut full["captionStyle"], &config["captionStyle"])?;
        let locale = regional::resolve(&mut full, config, locale)?;
        let ties = crate::paragraph::ties::Language::code(locale);
        let body = &mut full["bodyText"];
        if !matches!(config["bodyText"]["wordTies"].as_str(), Some("allow" | "warn" | "avoid")) {
            body["wordTies"] = if ties.is_some() { "avoid" } else { "allow" }.into();
        }
        if let Some(language) = ties {
            body["wordTieLanguage"] = language.into();
        }
        let numerals = crate::DigitSystem::resolve(config["numerals"].as_str(), locale);
        if numerals == crate::DigitSystem::Latin {
            full.as_object_mut().unwrap().shift_remove("numerals");
        } else {
            full["numerals"] = numerals.name().into();
        }
        let mut page = PageStyle::read(&full)?;
        let side_issues = page.side_issues(&full);
        page.numbering = crate::parse_number_format(&page.numbering, locale).unwrap_or("decimal").to_owned();
        if let Some(settings) =
            full.get_mut("page").and_then(|p| p.get_mut("pageNumbering")).and_then(Value::as_object_mut)
        {
            settings.insert("format".into(), page.numbering.as_str().into());
        }
        // A spread belongs to a vertical book. Resolve the fallback
        // before any pass reserves space or renumbers a call (#2672).
        let horizontal_spread = full["footnotes"]["placement"] == "spread" && !page.writing.vertical();
        let footnote_fallback = horizontal_spread.then(|| {
            full["footnotes"]["placement"] = "column".into();
            Box::new(crate::composed::Issue::new("unknownConfigValue", "footnotes.placement", "spread", "column"))
        });
        if !matches!(
            config["footnotes"]["numbering"].as_str(),
            Some("chapter" | "document" | "book" | "column" | "page" | "spread")
        ) {
            if let Some(numbering) = regional::note_numbering(config, locale) {
                full["footnotes"]["numbering"] = numbering.into();
            } else if horizontal_spread {
                full["footnotes"]["numbering"] = "page".into();
            } else if full["footnotes"]["placement"] == "spread" {
                full["footnotes"]["numbering"] = "spread".into();
            } else if full["footnotes"]["numberFormat"] == "symbols" && full["footnotes"]["placement"] == "column" {
                full["footnotes"]["numbering"] = "page".into();
            }
        }
        lists::resolve(&mut full, config);
        crate::markup::section_break::declare(&mut full);
        let body = &full["bodyText"];
        let mut main = ParagraphStyle::read(body, &page, locale, full["direction"] == "rtl")?;
        let grid = CharacterGrid::resolve(&mut page, &main.text, &mut full)?;
        if grid.is_some() {
            // The grid moves the margins that a part takes from the page.
            part_margins(&mut full);
        }
        let body = &full["bodyText"];
        let notes = &full["footnotes"];
        main.note_inline = matches!(notes["markerPosition"].as_str(), Some("inline" | "side"))
            || page.writing.vertical() && notes["markerPosition"] == "right";
        main.note_marker =
            character::NoteMarker::read(notes, page.dpi, main.text.size, page.writing.vertical()).map(Arc::new);
        main.math = Arc::new(MathStyle::read(&full["math"])?);
        main.cjk = Arc::new(regional::composition(&full["cjk"], page.dpi));
        main.annotations = Some(Arc::new(annotations::Annotations::read(
            &full["cjk"],
            &config["markStyles"],
            links::LinkLook::ruled(&full),
            page.dpi,
        )));
        let mut palette = BTreeMap::new();
        for entry in array(&full["colorPalette"]) {
            if let Some(id) = entry["id"].as_str()
                && let Some(color) = entry["value"]["hex"].as_str().and_then(Color::from_hex)
            {
                palette.entry(Arc::from(id)).or_insert(color);
            }
        }
        main.palette = Arc::new(palette);
        main.inline_code = InlineCodeStyle::read(&full["codeStyle"], page.dpi)?;
        if full["codeStyle"].is_object() {
            main.callout_numbers = Arc::new(CalloutNumbers::read(&full["codeStyle"]));
        }
        main.characters = CharacterStyle::read(&config["characterStyles"], page.dpi);
        main.chip_styles = Arc::new(if config["chipStyles"].is_array() {
            config["chipStyles"].clone()
        } else {
            serde_json::json!([{"id":"chip"}])
        });
        if config["bodyText"]["hyphenation"]["locale"].is_null() {
            main.dictionary = Arc::from(locale);
        }
        let mut hyphenation_fallback = None;
        if crate::Languages::resolve(&main.dictionary).is_none() {
            let asked = std::mem::replace(&mut main.dictionary, Arc::from("en-us"));
            // A book in a language without hyphenation asks for it.
            let on = config["bodyText"]["hyphenation"]["enabled"].as_bool();
            let on = on.unwrap_or_else(|| crate::language::divides_words(locale));
            let divides = on && crate::language::divides_words(&asked);
            hyphenation_fallback = divides.then_some(asked);
        }
        let quote = quotation(&main, body, page.dpi);
        let mut headings = Vec::with_capacity(6);
        let mut heading_grid = [HeadingGrid::default(); 6];
        for (i, grid) in heading_grid.iter_mut().enumerate() {
            let (style, rules) = main.heading((i as u64 + 1, None), &full, &page, config, locale)?;
            *grid = rules;
            headings.push(Arc::new(style));
        }
        let mut named_headings = BTreeMap::new();
        for v in array(&full["headingStyles"]) {
            let Some(name) = v["id"].as_str().filter(|s| !s.is_empty()) else { continue };
            let levels = (1..=6)
                .map(|n| Ok(Arc::new(main.heading((n, Some(v)), &full, &page, config, locale)?.0)))
                .collect::<Result<Vec<_>>>()?;
            named_headings.entry(name.to_string()).or_insert(levels);
        }
        let mut note = main.overlay(&full["footnotes"], &page)?;
        note.word_break(&full["footnotes"]["wordBreak"]);
        // Notes of their own alignment divide words as that alignment does.
        note.local_breaks(body, &Value::Null, locale);
        note.before = dim(&full["footnotes"]["spaceAbove"], page.dpi, main.text.size, 0.)
            + dim(&full["footnotes"]["spaceBelowRule"], page.dpi, main.text.size, 0.);
        note.after = dim(&full["footnotes"]["spaceBetween"], page.dpi, note.text.size, 0.);
        note.snap = false;
        note.first_indent = dim(&full["footnotes"]["firstLineIndent"], page.dpi, note.text.size, 0.0);
        note.indent = dim(&full["footnotes"]["hangingIndent"], page.dpi, note.text.size, 0.0);
        // The first line of a hanging note is flush.
        if note.indent > 0. {
            note.first_indent = 0.;
        }
        note.text.word_spacing = dim(&body["wordSpacing"], page.dpi, note.text.size, 0.);
        let code = listing::face(&main, &full["codeStyle"], &page)?;
        let mut named = BTreeMap::new();
        for style in array(&full["paragraphStyles"]) {
            let key = string(&style["id"], string(&style["name"], ""));
            if !key.is_empty() {
                named.insert(key.to_owned(), Arc::new(main.named(style, body, &page, locale)?));
            }
        }
        Ok(Self {
            page,
            start: Arc::default(),
            locale: locale.into(),
            numerals,
            grid,
            body: Arc::new(main),
            headings,
            heading_grid,
            named_headings,
            quote: Arc::new(quote),
            note: Arc::new(note),
            code: Arc::new(code),
            named,
            settings: Arc::new(full),
            part_lists: None,
            callout_issues,
            factory,
            footnote_fallback,
            side_issues,
            hyphenation_fallback,
            print: OnceLock::new(),
            templates: OnceLock::new(),
        })
    }
    /// The patterns that divide a passage in another language. One in the
    /// language of the text keeps those of the text.
    /// Set a paragraph in the language its passage names.
    pub(crate) fn speak(&self, style: &mut ParagraphStyle, lang: &Arc<str>) {
        style.text.language = lang.clone();
        style.dictionary = self.dictionary(lang);
        let ruled = style.spaces.any();
        style.spaces.speak(lang);
        let body = &self.settings["bodyText"];
        if style.align != Alignment::Justify
            && ruled != style.spaces.any()
            && style.stacks.is_none()
            && body["optimalRagged"] == false
            && body["optimalLineBreaking"] != false
        {
            style.optimal = !ruled;
        }
    }
    pub(crate) fn dictionary(&self, lang: &Arc<str>) -> Arc<str> {
        if crate::Languages::resolve(lang).is_none() && crate::language::tag::same(lang, &self.body.text.language) {
            self.body.dictionary.clone()
        } else {
            lang.clone()
        }
    }

    /// Resolve the style of a semantic block, including local direction,
    /// script language and explicitly named paragraph styles.
    pub fn of(&self, b: &Block) -> Arc<ParagraphStyle> {
        self.of_in(b, &self.body)
    }

    pub(crate) fn named_heading(&self, b: &Block, n: u8) -> Option<&Arc<ParagraphStyle>> {
        self.named_headings.get(b.attrs.get("style")?)?.get(n.saturating_sub(1) as usize)
    }

    pub(crate) fn of_in(&self, b: &Block, body: &Arc<ParagraphStyle>) -> Arc<ParagraphStyle> {
        // A quotation in a box is set over the text of the box.
        let inner = (matches!(b.kind, BlockKind::Quote) && !Arc::ptr_eq(body, &self.body))
            .then(|| Arc::new(quotation(body, &self.settings["bodyText"], self.page.dpi)));
        let base = if b.footnote.is_some() {
            &self.note
        } else if let BlockKind::Heading(n) = b.kind
            && let Some(h) = self.named_heading(b, n)
        {
            h
        } else if let Some(style) =
            b.attrs.get("style").or_else(|| b.attrs.get("class")).and_then(|k| self.named.get(k))
        {
            style
        } else {
            match b.kind {
                BlockKind::Heading(n) => self.headings.get(n.saturating_sub(1) as usize).unwrap_or(&self.body),
                BlockKind::Code(_) => &self.code,
                BlockKind::Quote => inner.as_ref().unwrap_or(&self.quote),
                _ => body,
            }
        };
        let mut result = Arc::clone(base);
        if matches!(b.kind, BlockKind::Heading(_)) {
            let hidden = match b.attrs.get("hidden").map(String::as_str) {
                Some("true" | "yes" | "1") => true,
                Some("false" | "no" | "0") => false,
                _ => base.hidden,
            };
            if hidden || base.hidden {
                let s = Arc::make_mut(&mut result);
                s.hidden = hidden;
                if hidden {
                    // It opens its page, or the band under the text.
                    if s.span && s.break_before == PageBreak::Auto && !s.span_opens {
                        s.opens_band = Some((s.before, s.after));
                    } else if s.span && s.span_opens && matches!(s.break_before, PageBreak::Auto | PageBreak::Column) {
                        s.break_before = PageBreak::Page;
                    }
                    // A structural destination has no display band. What
                    // follows it still starts on the grid.
                    s.before = 0.;
                    s.after = 0.;
                    s.span = false;
                }
            }
        }
        if let Some(lang) = &b.language
            && lang != &base.text.language
        {
            self.speak(Arc::make_mut(&mut result), lang);
        }
        if let Some(dir) = &b.direction {
            Arc::make_mut(&mut result).rtl = dir.as_ref() == "rtl"
        }
        // A short final line is a fault of a paragraph. In a list it
        // depends on the setting and a quotation is left alone.
        let keeps_runt = match b.kind {
            BlockKind::Quote => true,
            BlockKind::ListItem(..) => self.settings["bodyText"]["avoidRuntsInLists"] == false,
            _ => false,
        };
        if keeps_runt && result.runt.0 != 0. {
            Arc::make_mut(&mut result).runt.0 = 0.;
        }
        if b.continues || b.verse || matches!(b.kind, BlockKind::ListItem(..)) {
            let p = Arc::make_mut(&mut result);
            p.first_indent = 0.0;
            if b.verse {
                p.align = Alignment::Start;
                p.hyphenate = false
            }
        }
        result
    }
}

/// A heading design that is on and names no slot has the elements of the
/// factory running head.
fn unnamed_designs(rows: &mut Value, written: &Value, key: &str) {
    for row in rows.as_array_mut().into_iter().flatten() {
        let source = written.as_array().into_iter().flatten().find(|w| w[key] == row[key]);
        if let Some(design) = source.map(|w| &w["advancedDesign"])
            && design["enabled"] == true
            && design.get("slot").is_none()
        {
            row["advancedDesign"]["slot"] = defaults()["header"].clone();
        }
    }
}
