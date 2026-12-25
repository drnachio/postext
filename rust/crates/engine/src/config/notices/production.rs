//! The print editions of a book: its versions, bindings, papers and
//! collection. A part that does not read is left out by the cover, and is
//! named here with the reason.
use super::{Review, fields, items, words};
use serde_json::Value;

const MEASURES: &str = "spineAllowance bleed hingeScore flapWidth flapFoldInset board square joint turnIn \
    boardSetback caseSpineAllowance roundSpineAllowance jacketFoldAllowance jacketFlapWidth jacketBleed \
    endpaperGlueStrip endpaperBleed safeMargin designMargin spineSafe hingeClear";

fn number(value: &Value) -> bool {
    value.as_f64().is_some_and(|n| n.is_finite() && n >= 0.)
}

fn positive(value: &Value) -> bool {
    value.as_f64().is_some_and(|n| n.is_finite() && n > 0.)
}

fn boolean(value: &Value) -> bool {
    value.is_boolean()
}

fn text(value: &Value) -> bool {
    value.is_string()
}

/// The identifier of an entry, when it has one.
fn id(value: &Value) -> Option<&str> {
    value["id"].as_str().filter(|id| !id.is_empty())
}

/// A field that need not be there.
fn optional(value: &Value, key: &str, reads: impl Fn(&Value) -> bool) -> bool {
    value.get(key).is_none_or(reads)
}

fn all(value: &Value, reads: impl Fn(&Value) -> bool) -> bool {
    value.as_array().is_some_and(|list| list.iter().all(reads))
}

fn size(value: &Value) -> bool {
    number(&value["width"]) && number(&value["height"])
}

fn accepts(value: &Value) -> bool {
    let ends = |value: &Value, reads: fn(&Value) -> bool| {
        value.is_object() && optional(value, "min", reads) && optional(value, "max", reads)
    };
    value.is_object()
        && optional(value, "trim", |v| ends(v, size))
        && optional(value, "spine", |v| ends(v, number))
        && optional(value, "pages", |v| ends(v, number))
}

/// A measure: millimetres, steps by size, or a share of the page.
fn length(value: &Value) -> bool {
    let step = |s: &Value| number(&s["mm"]) && optional(s, "upTo", size);
    match value {
        Value::Array(list) => !list.is_empty() && list.iter().all(step),
        Value::Object(_) => {
            number(&value["ratio"])
                && optional(value, "min", number)
                && optional(value, "max", number)
                && optional(value, "of", |v| v == "width" || v == "height")
        }
        _ => number(value),
    }
}

fn listing(value: &Value) -> bool {
    text(&value["platform"])
        && optional(value, "bannedTerms", |v| all(v, text))
        && optional(value, "keywords", |v| {
            v.is_object() && optional(v, "max", positive) && optional(v, "maxBytes", positive)
        })
        && optional(value, "description", |v| {
            v.is_object() && optional(v, "maxChars", positive) && optional(v, "tags", |t| all(t, text))
        })
}

fn five_digits(value: &Value) -> bool {
    value.as_str().is_some_and(|s| s.len() == 5 && s.bytes().all(|b| b.is_ascii_digit()))
}

/// A board can be wider than its page, so its setback can be negative.
fn setback(key: &str, value: &Value) -> bool {
    key == "boardSetback" && value.is_number()
}

impl Review {
    pub(super) fn production(&mut self, settings: &Value) {
        let Some(book) = settings.get("production") else { return };
        if !book.is_object() {
            return self.bad("production", "badText", "");
        }
        self.keys(book, "production", "versions bindings papers collection");
        let versions = self.entries(book, "versions", Self::version);
        self.entries(book, "bindings", Self::binding);
        self.entries(book, "papers", Self::paper);
        let collection = book.get("collection").filter(|c| self.collection(c));
        for (i, version) in versions.into_iter().enumerate() {
            for key in ["isbn", "workIsbn"] {
                self.isbn(&version[key], format!("production.versions[{i}].{key}"));
            }
        }
        let Some(collection) = collection else { return };
        let whole = |e: &&Value| id(e).is_some() && text(&e["title"]) && optional(e, "resource", text);
        if let Some(volume) = collection["volume"].as_str().filter(|v| !v.is_empty())
            && !items(&collection["catalogue"]).map(|(_, e)| e).filter(whole).any(|e| e["id"] == volume)
        {
            self.bad("production.collection.volume", volume, "");
        }
        self.isbn(&collection["isbn"], "production.collection.isbn".into());
    }

    fn isbn(&mut self, value: &Value, path: String) {
        if let Some(written) = value.as_str().filter(|s| crate::isbn::isbn13(s).is_err()) {
            self.bad(path, written, "");
        }
    }

    /// The entries of a list that read, the first with each identifier.
    fn entries<'a>(&mut self, book: &'a Value, key: &str, read: fn(&mut Self, &Value, &str) -> bool) -> Vec<&'a Value> {
        let mut out: Vec<&Value> = Vec::new();
        if book.get(key).is_some_and(|list| !list.is_array()) {
            self.bad(format!("production.{key}"), "badText", "");
        }
        for (i, entry) in items(&book[key]) {
            let path = format!("production.{key}[{i}]");
            if !read(self, entry, &path) {
                continue;
            }
            if out.iter().any(|old| old["id"] == entry["id"]) {
                self.bad(path, "missingId", "");
            } else {
                out.push(entry);
            }
        }
        out
    }

    /// Tell a field that is there and does not read.
    fn field(&mut self, node: &Value, path: &str, key: &str, reason: &str, reads: impl Fn(&Value) -> bool) {
        if !optional(node, key, reads) {
            self.bad(format!("{path}.{key}"), reason, "");
        }
    }

    fn version(&mut self, version: &Value, path: &str) -> bool {
        if id(version).is_none() {
            self.bad(path, "missingId", "");
            return false;
        }
        let binding = &version["binding"];
        if binding.is_object() {
            if !self.binding(binding, &format!("{path}.binding")) {
                return false;
            }
        } else if binding.as_str().is_none_or(str::is_empty) {
            self.bad(format!("{path}.binding"), "missingId", "");
            return false;
        }
        for key in ["name", "isbn", "workIsbn"] {
            self.field(version, path, key, "badText", text);
        }
        self.field(version, path, "isbnAddOn", "badText", five_digits);
        self.field(version, path, "flaps", "badText", boolean);
        self.field(version, path, "caseMaterial", "badText", |v| v == "printed" || v == "cloth");
        self.field(version, path, "spineOverride", "badNumber", positive);
        self.field(version, path, "barcodeBy", "badText", |v| v == "book" || v == "printer");
        self.measures(version, path, "overrides", number);
        let spine = &version["spineText"];
        if spine.is_object() {
            let path = format!("{path}.spineText");
            self.field(spine, &path, "direction", "badText", |v| v == "bottomToTop" || v == "topToBottom");
            self.field(spine, &path, "minSpine", "badNumber", number);
            self.field(spine, &path, "minPages", "badNumber", number);
        } else {
            self.field(version, path, "spineText", "badText", |_| false);
        }
        true
    }

    fn measures(&mut self, node: &Value, path: &str, key: &str, reads: fn(&Value) -> bool) {
        for (name, value) in fields(&node[key]) {
            let known = words(MEASURES).any(|word| word == name);
            if !known || !(reads(value) || setback(name, value)) {
                self.bad(format!("{path}.{key}.{name}"), if known { "badNumber" } else { "badMeasure" }, "");
            }
        }
        self.field(node, path, key, "badMeasure", Value::is_object);
    }

    fn binding(&mut self, binding: &Value, path: &str) -> bool {
        let style = binding["style"].as_str();
        if id(binding).is_none() {
            self.bad(path, "missingId", "");
            return false;
        }
        if !style.is_some_and(|s| matches!(s, "perfect" | "sewnSoftcover" | "caseFlat" | "caseRound")) {
            self.bad(path, "unknownStyle", "");
            return false;
        }
        self.field(binding, path, "name", "badText", text);
        self.field(binding, path, "printer", "badText", text);
        let mut check = |key, reads: &dyn Fn(&Value) -> bool| self.field(binding, path, key, "badNumber", reads);
        check("accepts", &accepts);
        check("signature", &positive);
        check("pageCaliper", &positive);
        check("spineTable", &|v| all(v, |t| number(&t["upToPages"]) && number(&t["mm"])));
        check("barcodeBox", &|v| ["width", "height", "fromSpine", "fromFoot"].iter().all(|key| number(&v[*key])));
        check("listing", &listing);
        check("spineText", &|v| v.is_object() && optional(v, "minPages", number) && optional(v, "minSpine", number));
        self.measures(binding, path, "measures", length);
        true
    }

    fn paper(&mut self, paper: &Value, path: &str) -> bool {
        if id(paper).is_none() {
            self.bad(path, "missingId", "");
            return false;
        }
        let sizes = ["grammage", "bulk"];
        for key in sizes {
            self.field(paper, path, key, "badNumber", positive);
        }
        let plain = |v: &Value| v.is_string() || v.is_number() || v.is_boolean();
        for (key, _) in fields(paper).filter(|(key, v)| !plain(v) && !sizes.contains(&key.as_str())) {
            self.bad(format!("{path}.{key}"), "badText", "");
        }
        for key in ["name", "supplier", "commercialName"] {
            self.field(paper, path, key, "badText", |v| text(v) || !plain(v));
        }
        true
    }

    fn collection(&mut self, collection: &Value) -> bool {
        let path = "production.collection";
        if !text(&collection["name"]) {
            self.bad(path, "badText", "");
            return false;
        }
        self.field(collection, path, "isbn", "badText", text);
        for (i, entry) in items(&collection["catalogue"]) {
            if id(entry).is_none() || !text(&entry["title"]) || !optional(entry, "resource", text) {
                self.bad(format!("{path}.catalogue[{i}]"), "badText", "");
            }
        }
        self.field(collection, path, "catalogue", "badText", Value::is_array);
        self.field(collection, path, "volume", "badText", |v| v.as_str().is_some_and(|s| !s.is_empty()));
        true
    }
}
