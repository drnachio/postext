//! Formulas that a screen reader or a reading system will not get whole.
use crate::{Snapshot, SourceRange};
use std::{collections::BTreeSet, sync::Arc};

/// Languages that formulas can be spoken in.
const SPOKEN: &[&str] = &["en", "es", "ca", "fr", "de", "it", "da", "nb", "nn", "sv", "af", "hi", "ko"];

/// Whether 1.x can read formulas aloud in a language.
pub(crate) fn spoken(locale: &str) -> bool {
    let base = locale.split(['-', '_']).next().unwrap_or_default().to_lowercase();
    SPOKEN.contains(&if base == "no" { "nb" } else { &base })
}

/// What is wrong with a formula, or with how it is to be read aloud.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormulaProblem {
    /// A command that is not of TeX and that the settings do not define.
    UnknownMacro,
    /// Its MathML has elements that are outside MathML Core.
    OutsideCore,
    /// The book asks for spoken formulas in a language that has no rules.
    Unspoken,
}
impl FormulaProblem {
    /// Its name in the reports.
    pub fn code(self) -> &'static str {
        match self {
            Self::UnknownMacro => "macroUnknown",
            Self::OutsideCore => "mathmlUnsupported",
            Self::Unspoken => "speechUnavailable",
        }
    }
}

/// A formula with a problem, told once for each chapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormulaNotice {
    /// What is wrong.
    pub problem: FormulaProblem,
    /// The command, the elements or the language.
    pub name: String,
    /// Its TeX.
    pub tex: Option<Arc<str>>,
    /// The block that sets it.
    pub source: Option<SourceRange>,
    /// Zero-based page.
    pub page: usize,
}

impl Snapshot {
    /// Problems of the formulas that the book sets.
    pub fn formula_notices(&self) -> Vec<FormulaNotice> {
        use FormulaProblem::*;
        let math = &self.styles().settings["math"];
        let mut out = vec![];
        if math["enabled"] == false {
            return out;
        }
        if math["altText"] == "speech" {
            let locale = math["speech"]["locale"].as_str().unwrap_or(self.document().locale());
            if !spoken(locale) {
                out.push(FormulaNotice { problem: Unspoken, name: locale.into(), tex: None, source: None, page: 0 });
            }
        }
        let mathml = ["html", "epub"].iter().any(|to| math["output"][to] != "svg");
        let mut seen = BTreeSet::new();
        for page in self.pages() {
            let mut blocks: Vec<_> = page.fragments.iter().collect();
            blocks.sort_by_key(|f| f.floating);
            for f in blocks {
                for eq in f.lines.iter().flat_map(|l| l.line.runs.iter()).filter_map(|r| r.equation.as_ref()) {
                    let tex = eq.formula.tex();
                    if eq.error.is_some() || !seen.insert((f.block.chapter, tex)) {
                        continue;
                    }
                    let mut tell = |problem, name| {
                        let source = self.source(f.block);
                        out.push(FormulaNotice { problem, name, tex: Some(tex.into()), source, page: page.index });
                    };
                    for name in eq.formula.unknown_macros() {
                        tell(UnknownMacro, name.clone());
                    }
                    let outside = eq.formula.unsupported();
                    if mathml && !outside.is_empty() {
                        tell(OutsideCore, outside.join(", "));
                    }
                }
            }
        }
        out
    }
}
