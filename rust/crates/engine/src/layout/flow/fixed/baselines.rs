//! Position one shaped story after frame fitting and before preflight.
//! A trial layout never mutates its cached paragraph.
use super::Plan;
use crate::{Composer, Diagnostic, Page, Result};
use std::sync::Arc;

pub(in crate::layout::flow) fn place(
    plan: &Plan<'_>,
    worker: &mut Composer,
    page: &mut Page,
    findings: &mut Vec<Diagnostic>,
) -> Result<()> {
    let Some(info) = page.composed.as_mut().filter(|info| !info.paths.is_empty()) else { return Ok(()) };
    let info = Arc::make_mut(info);
    let fragments = Arc::make_mut(&mut page.fragments);
    let frames = Arc::make_mut(&mut info.frames);
    let mut overflows = info.overflows.to_vec();
    for (index, path) in std::mem::take(&mut info.paths) {
        let frame = &mut frames[index];
        let parts = &mut fragments[frame.fragments.clone()];
        let at = page.columns[frame.columns.start].bounds.origin();
        if let [part] = parts
            && part.object.is_none()
            && let [row] = Arc::make_mut(&mut part.lines)
            && let Some(excess) = path.place(worker, row, at)?
        {
            part.bounds = row.bounds;
            if excess > 0.01 {
                frame.overflow = frame.overflow.max(excess);
                if let Err(k) = overflows.binary_search(&index) {
                    overflows.insert(k, index);
                }
            }
        } else {
            let mut issue = Diagnostic::warning(
                "textPath",
                format!("{} requires one horizontal line of text on its path", frame.name),
            );
            issue.page = Some(page.index);
            issue.source = parts.first().and_then(|f| plan.chapters.get(f.block.chapter)?.range(f.block.index));
            findings.push(issue.with("frame", frame.name.as_ref()));
        }
    }
    info.overflows = overflows.into();
    Ok(())
}
