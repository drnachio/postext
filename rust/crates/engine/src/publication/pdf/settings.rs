use super::{ColorSpace, Options};
use crate::{Diagnostic, Error, Result, color::PrintPolicy};
use serde_json::Value;

/// Whether the writer recognizes a single archival or accessibility
/// target. Combinations are checked against the effective PDF version
/// and the project's conflict policy at export.
pub fn supports_target(id: &str) -> bool {
    matches!(
        id,
        "pdfua-1"
            | "pdfua-2"
            | "pdfa-1a"
            | "pdfa-1b"
            | "pdfa-2a"
            | "pdfa-2b"
            | "pdfa-2u"
            | "pdfa-3a"
            | "pdfa-3b"
            | "pdfa-3u"
            | "pdfa-4"
            | "pdfa-4f"
    )
}

/// Where the MathML of a formula goes. Only PDF/UA-2 has a place for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum FormulaMarkup {
    /// The formula has its alternate text only.
    #[default]
    None,
    /// A file of its own, associated with the formula.
    Associated,
    /// Elements of the structure tree.
    Structure,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Target {
    pub space: ColorSpace,
    pub negative: bool,
    pub part: u8,
    pub level: Option<char>,
    pub ua: u8,
    pub tagged: bool,
    pub press: Option<&'static str>,
    pub strict: bool,
    pub source: bool,
    pub config: bool,
    pub tables: bool,
    pub mathml: FormulaMarkup,
}
impl Target {
    pub fn version(&self) -> &'static str {
        if self.part == 1 || self.press == Some("PDF/X-1a:2003") {
            "1.4"
        } else if self.press.is_some() {
            "1.6"
        } else if self.part == 4 || self.ua == 2 {
            "2.0"
        } else {
            "1.7"
        }
    }
    /// Whether the standard asked for allows no glyph that stands for a
    /// missing one. The first part of PDF/A says nothing of it.
    pub fn whole_text(&self) -> bool {
        self.part > 1 || self.ua > 0
    }
    pub fn classic(&self) -> bool {
        self.version() == "1.4"
    }
    pub fn two(&self) -> bool {
        self.version() == "2.0"
    }
    pub fn resolve(v: &Value, options: &Options, print: &PrintPolicy, log: &mut Vec<Diagnostic>) -> Result<Self> {
        let v = &v["pdfGeneration"];
        let strict = v["archive"]["onConflict"] == "error";
        let mut conflict = |message: &str| -> Result<()> {
            if strict {
                return Err(Error::Configuration(format!("PDF conformance: {message}")));
            }
            log.push(Diagnostic::warning("pdfConformanceConflict", message));
            Ok(())
        };
        let press = match print.standard.as_str() {
            "pdfx4" => Some("PDF/X-4"),
            "pdfx1a" => Some("PDF/X-1a:2003"),
            _ => None,
        };
        let space = if press.is_some() {
            ColorSpace::Cmyk
        } else if let Some(s) = options.color_space {
            s
        } else if v["forceColorSpace"] == true {
            match v["colorSpace"].as_str().unwrap_or("cmyk") {
                "rgb" => ColorSpace::Rgb,
                "grayscale" => ColorSpace::Grayscale,
                "cmyk" => ColorSpace::Cmyk,
                other => return Err(Error::Configuration(format!("PDF colour space {other}"))),
            }
        } else {
            ColorSpace::Rgb
        };
        let mut t = Self { press, strict, space, ..Self::default() };
        let settings;
        let requests = if let Some(items) = &options.conformance {
            items
        } else {
            settings = v["conformance"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| x.as_str().unwrap_or("").to_string())
                .collect::<Vec<_>>();
            &settings
        };
        let mut ua1 = false;
        for id in requests {
            match id.as_str() {
                "pdfua-1" => ua1 = true,
                "pdfua-2" => t.ua = 2,
                _ if supports_target(id) => {
                    if t.part == 0 {
                        t.part = id.as_bytes()[5] - b'0';
                        t.level = id.as_bytes().get(6).map(|c| c.to_ascii_uppercase() as char);
                    } else {
                        conflict(&format!("ignored additional archival target {id}"))?
                    }
                }
                _ => conflict(&format!("unknown PDF target {id}"))?,
            }
        }
        if ua1 {
            if t.ua == 2 { conflict("both PDF/UA parts requested, selected part 2")? } else { t.ua = 1 }
        }
        if t.ua == 2 && (matches!(t.part, 1..=3) || press.is_some()) {
            conflict("selected PDF/UA-1 for an earlier PDF version")?;
            t.ua = 1;
        }
        if t.part == 4 && (t.ua == 1 || press.is_some()) {
            conflict("omitted PDF/A-4 for an earlier PDF version")?;
            t.part = 0;
            t.level = None;
        }
        let accessible = options.accessible.or_else(|| v["accessible"].as_bool()).unwrap_or(true);
        t.tagged = accessible || t.ua != 0 || t.level == Some('A');
        if t.tagged && !accessible {
            conflict("the selected conformance target requires tagging")?
        }
        if let Some(attach) = v["archive"]["attach"].as_array().filter(|v| !v.is_empty()) {
            if t.part == 3 || t.level == Some('F') {
                for field in attach {
                    match field.as_str() {
                        Some("source") => t.source = true,
                        Some("config") => t.config = true,
                        Some("data") => t.tables = true,
                        _ => conflict("unknown archival attachment type")?,
                    }
                }
            } else if t.part > 0 {
                conflict("the selected archival target forbids arbitrary attachments")?
            }
        }
        // PDF/A-4 takes no file that is not PDF/A itself. PDF/A-4f does.
        let closed = t.part == 4 && t.level.is_none();
        t.mathml = match v["formulaMathML"].as_str() {
            Some(mode @ ("associated" | "structure")) if t.ua != 2 => {
                conflict(&format!("formulaMathML {mode:?} needs PDF/UA-2"))?;
                FormulaMarkup::None
            }
            Some("associated") if closed => {
                conflict("PDF/A-4 takes no MathML file, so formulas carry it as structure elements")?;
                FormulaMarkup::Structure
            }
            Some("structure") => FormulaMarkup::Structure,
            Some("none") => FormulaMarkup::None,
            _ if t.ua != 2 || closed => FormulaMarkup::None,
            _ => FormulaMarkup::Associated,
        };
        t.negative = options.page_negative && !t.classic();
        if options.page_negative && !t.negative {
            log.push(Diagnostic::warning("pageNegativeIgnored", "negative proof requires transparency and blending"));
        }
        Ok(t)
    }
}
