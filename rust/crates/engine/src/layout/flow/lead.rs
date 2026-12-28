//! A paragraph that introduces a list or a poem keeps its last line with
//! the start of what it introduces.
use super::{Content, FlowLead, Geometry, Item};
use crate::{Paragraph, vdt::Role};
use postext_layout::paginate::{OrphanWidowConfig, choose_paragraph_split};

/// Whether the words end with a colon, which ties them to a list below.
pub(in crate::layout) fn introduces(paragraph: &Paragraph) -> bool {
    let line = paragraph.lines.last();
    line.is_some_and(|l| l.text.trim_end().ends_with([':', '：', '︰', '﹕']))
}

/// The rule between two consecutive blocks, if there is one. The caller
/// fills in the position of the first.
pub(super) fn between(plan: &Geometry<'_>, item: &Item, next: &Item) -> Option<FlowLead> {
    let Content::Text { paragraph, .. } = &item.content else { return None };
    if !matches!(item.role, Role::Paragraph) || !matches!(next.content, Content::Text { .. }) {
        return None;
    }
    let verse =
        |it: &Item| plan.chapters.get(it.id.chapter).and_then(|c| c.block(it.id.index)).is_some_and(|b| b.verse);
    let body = &plan.styles.settings["bodyText"];
    let list = matches!(next.role, Role::ListItem(_));
    let colon = || introduces(paragraph);
    let poem = matches!(next.role, Role::Paragraph) && verse(next) && !verse(item);
    if !(poem || list && body["keepColonWithList"] != false && colon()) {
        return None;
    }
    let leading = next.height();
    let gap = item.style.after.max(next.style.before);
    let mut need = if list { plan.styles.body.text.leading } else { 0. };
    if !list || body["colonListRoom"] != "line" {
        need = need.max(first_lines(body, next, list) as f64 * leading);
    }
    Some(FlowLead { block: 0, gap, snap: list && next.style.snap_top == Some(true), need, whole: list })
}

/// The fewest lines of a block that may stand at the foot of a column.
fn first_lines(body: &serde_json::Value, item: &Item, list: bool) -> u32 {
    let lines = item.lines() as u32;
    let number = |k: &str, default: f64| body[k].as_f64().unwrap_or(default);
    let rules = OrphanWidowConfig {
        avoid_orphans: item.style.orphans > 1 && !(list && body["avoidOrphansInLists"] == false),
        orphan_min_lines: item.style.orphans as u32,
        orphan_penalty: number("orphanPenalty", 1000.),
        avoid_widows: item.style.widows > 1 && !(list && body["avoidWidowsInLists"] == false),
        widow_min_lines: item.style.widows as u32,
        widow_penalty: number("widowPenalty", 1000.),
        slack_weight: number("slackWeight", 10.),
    };
    (1..lines.min(64)).find(|&fit| choose_paragraph_split(lines, fit, rules).split_at > 0).unwrap_or(lines)
}
