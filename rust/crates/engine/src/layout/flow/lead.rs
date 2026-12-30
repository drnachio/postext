//! A paragraph that introduces a list, a poem or a formula keeps its last
//! line with the start of what it introduces.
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
    // A space written between them parts them.
    if !matches!(item.role, Role::Paragraph) || next.skip > 0. {
        return None;
    }
    let gap = item.style.after.max(next.style.before);
    if matches!(next.role, Role::Formula) {
        let kept = plan.styles.settings["math"]["keepWithLeadIn"] == true && !directed(plan, item, next);
        return kept.then(|| FlowLead { gap, need: next.height(), ..Default::default() });
    }
    // A list may open a box or a group of columns. It is no less the list.
    let directed = directed(plan, item, next);
    let next = first(next)?;
    let gap = item.style.after.max(next.style.before);
    let verse =
        |it: &Item| plan.chapters.get(it.id.chapter).and_then(|c| c.block(it.id.index)).is_some_and(|b| b.verse);
    let body = &plan.styles.settings["bodyText"];
    let list = matches!(next.role, Role::ListItem(_));
    let colon = || introduces(paragraph);
    let poem = matches!(next.role, Role::Paragraph) && verse(next) && !verse(item);
    if directed || !(poem || list && body["keepColonWithList"] != false && colon()) {
        return None;
    }
    let leading = next.height();
    let mut need = if list { plan.styles.body.text.leading } else { 0. };
    if !list || body["colonListRoom"] != "line" {
        need = need.max(first_lines(body, next, list) as f64 * leading);
    }
    Some(FlowLead { block: 0, gap, snap: list && next.style.snap_top == Some(true), need, whole: list })
}

/// Whether an instruction that prints nothing stands between two items. It parts
/// words from a list, a poem or a formula. The place of a list that the book
/// makes, such as `:::toc`, is no instruction.
fn directed(plan: &Geometry<'_>, item: &Item, next: &Item) -> bool {
    let Some(chapter) = plan.chapters.get(item.id.chapter) else { return false };
    let between = item.id.index + 1..next.id.index;
    item.id.chapter == next.id.chapter
        && between
            .filter_map(|i| chapter.block(i))
            .any(|b| matches!(&b.kind, crate::BlockKind::Directive(name) if matches!(&**name, "numbering" | "terms")))
}

/// The first text of a block, which may be a box.
fn first(item: &Item) -> Option<&Item> {
    match &item.content {
        Content::Text { .. } => Some(item),
        Content::Inset(frame) => frame.items().next().and_then(first).filter(|i| matches!(i.role, Role::ListItem(_))),
        _ => None,
    }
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
