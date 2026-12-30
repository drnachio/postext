//! What a longer book gives to a part of it that is laid out alone: the
//! titles, figures, marks and names of all of it with their pages, its
//! citations and its glossary. The host keeps it, and it is never saved.
use crate::{
    BlockId, Error, Result,
    markup::{Marks, Runs, Text},
    math::numbering,
    utf16::Utf16 as _,
    vdt::{ReferenceKind, ReferenceTarget, reference},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// The file of a project opened in a session that holds it.
pub(crate) const FILE: &str = "book.json";

/// The outline, the citations and the glossary of the book that a document is
/// a part of. A member that is absent is read from the document itself.
///
/// It has the form that 1.x gives to each chapter: `outline` is a list of
/// `OutlineEntry`, `citations` a `CitationContext` and `glossary` a
/// `GlossaryCarry`.
#[derive(Clone, Debug, Default)]
pub struct BookContext {
    pub(crate) outline: Option<Arc<Listed>>,
    #[cfg_attr(not(feature = "csl"), allow(dead_code))]
    pub(crate) citations: Option<Arc<Cited>>,
    pub(crate) glossary: Option<Arc<Carried>>,
    /// Page ids of chapters that the host will compose separately.
    pub(crate) later: BTreeMap<String, usize>,
    /// Entries correspond to the source fences staged after chapter zero.
    pub(crate) arrivals: Arc<[Value]>,
}

/// Where the book prints something.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Place {
    /// Page of the longer book, counted from zero.
    pub page: Option<usize>,
    pub label: Option<Arc<str>>,
    pub format: Arc<str>,
}

/// A title or a part.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Head {
    /// Zero for a part.
    pub level: u8,
    pub title: Text,
    pub number: Arc<str>,
    pub numbered: bool,
    pub listed: bool,
    pub attrs: BTreeMap<String, String>,
    pub palette: BTreeMap<Arc<str>, Arc<str>>,
    pub place: Place,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Figure {
    /// Titles and parts before it.
    pub before: usize,
    pub id: Arc<str>,
    pub kind: Arc<str>,
    pub prefix: String,
    pub number: Arc<str>,
    pub caption: Text,
    pub short: Option<Text>,
    pub place: Place,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Mark {
    pub index: Arc<str>,
    pub path: Vec<String>,
    pub sort: Option<String>,
    pub reading: Option<String>,
    pub ruby: Option<String>,
    pub see: Option<String>,
    pub also: Option<String>,
    pub main: bool,
    /// Whether it opens a range or closes one.
    pub opens: Option<bool>,
    pub place: Place,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Named {
    pub target: ReferenceTarget,
    pub place: Place,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Solved {
    pub number: String,
    pub key: String,
    pub solution: Vec<String>,
    /// Title of its chapter.
    pub chapter: Option<String>,
}

/// The entries of an outline by what reads them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Listed {
    pub heads: Vec<Head>,
    pub figures: Vec<Figure>,
    pub marks: Vec<Mark>,
    pub targets: BTreeMap<Arc<str>, Named>,
    pub solved: Vec<Solved>,
    /// Where each title is written, in the text of its chapter. Nothing
    /// prints it.
    pub sources: Vec<Option<i64>>,
}

#[derive(Debug)]
pub(crate) struct Cited {
    pub given: Value,
    #[cfg(feature = "csl")]
    pub read: std::sync::OnceLock<Arc<crate::citations::csl::Given>>,
}

impl From<Value> for Cited {
    fn from(given: Value) -> Self {
        Self {
            given,
            #[cfg(feature = "csl")]
            read: Default::default(),
        }
    }
}

/// The entries of a glossary, and those that an earlier part introduced.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Carried {
    pub entries: Vec<(String, Value)>,
    pub used: BTreeSet<String>,
}

fn string(v: &Value) -> Option<Arc<str>> {
    v.as_str().map(Arc::from)
}

fn words(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

fn place(v: &Value) -> Place {
    Place {
        page: v["pageIndex"].as_u64().and_then(|n| usize::try_from(n).ok()),
        label: string(&v["pageLabel"]),
        format: v["pageFormat"].as_str().unwrap_or_default().into(),
    }
}

/// The runs of a title or of a caption, in their weight and slope.
fn runs(spans: &Value) -> Text {
    let mut out = Runs::default();
    for s in spans.as_array().into_iter().flatten() {
        let marks = Marks { bold: s["bold"] == true, italic: s["italic"] == true, ..Marks::default() };
        out.push(s["text"].as_str().unwrap_or_default(), &marks);
    }
    out.finish()
}

fn titled(v: &Value) -> Text {
    if v["spans"].as_array().is_some_and(|s| !s.is_empty()) {
        return runs(&v["spans"]);
    }
    let mut out = Runs::default();
    out.push(v["title"].as_str().unwrap_or_default(), &Marks::default());
    out.finish()
}

impl Listed {
    fn read(list: &[Value]) -> Result<Self> {
        let mut out = Self::default();
        for (n, v) in list.iter().enumerate() {
            let bad = || Error::Manifest(format!("{FILE}: entry {n} of the outline"));
            let kind = v["kind"].as_str().ok_or_else(bad)?;
            let number: Arc<str> = v["number"].as_str().unwrap_or_default().into();
            let numbered = v["numbered"] == true;
            let level = v["level"].as_u64().and_then(|n| u8::try_from(n).ok());
            if matches!(kind, "heading" | "anchor")
                && let Some(id) = string(&v["anchorId"])
            {
                let kind = if kind == "heading" {
                    ReferenceKind::Heading(level.ok_or_else(bad)?)
                } else {
                    ReferenceKind::Anchor
                };
                let target = ReferenceTarget {
                    block: BlockId::ELSEWHERE,
                    kind,
                    number: if numbered { number.clone() } else { "".into() },
                    title: v["title"].as_str().unwrap_or_default().into(),
                    label: v["numberLabel"].as_str().unwrap_or_default().into(),
                };
                out.targets.entry(id).or_insert_with(|| Named { target, place: place(v) });
            }
            match kind {
                "heading" | "part" => {
                    let level =
                        if kind == "part" { 0 } else { level.filter(|n| (1..=6).contains(n)).ok_or_else(bad)? };
                    let pairs = |key: &str| v[key].as_object().into_iter().flatten();
                    out.sources.push(v["headingSource"].as_i64());
                    out.heads.push(Head {
                        level,
                        title: titled(v),
                        number,
                        numbered,
                        listed: v["listed"] != false,
                        attrs: pairs("attrs").filter_map(|(k, v)| Some((k.clone(), v.as_str()?.into()))).collect(),
                        palette: pairs("palette").filter_map(|(k, v)| Some((k.as_str().into(), string(v)?))).collect(),
                        place: place(v),
                    });
                }
                "resource" => {
                    let r = &v["resource"];
                    out.figures.push(Figure {
                        before: out.heads.len(),
                        id: string(&r["id"]).ok_or_else(bad)?,
                        kind: string(&r["typeId"]).ok_or_else(bad)?,
                        prefix: r["prefix"].as_str().unwrap_or_default().trim().into(),
                        number,
                        caption: runs(&v["spans"]),
                        short: r["short"].is_object().then(|| runs(&r["short"]["spans"])),
                        place: place(v),
                    });
                }
                "indexMark" => {
                    let m = &v["indexMark"];
                    let path = m["path"].as_array().ok_or_else(bad)?;
                    out.marks.push(Mark {
                        index: m["index"].as_str().unwrap_or_default().into(),
                        path: path.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
                        sort: words(&m["sort"]),
                        reading: words(&m["yomi"]),
                        ruby: words(&m["rubyYomi"]),
                        see: words(&m["see"]),
                        also: words(&m["seeAlso"]),
                        main: m["main"] == true,
                        opens: match m["range"].as_str() {
                            Some("start") => Some(true),
                            Some("end") => Some(false),
                            _ => None,
                        },
                        place: place(v),
                    });
                }
                "exercise" => {
                    let e = &v["exercise"];
                    let steps = e["solution"].as_array().into_iter().flatten();
                    out.solved.push(Solved {
                        number: number.to_string(),
                        key: e["key"].as_str().unwrap_or_default().into(),
                        solution: steps.filter_map(Value::as_str).map(str::to_owned).collect(),
                        chapter: words(&e["chapter"]),
                    });
                }
                _ => (),
            }
        }
        Ok(out)
    }

    /// The name of a destination and what the book says of it.
    pub fn named(&self, key: &str) -> Option<(&Arc<str>, &Named)> {
        reference::find_entry(&self.targets, key)
    }

    /// What a formula can refer to.
    pub fn counted(&self) -> impl Iterator<Item = (String, numbering::Target)> {
        self.targets.iter().filter(|(_, n)| !n.target.label.is_empty()).map(|(key, n)| {
            let target = numbering::Target {
                block: BlockId::ELSEWHERE,
                kind: numbering::Kind::Statement,
                number: n.target.number.to_string(),
                label: n.target.label.to_string(),
            };
            (key.to_string(), target)
        })
    }

    /// Whether anything that it lists is a part.
    pub fn parted(&self) -> bool {
        self.heads.iter().any(|h| h.level == 0)
    }
}

impl Figure {
    /// The words of its row, by its short caption when it has one.
    pub fn words(&self, sentence: impl FnOnce(&str) -> Option<usize>) -> Text {
        if let Some(short) = &self.short {
            return short.clone();
        }
        match sentence(&self.caption.value) {
            Some(end) => self.caption.head(self.caption.value[..end].trim_end().utf16_len()),
            None => self.caption.clone(),
        }
    }
}

impl Carried {
    fn read(v: &Value) -> Result<Self> {
        let bad = || Error::Manifest(format!("{FILE}: glossary"));
        let mut out = Self::default();
        let list = |key: &str| match &v[key] {
            Value::Null => Ok(&[][..]),
            Value::Array(list) => Ok(list.as_slice()),
            _ => Err(bad()),
        };
        let mut known = BTreeSet::new();
        for entry in list("entries")? {
            let id = entry["id"].as_str().ok_or_else(bad)?;
            if known.insert(id) {
                out.entries.push((id.into(), entry.clone()));
            }
        }
        out.used = list("used")?.iter().filter_map(Value::as_str).map(str::to_owned).collect();
        Ok(out)
    }
}

impl BookContext {
    /// Read the `book.json` of a session.
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let v: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|e| Error::Manifest(format!("{FILE}: {e}")))?;
        Self::from_value(v)
    }

    /// The same from JSON that is already read.
    pub fn from_value(mut v: Value) -> Result<Self> {
        let bad = |what: &str| Error::Manifest(format!("{FILE}: {what}"));
        if !v.is_object() {
            return Err(bad("expected an object"));
        }
        let outline = match &v["outline"] {
            Value::Null => None,
            Value::Array(list) => Some(Arc::new(Listed::read(list)?)),
            _ => return Err(bad("outline")),
        };
        let citations = match v["citations"].take() {
            Value::Null => None,
            given if given["items"].is_array() && given["clusters"].is_array() && given["local"].is_array() => {
                Some(Arc::new(given.into()))
            }
            _ => return Err(bad("citations")),
        };
        let glossary = match &v["glossary"] {
            Value::Null => None,
            given if given.is_object() => Some(Arc::new(Carried::read(given)?)),
            _ => return Err(bad("glossary")),
        };
        let later = match v["laterPageIds"].take() {
            Value::Null => BTreeMap::new(),
            value => serde_json::from_value(value).map_err(|_| bad("laterPageIds"))?,
        };
        let arrivals = match v["storyJumps"].take() {
            Value::Null => Arc::default(),
            Value::Array(values)
                if values.iter().all(|v| {
                    v["target"].is_string() && v["fromFrameId"].is_string() && v["native"]["story"].is_u64()
                }) =>
            {
                values.into()
            }
            _ => return Err(bad("storyJumps")),
        };
        Ok(Self { outline, citations, glossary, later, arrivals })
    }

    /// Whether the book gives nothing.
    pub fn is_empty(&self) -> bool {
        self.outline.is_none()
            && self.citations.is_none()
            && self.glossary.is_none()
            && self.later.is_empty()
            && self.arrivals.is_empty()
    }

    /// Where a title of the outline is written, in the text of its chapter.
    pub(crate) fn source(&self, row: usize) -> Option<i64> {
        *self.outline.as_ref()?.sources.get(row)?
    }

    /// The citations of the book, read the first time that they are asked for.
    #[cfg(feature = "csl")]
    pub(crate) fn cited(&self) -> Option<Arc<crate::citations::csl::Given>> {
        let cited = self.citations.as_ref()?;
        Some(cited.read.get_or_init(|| Arc::new(crate::citations::csl::Given::read(&cited.given))).clone())
    }

    /// Whether both give the same.
    pub(crate) fn same(&self, other: &Self) -> bool {
        fn given(c: &BookContext) -> Option<&Value> {
            c.citations.as_ref().map(|c| &c.given)
        }
        self.outline == other.outline
            && self.glossary == other.glossary
            && given(self) == given(other)
            && self.later == other.later
            && self.arrivals == other.arrivals
    }

    /// Keep what is the same in an earlier one, with what was read from it.
    pub(crate) fn sharing(mut self, old: &Self) -> Self {
        if let (Some(new), Some(old)) = (&mut self.citations, &old.citations)
            && new.given == old.given
        {
            *new = old.clone();
        }
        if self.outline == old.outline {
            self.outline.clone_from(&old.outline);
        }
        if self.arrivals == old.arrivals {
            self.arrivals.clone_from(&old.arrivals);
        }
        if self.glossary == old.glossary {
            self.glossary.clone_from(&old.glossary);
        }
        self
    }
}
