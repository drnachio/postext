//! The slot that supplies a running head or folio, and where its elements
//! are measured from. Running matter is laid on the sheet, whatever the
//! writing mode of the flow.
use super::Fields;
use crate::{
    DesignRole, Page, Rect, Styles,
    layout::design::geometry::{Frames, references},
    vdt::{DecorationSource, RunningElement, RunningKind, RunningOwner},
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
pub(crate) fn visible(element: &Value, role: DesignRole<'_>, odd: bool, first: bool) -> bool {
    element["enabled"] != false
        && role.accepts(element["pages"].as_str())
        && !(element["parity"] == "odd" && !odd
            || element["parity"] == "even" && odd
            || element["hideOnFirstPage"] == true && first)
}

/// A header or footer as one page uses it.
pub(super) struct Master<'a> {
    pub elements: &'a [Value],
    pub owner: RunningOwner,
    pub header: bool,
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
        let odd = page.index.is_multiple_of(2);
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
        Self {
            elements: elements.map_or(&[], Vec::as_slice),
            owner,
            header,
            frames: Frames {
                band,
                page: trim,
                bleed: page.bleed,
                outer: Some(outer),
                start_right: styles.body.rtl || page.writing.vertical(),
                dpi: styles.page.dpi,
            },
            odd,
            first: page.index == 0,
            role,
        }
    }

    /// The slot was written, by the document or by a style or template.
    pub(super) fn authored(&self, doc: &crate::Document) -> bool {
        self.owner != RunningOwner::Document || !doc.config()[if self.header { "header" } else { "footer" }].is_null()
    }

    fn visible(&self, e: &Value) -> bool {
        visible(e, self.role, self.odd, self.first)
    }

    /// The elements this page draws. One that its fence leaves out takes
    /// with it what stands on it or is sized to it.
    pub(super) fn drawn(&self, fields: &Fields<'_>) -> Vec<bool> {
        let mut keep: Vec<bool> = self.elements.iter().map(|e| fields.wanted(e)).collect();
        if keep.contains(&false) {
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
        for (keep, e) in keep.iter_mut().zip(self.elements) {
            *keep &= self.visible(e);
        }
        keep
    }

    pub(super) fn source(&self, ordinal: usize) -> DecorationSource {
        let id = self.elements[ordinal]["id"].as_str().map(Arc::from);
        if self.header { DecorationSource::Header(id) } else { DecorationSource::Footer(id) }
    }

    pub(super) fn element(&self, ordinal: usize, kind: RunningKind, bounds: Rect) -> RunningElement {
        RunningElement {
            source: self.source(ordinal),
            owner: self.owner.clone(),
            ordinal,
            kind,
            bounds,
            effect: None,
            decorations: 0..0,
            clip: false,
            content: None,
            panel: None,
            href: None,
        }
    }
}

/// Enabled running matter in design order, including empty text fields.
/// Readers paint only occupied elements. A page-faithful editor can also
/// retain a blank title or running head for later editing.
pub(crate) struct Slot<'a> {
    pub definition: &'a Value,
    pub source: DecorationSource,
    frames: Frames,
}

impl Slot<'_> {
    pub fn bounds(&self, width: f64, height: f64) -> Rect {
        self.frames.placement(self.definition, |_| None).rect(width, height)
    }
}

pub(crate) fn slots<'a>(
    styles: &'a Styles,
    page: &Page,
    header: bool,
    role: DesignRole<'a>,
) -> impl Iterator<Item = Slot<'a>> + use<'a> {
    let master = Master::new(styles, page, header, role);
    (0..master.elements.len()).filter_map(move |i| {
        let definition = &master.elements[i];
        master.visible(definition).then(|| Slot { definition, source: master.source(i), frames: master.frames })
    })
}
