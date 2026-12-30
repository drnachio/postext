//! The slot that supplies a running head or folio, and where its elements
//! are measured from. Running matter is laid on the sheet, whatever the
//! writing mode of the flow.
use super::Fields;
use crate::{
    DesignRole, Page, Point, Rect, Styles, WritingMode,
    layout::design::geometry::{Frames, references},
    style::array,
    vdt::{Backdrop, DecorationSource, RunningElement, RunningKind, RunningOwner},
};
use serde_json::Value;
use std::sync::Arc;

fn settings<'a>(styles: &'a Styles, page: &Page, header: bool) -> (&'a Value, RunningOwner) {
    let key = if header { "header" } else { "footer" };
    if let Some(template) = page.template(styles) {
        let t = template.settings();
        if t[key] == false {
            return (&t[key], RunningOwner::Document);
        }
        if t[key].is_object() {
            let origin = t[if header { "headerPath" } else { "footerPath" }]
                .as_str()
                .map(Arc::from)
                .unwrap_or_else(|| format!("{}/{key}", template.path()).into());
            return (&t[key], RunningOwner::Template(origin));
        }
    }
    if let Some(s) = &page.section {
        let local = &styles.settings["headingStyles"][s.index][key];
        if local.is_object() {
            return (local, RunningOwner::Heading(s.index));
        }
    }
    (&styles.settings[key], RunningOwner::Document)
}

/// A flow section can know its role and side before the receiving
/// application assigns page numbers. Keep the same test for fixed pages.
fn visible(element: &Value, role: DesignRole<'_>, odd: bool, first: bool) -> bool {
    element["enabled"] != false
        && role.accepts(element["pages"].as_str())
        && !(element["parity"] == "odd" && !odd
            || element["parity"] == "even" && odd
            || element["hideOnFirstPage"] == true && first)
}

/// The three designs that a page can have round its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Slot {
    Header,
    Footer,
    /// Decoration of the page's template.
    Template,
}

/// The frames of a running head or foot, from the text area, the trim and
/// the bleed of its page.
fn around(styles: &Styles, writing: WritingMode, header: bool, odd: bool, [area, trim, bleed]: [Rect; 3]) -> Frames {
    let band = if header {
        Rect::new(area.x, trim.y, area.width, (area.y - trim.y).max(0.))
    } else {
        Rect::new(area.x, area.bottom(), area.width, (trim.bottom() - area.bottom()).max(0.))
    };
    // The outer margin is on the side away from the spine.
    let outer = if odd != styles.page.right_binding {
        Rect::new(area.right(), area.y, (trim.right() - area.right()).max(0.), area.height)
    } else {
        Rect::new(trim.x, area.y, (area.x - trim.x).max(0.), area.height)
    };
    Frames {
        band,
        page: trim,
        bleed,
        outer: Some(outer),
        start_right: styles.body.rtl || writing.vertical(),
        dpi: styles.page.dpi,
    }
}

/// A header, footer or decoration as one page uses it.
pub(super) struct Master<'a> {
    pub elements: &'a [Value],
    pub owner: RunningOwner,
    pub slot: Slot,
    back: Option<&'a Backdrop>,
    pub frames: Frames,
    odd: bool,
    first: bool,
    role: DesignRole<'a>,
}

impl<'a> Master<'a> {
    pub fn new(styles: &'a Styles, page: &Page, header: bool, role: DesignRole<'a>) -> Self {
        let (section, owner) = settings(styles, page, header);
        let hide = page.comic().is_some() && styles.settings["comics"]["runningHeads"] != true;
        let elements = section["elements"].as_array().filter(|_| !hide && section["enabled"] != false);
        let (area, trim) = (page.content, page.trim);
        let odd = styles.page.recto(page.index);
        Self {
            elements: elements.map_or(&[], Vec::as_slice),
            owner,
            slot: if header { Slot::Header } else { Slot::Footer },
            back: None,
            frames: around(styles, page.writing, header, odd, [area, trim, page.bleed]),
            odd,
            first: page.index + styles.page.before == 0,
            role,
        }
    }

    /// A slot of a text without pages yet, on a sheet of its own.
    #[cfg(feature = "publication")]
    pub fn flowing(
        styles: &Styles,
        page: &crate::PageStyle,
        elements: &'a [Value],
        side: super::flowing::Side<'a>,
        sheet: [Rect; 3],
    ) -> Self {
        Self {
            elements,
            owner: RunningOwner::Document,
            slot: if side.header { Slot::Header } else { Slot::Footer },
            back: None,
            frames: around(styles, page.writing, side.header, side.recto, sheet),
            odd: side.recto,
            first: side.first,
            role: side.role,
        }
    }

    /// The elements of a page whose fence has no attributes.
    #[cfg(feature = "publication")]
    pub fn wanted(&self) -> Vec<bool> {
        let mut keep: Vec<bool> = self.elements.iter().map(|e| super::fields::wanted(e, |_| None)).collect();
        self.hang(&mut keep);
        for (keep, e) in keep.iter_mut().zip(self.elements) {
            *keep &= self.visible(e);
        }
        keep
    }

    /// The decoration of a template, which is measured from the sheet. The
    /// second page of a spread shows the one of the first.
    pub fn decoration(styles: &Styles, page: &Page, back: &'a Backdrop, index: usize, role: DesignRole<'a>) -> Self {
        let settings = back.template.settings();
        let half = page.composed.as_ref().and_then(|c| c.half).unwrap_or(0);
        let [trim, bleed, content] = back.spread.unwrap_or([page.trim, page.bleed, page.content]);
        let here = |r: Rect| r.translate(Point::new(-back.offsets[half], 0.));
        let band = match settings["area"].as_str() {
            Some("trim") => trim,
            Some("bleed") => bleed,
            _ => content,
        };
        Self {
            elements: array(&settings["decoration"]["elements"]),
            owner: RunningOwner::Template(back.template.path().into()),
            slot: Slot::Template,
            frames: Frames {
                band: here(band),
                page: here(trim),
                bleed: here(bleed),
                outer: None,
                start_right: styles.body.rtl || page.writing.vertical(),
                dpi: styles.page.dpi,
            },
            back: Some(back),
            odd: styles.page.recto(index),
            first: index + styles.page.before == 0,
            role,
        }
    }

    /// The slot that holds an element, or the place of a decoration.
    pub(super) fn written(&self, ordinal: usize) -> RunningOwner {
        let path = |b: &Backdrop| b.template.settings()["decorationPaths"][ordinal].as_str().map(Arc::from);
        self.back.and_then(path).map_or_else(|| self.owner.clone(), RunningOwner::Template)
    }

    /// Set over the frames of the page. A text of a module is, for it goes
    /// with what the module holds.
    fn over(&self, ordinal: usize) -> bool {
        let e = &self.elements[ordinal];
        e["over"].as_bool().unwrap_or_else(|| match e["kind"].as_str() {
            Some("text") => self.module(ordinal).is_some(),
            Some("connector") => {
                let aims = |end: &Value| end["anchor"].as_str().is_some_and(|a| !a.trim().is_empty());
                let to = &e["to"];
                aims(&e["from"]) || aims(to) || array(to).iter().any(aims)
            }
            _ => false,
        }) && e["kind"] != "rule"
    }

    /// The module whose design has an element.
    pub(super) fn module(&self, ordinal: usize) -> Option<&'a str> {
        let modules = array(&self.back?.template.settings()["modules"]);
        let own = |m: &&Value| {
            let at = |key: &str| m["decoration"][key].as_u64().map(|n| n as usize);
            at("start").zip(at("end")).is_some_and(|(a, b)| (a..b).contains(&ordinal))
        };
        modules.iter().find(own)?["name"].as_str()
    }

    /// The slot was written, by the document or by a style or template.
    pub(super) fn authored(&self, doc: &crate::Document) -> bool {
        self.owner != RunningOwner::Document
            || !doc.config()[if self.slot == Slot::Header { "header" } else { "footer" }].is_null()
    }

    fn visible(&self, e: &Value) -> bool {
        visible(e, self.role, self.odd, self.first)
    }

    /// The elements this page draws. One that its fence leaves out takes
    /// with it what stands on it or is sized to it.
    pub(super) fn drawn<'f>(&self, fields: impl Fn(usize) -> Fields<'f>) -> Vec<bool> {
        let mut keep: Vec<bool> = self.elements.iter().enumerate().map(|(i, e)| fields(i).wanted(e)).collect();
        if let Some(back) = self.back {
            self.leave(back, &mut keep);
        }
        self.hang(&mut keep);
        for (keep, e) in keep.iter_mut().zip(self.elements) {
            *keep &= self.visible(e);
        }
        keep
    }

    /// Leave out what stands on an element that is left out, or is sized
    /// to it.
    fn hang(&self, keep: &mut [bool]) {
        if !keep.contains(&false) {
            return;
        }
        let place = |id: &str| {
            let id = id.strip_prefix('#')?;
            self.elements.iter().position(|e| e["id"] == id)
        };
        loop {
            let hangs = |i: usize| {
                references(&self.elements[i])
                    .iter()
                    .any(|r| r["to"].as_str().and_then(place).is_some_and(|at| !keep[at]))
            };
            let Some(next) = (0..keep.len()).find(|&i| keep[i] && hangs(i)) else { break };
            keep[next] = false;
        }
    }

    /// Leave out what stands on a frame that takes no room, or on one that
    /// the page does not have.
    fn leave(&self, back: &Backdrop, keep: &mut [bool]) {
        let target = |e: &'a Value| e["placement"]["anchor"]["to"].as_str()?.strip_prefix('#');
        let mut gone: Vec<&str> = vec![];
        loop {
            let hangs = |e: &'a Value| target(e).is_some_and(|id| gone.contains(&id) || back.lacks(id));
            let Some(i) = (0..keep.len()).find(|&i| keep[i] && hangs(&self.elements[i])) else { break };
            keep[i] = false;
            gone.extend(self.elements[i]["id"].as_str());
        }
    }

    pub(super) fn source(&self, ordinal: usize) -> DecorationSource {
        let id = self.elements[ordinal]["id"].as_str().map(Arc::from);
        match self.slot {
            Slot::Header => DecorationSource::Header(id),
            Slot::Footer => DecorationSource::Footer(id),
            Slot::Template => DecorationSource::Template { id, over: self.over(ordinal) },
        }
    }

    pub(super) fn element(&self, ordinal: usize, kind: RunningKind, bounds: Rect) -> RunningElement {
        RunningElement {
            source: self.source(ordinal),
            owner: self.written(ordinal),
            ordinal,
            kind,
            bounds,
            effect: None,
            decorations: 0..0,
            clip: false,
            cut: None,
            initial: None,
            markers: None,
            content: None,
            panel: None,
            href: None,
        }
    }
}

/// Enabled running matter in design order, including empty text fields.
/// Readers paint only occupied elements. A page-faithful editor can also
/// retain a blank title or running head for later editing.
pub(crate) struct Written<'a> {
    pub definition: &'a Value,
    /// Its place in the slot.
    pub ordinal: usize,
    frames: Frames,
}

impl Written<'_> {
    pub fn bounds(&self, width: f64, height: f64) -> Rect {
        self.frames.placement(self.definition, |_| None).rect(width, height)
    }
}

pub(crate) fn slots<'a>(
    styles: &'a Styles,
    page: &Page,
    header: bool,
    role: DesignRole<'a>,
) -> impl Iterator<Item = Written<'a>> + use<'a> {
    let master = Master::new(styles, page, header, role);
    (0..master.elements.len()).filter_map(move |i| {
        let definition = &master.elements[i];
        master.visible(definition).then_some(Written { definition, ordinal: i, frames: master.frames })
    })
}

/// The texts that the running heads and the decoration of a composed page
/// want on it, by their place and name, once its side, its role and the
/// attributes of its fences have been asked. True for a page number.
pub(crate) fn wanted(styles: &Styles, page: &Page, role: DesignRole<'_>) -> Vec<(DecorationSource, bool)> {
    let Some(sheet) = page.composed.as_deref() else { return vec![] };
    let mut out = vec![];
    // The decoration of a spread is drawn once, for both of its pages.
    let back = sheet.backdrop.as_deref().filter(|b| b.spread.is_none());
    let masters = [
        Some(Master::new(styles, page, true, role)),
        Some(Master::new(styles, page, false, role)),
        back.map(|b| Master::decoration(styles, page, b, page.index, role)),
    ];
    for master in masters.into_iter().flatten() {
        let attrs = |i| {
            let module = master.module(i).and_then(|name| Some(sheet.module(name)?.attrs.as_ref()));
            move |name: &str| module.and_then(|a| a.get(name)).or_else(|| sheet.attrs.get(name))
        };
        let mut keep: Vec<bool> =
            master.elements.iter().enumerate().map(|(i, e)| super::fields::wanted(e, attrs(i))).collect();
        master.hang(&mut keep);
        for (i, e) in master.elements.iter().enumerate() {
            let text = e["content"].as_str().unwrap_or("");
            let running = master.slot != Slot::Template || runs(text);
            if keep[i] && e["kind"] == "text" && running && e["id"].is_string() && master.visible(e) {
                out.push((master.source(i), text.contains("{pageNumber}")));
            }
        }
    }
    out
}

/// A text of a decoration that works as a running head or as a folio.
fn runs(text: &str) -> bool {
    const FIELDS: [&str; 7] =
        ["pageNumber", "chapterTitle", "chapterNumber", "partTitle", "partNumber", "firstMark.", "lastMark."];
    text.split('{').skip(1).any(|s| s.starts_with("attr.") || FIELDS.iter().any(|name| s.starts_with(name)))
}
