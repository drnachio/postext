//! Six-dot literary braille and embossed editions. Text and math use
//! separate codes. All page and line lengths here count braille cells.
mod cells;
mod document;
mod encode;
mod nemeth;
mod pager;
mod placed;
mod translate;
pub use cells::{BLANK, ascii, cell, unicode};
pub use nemeth::nemeth;
pub use pager::{wrap, wrap_cells};
pub use translate::{Piece, Substitution, Translation, normalize, translate, translate_pieces, translate_pieces_with};

use crate::{Diagnostic, Error, Result};
use serde_json::Value;

/// Literary code for text, numbering and punctuation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Code {
    /// Unified English Braille.
    #[default]
    Ueb,
    /// Spanish.
    Spanish,
    /// French with Antoine numbers.
    French,
}
impl Code {
    /// Select a text code from a language tag.
    pub fn for_language(lang: &str) -> Self {
        match lang.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase().as_str() {
            "es" => Self::Spanish,
            "fr" => Self::French,
            _ => Self::Ueb,
        }
    }
    /// Project configuration key.
    pub fn key(self) -> &'static str {
        match self {
            Self::Ueb => "ueb",
            Self::Spanish => "es",
            Self::French => "fr",
        }
    }
}
/// Use uncontracted text or the standing-alone wordsigns supported by Postext.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grade {
    /// Grade 1.
    #[default]
    Uncontracted,
    /// Grade 2 wordsigns in UEB. Other codes fall back with a warning.
    Contracted,
}
/// Preferred encoding for a mathematical expression.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MathCode {
    /// Use Nemeth. Report any formula requiring a TeX fallback.
    #[default]
    Nemeth,
    /// Transcribe the TeX source as uncontracted text.
    Latex,
}

/// Overrides for a single edition. Missing fields inherit the corresponding
/// project setting. Physical pages, fonts, margins and DPI are irrelevant.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Override the code selected from the document language.
    pub code: Option<Code>,
    /// Requested contraction level.
    pub grade: Option<Grade>,
    /// Columns including indents. Clamped to 10 through 100.
    pub cells_per_line: Option<usize>,
    /// Rows including the footer. Clamped to 5 through 100.
    pub lines_per_page: Option<usize>,
    /// Math notation. Defaults to Nemeth in UEB and TeX in other codes.
    pub math_code: Option<MathCode>,
    /// Mark both sides of each PEF sheet for embossing.
    pub duplex: bool,
    /// If there is no authored title, use the book name on a title page.
    /// Set to false to omit the implicit title on a loose chapter.
    pub omit_implicit_title: bool,
}
/// Effective parameters after inheritance, fallback and validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Literary code in use.
    pub code: Code,
    /// Grade actually written.
    pub grade: Grade,
    /// Number of cells per row.
    pub cells_per_line: usize,
    /// Rows per page including the page number.
    pub lines_per_page: usize,
    /// Preferred notation.
    pub math_code: MathCode,
}
impl Options {
    /// Parse an override object using Postext project keys. Invalid or
    /// absent fields keep their defaults.
    pub fn from_settings(v: &Value) -> Self {
        let dim = |key: &str| v[key].as_f64().filter(|n| n.is_finite()).map(|n| n.round() as usize);
        Self {
            code: match v["code"].as_str() {
                Some("ueb") => Some(Code::Ueb),
                Some("es") => Some(Code::Spanish),
                Some("fr") => Some(Code::French),
                _ => None,
            },
            grade: match v["grade"].as_f64() {
                Some(2.) => Some(Grade::Contracted),
                Some(1.) => Some(Grade::Uncontracted),
                _ => None,
            },
            cells_per_line: dim("cellsPerLine"),
            lines_per_page: dim("linesPerPage"),
            math_code: match v["mathCode"].as_str() {
                Some("nemeth") => Some(MathCode::Nemeth),
                Some("latex") => Some(MathCode::Latex),
                _ => None,
            },
            duplex: v["duplex"] == true,
            omit_implicit_title: v["omitImplicitTitle"] == true,
        }
    }
    /// Apply field overrides and select the effective grade and dimensions.
    pub fn resolve(&self, project: &Value, language: &str) -> (Settings, Vec<Diagnostic>) {
        let base = Self::from_settings(project);
        let code = self.code.or(base.code).unwrap_or_else(|| Code::for_language(language));
        let mut grade = self.grade.or(base.grade).unwrap_or_default();
        let mut diagnostics = Vec::new();
        if grade == Grade::Contracted && code != Code::Ueb {
            diagnostics.push(Diagnostic::warning(
                "braille.gradeUnavailable",
                format!("Grade 2 is written for UEB only: the {} text is uncontracted (grade 1)", code.key()),
            ));
            grade = Grade::Uncontracted;
        }
        let math_code = self.math_code.or(base.math_code).unwrap_or(if code == Code::Ueb {
            MathCode::Nemeth
        } else {
            MathCode::Latex
        });
        (
            Settings {
                code,
                grade,
                math_code,
                cells_per_line: self.cells_per_line.or(base.cells_per_line).unwrap_or(40).clamp(10, 100),
                lines_per_page: self.lines_per_page.or(base.lines_per_page).unwrap_or(25).clamp(5, 100),
            },
            diagnostics,
        )
    }
}

/// A complete edition shared by the BRF and PEF encoders.
#[derive(Clone, Debug)]
pub struct Edition {
    /// Unicode braille rows. The last row contains the right-aligned page number.
    pub pages: Vec<Vec<String>>,
    /// Effective page dimensions and codes.
    pub settings: Settings,
    /// Display title for the PEF metadata.
    pub title: String,
    /// Content language.
    pub language: String,
    /// Actions that require transcriber review.
    pub diagnostics: Vec<Diagnostic>,
}
impl Edition {
    fn check(&self) -> Result<()> {
        for page in &self.pages {
            if page.len() != self.settings.lines_per_page
                || page.iter().any(|r| {
                    r.chars().count() > self.settings.cells_per_line
                        || !r.chars().all(|c| ('\u{2800}'..='\u{283f}').contains(&c))
                })
            {
                return Err(Error::Export("a row does not fit the six-dot embosser specification".into()));
            }
        }
        Ok(())
    }
}
