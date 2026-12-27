//! A format carries through later chapters. A restart is local to
//! the first section of the chapter containing the directive.
use super::Result;
use crate::{Block, Styles, layout::folio_start, parse_number_format};
use std::fmt::Write;

#[derive(Clone, Copy, Default)]
pub(super) struct Folios {
    format: Option<&'static str>,
    start: Option<i64>,
}

impl Folios {
    pub(super) fn book(styles: &Styles) -> Self {
        let numbering = styles.start.format.as_deref().unwrap_or(&styles.page.numbering);
        let format = parse_number_format(numbering, &styles.locale).filter(|&f| f != "decimal");
        let first = styles.start.number.unwrap_or(styles.page.first_number);
        Self { format, start: (first >= 0 && first != 1).then_some(first) }
    }

    /// The number that the count starts from here.
    pub(super) fn starts(self) -> Option<i64> {
        self.start
    }

    pub(super) fn next(self) -> Self {
        Self { start: None, ..self }
    }

    pub(super) fn change(&mut self, b: &Block, styles: &Styles) {
        if let Some(format) = b.attrs.get("format").and_then(|s| parse_number_format(s, &styles.locale)) {
            self.format = Some(format);
        }
        if let Some(start) = b.attrs.get("startAt").and_then(|s| folio_start(s)) {
            self.start = Some(start);
        }
    }

    pub(super) fn write(self, xml: &mut String, styles: &Styles, first: bool) -> Result<()> {
        let format = match self.format {
            None | Some("decimal") if styles.numerals.name() != "latn" => Some("hindiNumbers"),
            f => f.map(word_format),
        };
        let start = self.start.filter(|_| first);
        if format.is_some() || start.is_some() {
            xml.push_str("<w:pgNumType");
            if let Some(fmt) = format {
                write!(xml, r#" w:fmt="{fmt}""#)?;
            }
            if let Some(n) = start {
                write!(xml, r#" w:start="{n}""#)?;
            }
            xml.push_str("/>");
        }
        Ok(())
    }
}

/// How Word counts the notes: their format and where the count starts again.
/// `first` tells whether a section begins a chapter. Without it this is the
/// setting of the whole file, which leaves out what Word does by itself.
pub(in crate::publication::word) fn notes(styles: &Styles, first: Option<bool>) -> String {
    let conf = &styles.settings["footnotes"];
    let format = match conf["numberFormat"].as_str().unwrap_or_default() {
        "symbols" => "chicago",
        name => parse_number_format(name, &styles.locale).map(word_format).filter(|&f| f != "decimal").unwrap_or(""),
    };
    let ends = conf["placement"] == "chapterEnd";
    let restart = match conf["numbering"].as_str() {
        Some("page" | "column" | "spread") if !ends => "eachPage",
        Some("page" | "column" | "spread" | "chapter") if first == Some(true) => "eachSect",
        _ if first.is_some() => "continuous",
        _ => "",
    };
    let mut xml = String::new();
    if !format.is_empty() {
        let _ = write!(xml, r#"<w:numFmt w:val="{format}"/>"#);
    }
    if first.is_some() {
        xml.push_str(r#"<w:numStart w:val="1"/>"#);
    }
    if !restart.is_empty() {
        let _ = write!(xml, r#"<w:numRestart w:val="{restart}"/>"#);
    }
    if first.is_none() {
        xml.push_str(r#"<w:footnote w:id="-1"/><w:footnote w:id="0"/>"#);
    }
    if xml.is_empty() { xml } else { format!("<w:footnotePr>{xml}</w:footnotePr>") }
}

// Word offers a single Cyrillic alphabet. Its two Japanese syllabary
// sequences and Arabic digit series likewise cover several spellings.
fn word_format(name: &str) -> &'static str {
    match name {
        "simp-chinese-informal" => "chineseCountingThousand",
        "trad-chinese-informal" => "taiwaneseCountingThousand",
        "simp-chinese-formal" => "chineseLegalSimplified",
        "trad-chinese-formal" => "ideographLegalTraditional",
        "japanese-informal" => "japaneseCounting",
        "japanese-formal" => "japaneseLegal",
        "hiragana" | "katakana" => "aiueoFullWidth",
        "hiragana-iroha" | "katakana-iroha" => "irohaFullWidth",
        "cjk-decimal" => "ideographDigital",
        "cjk-heavenly-stem" => "ideographTraditional",
        "cjk-earthly-branch" => "ideographZodiac",
        "circled-decimal" => "decimalEnclosedCircle",
        "fullwidth-decimal" => "decimalFullWidth",
        "arabic-indic" | "persian" => "hindiNumbers",
        "arabic-abjad" | "arabic-abjad-maghrebi" | "abjad" => "arabicAbjad",
        "hijai" => "arabicAlpha",
        "lower-russian" | "lower-ukrainian" | "lower-belorussian" | "lower-bulgarian" | "lower-serbian"
        | "lower-macedonian" => "russianLower",
        "upper-russian" | "upper-ukrainian" | "upper-belorussian" | "upper-bulgarian" | "upper-serbian"
        | "upper-macedonian" => "russianUpper",
        f => super::super::numbering::number_format(f).0,
    }
}
