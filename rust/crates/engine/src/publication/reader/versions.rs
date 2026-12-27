//! One HTML page with several versions of a book. The first is in the page
//! as in a page of its own, and is read without a script. The others wait
//! in templates, and the list of a small bar puts them in its place.
use super::{Reader, Xml, controls, reader, web};
use crate::{
    CancellationToken, Error, Progress, Result, Snapshot, Stage,
    language::tag::{normalized, parts},
    publication::{ExportOptions, Format, Publication, files::FileNames},
    runtime::Job,
    style::rtl,
    xml::DoubleQuoted,
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::OnceLock;

const CSS: &str = include_str!("versions.css");
const SCRIPT: &str = include_str!("versions.js");

/// A version of a book for a page that has several.
#[derive(Clone, Copy, Debug)]
pub struct HtmlVersion<'a> {
    /// Its name in the address of the page (`?version=teacher`).
    pub name: &'a str,
    /// Its name for readers. See [`Document::variant_label`](crate::Document::variant_label).
    pub label: &'a str,
    /// The book composed in this version.
    pub view: &'a Snapshot,
}
impl HtmlVersion<'_> {
    /// Write the versions in one page, in the order of its list. The page
    /// opens with the version `initial`, or else with the first one, unless
    /// its address names another or the reader chose one before.
    ///
    /// Each picture and font is written once. `format` is
    /// [`Format::Html`] or [`Format::HtmlReflowable`].
    pub fn publish(
        versions: &[Self],
        initial: Option<&str>,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<Publication> {
        if !matches!(format, Format::Html | Format::HtmlReflowable) {
            return Err(Error::Unsupported("only an HTML page can have several versions".into()));
        }
        let names: BTreeSet<_> = versions.iter().map(|v| v.name).collect();
        if names.len() != versions.len() {
            return Err(Error::Export("two versions have the same name".into()));
        }
        let at = initial.map_or(Some(0), |name| versions.iter().position(|v| v.name == name));
        let first = at.and_then(|at| versions.get(at)).ok_or_else(|| Error::Export("no version to open".into()))?;
        let mut job = Job { cancel, report: &mut report, pass: 1 };
        job.send(Stage::Export, 0, None)?;
        if versions.len() == 1 {
            return first.view.export_with(format, options, cancel, report);
        }
        let ordered = std::iter::once(first).chain(versions.iter().filter(|v| v.name != first.name));
        let ordered: Vec<_> = ordered.collect();
        let mut diagnostics = vec![];
        let mut readers = vec![];
        for v in &ordered {
            let mut own = vec![];
            readers.push(reader(v.view, format, options, &job, &mut own)?);
            // What is missing in every version is told once.
            own.retain(|d| !diagnostics.contains(d));
            diagnostics.append(&mut own);
        }
        let mut names = FileNames::default();
        web::dress(&mut readers, options, &mut names);
        let (faces, looks) = styles(&readers);
        let shared = looks.windows(2).all(|w| w[0] == w[1]);
        let mut bodies = vec![];
        for (r, look) in readers.iter().zip(&looks) {
            let mut s = String::new();
            if !shared {
                write!(s, "<style>{look}</style>")?;
            }
            r.inside(&mut s, &mut job, &mut names)?;
            bodies.push(s);
        }
        let assets = share(&mut bodies);
        let practice = readers.iter().any(|r| r.practice);
        let main = &readers[0];
        let words = words(&main.book.meta.language);
        let list: Vec<_> = ordered.iter().zip(&readers).map(|(v, r)| r.places(v)).collect();
        let data = json!({"param":"version","initial":first.name,"words":words,"versions":list,"assets":assets});

        let mut out = String::new();
        main.open(&mut out, &format!("{faces}{}{CSS}", if shared { &looks[0] } else { "" }), practice)?;
        let direction = if rtl(&main.book.meta.language) { " dir=\"rtl\"" } else { "" };
        write!(
            out,
            r#"<div class="pt-versions" id="pt-versions" role="group" aria-labelledby="pt-version-label"{direction} hidden><label id="pt-version-label" for="pt-version">{}</label><select id="pt-version">"#,
            Xml(words["version"].as_str().unwrap_or("Version"))
        )?;
        for v in versions {
            let selected = if v.name == first.name { " selected" } else { "" };
            write!(out, r#"<option value="{}"{selected}>{}</option>"#, Xml(v.name), DoubleQuoted(v.label))?;
        }
        out.push_str(r#"</select></div><div class="pt-version-status" id="pt-version-status" role="status" aria-live="polite"></div>"#);
        for (i, (v, body)) in ordered.iter().zip(bodies).enumerate() {
            main.book.validate_size(out.len() + body.len(), options)?;
            if i == 0 {
                let (start, end) = if main.fixed { main.around() } else { ("<div id=\"pt-book\">", "</div>") };
                write!(out, "{start}{body}{end}")?;
            } else {
                write!(out, "<template data-pt-version=\"{}\">{body}</template>", Xml(v.name))?;
            }
        }
        write!(out, r#"<script type="application/json" id="pt-versions-data">{}</script>"#, controls::data(&data))?;
        write!(out, "<script>{SCRIPT}</script>")?;
        if practice {
            out.push_str(&controls::element(&controls::script(true), main.fixed));
        }
        out.push_str("</body></html>\n");
        main.book.validate_size(out.len(), options)?;
        Ok(Publication { format, bytes: out.into_bytes(), files: Vec::new(), diagnostics, weight: None, names })
    }
}

/// The fonts of all the versions, and the other rules of each.
fn styles(readers: &[Reader<'_>]) -> (String, Vec<String>) {
    let mut known = BTreeSet::new();
    let mut faces = String::new();
    let mut looks = vec![];
    for r in readers {
        let mut look = String::new();
        for line in r.assets.css.split_inclusive('\n') {
            if !line.starts_with("@font-face{") {
                look.push_str(line);
            } else if known.insert(line) {
                faces.push_str(line);
            }
        }
        looks.push(look);
    }
    (faces, looks)
}

/// Write the pictures of the pages only once. The first version has them
/// with a mark in their addresses, and the others name the mark. A picture
/// that the first version lacks goes to the data of the page.
fn share(bodies: &mut [String]) -> Map<String, Value> {
    let mut numbers = BTreeMap::<String, usize>::new();
    let mut assets = Map::new();
    for (i, body) in bodies.iter_mut().enumerate() {
        let mut out = String::with_capacity(body.len());
        let mut rest = body.as_str();
        while let Some(at) = rest.find("=\"data:") {
            let (before, tail) = rest.split_at(at + 2);
            out.push_str(before);
            rest = tail;
            let Some(end) = tail.find('"') else { break };
            let (url, after) = tail.split_at(end);
            rest = after;
            let next = numbers.len();
            let n = *numbers.entry(url.to_owned()).or_insert(next);
            if i == 0 {
                _ = write!(out, "{url}#pt-asset-{n}");
            } else {
                if n == next {
                    assets.insert(n.to_string(), url.into());
                }
                _ = write!(out, "pt-asset:{n}");
            }
        }
        out.push_str(rest);
        *body = out;
    }
    assets
}

impl Reader<'_> {
    /// Where each sheet or block starts and ends in the source, so that
    /// readers keep their place in another version. The source is that of
    /// the author, which is the same in all of them.
    fn places(&self, version: &HtmlVersion<'_>) -> Value {
        let view = self.book.view;
        let mut v = json!({"name":version.name,"label":version.label});
        if !self.fixed {
            let own = self.book.items.iter().filter_map(|item| {
                let s = view.source(item.read.id)?;
                Some((&item.key, [item.read.id.chapter, s.start.utf16, s.end.utf16]))
            });
            let (parts, pages): (Vec<_>, Vec<_>) = own.unzip();
            v["parts"] = json!(parts);
            v["pages"] = json!(pages);
            return v;
        }
        let place = |n: usize| {
            let chapter = self.page_chapter(n);
            let fragments = view.page(n).into_iter().flat_map(|p| p.fragments.iter());
            let mut extent: Option<(usize, usize)> = None;
            for f in fragments.filter(|f| f.block.chapter == chapter && f.generated.is_none()) {
                let Some(whole) = view.source(f.block) else { continue };
                let line = |l: Option<&crate::PlacedLine>| l.and_then(|l| view.line_source(f, l));
                // A paragraph that comes from another page starts at its line.
                let start = line(f.lines.first()).filter(|_| f.first_line > 0).unwrap_or(whole).start.utf16;
                let end = line(f.lines.last()).unwrap_or(whole).end.utf16;
                extent = Some(extent.map_or((start, end), |(a, b)| (a.min(start), b.max(end))));
            }
            extent.map_or(json!([chapter, -1, -1]), |(a, b)| json!([chapter, a, b.max(a)]))
        };
        v["pages"] = (0..self.count()).map(place).collect();
        v
    }
}

/// What the bar says in the language of the book.
fn words(locale: &str) -> &'static Value {
    static TABLE: OnceLock<Value> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/version-words.json")).expect("built-in version words")
    });
    let tag = normalized(locale);
    let tag = parts(&tag);
    let own = if tag.language == "zh" && tag.script == "hant" { "zh-hant" } else { tag.language };
    table.get(own).unwrap_or(&table["en"])
}
