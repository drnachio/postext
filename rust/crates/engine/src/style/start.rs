//! Where a book starts that goes on from a longer one: the pages before it,
//! and what the headings, figures, notes and lines were counted to there.
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, sync::Arc};

/// A counter and the numbers of the headings when it last went up.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StartCounter {
    /// Last number given.
    pub value: u32,
    /// Numbers of the headings of levels one to six at that place.
    pub headings: [u32; 6],
}

/// The number of a figure or table that an earlier book shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StartNumber {
    /// Number as printed.
    pub number: Arc<str>,
    /// Resource type.
    pub kind: Arc<str>,
    /// Numbers of the headings there.
    pub headings: [u32; 6],
}

/// The part that is open where the book starts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StartPart {
    /// Number as written.
    pub number: Arc<str>,
    /// Title as written.
    pub title: Arc<str>,
    /// Colours that the part gives to the palette, by name.
    pub palette: BTreeMap<Arc<str>, Arc<str>>,
    /// Chapter style of the chapters of the part.
    pub style: Option<Arc<str>>,
}

/// The state that a book takes from the one it continues.
///
/// It is the `start` of a manifest. A field of another type is left out, and
/// a book without any starts at its own beginning.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BookStart {
    /// Pages before the first one. An odd number makes it a verso.
    pub pages: Option<usize>,
    /// Number of the first page.
    pub number: Option<i64>,
    /// Format of the page numbers.
    pub format: Option<Arc<str>>,
    /// Last numbers of the headings, from level one to six.
    pub headings: Option<[u32; 6]>,
    /// Counters by resource type.
    pub resources: BTreeMap<Arc<str>, StartCounter>,
    /// Resources that are already placed, by identifier. They are cited by
    /// these numbers and are not placed again.
    pub known: BTreeMap<Arc<str>, StartNumber>,
    /// Counters of equations (`equation`), of boxes by their name, and of
    /// exercises (`exercise:` and their name).
    pub statements: BTreeMap<Arc<str>, StartCounter>,
    /// Last note, when they are counted through the book.
    pub note: Option<u32>,
    /// Last numbered line.
    pub line: Option<i64>,
    /// The part that is open.
    pub part: Option<StartPart>,
    /// The page before the first one is that of the part.
    pub after_part: bool,
    /// Pages of the longer book, which `{bookTotalPages}` prints. Without
    /// them it prints the pages up to the end of this one.
    pub total: Option<usize>,
    /// Figures and tables are counted through the longer book, as in an article.
    pub through: bool,
}

const MOST: f64 = 9_007_199_254_740_991.;

fn count(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite() && *n >= 0.).map(|n| n.floor().min(MOST))
}

fn small(v: &Value) -> Option<u32> {
    count(v).map(|n| n as u32)
}

fn text(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.trim().is_empty())
}

fn headings(v: &Value) -> Option<[u32; 6]> {
    v.is_object().then(|| std::array::from_fn(|i| small(&v[format!("h{}", i + 1)]).unwrap_or(0)))
}

fn counters(v: &Value) -> BTreeMap<Arc<str>, StartCounter> {
    let one = |v: &Value| {
        Some(StartCounter { value: small(&v["counter"])?, headings: headings(&v["heading"]).unwrap_or_default() })
    };
    v.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.as_str().into(), one(v)?))).collect()
}

fn levels(n: &[u32; 6]) -> Value {
    n.iter().enumerate().map(|(i, n)| (format!("h{}", i + 1), json!(n))).collect::<Map<_, _>>().into()
}

impl BookStart {
    /// Read the `start` of a manifest. None when it says nothing.
    pub fn read(v: &Value) -> Option<Self> {
        let numbering = &v["pageNumbering"];
        let known = |v: &Value| {
            Some(StartNumber {
                number: v["number"].as_str()?.into(),
                kind: text(&v["typeId"])?.into(),
                headings: headings(&v["heading"]).unwrap_or_default(),
            })
        };
        let part = &v["part"];
        let part = part["number"].as_str().zip(part["title"].as_str()).map(|(number, title)| StartPart {
            number: number.into(),
            title: title.into(),
            palette: part["palette"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.as_str().into(), v.as_str()?.into())))
                .collect(),
            style: text(&part["style"]).map(|s| s.trim().into()),
        });
        let found = Self {
            pages: count(&v["pageIndexOffset"]).map(|n| n as usize),
            number: numbering["startAt"].as_f64().filter(|n| n.is_finite()).map(|n| n.floor() as i64),
            format: text(&numbering["format"]).map(Arc::from),
            headings: headings(&v["headings"]),
            resources: counters(&v["resourceCounters"]),
            known: v["resourceNumbers"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.as_str().into(), known(v)?)))
                .collect(),
            statements: counters(&v["statementCounters"]),
            note: small(&v["footnoteNumber"]),
            line: count(&v["lineNumber"]).map(|n| n as i64),
            part,
            after_part: v["afterPartPage"] == true,
            total: count(&v["bookPageCount"]).map(|n| n as usize).filter(|n| *n > 0),
            through: v["numberingScope"] == "document",
        };
        (found != Self::default()).then_some(found)
    }

    /// The same data as a manifest writes it, with every heading level.
    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        let mut set = |key: &str, v: Option<Value>| {
            if let Some(v) = v {
                out.insert(key.into(), v);
            }
        };
        let some = |v: Map<String, Value>| (!v.is_empty()).then(|| Value::Object(v));
        let counters = |list: &BTreeMap<Arc<str>, StartCounter>| {
            let one = |c: &StartCounter| json!({"counter": c.value, "heading": levels(&c.headings)});
            some(list.iter().map(|(k, c)| (k.to_string(), one(c))).collect())
        };
        set("pageIndexOffset", self.pages.map(Value::from));
        let mut numbering = Map::new();
        if let Some(format) = &self.format {
            numbering.insert("format".into(), json!(&**format));
        }
        if let Some(number) = self.number {
            numbering.insert("startAt".into(), number.into());
        }
        set("pageNumbering", some(numbering));
        set("headings", self.headings.as_ref().map(levels));
        set("resourceCounters", counters(&self.resources));
        let known = |n: &StartNumber| json!({"number": &*n.number, "typeId": &*n.kind, "heading": levels(&n.headings)});
        set("resourceNumbers", some(self.known.iter().map(|(k, n)| (k.to_string(), known(n))).collect()));
        set("statementCounters", counters(&self.statements));
        set("footnoteNumber", self.note.map(Value::from));
        set("lineNumber", self.line.map(Value::from));
        set(
            "part",
            self.part.as_ref().map(|p| {
                let mut part = json!({"number": &*p.number, "title": &*p.title});
                if !p.palette.is_empty() {
                    part["palette"] = p.palette.iter().map(|(k, v)| (k.to_string(), json!(&**v))).collect();
                }
                if let Some(style) = &p.style {
                    part["style"] = json!(&**style);
                }
                part
            }),
        );
        set("afterPartPage", self.after_part.then(|| true.into()));
        set("bookPageCount", self.total.map(Value::from));
        set("numberingScope", self.through.then(|| "document".into()));
        out.into()
    }
}
