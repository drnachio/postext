//! What the composition found out about a book, in one form.
use serde_json::Value;

/// A finding under the name and with the fields that 1.x gives it, which
/// begin with `kind`. `sourceStart` and `pageIndex` say where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// The chapter of its offsets, which count UTF-16 units.
    pub chapter: Option<usize>,
    /// Its kind, place and values.
    pub details: Value,
}

impl Finding {
    /// Its stable name.
    pub fn kind(&self) -> &str {
        self.details["kind"].as_str().unwrap_or_default()
    }

    /// Its zero-based physical page.
    pub fn page(&self) -> Option<usize> {
        usize::try_from(self.details["pageIndex"].as_u64()?).ok()
    }

    /// A line of English that says what happened and what to do.
    pub fn message(&self) -> String {
        super::describe(&self.details)
    }

    /// Whether it only informs: what was written is what prints, or the
    /// author may well want it.
    pub fn is_note(&self) -> bool {
        match self.kind() {
            "slotEmpty" | "anchorUnlabelled" | "wordDividedBySyllable" | "emptyCaption" | "gfmConverted" => true,
            "codeOverflow" => self.details["mode"] == "wrap",
            _ => false,
        }
    }
}
