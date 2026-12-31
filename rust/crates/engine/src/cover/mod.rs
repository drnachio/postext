//! The cover of a printed book. A version of the book names a binding, and
//! its pages give the spine. From them come the flat sheets of the cover,
//! the jacket and the endpapers, and each one is a document of a single
//! page with the design of the book.
mod binding;
mod design;
mod guides;
mod isbn;
mod listing;
mod mirror;
mod page;
mod read;
pub(crate) mod shape;
mod sheet;
mod text;

use crate::{Document, Error, Paper, Rect, Result, Snapshot};
use read::{is, list};
use serde_json::{Value, json};
use std::fmt;
use std::sync::Arc;

pub use binding::{Sheets, Spine, SpineSource};
pub use guides::{Guide, GuideShape};
pub use isbn::{IsbnError, isbn13};
pub use sheet::{Crease, Panel, Sheet, SheetForm, Zone};

/// Something to check in a cover, under its name in 1.x.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// What it is about, for instance `spineOverridden`.
    pub kind: &'static str,
    /// Its figures and names.
    pub data: Value,
}

impl Notice {
    fn new(kind: &'static str, data: Value) -> Self {
        Self { kind, data }
    }
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(data) = self.data.as_object().filter(|data| !data.is_empty()) else { return f.write_str(self.kind) };
        for (i, (key, value)) in data.iter().enumerate() {
            let comma = if i > 0 { ", " } else { "" };
            match value {
                Value::String(text) => write!(f, "{comma}{key} {text}")?,
                _ => write!(f, "{comma}{key} {value}")?,
            }
        }
        Ok(())
    }
}

/// A sheet of a bound book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetKind {
    /// Cover of a softcover or covering of a case.
    #[default]
    Cover,
    /// Dust jacket.
    Jacket,
    /// Endpaper at the front.
    EndpaperFront,
    /// Endpaper at the back.
    EndpaperBack,
}

impl SheetKind {
    /// The names that a design or a text can give to the sheet, the most
    /// particular one first.
    fn names(self, form: SheetForm) -> &'static [&'static str] {
        match self {
            Self::Cover if form == SheetForm::Case => &["case", "cover"],
            Self::Cover => &["cover"],
            Self::Jacket => &["jacket"],
            Self::EndpaperFront => &["endpaperFront", "endpapers"],
            Self::EndpaperBack => &["endpaperBack", "endpapers"],
        }
    }

    fn of(self, sheets: &Sheets) -> Option<&Sheet> {
        match self {
            Self::Cover => Some(&sheets.cover),
            Self::Jacket => sheets.jacket.as_ref(),
            Self::EndpaperFront => sheets.endpapers.as_ref().map(|[front, _]| front),
            Self::EndpaperBack => sheets.endpapers.as_ref().map(|[_, back]| back),
        }
    }
}

/// A sheet of a cover, ready to compose.
#[derive(Clone, Debug)]
pub struct Cover {
    /// One page with the size, the design and the text of the sheet.
    pub document: Document,
    /// The sheet.
    pub sheet: Sheet,
    /// All the sheets of the version.
    pub sheets: Sheets,
    /// Place that the printer keeps for its barcode.
    pub barcode_box: Option<Rect>,
    /// What to check before it is printed.
    pub notices: Vec<Notice>,
}

/// The place that a printer keeps for its barcode: the corner of the back
/// cover by the spine and the foot.
fn barcode_box(sheet: &Sheet, spec: &Value) -> Option<Rect> {
    let n = |key: &str| read::num(&spec[key]);
    let (back, spine) = (sheet.zone(Panel::Back)?.rect, sheet.zone(Panel::Spine)?.rect);
    let on_right = spine.x >= back.right() - 0.01;
    let x = if on_right { back.right() - n("fromSpine") - n("width") } else { back.x + n("fromSpine") };
    let y = back.bottom() - n("fromFoot") - n("height");
    spec.is_object().then(|| Rect::new(x, y, n("width"), n("height")))
}

/// The design of a sheet: its own or that of the cover.
fn design_of(cover: &Value, names: &[&str]) -> (Value, bool) {
    let own = names.iter().map(|name| &cover["sheets"][*name]).find(|own| own.is_object());
    let mut out = own.unwrap_or(cover).clone();
    if own.is_none()
        && let Some(design) = out.as_object_mut()
    {
        design.shift_remove("sheets");
    }
    (out, own.is_none())
}

/// The caption of the ISBN of a whole work.
fn work_caption(isbn: &str, locale: &str) -> String {
    let words = &binding::DATA["workIsbn"];
    let key = crate::project::label_key(locale);
    let language = key.split('-').next().unwrap_or_default();
    let caption = words.get(&key).or_else(|| words.get(language)).unwrap_or(&words["en"]);
    format!("{} {}", caption.as_str().unwrap_or("ISBN"), isbn.trim())
}

fn is_cyrillic(locale: &str) -> bool {
    let key = crate::project::label_key(locale);
    matches!(key.as_str(), "ru" | "uk" | "be" | "bg" | "sr" | "mk")
}

impl Snapshot {
    /// A sheet of the cover of a printed version of the book. The version
    /// is one of `production.versions` in the settings, by default the
    /// first. Compose its document with the same engine as the book.
    pub fn cover(&self, version: Option<&str>, kind: SheetKind) -> Result<Cover> {
        let papers: Vec<_> = self.pages().map(|page| page.paper.clone()).collect();
        let metadata = self.chapter(0).map_or(Value::Null, |chapter| chapter.front.metadata.clone());
        self.document().sheet_of_cover(version, kind, &papers, metadata)
    }
}

impl Document {
    /// [Snapshot::cover] for a number of pages, all on the paper of the
    /// book, when the book is not composed.
    pub fn cover_for(&self, version: Option<&str>, kind: SheetKind, pages: usize) -> Result<Cover> {
        let metadata = crate::Parser::new().chapter(self, 0)?.front.metadata.clone();
        self.sheet_of_cover(version, kind, &vec![None; pages], metadata)
    }

    fn sheet_of_cover(
        &self,
        version: Option<&str>,
        kind: SheetKind,
        papers: &[Option<Arc<Paper>>],
        metadata: Value,
    ) -> Result<Cover> {
        let doc = self;
        let config = doc.config();
        let production = &config["production"];
        let versions = list(&production["versions"]);
        let found = match version {
            Some(id) => versions.iter().find(|version| version["id"] == id),
            None => versions.first(),
        };
        let Some(version) = found else {
            let ids: Vec<_> = versions.iter().filter_map(|version| version["id"].as_str()).collect();
            return Err(Error::Configuration(match version {
                Some(id) if !ids.is_empty() => {
                    format!("the book has no print version \"{id}\" (it has {})", ids.join(", "))
                }
                _ => "the book has no print version, add one to its production settings (production.versions)".into(),
            }));
        };
        let id = version["id"].as_str().unwrap_or_default();
        let styles = doc.resolved_styles()?;
        let page = &styles.page;
        let size = &styles.settings["page"];
        let mm = |key| Ok::<_, Error>(crate::style::pixels(&size[key], 96., 96. * 8. / 72.)? / 96. * 25.4);
        let sheets = binding::sheets(doc, version, (mm("width")?, mm("height")?), papers, page.right_binding).map_err(
            |notices| {
                let list: Vec<_> = notices.iter().map(|notice| format!("{} ({notice})", notice.kind)).collect();
                Error::Configuration(format!("no cover for version \"{id}\": {}", list.join("; ")))
            },
        )?;
        let Some(sheet) = kind.of(&sheets) else {
            return Err(Error::Configuration(format!("version \"{id}\" does not have that sheet")));
        };
        let locale = config["locale"].as_str().unwrap_or_default();
        // A jacket hides the case, so the barcode goes on the jacket.
        let outer = kind == SheetKind::Jacket || (kind == SheetKind::Cover && sheets.jacket.is_none());
        let kept = if outer { barcode_box(sheet, &sheets.profile["barcodeBox"]) } else { None };
        let ours = match version["barcodeBy"].as_str() {
            Some(by) => by != "printer",
            None => sheets.isbn.is_some(),
        };
        let isbn = version["isbn"].as_str().filter(|_| outer && sheets.isbn.is_some() && (ours || kept.is_none()));
        let collection = &production["collection"];
        let work = [&version["workIsbn"], &collection["isbn"]].into_iter().find(|isbn| !isbn.is_null());
        let work = work.and_then(Value::as_str).filter(|work| isbn.is_some() && !work.is_empty());
        let names = kind.names(sheet.form);
        let (base, inherited) = design_of(&config["cover"], names);
        let design = design::with_catalogue(base, collection);
        let few = sheets.notices.iter().any(|notice| notice.kind == "spineTextTooFewPages");
        let least = [&version["spineText"], &sheets.profile["spineText"]].map(|rule| rule["minSpine"].as_f64());
        let lettering = text::Lettering {
            rising: match version["spineText"]["direction"].as_str() {
                Some(way) => way == "bottomToTop",
                None => is_cyrillic(locale),
            },
            least: if few { f64::INFINITY } else { least.into_iter().flatten().next().unwrap_or(6.) },
        };
        let vertical = config["layout"]["writingMode"] == "vertical-rl";
        let made = page::make(&page::Request {
            doc,
            sheet,
            design: &design,
            inherited,
            lettering,
            isbn,
            add_on: version["isbnAddOn"].as_str().filter(|add| !add.is_empty()),
            work: work.map(|work| work_caption(work, locale)),
            barcode_box: kept,
            vertical,
            mirrored: page.mirrored_flow,
        });
        let own = doc.cover()?;
        let own = own.map(|source| source.text().replace("\r\n", "\n").replace('\r', "\n")).unwrap_or_default();
        let own = text::with_titles(&own, collection, locale);
        let slots: Vec<_> = made.slots.iter().map(String::as_str).collect();
        let (markdown, unplaced) = text::source(&own, &slots, &metadata, names, &made.elsewhere);
        let mut notices = sheets.notices.clone();
        notices.extend(made.notices);
        notices.extend(unplaced);
        let rules = &sheets.profile["listing"];
        if outer && is(rules) {
            notices.extend(listing::check(&metadata, rules));
        }
        let body = &config["bodyText"]["fontSize"];
        let body = if body.is_null() { 10. } else { crate::style::pixels(body, 72., 16.)? };
        let mut own = config.clone();
        if let Some(own) = own.as_object_mut() {
            for key in ["header", "footer", "lineNumbers", "dieCuts", "production", "cover"] {
                own.shift_remove(key);
            }
        }
        for (key, value) in made.page.as_object().into_iter().flatten() {
            own["page"][key] = value.clone();
        }
        let mut templates: Vec<_> =
            list(&config["pageTemplates"]).iter().filter(|t| t["id"] != read::PREFIX).cloned().collect();
        templates.push(made.template);
        own["pageTemplates"] = templates.into();
        own["paragraphStyles"] = text::paragraph_styles(&config["paragraphStyles"], body);
        own["header"] = json!({"elements": []});
        own["footer"] = json!({"elements": []});
        if vertical {
            own["layout"]["writingMode"] = "horizontal-tb".into();
        }
        let document = doc.for_cover(markdown, own, metadata, made.pictures)?;
        Ok(Cover { document, sheet: sheet.clone(), barcode_box: kept, notices, sheets })
    }
}
