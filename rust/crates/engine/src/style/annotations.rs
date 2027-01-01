//! Notes folded into the line and the brackets of book titles, from the
//! East Asian settings of the document.
use super::{CharacterStyle, Color, TextLength, array, defaults, length_px, pixels};
use crate::markup::Attributes;
use serde_json::Value;
use std::{borrow::Cow, sync::Arc};

/// Attributes that keep a passage together through the marks inside it.
/// An author cannot write these names.
pub(crate) const FOLD: &str = "postext/note";
pub(crate) const FOLD_OPEN: &str = "postext/note-open";
pub(crate) const FOLD_CLOSE: &str = "postext/note-close";
pub(crate) const BOOK: &str = "postext/title";
pub(crate) const KUNTEN: &str = "postext/kunten";
pub(crate) const KAERI: &str = "postext/kunten-kaeri";
pub(crate) const OKURI: &str = "postext/kunten-okuri";
pub(crate) const TATE: &str = "postext/kunten-tate";

/// Resolved reference destinations supplied to an unplaced paragraph.
pub(crate) const RESOLVED_FACE: &str = "postext/face";
pub(crate) const CALL_POSITION: &str = "postext/call-position";
pub(crate) const RUBY_ID: &str = "postext/ruby-id";
pub(crate) const READING_FONT: &str = "postext/reading-font";
pub(crate) const READING_INK: &str = "postext/reading-ink";
pub(crate) const INSERTED: &str = "postext/inserted";
pub(crate) const REF_ANCHOR: &str = "postext/ref-anchor";
pub(crate) const REF_PAGE: &str = "postext/ref-page";
/// Whether a reading, call or label is raised or lowered (`sup` or `sub`).
pub(crate) const SCRIPT: &str = "postext/script";
/// A highlight and the style it names.
pub(crate) const MARK: &str = "postext/mark";
pub(crate) const MARK_STYLE: &str = "postext/mark-style";
/// Shape, fill and side of the emphasis marks.
pub(crate) const DOTS: &str = "postext/dots";
/// Words whose italics are not those of the manuscript.
pub(crate) const SLANTED: &str = "postext/slanted";
/// Position, shape and side of a line beside the text.
pub(crate) const SIDE: &str = "postext/side";
pub(crate) const NAME: &str = "postext/name";
/// Direction of a passage that is ordered on its own, and where it opens.
pub(crate) const ISOLATE: &str = "postext/isolate";

const PASSAGES: [&str; 14] =
    [FOLD, FOLD_OPEN, FOLD_CLOSE, BOOK, KUNTEN, KAERI, OKURI, TATE, MARK, MARK_STYLE, DOTS, SIDE, NAME, ISOLATE];

type Brackets = (Arc<str>, Arc<str>);

/// The attributes that reach the text inside another mark.
pub(crate) fn inherited(outer: &Attributes) -> Attributes {
    if outer.is_empty() {
        return Attributes::new();
    }
    PASSAGES.iter().filter_map(|&k| Some((k.to_owned(), outer.get(k)?.clone()))).collect()
}

/// Gives `to` the passages that `from` belongs to, in place of its own.
pub(crate) fn carry(from: &Attributes, to: &mut Attributes) {
    to.retain(|key, _| !PASSAGES.contains(&key.as_str()));
    to.extend(inherited(from));
}

/// Adds to the attributes of a mark at `at` those of the passages that
/// contain it, and its own when it is one of them. A title keeps the titles
/// around it. A note or a kanbun mark takes the place of the outer one.
pub(crate) fn enclose(name: &str, at: usize, outer: &Attributes, own: &mut Attributes) {
    let mut passages = inherited(outer);
    let mut replace = |id: &str, parts: &[(&str, &str)]| {
        for &(key, kept) in parts {
            passages.remove(kept);
            if let Some(v) = own.get(key).cloned() {
                passages.insert(kept.into(), v);
            }
        }
        passages.insert(id.into(), at.to_string());
    };
    match name {
        "warichu" => replace(FOLD, &[("open", FOLD_OPEN), ("close", FOLD_CLOSE)]),
        "kunten" => replace(KUNTEN, &[("kaeri", KAERI), ("okuri", OKURI), ("tate", TATE)]),
        "book" => {
            let outer = passages.remove(BOOK).map_or(String::new(), |ids| ids + "/");
            passages.insert(BOOK.into(), format!("{outer}{at}"));
        }
        "mark" => replace(MARK, &[("style", MARK_STYLE)]),
        "name" => replace(NAME, &[]),
        "ltr" | "rtl" => {
            passages.insert(ISOLATE.into(), format!("{name}/{at}"));
        }
        "dots" | "sideline" => {
            let field = |key: &str| own.get(key).map_or("", String::as_str);
            let side = own.get("pos").or(own.get("position")).map_or("", String::as_str);
            let (key, value) = if name == "dots" {
                (DOTS, format!("{}/{}/{side}", field("style"), field("fill")))
            } else {
                (SIDE, format!("{at}/{}/{side}", field("style")))
            };
            passages.insert(key.into(), value);
        }
        _ => (),
    }
    own.extend(passages);
}

/// The East Asian settings of the author without the values of annotations
/// that mean nothing. Their defaults return to `full`, where the region of
/// the document can still replace them.
pub(super) fn known<'a>(authored: &'a Value, full: &mut Value) -> Cow<'a, Value> {
    fn mark(v: &Value) -> bool {
        matches!(v.as_str(), Some("brackets" | "wavy" | "none"))
    }
    fn pairs(v: &Value) -> bool {
        let pair = |p: &Value| p["open"].is_string() && p["close"].is_string();
        v.as_array().is_some_and(|list| !list.is_empty() && list.iter().all(pair))
    }
    fn size(v: &Value) -> bool {
        v["value"].as_f64().is_some_and(|n| n > 0. && length_px(n, v["unit"].as_str().unwrap_or(""), 72., 1.).is_ok())
    }
    type Rule = (&'static [&'static str], fn(&Value) -> bool);
    fn width(v: &Value) -> bool {
        matches!(v.as_str(), Some("fullwidth" | "kaiming" | "lineEndHalf" | "halfwidth"))
    }
    fn hanging(v: &Value) -> bool {
        matches!(v.as_str(), Some("none" | "allow" | "force"))
    }
    fn space(v: &Value) -> bool {
        v["value"].as_f64().is_some_and(|n| n >= 0.) && v["unit"].is_string()
    }
    let rules: [Rule; 13] = [
        (&["punctuationWidth"], width),
        (&["hangingPunctuation"], hanging),
        (&["latinSpacing"], space),
        (&["bookTitleMark"], mark),
        (&["bookTitleBrackets"], pairs),
        (&["ruby"], Value::is_object),
        (&["warichu"], Value::is_object),
        (&["kunten"], Value::is_object),
        (&["ruby", "fontSize"], size),
        (&["warichu", "fontSize"], size),
        (&["warichu", "open"], Value::is_string),
        (&["warichu", "close"], Value::is_string),
        (&["kunten", "fontSize"], size),
    ];
    let mut kept = Cow::Borrowed(authored);
    for (path, valid) in rules {
        let (key, outer) = path.split_last().unwrap();
        if outer.iter().fold(authored, |v, k| &v[k]).get(key).is_none_or(valid) {
            continue;
        }
        let preset = path.iter().fold(&defaults()["cjk"], |v, k| &v[k]).clone();
        outer.iter().fold(&mut *full, |v, k| &mut v[k])[key] = preset;
        if let Some(fields) = outer.iter().fold(kept.to_mut(), |v, k| &mut v[k]).as_object_mut() {
            fields.shift_remove(*key);
        }
    }
    kept
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Annotations {
    /// Type of a folded note, relative to the text around it.
    pub fold: CharacterStyle,
    /// Brackets of a note that does not name its own.
    pub enclose: Brackets,
    /// Letters of a note kept together on a line.
    pub least: usize,
    /// Brackets of a title, then of a title within one. Empty when the
    /// title is marked in another way.
    pub titles: Vec<Brackets>,
    /// A line marks the titles. They keep their characters together at the
    /// end of a line as titles between brackets do.
    pub lined: bool,
    /// Emphasized East Asian characters stand upright, with dots.
    pub dotted: bool,
    /// Highlighter styles and marks beside characters.
    pub marks: super::highlight::Marks,
}

impl Annotations {
    pub(super) fn read(cjk: &Value, highlights: &Value, links: bool, dpi: f64) -> Self {
        let note = &cjk["warichu"];
        let size = pixels(&note["fontSize"], dpi, 1.).ok().filter(|v| note["fontSize"].is_object() && *v > 0.);
        let size = size.map_or(TextLength::Em(0.5), |v| match note["fontSize"]["unit"].as_str() {
            Some("em" | "rem") => TextLength::Em(v),
            _ => TextLength::Pixels(v),
        });
        let color = [&note["color"], &cjk["annotationColor"]];
        let text = |v: &Value| Arc::from(v.as_str().unwrap_or_default());
        let least = &note["minChars"];
        let least =
            least.as_f64().or_else(|| least.as_str()?.trim().parse().ok()).filter(|n| n.is_finite() && *n >= 1.);
        let mark = cjk["bookTitleMark"].as_str().unwrap_or("brackets");
        let brackets = mark == "brackets";
        let titles = array(if brackets { &cjk["bookTitleBrackets"] } else { &Value::Null });
        Self {
            fold: CharacterStyle {
                color: color.into_iter().find_map(|v| v["hex"].as_str().and_then(Color::from_hex)),
                ..CharacterStyle::sized(size)
            },
            enclose: (text(&note["open"]), text(&note["close"])),
            least: least.map_or(2, |n| n.floor() as usize),
            titles: titles.iter().map(|v| (text(&v["open"]), text(&v["close"]))).collect(),
            lined: mark == "wavy",
            dotted: cjk["emphasis"] == "dots",
            marks: super::highlight::Marks::read(cjk, highlights, links, dpi),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn attrs(list: &[(&str, &str)]) -> Attributes {
        list.iter().map(|&(k, v)| (k.to_owned(), v.to_owned())).collect()
    }

    #[test]
    fn a_note_replaces_the_outer_note_and_a_title_joins_the_outer_title() {
        let mut outer = attrs(&[("open", "["), ("close", "]"), ("id", "a")]);
        enclose("warichu", 1, &Attributes::new(), &mut outer);
        let mut note = Attributes::new();
        enclose("warichu", 5, &outer, &mut note);
        assert_eq!(note, attrs(&[(FOLD, "5")]));
        let mut title = Attributes::new();
        enclose("book", 6, &outer, &mut title);
        let mut second = Attributes::new();
        enclose("book", 9, &title, &mut second);
        assert_eq!(second[BOOK], "6/9");
        assert_eq!(second[FOLD_OPEN], "[");
        assert!(!second.contains_key("id"));
    }

    #[test]
    fn meaningless_settings_return_to_their_defaults() {
        let authored = json!({"region":"japan","bookTitleMark":"stars","bookTitleBrackets":[],
            "warichu":{"open":3,"fontSize":{"value":-1,"unit":"pt"},"minChars":4},"kunten":null});
        let mut full = json!({"cjk":defaults()["cjk"].clone()});
        for (key, value) in authored.as_object().unwrap() {
            full["cjk"][key] = value.clone();
        }
        let kept = known(&authored, &mut full["cjk"]);
        assert_eq!(*kept, json!({"region":"japan","warichu":{"minChars":4}}));
        assert_eq!(full["cjk"]["bookTitleMark"], defaults()["cjk"]["bookTitleMark"]);
        assert_eq!(full["cjk"]["kunten"], defaults()["cjk"]["kunten"]);
        let right = json!({"bookTitleMark":"wavy"});
        assert!(matches!(known(&right, &mut full["cjk"]), Cow::Borrowed(_)));
    }
}
