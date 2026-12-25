//! The faces that a run could not set, for `--strict` and for `--json`.
//! Metadata of the font cache never registers a font or changes a line.
use super::{Args, Report};
use postext::engine::Snapshot;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Problem {
    /// No font has the family.
    Family,
    /// The family has another weight or slant.
    Face,
}

/// A face that the text asks for and another one sets.
pub(super) struct Request {
    pub page: usize,
    pub problem: Problem,
    pub family: Arc<str>,
    pub cut: (u16, bool),
    pub record: Value,
}

fn hint(args: &Args) -> &'static str {
    if args.flag("system-fonts") {
        "add it with --font-dir"
    } else if cfg!(windows) {
        "add it with --font-dir, or read the installed fonts with --system-fonts (a font installed with right-click › \
         Install is in --font-dir \"%LOCALAPPDATA%\\Microsoft\\Windows\\Fonts\")"
    } else {
        "add it with --font-dir, or read the installed fonts with --system-fonts"
    }
}

fn cut(weight: &Value, style: &Value) -> String {
    let weight = weight.to_string();
    if style == "italic" { format!("{weight} italic") } else { weight }
}

impl Report {
    pub(super) fn fallback(&mut self, record: Value) {
        let fonts = &mut self.data["fonts"];
        if record["expected"] == false {
            fonts["unexpected"] = (fonts["unexpected"].as_u64().unwrap_or_default() + 1).into();
        }
        fonts["fallbacks"].as_array_mut().unwrap().push(record);
    }

    /// Warns of a family that no font has.
    pub(super) fn missing(&mut self, args: &Args, family: &str, resolved: &str, more: &Value) {
        let place =
            if args.get("offline") == Some("false") { " nor on Google Fonts or Fontsource" } else { " (offline)" };
        let message =
            format!("font family \"{family}\" is not in the book{place}; set in {resolved} instead ({})", hint(args));
        let mut warning = json!({"kind":"missingFont","severity":"warning","message":message,
            "data":{"family":family,"resolved":{"family":resolved,"source":"fallback"}}});
        for key in ["at", "page"] {
            if let Some(place) = more.get(key).filter(|place| !place.is_null()) {
                warning[key] = place.clone();
            }
        }
        if let Some(requested) = more.get("requested") {
            warning["data"]["requested"] = requested.clone();
        }
        self.warn(warning);
    }

    /// Warns of the families that are missing where no line says it, such as
    /// the lettering of a comic.
    pub(super) fn absent(&mut self, view: &Snapshot, args: &Args) {
        let mut told: BTreeSet<String> = self.data["warnings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|w| Some(w["data"]["family"].as_str()?.to_lowercase()))
            .collect();
        let of = |d: &postext::engine::Diagnostic| Some(d.details.as_ref()?.get("family")?.as_str()?.to_owned());
        let body = &view.styles().body.text.family;
        for family in view.diagnostics().iter().filter(|d| is_absence(d.code)).filter_map(of) {
            if told.insert(family.to_lowercase()) {
                self.missing(args, &family, body, &Value::Null);
            }
        }
    }

    pub(super) fn requests(&mut self, args: &Args, mut requests: Vec<Request>, list: bool) {
        let cache = crate::fonts::cache(args);
        let mut catalog = BTreeMap::<String, BTreeSet<postext::Cut>>::new();
        let mut seen = BTreeSet::new();
        // Keep the first use even when a running element precedes the
        // first body paragraph to request the same cut.
        requests.sort_by_key(|r| r.page);
        requests.retain(|r| seen.insert((r.family.to_lowercase(), r.cut)));
        let mut absent: Vec<(Arc<str>, Value)> = vec![];
        for Request { problem, family, cut: (weight, italic), record, .. } in requests {
            let name = family.to_lowercase();
            let mut out = json!({"kind":"faceSubstituted","expected":true});
            if problem == Problem::Family {
                out = json!({"kind":"missingFamily","expected":false});
                let first = absent.iter().position(|(known, _)| known.eq_ignore_ascii_case(&family));
                let first = first.unwrap_or_else(|| {
                    let mut found = record.clone();
                    found["requested"] = json!([]);
                    absent.push((family.clone(), found));
                    absent.len() - 1
                });
                absent[first].1["requested"].as_array_mut().unwrap().push(record["requested"].clone());
            } else if cache.as_ref().is_some_and(|cache| {
                catalog
                    .entry(name)
                    .or_insert_with_key(|name| cache.family(name).map(|f| f.cuts()).unwrap_or_default())
                    .contains(&(weight, italic))
            }) {
                out = json!({"kind":"faceNotLoaded","expected":false});
                let (asked, used) = (&record["requested"], &record["resolved"]);
                let message = format!(
                    "{family} {}: the family ships this face but it is not loaded (offline with no cached file, a \
                     failed download or a font folder without it); the text is set in its {} instead, and lines may \
                     break otherwise than where the face is there",
                    cut(&asked["weight"], &asked["style"]),
                    cut(&used["weight"], &used["style"])
                );
                let mut warning = json!({"kind":"fontFallback","severity":"warning","message":message,
                    "page":record["page"],"data":{"requested":asked,"resolved":used}});
                if let Some(at) = record.get("at") {
                    warning["at"] = at.clone();
                }
                self.warn(warning);
            }
            if list {
                out.as_object_mut()
                    .unwrap()
                    .extend(record.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())));
                self.fallback(out);
            }
        }
        for (family, record) in absent {
            let resolved = record["resolved"]["family"].as_str().unwrap_or_default().to_owned();
            self.missing(args, &family, &resolved, &record);
        }
    }
}

/// Whether a diagnostic says that a family is missing.
pub(super) fn is_absence(code: &str) -> bool {
    matches!(code, "font-substitution" | "running-font")
}
