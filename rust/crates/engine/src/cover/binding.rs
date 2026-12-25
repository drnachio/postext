//! What a binding makes of a book: the measures of its sheets, the spine
//! of its pages and what the printer does not accept.
use super::read::{list, num_or};
use super::{Notice, isbn, sheet::Sheet};
use crate::{Document, Paper};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

/// Measures, profiles and words of 1.x, written by `migration/covers`.
pub(super) static DATA: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../data/bindings.json")).expect("binding profiles"));

/// Where the width of a spine comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpineSource {
    /// A figure set by hand.
    Override,
    /// An estimate for a platform that gives its own.
    Estimate,
    /// The thickness of a page of the printer.
    PageCaliper,
    /// The table of the printer by pages.
    SpineTable,
    /// The paper of the book, leaf by leaf.
    Paper,
}

impl SpineSource {
    /// Its name in the reports of 1.x.
    pub fn name(self) -> &'static str {
        match self {
            Self::Override => "override",
            Self::Estimate => "estimate",
            Self::PageCaliper => "pageCaliper",
            Self::SpineTable => "spineTable",
            Self::Paper => "paper",
        }
    }
}

/// The spine of a book.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spine {
    /// Pages in whole signatures.
    pub pages: usize,
    /// Blank pages added for that.
    pub blanks: usize,
    /// Thickness of the pages in millimetres.
    pub block: f64,
    /// Width worked out from the pages.
    pub calculated: f64,
    /// Width that the sheets have, before the boards of a case.
    pub used: f64,
    /// Where it comes from.
    pub source: SpineSource,
    /// Width with the boards of a case.
    pub case: Option<f64>,
}

/// The sheets of one version of a book.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheets {
    /// Id of the version.
    pub version: String,
    /// Profile of the binding, as it is written.
    pub profile: Value,
    /// The spine.
    pub spine: Spine,
    /// Cover of a softcover, or covering of a case.
    pub cover: Sheet,
    /// Dust jacket of a case with flaps.
    pub jacket: Option<Sheet>,
    /// Front and back endpapers of a case.
    pub endpapers: Option<[Sheet; 2]>,
    /// ISBN in thirteen digits.
    pub isbn: Option<String>,
    /// What to check with the printer.
    pub notices: Vec<Notice>,
}

/// The measures of a binding for one trim, in millimetres.
#[derive(Clone, Debug, Default)]
pub(super) struct Measures(BTreeMap<String, f64>);

impl Measures {
    fn new(profile: &Value, trim: (f64, f64), own: &Value) -> Self {
        let style = profile["style"].as_str().unwrap_or_default();
        let base = DATA["measures"].get(style).unwrap_or(&DATA["measures"]["perfect"]);
        let mut out = BTreeMap::new();
        for (key, value) in base.as_object().into_iter().chain(profile["measures"].as_object()).flatten() {
            out.insert(key.clone(), length(value, trim));
        }
        for (key, value) in &mut out {
            *value = num_or(&own[key], *value);
        }
        Self(out)
    }

    pub fn maybe(&self, key: &str) -> Option<f64> {
        self.0.get(key).copied()
    }

    pub fn get(&self, key: &str) -> f64 {
        self.maybe(key).unwrap_or(0.)
    }

    /// Size of a board.
    pub fn boards(&self, (width, height): (f64, f64)) -> (f64, f64) {
        let square = self.get("square");
        (width - self.get("boardSetback") + square, height + 2. * square)
    }
}

/// A length: a number, steps by the size of the page, or a share of it.
fn length(value: &Value, (width, height): (f64, f64)) -> f64 {
    if let Some(n) = value.as_f64() {
        return n;
    }
    if let Some(steps) = value.as_array() {
        let holds = |step: &&Value| {
            let to = &step["upTo"];
            to.is_null() || (width <= num_or(&to["width"], 0.) && height <= num_or(&to["height"], 0.))
        };
        return steps.iter().find(holds).or(steps.last()).map_or(0., |step| num_or(&step["mm"], 0.));
    }
    let of = if value["of"] == "height" { height } else { width };
    let least = num_or(&value["min"], f64::NEG_INFINITY);
    (num_or(&value["ratio"], 0.) * of).max(least).min(num_or(&value["max"], f64::INFINITY))
}

/// Consecutive pages on one paper.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    pages: usize,
    leaf: f64,
}

/// Millimetres of a leaf: the grams of a square metre by its bulk.
fn leaf(book: &Value, own: Option<&Paper>) -> f64 {
    let papers = &DATA["papers"];
    let named = own.and_then(|paper| paper.stock.as_deref());
    // A page that names a paper takes nothing from that of the book.
    let book = if named.is_some() { &Value::Null } else { book };
    let stock = named.or_else(|| book["type"].as_str()).unwrap_or_default();
    let stock = papers.get(stock).unwrap_or(&papers["uncoated"]);
    let value = |own: Option<f64>, key: &str, least: f64, most: f64| {
        let own = own.or_else(|| book[key].as_f64()).filter(|n| *n > 0.);
        own.map_or_else(|| num_or(&stock[key], 1.), |n| n.clamp(least, most))
    };
    let grams = value(own.and_then(|paper| paper.grammage), "grammage", 20., 2500.);
    grams * value(own.and_then(|paper| paper.bulk), "bulk", 0.5, 3.) / 1000.
}

fn runs(pages: &[Option<Arc<Paper>>], book: &Value) -> Vec<Run> {
    let mut out: Vec<(Run, &Option<Arc<Paper>>)> = Vec::new();
    for paper in pages {
        match out.last_mut() {
            Some((run, last)) if *last == paper => run.pages += 1,
            _ => out.push((Run { pages: 1, leaf: leaf(book, paper.as_deref()) }, paper)),
        }
    }
    out.into_iter().map(|(run, _)| run).collect()
}

/// Each leaf has the paper of its first page, and the blank ones that of
/// the end.
fn thickness(runs: &[Run], blanks: usize) -> f64 {
    let mut start = 0;
    let mut out = 0.;
    for (i, run) in runs.iter().enumerate() {
        let end = start + run.pages + if i + 1 == runs.len() { blanks } else { 0 };
        out += (end.div_ceil(2) - start.div_ceil(2)) as f64 * run.leaf;
        start = end;
    }
    out
}

fn spine(profile: &Value, runs: &[Run], allowance: f64, own: Option<f64>) -> Spine {
    let count: usize = runs.iter().map(|run| run.pages).sum();
    let unit = profile["signature"].as_f64().filter(|n| *n >= 1.).map_or(2, |n| n as usize);
    let pages = count.next_multiple_of(unit);
    let blanks = pages - count;
    let steps = list(&profile["spineTable"]);
    let (block, calculated, source) = if let Some(caliper) = profile["pageCaliper"].as_f64() {
        let block = pages as f64 * caliper;
        (block, block + allowance, SpineSource::PageCaliper)
    } else {
        let block = thickness(runs, blanks);
        let step = steps.iter().find(|step| pages as f64 <= num_or(&step["upToPages"], 0.)).or(steps.last());
        match step {
            Some(step) => (block, num_or(&step["mm"], 0.), SpineSource::SpineTable),
            None => (block, block + allowance, SpineSource::Paper),
        }
    };
    let source = if profile["spineEstimated"] == true { SpineSource::Estimate } else { source };
    let (used, source) = own.map_or((calculated, source), |own| (own, SpineSource::Override));
    Spine { pages, blanks, block, calculated, used, source, case: None }
}

/// What of a book the printer does not accept.
fn accepts(profile: &Value, (width, height): (f64, f64), spine: f64, out: &mut Vec<Notice>) {
    let a = &profile["accepts"];
    for (measure, value, limit, side) in [
        ("trimWidth", width, &a["trim"]["min"]["width"], "min"),
        ("trimHeight", height, &a["trim"]["min"]["height"], "min"),
        ("trimWidth", width, &a["trim"]["max"]["width"], "max"),
        ("trimHeight", height, &a["trim"]["max"]["height"], "max"),
        ("spine", spine, &a["spine"]["min"], "min"),
        ("spine", spine, &a["spine"]["max"], "max"),
    ] {
        let Some(limit) = limit.as_f64() else { continue };
        if if side == "min" { value < limit } else { value > limit } {
            out.push(Notice::new(
                "profileOutOfRange",
                json!({"profile":profile["id"], "measure":measure, "value":value, "limit":limit, "side":side}),
            ));
        }
    }
}

/// The profile that a version names: its own, one of the book or one of
/// the built-in ones.
fn profile<'a>(binding: &'a Value, library: &'a Value) -> Option<&'a Value> {
    let Some(name) = binding.as_str() else { return Some(binding).filter(|binding| binding.is_object()) };
    list(library).iter().chain(list(&DATA["profiles"])).find(|profile| profile["id"] == name)
}

fn is_case(profile: &Value) -> bool {
    matches!(profile["style"].as_str(), Some("caseFlat" | "caseRound"))
}

/// The sheets of a version, or what stops them.
pub(super) fn sheets(
    doc: &Document,
    version: &Value,
    trim: (f64, f64),
    pages: &[Option<Arc<Paper>>],
    rtl: bool,
) -> Result<Sheets, Vec<Notice>> {
    let config = doc.config();
    let Some(profile) = profile(&version["binding"], &config["production"]["bindings"]) else {
        let name = version["binding"].as_str().unwrap_or("undefined");
        return Err(vec![Notice::new("bindingProfileMissing", json!({"profile": name}))]);
    };
    let m = Measures::new(profile, trim, &version["overrides"]);
    let own = version["spineOverride"].as_f64();
    let mut spine = spine(profile, &runs(pages, &config["folio"]["paper"]), m.get("spineAllowance"), own);
    let mut notices = Vec::new();
    match spine.source {
        SpineSource::Override => {
            notices.push(Notice::new("spineOverridden", json!({"calculated":spine.calculated, "used":spine.used})))
        }
        SpineSource::Estimate => {
            notices.push(Notice::new("spineEstimated", json!({"profile":profile["id"], "spine":spine.calculated})))
        }
        _ => (),
    }
    if spine.blanks > 0 {
        notices.push(Notice::new("signatureBlanks", json!({"blanks": spine.blanks})));
    }
    accepts(profile, trim, spine.used, &mut notices);
    let count = &profile["accepts"]["pages"];
    for side in ["min", "max"] {
        let Some(limit) = count[side].as_f64() else { continue };
        let pages = spine.pages as f64;
        if if side == "min" { pages < limit } else { pages > limit } {
            let data = json!({"profile":profile["id"], "pages":spine.pages, "limit":limit, "side":side});
            notices.push(Notice::new("pagesOutOfRange", data));
        }
    }
    let case = is_case(profile);
    if case {
        // A table gives the finished spine, with its boards.
        let tabled = !list(&profile["spineTable"]).is_empty() && own.is_none();
        let round = if profile["style"] == "caseRound" { m.get("roundSpineAllowance") } else { 0. };
        let boards = 2. * m.get("board") + m.get("caseSpineAllowance") + round;
        spine.case = Some(if tabled { spine.used } else { spine.used + boards });
    }
    let lettered = spine.case.unwrap_or(spine.used);
    let rule = |key: &str| version["spineText"][key].as_f64().or_else(|| profile["spineText"][key].as_f64());
    let least = rule("minSpine").unwrap_or(6.);
    if lettered < least {
        notices.push(Notice::new("spineTooThinForText", json!({"spine":lettered, "minSpine":least})));
    } else if let Some(least) = rule("minPages").filter(|least| (spine.pages as f64) < *least) {
        notices.push(Notice::new("spineTextTooFewPages", json!({"pages":spine.pages, "minPages":least})));
    }
    let mut number = None;
    if let Some(raw) = version["isbn"].as_str().filter(|raw| !raw.is_empty()) {
        match isbn::isbn13(raw) {
            Ok(digits) => number = Some(digits),
            Err(error) => notices.push(Notice::new("isbnInvalid", json!({"isbn":raw, "error":error.name()}))),
        }
    }
    let side = |sheet: Sheet| if rtl { sheet.mirrored() } else { sheet };
    let flaps = super::read::is(&version["flaps"]);
    let (cover, jacket, endpapers) = match spine.case {
        None => (Sheet::softcover(trim, spine.used, &m, flaps), None, None),
        Some(back) => (
            Sheet::case(trim, back, &m),
            flaps.then(|| side(Sheet::jacket(trim, back, &m))),
            Some([true, false].map(|front| Sheet::endpaper(trim, &m, front, rtl))),
        ),
    };
    Ok(Sheets {
        version: version["id"].as_str().unwrap_or_default().to_owned(),
        profile: profile.clone(),
        spine,
        cover: side(cover),
        jacket,
        endpapers,
        isbn: number,
        notices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_follow_the_page() {
        let steps = json!([{"upTo": {"width": 150, "height": 230}, "mm": 2}, {"mm": 3}]);
        assert_eq!((length(&steps, (150., 230.)), length(&steps, (151., 230.))), (2., 3.));
        assert_eq!(length(&json!({"ratio": 0.5, "min": 80}), (150., 230.)), 80.);
        assert_eq!(length(&json!({"ratio": 0.5, "of": "height"}), (150., 230.)), 115.);
    }

    #[test]
    fn a_leaf_has_the_paper_of_its_first_page() {
        let run = |pages, leaf| Run { pages, leaf };
        assert_eq!(thickness(&[run(3, 1.), run(5, 10.)], 0), 22.);
        assert_eq!(thickness(&[run(3, 1.)], 13), 8.);
        let thick = Some(Arc::new(Paper { grammage: Some(200.), ..Paper::default() }));
        let book = json!({"type": "bookWove"});
        assert_eq!(runs(&[None, None, thick], &book), [run(2, 0.128), run(1, 0.32)]);
    }

    #[test]
    fn a_table_gives_the_finished_spine() {
        let profile = json!({"signature": 4, "spineTable": [{"upToPages": 24, "mm": 6}, {"upToPages": 84, "mm": 8}]});
        let spine = |pages, own| super::spine(&profile, &[Run { pages, leaf: 0.1 }], 1., own);
        assert_eq!((spine(23, None).used, spine(25, None).used, spine(900, None).used), (6., 8., 8.));
        assert_eq!((spine(23, Some(9.)).source, spine(23, None).blanks), (SpineSource::Override, 1));
    }
}
