//! Formulas that a screen reader or a reading system will not get whole.
use crate::{Snapshot, SourceRange};
use std::{collections::BTreeSet, sync::Arc};

/// Languages that formulas can be spoken in.
pub(crate) const SPOKEN: [&str; 13] = ["en", "es", "ca", "fr", "de", "it", "da", "nb", "nn", "sv", "af", "hi", "ko"];

/// The language whose rules read formulas aloud in a locale.
pub(crate) fn spoken(locale: &str) -> Option<&'static str> {
    let base = locale.split(['-', '_']).next().unwrap_or_default().to_lowercase();
    let base = if base == "no" { "nb" } else { &base };
    SPOKEN.into_iter().find(|l| *l == base)
}

/// The locale that formulas are read aloud in. An empty one is that of the
/// book.
pub(crate) fn spoken_locale(view: &Snapshot) -> &str {
    let locale = view.styles().settings["math"]["speech"]["locale"].as_str();
    locale.filter(|l| !l.is_empty()).unwrap_or(view.document().locale())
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
            let locale = spoken_locale(self);
            if spoken(locale).is_none() {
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
