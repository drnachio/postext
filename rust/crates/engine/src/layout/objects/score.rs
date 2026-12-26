//! A score in the text: one block for each system, so that it runs on over
//! columns and pages without ever cutting a staff.
use super::{Content, Display, Item, Plan};
use crate::{
    Block, BlockId, Diagnostic, Rect,
    engraving::{EngravedSystem, ScoreStyle},
    vdt::{Object, Role},
};
use serde_json::{Value, json};
use std::{borrow::Cow, sync::Arc};

/// A room of two staves and a half stands for a score without its notes.
const BLANK: f64 = 2.5;

fn waiting(diagnostics: &mut Vec<Diagnostic>, plan: &Plan<'_>, id: BlockId) {
    let mut d = Diagnostic::warning("score-engraving", "a music score waits for its engraved systems");
    d.source = plan.chapters[id.chapter].range(id.index);
    diagnostics.push(d);
}

pub(in crate::layout) fn systems(
    plan: &Plan<'_>,
    b: &Block,
    id: BlockId,
    measure: f64,
    body: &crate::ParagraphStyle,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Item> {
    let Some(score) = b.model.as_deref() else { return vec![] };
    let page = &plan.styles.page;
    let style = ScoreStyle::of(plan.styles, b.attrs.get("style").map(String::as_str));
    // Every score is drawn for the column of the text. A narrower room,
    // such as a box, reduces it.
    let column = page.frames(0, false).first().map_or(measure, |r| page.page_to_flow(page.trim()).bounds(*r).width);
    let engraving = style.engraving(plan.doc, score, column);
    let mut alt = b.attrs.get("alt").map(|s| s.trim().to_owned()).unwrap_or_default();
    if alt.is_empty() {
        alt = engraving.map(|e| e.name()).unwrap_or_default();
    }
    let blank = EngravedSystem { width: column, height: style.staff() * BLANK, svg: "".into() };
    let drawn = engraving.map_or(std::slice::from_ref(&blank), |e| &e.systems);
    if engraving.is_none() {
        waiting(diagnostics, plan, id);
    }
    let count = drawn.len();
    let mut look = super::display_style(body);
    look.writing = page.writing;
    drawn
        .iter()
        .enumerate()
        .map(|(i, system)| {
            let scale = if system.width > measure { measure / system.width } else { 1. };
            let bounds = Rect::new(0., 0., system.width * scale, system.height * scale);
            let mut own = look.clone();
            own.before = if i == 0 { style.before() } else { style.gap() };
            own.after = if i + 1 == count { style.after() } else { 0. };
            own.snap = i + 1 == count;
            let alt = match i {
                0 => alt.as_str().into(),
                _ => format!("{alt} ({}/{count})", i + 1).trim_start().into(),
            };
            let object =
                Object::Vector { bounds, svg: style.picture(&[(0., system)], system.width, system.height), alt };
            Item {
                skip: 0.,
                id,
                role: Role::Score,
                anchor: b.attrs.get("id").filter(|_| i == 0).map(|s| s.as_str().into()),
                style: Arc::new(own),
                content: Content::Display(Display {
                    columns: 1,
                    frame: None,
                    caption: None,
                    caption_background: None,
                    resource_note: None,
                    picture_fit: None,
                    adjust: Default::default(),
                    divided: None,
                    margin: None,
                    floating: None,
                    wrap: None,
                    refused: None,
                    aside: false,
                    object: Some(Arc::new(object)),
                    lines: Arc::new([]),
                    depth: bounds.height,
                }),
            }
        })
        .collect()
}

/// A score of the catalog as the single picture of its systems, drawn for
/// the width it is set at.
pub(super) fn example<'a>(plan: &Plan<'_>, spec: &'a Value, width: f64) -> Cow<'a, Value> {
    if spec["kind"] != "score" {
        return Cow::Borrowed(spec);
    }
    let score = &spec["score"];
    let style = ScoreStyle::of(plan.styles, score["styleId"].as_str());
    let engraving = style.engraving(plan.doc, score, width);
    let mut rows = Vec::new();
    let mut depth = 0.;
    for system in engraving.iter().flat_map(|e| &e.systems) {
        if !rows.is_empty() {
            depth += style.gap();
        }
        rows.push((depth, system));
        depth += system.height;
    }
    if rows.is_empty() {
        depth = style.staff() * BLANK;
    }
    let full = rows.iter().map(|(_, s)| s.width).fold(width, f64::max);
    let mut entry = spec.clone();
    entry["svg"] = json!(&*style.picture(&rows, full, depth));
    entry["width"] = json!(full);
    entry["height"] = json!(depth);
    let named = |v: &Value| !super::text(v).trim().is_empty();
    if let Some(e) = engraving
        && !named(&entry["alt"])
        && !named(&entry["altText"])
    {
        entry["altText"] = e.name().into();
    }
    Cow::Owned(entry)
}

/// The room that the systems kept with this one still need below it.
pub(in crate::layout) fn kept(
    styles: &crate::Styles,
    chapters: &[Arc<crate::ParsedChapter>],
    items: &[Item],
    i: usize,
) -> Option<(f64, f64)> {
    let item = &items[i];
    let same = |it: &&Item| matches!(it.role, Role::Score) && it.id == item.id;
    if !items.get(i + 1).is_some_and(|n| same(&n)) {
        return None;
    }
    let index = items[..i].iter().rev().take_while(same).count();
    let count = index + items[i..].iter().take_while(same).count();
    let b = chapters.get(item.id.chapter)?.block(item.id.index)?;
    let least = ScoreStyle::of(styles, b.attrs.get("style").map(String::as_str)).least();
    let whole = count < least.saturating_mul(2);
    let span = match index {
        0 if whole => count,
        0 => least,
        _ if !whole && index == count - least => least,
        _ => return None,
    };
    let rest = items[i + 1..i + span].iter();
    let need = rest.enumerate().map(|(k, n)| n.height() + if k > 0 { n.style.before } else { 0. }).sum::<f64>();
    (span > 1).then(|| (items[i + 1].style.before, need))
}
