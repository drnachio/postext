use super::AnswerPolicy;
use crate::{
    language::{
        collate::{Collator, Han},
        tag,
    },
    markup::EditionScope,
    style::{dim, rtl},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// Effective digital settings, shared between a session and its exports.
#[derive(Clone, Debug)]
pub struct DigitalSettings {
    /// Allow answering in a digital edition.
    pub interactive: bool,
    /// Retain the reader's own responses.
    pub persist: bool,
    /// Client-side evaluation mode.
    pub check: String,
    /// Whether a published edition carries the answer key.
    pub answers: AnswerPolicy,
    /// Passing score in percent. Zero means no threshold.
    pub passing_score: f64,
    /// Student or teacher edition.
    pub teacher: bool,
    locale: String,
    styles: Vec<Value>,
    limits: Value,
    main: String,
}
pub(crate) fn words(locale: &str) -> &'static Value {
    static TABLE: OnceLock<Value> = OnceLock::new();
    let data = TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/course/labels.json")).expect("built-in exercise words")
    });
    let locale = locale.to_ascii_lowercase();
    let mut parts = locale.split(['-', '_']);
    let lang = match parts.next().unwrap_or("en") {
        "bs" | "sh" => "sr-latn",
        "sr" if parts.any(|p| p == "latn") => "sr-latn",
        "no" => "nb",
        tag => tag,
    };
    data.get(lang).unwrap_or(&data["en"])
}
fn styles(cfg: &Value) -> Vec<Value> {
    let Some(list) = cfg["exerciseStyles"].as_array().filter(|v| !v.is_empty()) else {
        return vec![json!({"id":"exercise"})];
    };
    let by_id: BTreeMap<_, _> = list.iter().filter_map(|s| Some((s["id"].as_str()?, s))).collect();
    let mut resolved = vec![];
    for style in list {
        let Some(id) = style["id"].as_str() else { continue };
        let mut chain = vec![style];
        let mut seen = BTreeSet::from([id]);
        while let Some(parent) = chain.last().and_then(|s| s["extends"].as_str()) {
            if !seen.insert(parent) {
                break;
            }
            let Some(&next) = by_id.get(parent) else {
                break;
            };
            chain.push(next);
        }
        let mut output = json!({});
        for v in chain.into_iter().rev() {
            if let Some(fields) = v.as_object() {
                for (k, field) in fields {
                    if let (Some(a), Some(b)) = (output.get_mut(k).and_then(Value::as_object_mut), field.as_object()) {
                        a.extend(b.clone());
                    } else {
                        output[k] = field.clone();
                    }
                }
            }
        }
        resolved.push(output);
    }
    if resolved.is_empty() {
        resolved.push(json!({"id":"exercise"}));
    }
    resolved
}
/// The places of the words of a bank in the alphabetical order of a language.
pub(super) fn alphabetical(words: &[impl AsRef<str>], locale: &str) -> Vec<usize> {
    let tag = tag::normalized(locale);
    let parts = tag::parts(&tag);
    let traditional = parts.script == "hant" || parts.script.is_empty() && matches!(parts.region, "tw" | "hk" | "mo");
    let han = (parts.language == "zh").then_some(if traditional { Han::Strokes } else { Han::Pinyin });
    let collator = Collator::new(&tag, han);
    let mut order: Vec<_> = (0..words.len()).collect();
    order.sort_by_cached_key(|&i| collator.key(words[i].as_ref()));
    order
}
pub(super) fn color<'a>(v: &'a Value, fallback: &'a str) -> &'a str {
    v["hex"].as_str().or_else(|| v.as_str()).unwrap_or(fallback)
}
fn main_color(cfg: &Value) -> &str {
    let palette = cfg["colorPalette"].as_array();
    let main = palette.and_then(|colors| colors.iter().find(|c| c["id"] == "main-color"));
    main.map_or("#295AA3", |p| color(&p["value"], "#295AA3"))
}
/// An exercise style and the main colour, in the settings of a part or a
/// section, which can have colours of their own.
pub(crate) fn dressed(cfg: &Value, id: &str) -> (Value, String) {
    let mut all = styles(cfg);
    let at = all.iter().position(|s| s["id"] == id).unwrap_or(0);
    (all.swap_remove(at), main_color(cfg).into())
}
impl DigitalSettings {
    pub(crate) fn is_teacher(cfg: &Value) -> bool {
        let ex = &cfg["exercises"];
        ex["digital"]["keys"] != "omit"
            && (ex["edition"] == "teacher"
                || ex["edition"].is_null() && EditionScope::new(cfg).value("audience") == Some("teacher"))
    }

    pub(super) fn new(cfg: &Value, language: &str) -> Self {
        let ex = &cfg["exercises"];
        let d = &ex["digital"];
        let answers = if d["keys"] == "omit" { AnswerPolicy::Omit } else { AnswerPolicy::Include };
        let teacher = Self::is_teacher(cfg);
        Self {
            interactive: d["interactive"] != false,
            persist: d["persist"] != false,
            check: d["check"].as_str().unwrap_or("button").to_owned(),
            passing_score: d["passingScore"].as_f64().unwrap_or_default().clamp(0., 100.),
            teacher,
            answers,
            locale: language.to_owned(),
            styles: styles(cfg),
            limits: d.clone(),
            main: main_color(cfg).into(),
        }
    }
    pub(crate) fn style(&self, key: Option<&String>) -> &Value {
        self.styles.iter().find(|s| key.is_some_and(|k| s["id"] == *k)).unwrap_or(&self.styles[0])
    }
    /// Main colour of the publication.
    pub(crate) fn main(&self) -> &str {
        &self.main
    }
    pub(super) fn counters(&self) -> BTreeMap<&str, u8> {
        let mut out = BTreeMap::new();
        for v in &self.styles {
            let n = &v["number"];
            let name = n["counter"].as_str().unwrap_or("exercise");
            let level = match n["resetOn"].as_str() {
                Some("never") => 0,
                Some("h2") => 2,
                _ => 1,
            };
            let a = out.entry(name).or_insert(level);
            *a = (*a).max(level);
        }
        out
    }
    pub(super) fn truth(&self, s: &Value) -> [String; 2] {
        let w = &words(&self.locale)["exercise"]["trueFalse"];
        std::array::from_fn(|i| {
            s["trueFalse"]["labels"][i].as_str().or_else(|| w[i].as_str()).unwrap_or(["T", "F"][i]).into()
        })
    }
    /// Digital settings in the existing player interchange format.
    pub fn interchange(&self) -> Value {
        let mut v = json!({"words":words(&self.locale)["exercise"],"interactive":self.interactive,
            "persist":self.persist,"check":self.check,"styles":{}});
        if self.answers == AnswerPolicy::Omit {
            v["keys"] = json!("omit");
        }
        if self.passing_score > 0. {
            v["passingScore"] = json!(self.passing_score);
        }
        for s in &self.styles {
            let id = s["id"].as_str().unwrap_or("exercise");
            if v["styles"].get(id).is_some() {
                continue;
            }
            let d = &s["digital"];
            let marker = s["options"]["marker"].as_str().filter(|m| matches!(*m, "circle" | "box")).unwrap_or("none");
            let mut style = json!({"correct":color(&d["correctColor"],"#1e8e3e"),
                "wrong":color(&d["wrongColor"],"#c5221f"),"answer":color(&s["answers"]["color"],"#d6246e"),
                "marker":marker,"trueFalse":self.truth(s),"ink":color(&s["match"]["color"],&self.main)});
            let setting = |k: &str| d.get(k).unwrap_or(&self.limits[k]);
            let count = |k: &str| setting(k).as_f64().unwrap_or_default().floor().max(0.) as u64;
            let (checks, resets, reset) = (count("maxChecks"), count("maxResets"), setting("reset") != false);
            let show = setting("showSolution")
                .as_str()
                .filter(|x| matches!(*x, "afterCheck" | "never" | "noChecksLeft"))
                .unwrap_or("always");
            if checks > 0 || resets > 0 || !reset || show != "always" {
                style["limits"] = json!({"maxChecks":checks,"reset":reset,"maxResets":resets,"showSolution":show});
            }
            v["styles"][id] = style;
        }
        v
    }
}
pub(super) struct Settings<'a> {
    pub style: &'a Value,
    pub cfg: &'a Value,
    pub digits: crate::DigitSystem,
    pub locale: &'a str,
    pub teacher: bool,
    pub seed: i64,
    pub size: f64,
    pub line: f64,
    pub width: f64,
    pub vertical: bool,
}
impl Settings<'_> {
    pub fn measure(&self) -> f64 {
        let Some(name) = self.style["box"].as_str() else { return self.width };
        let Some(b) = self.cfg["calloutStyles"].as_array().and_then(|all| all.iter().find(|b| b["id"] == name)) else {
            return self.width;
        };
        let inset = |side: &str| dim(&b["padding"][side], 72., self.size, 0.);
        let border = if b["border"]["enabled"] == true { dim(&b["border"]["width"], 72., self.size, 0.) } else { 0. };
        (self.width - inset("left") - inset("right") - border * 2.).max(1.)
    }
    pub fn lang(&self) -> &str {
        self.locale.split(['-', '_']).next().unwrap_or("en")
    }
    pub fn rtl(&self) -> bool {
        rtl(self.locale)
    }
    pub fn local(&self, text: &str) -> String {
        let digits = self.cfg["digitSystem"].as_str().or_else(|| self.cfg["layout"]["digitSystem"].as_str());
        let offset = match digits {
            Some("ar" | "arab" | "arabic-indic") => 0x660,
            Some("fa" | "arabext" | "persian") => 0x6f0,
            Some(_) => return text.to_owned(),
            None => self.digits.zero() as u32,
        };
        if offset == '0' as u32 {
            return text.to_owned();
        }
        text.chars()
            .map(|c| if c.is_ascii_digit() { char::from_u32(offset + c as u32 - '0' as u32).unwrap() } else { c })
            .collect()
    }
    pub fn num(&self, n: usize) -> String {
        self.local(&n.to_string())
    }
    /// Mark after an option's letter where the style names none.
    pub fn suffix(&self) -> &'static str {
        match self.lang() {
            "zh" => ".",
            "ja" => "",
            _ => ")",
        }
    }
    pub fn label(&self, n: usize, bare: bool) -> String {
        let options = &self.style["options"];
        let default = match self.lang() {
            "zh" => "alpha-upper",
            "ja" => "katakana",
            "ar" => "abjad",
            _ => "alpha-lower",
        };
        let suffix = self.suffix();
        let style = options["labels"].as_str().unwrap_or(default);
        let name = match style {
            "none" => return String::new(),
            _ => self.local(&crate::layout::number((n + 1) as i64, style)),
        };
        if bare {
            name
        } else {
            format!(
                "{}{}{}",
                options["prefix"].as_str().unwrap_or(""),
                name,
                options["suffix"].as_str().unwrap_or(suffix)
            )
        }
    }
    pub fn pt(&self, value: &Value, fallback: f64) -> f64 {
        dim(value, 72., self.size, fallback).clamp(0.01, 100_000.)
    }
    pub fn comma(&self) -> &str {
        match self.lang() {
            "ja" | "zh" => "、",
            "ar" => "، ",
            _ => ", ",
        }
    }
}
