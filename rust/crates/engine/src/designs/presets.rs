//! Settings that a language or a kind of document starts from.
use super::{Design, DesignPart};
use serde_json::{Value, json};

/// The rules that the typesetting tradition of a language asks for, as a
/// design with the composition part alone. A rule is only set where the
/// tradition is clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Convention {
    /// The language that names it.
    pub locale: &'static str,
    /// Hyphens in a row, when the tradition limits them.
    hyphens: Option<u8>,
    /// Whether a paragraph may end on the end of a divided word.
    last_word: bool,
    /// Whether a column may end on a hyphen.
    across: bool,
    /// Whether two lines may end with the same word.
    stacks: bool,
}

const fn hyphens(locale: &'static str, most: u8, last_word: bool) -> Convention {
    Convention { locale, hyphens: Some(most), last_word, across: true, stacks: true }
}

const fn ties(locale: &'static str) -> Convention {
    Convention { locale, hyphens: None, last_word: true, across: true, stacks: true }
}

impl Convention {
    /// Every convention.
    pub const ALL: &'static [Self] = &[
        Self { across: false, stacks: false, ..hyphens("es", 1, false) },
        hyphens("en-US", 3, false),
        hyphens("en-GB", 2, false),
        hyphens("fr", 3, false),
        hyphens("de", 3, true),
        Self { across: false, ..hyphens("ru", 4, true) },
        ties("pl"),
        ties("cs"),
        ties("sk"),
        ties("sl"),
        ties("hr"),
        ties("hu"),
    ];

    /// The convention of a language tag, in any case. English outside the
    /// regions that follow British practice is American.
    ///
    /// ```
    /// use postext_engine::designs::Convention;
    /// assert_eq!(Convention::for_language("en_IE").unwrap().locale, "en-GB");
    /// assert_eq!(Convention::for_language("es-MX").unwrap().locale, "es");
    /// assert!(Convention::for_language("it").is_none());
    /// ```
    pub fn for_language(tag: &str) -> Option<&'static Self> {
        let tag = tag.to_ascii_lowercase();
        let mut parts = tag.split(['-', '_']);
        let mut language = parts.next()?;
        if language == "en" {
            let number = |s: &str| s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit());
            let region = parts.find(|s| number(s) || (s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase())));
            let british = matches!(region, Some("gb" | "uk" | "ie" | "au" | "nz"));
            language = if british { "en-GB" } else { "en-US" };
        }
        Self::ALL.iter().find(|convention| convention.locale == language)
    }

    /// The convention as a design to apply.
    pub fn design(&self) -> Design {
        let config = if let Some(most) = self.hyphens {
            let mut body = json!({"hyphenation": {"ladders": "avoid", "maxConsecutive": most}});
            if !self.last_word {
                body["hyphenation"]["lastWord"] = "avoid".into();
            }
            if !self.stacks {
                body["stacks"] = "avoid".into();
            }
            if !self.across {
                body["hyphenateAcrossColumns"] = false.into();
            }
            json!({"bodyText": body})
        } else {
            json!({"bodyText": {"wordTies": "avoid"}, "typography": {"quotes": "auto"}})
        };
        Design { parts: vec![DesignPart::Composition], config }
    }
}

/// Settings that a kind of document starts with, under those of the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Starter {
    /// Its name.
    pub id: &'static str,
    /// Other names it answers to.
    pub aliases: &'static [&'static str],
}

impl Starter {
    /// Every starter preset.
    pub const ALL: &'static [Self] =
        &[Self { id: "article", aliases: &["whitepaper", "white-paper", "paper", "rfc", "spec"] }];

    /// The preset with this name or alias, in any case.
    pub fn named(name: &str) -> Option<&'static Self> {
        let name = name.trim().to_lowercase();
        Self::ALL.iter().find(|s| s.id == name || s.aliases.contains(&name.as_str()))
    }

    /// The settings alone. A document of one chapter prints its own title
    /// in the running head, sets its paragraphs flush and apart, and keeps
    /// a figure on the page that cites it.
    pub fn config(&self) -> Value {
        let defaults = crate::style::defaults();
        let mut head = defaults["header"].clone();
        if let Some(elements) = head.get_mut("elements").and_then(Value::as_array_mut) {
            elements.retain(|element| element["id"] != "chapterEven");
            for element in elements.iter_mut().filter(|element| element["id"] == "titleOdd") {
                element["id"] = "title".into();
                element["parity"] = "all".into();
            }
        }
        json!({
            "bodyText": {
                "indentAfterHeading": false,
                "firstLineIndent": {"value": 0, "unit": "em"},
                "paragraphSpacing": {"value": 0.5, "unit": "em"},
            },
            "layout": {"floatsAtCitingPage": true},
            "markdown": {"figurePlacement": "auto"},
            "header": head,
            "footer": defaults["footer"],
        })
    }

    /// The settings of a book over those of the preset.
    pub fn under(&self, book: &Value) -> Value {
        crate::merge_config(&self.config(), book)
    }
}
