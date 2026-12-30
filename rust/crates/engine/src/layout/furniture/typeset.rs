//! Measure a running text once for each effective design and width.
//! Another page takes the retained lines when they stand in the same place.
//! Moved lines would keep the rounding of the page they were first set for.
use super::{Design, Fields, Master, master::Slot, section};
use crate::{
    Composer, Error, Result,
    layout::design::{
        art::{Layout, Placed, Source},
        geometry::Placement,
    },
    quality::{RunningFontIssue, RunningFontProblem},
    vdt::{HeadingContent, RunningOwner},
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Key {
    slot: Slot,
    owner: RunningOwner,
    ordinal: usize,
    text: String,
    /// The address can change with the page while the words do not.
    link: String,
    room: [u64; 4],
    at: [u64; 2],
    align: Option<&'static str>,
    /// A part can change it on some pages.
    color: [u8; 4],
}

#[derive(Clone)]
pub(super) struct Text {
    pub placed: Placed,
    pub markers: Option<Arc<[crate::vdt::ConnectorMark]>>,
    pub issues: Arc<[RunningFontIssue]>,
    pub content: Option<Arc<crate::markup::Text>>,
}

#[derive(Default)]
pub(super) struct Texts(BTreeMap<Key, Text>);

impl Texts {
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        plan: &Design<'_>,
        master: &Master<'_>,
        layout: &Layout<'_>,
        fields: &Fields<'_>,
        ordinal: usize,
        place: Placement,
        worker: &mut Composer,
    ) -> Result<Option<Text>> {
        let e = &master.elements[ordinal];
        let text = fields.label(e["content"].as_str().unwrap_or_default(), false, false).0.text;
        let link = e["link"].as_str().map(|l| fields.label(l, false, false).0.text).unwrap_or_default();
        let bits = |v: Option<f64>| v.map_or(u64::MAX, f64::to_bits);
        let at = place.rect(0., 0.);
        let key = Key {
            slot: master.slot,
            owner: master.written(ordinal),
            ordinal,
            text,
            link,
            room: [bits(place.width), bits(place.height), place.room.to_bits(), place.depth.to_bits()],
            at: [at.x.to_bits(), at.y.to_bits()],
            align: place.align,
            color: layout.color(&e["color"]).map_or([0; 4], |c| [c.r, c.g, c.b, c.a]),
        };
        if let Some(known) = self.0.get(&key) {
            return Ok(Some(known.clone()));
        }
        let Some(placed) = layout.element(e, place, worker)? else { return Ok(None) };
        let text = inspect(plan, master, ordinal, &key.text, placed, worker)?;
        if self.0.len() < 2048 {
            self.0.insert(key, text.clone());
        }
        Ok(Some(text))
    }
}

fn inspect(
    plan: &Design<'_>,
    master: &Master<'_>,
    ordinal: usize,
    text: &str,
    placed: Placed,
    worker: &mut Composer,
) -> Result<Text> {
    let e: &Value = &master.elements[ordinal];
    let authored = master.authored(plan.doc);
    let mut issues = Vec::new();
    if let Some(family) = placed.family.as_ref().filter(|_| !placed.lines.is_empty()) {
        let source = master.source(ordinal);
        for l in &placed.lines {
            let found = crate::quality::running::inspect(&l.line, family, &source, worker.fonts(), authored);
            if plan.strict
                && found
                    .iter()
                    .any(|issue| matches!(issue.problem, RunningFontProblem::Family | RunningFontProblem::Missing))
            {
                return Err(Error::MissingFont(family.to_string()));
            }
            issues.extend_from_slice(&found);
        }
    }
    let whole = matches!(placed.element.content, HeadingContent::Text { cut: None, .. });
    let content = (whole && e["overflow"] != "clip" && section::page_element(master, ordinal)).then(|| {
        let rich = (e["inlineMarks"] == true).then(|| crate::markup::inline_affix(text));
        Arc::new(rich.unwrap_or_else(|| crate::markup::Text::plain(text, 0)))
    });
    Ok(Text { placed, markers: None, issues: issues.into(), content })
}
