//! Source-owned heading transitions. A section lasts until a new
//! opening, a closing heading or a part divider. It can span chapters.
use super::{Plan, outline::Outline};
use crate::{BlockId, HeadingSection, Page, vdt::Role};
use serde_json::Value;
use std::sync::Arc;

impl Outline {
    pub(super) fn section(&mut self, block: BlockId, level: u8, index: usize, style: &Value) {
        let Some(id) = style["id"].as_str().filter(|s| !s.is_empty()) else { return };
        let opens = ["header", "footer", "margins", "layout", "bodyStyle"].iter().any(|&k| {
            let v = &style[k];
            v.is_object() || v.as_str().is_some_and(|s| !s.is_empty())
        }) || style["palette"].as_object().is_some_and(|v| !v.is_empty());
        if opens {
            self.sections.insert(
                block,
                Arc::new(HeadingSection {
                    block,
                    level,
                    index,
                    style: id.into(),
                    until_heading: style["sectionEnd"] == "heading",
                }),
            );
        }
    }

    pub(super) fn transition(&self, current: &mut Option<Arc<HeadingSection>>, block: BlockId, level: u8) {
        if let Some(next) = self.sections.get(&block) {
            *current = Some(next.clone());
        } else if current.as_ref().is_some_and(|s| level <= s.level || s.until_heading) {
            *current = None;
        }
    }
}

pub(super) fn apply(plan: &Plan<'_>, page: &mut Page) {
    if plan.outline.sections.is_empty() {
        return;
    }
    if page.part_opener().is_some() {
        page.section = None;
    }
    page.opening_section = page.section.clone();
    let first = page.fragments.iter().position(|f| !f.floating);
    for (i, f) in page.fragments.iter().enumerate() {
        if let Role::Heading(level) = f.role
            && page.part_band.as_ref().is_none_or(|b| b.fragment != i)
        {
            plan.outline.transition(&mut page.section, f.block, level);
            if first == Some(i) {
                page.opening_section = page.section.clone();
            }
        }
    }
}
