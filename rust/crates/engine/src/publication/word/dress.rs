//! The chapter styles of a book. A chapter in one is written with its
//! settings, and with catalogs of its own under the usual identifiers of the
//! styles. When the file is put together, a style that sets the text as that
//! of the book does is the one of the book. Any other gets an identifier and
//! a name of its own, as `Normal (Appendix)`: Word knows styles by name.
use super::{Result, Writer, flow, furniture};
use crate::layout::{ChapterStyle, chapter_styles};
use crate::publication::manuscript::Manuscript;
use crate::{Document, Styles};
use serde_json::Value;
use std::{collections::BTreeMap, fmt::Write, mem::swap, ops::Range, sync::Arc};

/// What the writer keeps for the settings of a chapter.
struct Wardrobe {
    styles: Arc<Styles>,
    slots: furniture::Slots,
    callouts: flow::callout::Catalog,
    paragraph_styles: flow::group::Catalog,
    design_styles: BTreeMap<String, String>,
    table_styles: BTreeMap<String, String>,
    lists: flow::lists::Catalog,
    chips: BTreeMap<String, (String, String)>,
    sheets: BTreeMap<usize, Option<Arc<Styles>>>,
    looks: BTreeMap<String, Arc<crate::exercises::Looks>>,
    tone: Option<flow::composed::Tone>,
    tones: Vec<flow::composed::Tone>,
}

pub(super) struct Dress {
    style: ChapterStyle,
    /// What the identifiers of its own styles end with.
    suffix: String,
    /// Its catalogs, or those of the book while it is worn.
    kept: Wardrobe,
}

/// Where a chapter in a chapter style is, in each part of the file.
pub(super) struct Worn {
    dress: usize,
    body: Range<usize>,
    notes: Range<usize>,
    headers: Range<usize>,
    footers: Range<usize>,
}

/// The styles of a chapter style that are its own, by identifier and by name.
#[derive(Default)]
struct Renames {
    ids: BTreeMap<String, String>,
    names: Vec<(String, String)>,
}

/// The identifier that a style has without its chapter style.
pub(super) fn undressed(id: &str) -> &str {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match id.rsplit_once("Cs") {
        Some((own, n)) if !own.is_empty() => {
            let (n, again) = n.split_once('x').map_or((n, None), |(n, k)| (n, Some(k)));
            if digits(n) && again.is_none_or(digits) { own } else { id }
        }
        _ => id,
    }
}

impl Writer<'_> {
    /// Resolves the chapter styles in use. Returns the one of each chapter,
    /// from one.
    pub(super) fn plan_dresses(&mut self, source: &Manuscript<'_>) -> Result<Vec<usize>> {
        let doc = source.document();
        let (styles, own) = chapter_styles(doc, &source.chapters, &self.styles)?;
        let list = crate::style::array(&doc.config()["chapterStyles"]);
        for style in styles {
            let n = list.iter().position(|s| s["id"] == *style.id).unwrap_or_default() + 1;
            let kept = Wardrobe {
                styles: style.styles.clone(),
                slots: furniture::Slots::read(&style.styles.settings),
                callouts: Default::default(),
                paragraph_styles: Default::default(),
                design_styles: BTreeMap::new(),
                table_styles: BTreeMap::new(),
                lists: BTreeMap::new(),
                chips: BTreeMap::new(),
                sheets: BTreeMap::new(),
                looks: BTreeMap::new(),
                tone: None,
                tones: vec![],
            };
            self.dresses.push(Dress { style, suffix: format!("Cs{n}"), kept });
        }
        // Whether both sides differ is a setting of the whole file.
        let parity = self.slots.parity || self.dresses.iter().any(|d| d.kept.slots.parity);
        self.slots.parity = parity;
        self.dresses.iter_mut().for_each(|d| d.kept.slots.parity = parity);
        Ok(own.into_iter().map(|n| n.map_or(0, |n| n + 1)).collect())
    }

    /// Changes to the settings of a chapter style, or to those of the book
    /// with zero.
    pub(super) fn wear(&mut self, dress: usize) {
        if dress != self.dress {
            self.change(self.dress);
            self.change(dress);
            self.dress = dress;
        }
    }

    fn change(&mut self, dress: usize) {
        let Some(n) = dress.checked_sub(1) else { return };
        let kept = &mut self.dresses[n].kept;
        swap(&mut self.styles, &mut kept.styles);
        swap(&mut self.slots, &mut kept.slots);
        swap(&mut self.callouts, &mut kept.callouts);
        swap(&mut self.paragraph_styles, &mut kept.paragraph_styles);
        swap(&mut self.design_styles, &mut kept.design_styles);
        swap(&mut self.table_styles, &mut kept.table_styles);
        swap(&mut self.lists, &mut kept.lists);
        swap(&mut self.chips, &mut kept.chips);
        swap(&mut self.sheets, &mut kept.sheets);
        swap(&mut self.looks, &mut kept.looks);
        swap(&mut self.tone, &mut kept.tone);
        swap(&mut self.tones, &mut kept.tones);
    }

    /// The settings that the text is in.
    pub(super) fn config<'a>(&'a self, doc: &'a Document) -> &'a Value {
        self.dress.checked_sub(1).map_or(doc.config(), |n| &self.dresses[n].style.config)
    }

    /// Where the text, the notes and the running heads end now.
    pub(super) fn reach(&self) -> [usize; 4] {
        [self.body.len(), self.notes.len(), self.headers.len(), self.footers.len()]
    }

    /// Notes what a chapter has written since then.
    pub(super) fn wore(&mut self, from: [usize; 4]) {
        if self.dress > 0 {
            let to = self.reach();
            self.worn.push(Worn {
                dress: self.dress,
                body: from[0]..to[0],
                notes: from[1]..to[1],
                headers: from[2]..to[2],
                footers: from[3]..to[3],
            });
        }
    }

    /// Every style that the file defines. The chapters in a chapter style
    /// then name their own.
    pub(super) fn settle(&mut self) -> Result<String> {
        let styles = self.settle_styles()?;
        if self.notes_written > 0 && self.controls > 0 {
            mark_noted_controls(&mut self.body);
        }
        Ok(styles)
    }

    fn settle_styles(&mut self) -> Result<String> {
        self.wear(0);
        let mut sheet = self.style_sheet()?;
        if self.worn.is_empty() {
            return Ok(super::styles::own_names(&sheet));
        }
        let mut renames = Vec::with_capacity(self.dresses.len());
        for n in 1..=self.dresses.len() {
            self.wear(n);
            let own = self.style_sheet()?;
            let dress = &self.dresses[n - 1];
            renames.push(merge(&mut sheet, &own, &dress.suffix, &dress.style.name)?);
        }
        self.wear(0);
        for worn in std::mem::take(&mut self.worn).iter().rev() {
            let own = &renames[worn.dress - 1];
            if own.ids.is_empty() {
                continue;
            }
            for (text, range) in [(&mut self.body, &worn.body), (&mut self.notes, &worn.notes)] {
                let named = own.apply(&text[range.clone()]);
                text.replace_range(range.clone(), &named);
            }
            for (parts, range) in [(&mut self.headers, &worn.headers), (&mut self.footers, &worn.footers)] {
                for part in &mut parts[range.clone()] {
                    *part = own.apply(part);
                }
            }
        }
        Ok(super::styles::own_names(&sheet))
    }
}

/// LibreOffice 26.8 rejects a block content control whose first paragraph
/// contains a note reference unless the control identifies a document part.
/// Apply this once after all chapter-relative edits (including nested controls).
fn mark_noted_controls(body: &mut String) {
    const END: &str = "</w:sdtPr><w:sdtContent>";
    const PART: &str = r#"<w:docPartObj><w:docPartGallery w:val="Postext"/></w:docPartObj>"#;
    let mut updated = String::new();
    let mut base = 0;
    let mut copied = 0;
    for paragraph in body.split_inclusive("</w:p>") {
        if let Some((before, _)) = paragraph.split_once("<w:footnoteReference") {
            for (at, _) in before.match_indices(END) {
                if copied == 0 {
                    updated.reserve(body.len() + PART.len());
                }
                updated.push_str(&body[copied..base + at]);
                updated.push_str(PART);
                copied = base + at;
            }
        }
        base += paragraph.len();
    }
    if copied != 0 {
        updated.push_str(&body[copied..]);
        *body = updated;
    }
}

/// A style as it is written, without the styles that it names.
struct Definition<'a> {
    xml: &'a str,
    name: &'a str,
    base: Option<&'a str>,
    next: Option<&'a str>,
}

fn value<'a>(xml: &'a str, open: &str) -> Option<&'a str> {
    xml.split_once(open)?.1.split('"').next()
}

const NAME: &str = r#"<w:name w:val=""#;
const BASE: &str = r#"<w:basedOn w:val=""#;
const NEXT: &str = r#"<w:next w:val=""#;
const ID: &str = r#" w:styleId=""#;

fn definitions(sheet: &str) -> Vec<(&str, Definition<'_>)> {
    let styles = sheet.split_inclusive("</w:style>").filter_map(|s| Some(&s[s.find("<w:style ")?..]));
    styles
        .filter_map(|xml| {
            let name = value(xml, NAME)?;
            Some((value(xml, ID)?, Definition { xml, name, base: value(xml, BASE), next: value(xml, NEXT) }))
        })
        .collect()
}

/// Adds to the styles of the book those of a chapter style that set the text
/// in another way.
fn merge(sheet: &mut String, own: &str, suffix: &str, label: &str) -> Result<Renames> {
    let mut renames = Renames::default();
    let mut added = String::new();
    {
        let book: BTreeMap<_, _> = definitions(sheet).into_iter().collect();
        let own = definitions(own);
        let mut other: BTreeMap<&str, bool> =
            own.iter().map(|(id, d)| (*id, book.get(id).is_none_or(|b| b.xml != d.xml))).collect();
        // A style on top of one that differs differs too.
        loop {
            let more: Vec<_> = own
                .iter()
                .filter(|(id, d)| !other[id] && d.base.is_some_and(|b| other.get(b) == Some(&true)))
                .map(|(id, _)| *id)
                .collect();
            if more.is_empty() {
                break;
            }
            other.extend(more.into_iter().map(|id| (id, true)));
        }
        for (id, d) in own.iter().filter(|(id, _)| other[id]) {
            let mut to = format!("{id}{suffix}");
            let mut n = 1;
            while book.contains_key(&*to) {
                n += 1;
                to = format!("{id}{suffix}x{n}");
            }
            renames.ids.insert((*id).to_owned(), to);
            renames.names.push((d.name.to_owned(), format!("{} ({})", d.name, super::Xml(label))));
        }
        for (id, d) in own.iter().filter(|(id, _)| other[id]) {
            let named = |id: &str| renames.ids.get(id).cloned().unwrap_or_else(|| id.to_owned());
            let kind = value(d.xml, r#" w:type=""#).unwrap_or("paragraph");
            write!(
                added,
                r#"<w:style w:type="{kind}" w:customStyle="1"{ID}{}">{NAME}{} ({})"/>"#,
                named(id),
                d.name,
                super::Xml(label)
            )?;
            let mut rest = d.xml.split_once(NAME).and_then(|(_, s)| s.split_once("\"/>")).map_or("", |(_, s)| s);
            for (open, to) in [(BASE, d.base), (NEXT, d.next)] {
                if let Some(to) = to
                    && let Some((before, after)) = rest.split_once(open)
                {
                    write!(added, "{before}{open}{}", named(to))?;
                    rest = &after[to.len()..];
                }
            }
            added.push_str(rest);
        }
    }
    sheet.push_str(&added);
    Ok(renames)
}

impl Renames {
    /// Some text of the file with the styles of its own.
    fn apply(&self, xml: &str) -> String {
        const PROPS: &str = "<w:pPr>";
        const STYLE: &str = r#"<w:pStyle w:val=""#;
        // A paragraph without a style has the one of the book.
        let normal = self.ids.get("Normal").map(|id| format!(r#"{STYLE}{id}"/>"#));
        let mut out = String::with_capacity(xml.len() + xml.len() / 16);
        let mut rest = xml;
        while let Some(at) = rest.find("<w:") {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some(normal) = &normal {
                if let Some(after) = rest.strip_prefix("<w:p/>") {
                    let _ = write!(out, "<w:p>{PROPS}{normal}</w:pPr></w:p>");
                    rest = after;
                    continue;
                }
                if let Some(after) = rest.strip_prefix("<w:p>") {
                    out.push_str("<w:p>");
                    rest = after;
                    match rest.strip_prefix(PROPS) {
                        Some(own) if own.starts_with(STYLE) => {}
                        Some(own) => {
                            out.push_str(PROPS);
                            out.push_str(normal);
                            rest = own;
                        }
                        None => {
                            let _ = write!(out, "{PROPS}{normal}</w:pPr>");
                        }
                    }
                    continue;
                }
            }
            let named = [STYLE, r#"<w:rStyle w:val=""#, r#"<w:tblStyle w:val=""#]
                .into_iter()
                .find_map(|open| rest.strip_prefix(open).map(|after| (open, after)));
            let (open, after) = named.unwrap_or_else(|| rest.split_at(3));
            out.push_str(open);
            rest = after;
            if named.is_some()
                && let Some((id, _)) = after.split_once('"')
                && let Some(to) = self.ids.get(id)
            {
                out.push_str(to);
                rest = &after[id.len()..];
            }
        }
        out.push_str(rest);
        self.titles(out)
    }

    /// A running head reads the title of a chapter by the name of its style.
    fn titles(&self, xml: String) -> String {
        if !xml.contains("STYLEREF") {
            return xml;
        }
        let mut xml = xml;
        for (from, to) in &self.names {
            for quote in ["\"", "&quot;"] {
                let (from, to) = (format!("STYLEREF {quote}{from}{quote}"), format!("STYLEREF {quote}{to}{quote}"));
                if xml.contains(&from) {
                    xml = xml.replace(&from, &to);
                }
            }
        }
        xml
    }
}
