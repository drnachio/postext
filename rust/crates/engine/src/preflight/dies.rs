//! What the maker of a die, or the binder, would send back.
use super::{Check, Level, PreflightIssue, Scan, page::excerpt};
use crate::{
    BlockId, BlockKind, CancellationToken, Page, PlacedLine, Rect, Result, SourceRange,
    paint::outline::{distance, polygons},
    vdt::LineRole,
};

/// The closest that a hole can be to the trim, in millimetres.
const CLEAR: f64 = 3.;

impl Scan<'_> {
    /// Dies that no shape defines: those of the page list, then those of the
    /// text.
    pub(super) fn unknown_dies(&mut self) {
        let styles = &self.view.styles;
        let offset = self.options.page_offset;
        let missing = |id: &str| !crate::layout::die_defined(styles, id);
        let issue = |id: &str, page: usize| {
            PreflightIssue::new(Check::DieCutUnknown(id.to_owned()), Level::Warning, page + offset)
        };
        for placed in crate::style::array(&styles.settings["dieCuts"]["pages"]) {
            if let Some(id) = placed["die"].as_str().filter(|id| missing(id)) {
                self.report.issues.push(issue(id, 0));
            }
        }
        let view = self.view;
        for chapter in 0.. {
            let Some(parsed) = view.chapter(chapter) else { break };
            for (index, b) in parsed.blocks().enumerate() {
                if !matches!(&b.kind, BlockKind::Begin(name) if &**name == "diecut") {
                    continue;
                }
                let die = b.attrs.get("die").map(|d| d.trim()).unwrap_or_default();
                if missing(die) {
                    let id = BlockId { chapter, index };
                    let after = |p: &Page| p.fragments.iter().any(|f| f.block >= id);
                    let page = view.pages().position(after).unwrap_or(0);
                    self.report.issues.push(issue(die, page).at(None, parsed.range(index)));
                }
            }
        }
    }

    pub(super) fn dies(&mut self, p: &Page, cancel: &CancellationToken) -> Result<()> {
        let Some(cut) = p.die_cut.as_ref().filter(|c| !c.holes.is_empty()) else { return Ok(()) };
        let limits = self.limits;
        let clear = CLEAR / 25.4 * limits.dpi;
        let number = p.index + self.options.page_offset;
        let mut lines: Vec<(Rect, &PlacedLine, Option<SourceRange>)> = vec![];
        for f in p.fragments.iter().filter(|f| !f.floating).chain(p.floats()) {
            for l in f.painted_lines().iter().filter(|l| !l.text().trim().is_empty()) {
                let local = matches!(l.role, LineRole::Cell(..) | LineRole::Caption | LineRole::ResourceNote);
                // Where the letters stand, at either end of the line.
                let ink = l.advance_bounds();
                let at = if local { f.transform.bounds(ink) } else { ink };
                lines.push((at, l, self.view.source(f.block)));
            }
        }
        // The spine is to the left of a right-hand page, unless the book is
        // bound on the right.
        let left = self.view.styles.page.recto(p.index) != self.view.styles.page.right_binding;
        for hole in cut.holes.iter() {
            cancel.check()?;
            let b = hole.bounds;
            let mut issue = |check, level, rect, source| {
                self.report.issues.push(PreflightIssue::new(check, level, number).at(Some(rect), source))
            };
            let sides = [b.x - p.trim.x, p.trim.right() - b.right()];
            let (spine, fore) = if left { (sides[0], sides[1]) } else { (sides[1], sides[0]) };
            if spine < clear {
                issue(Check::DieCutGutter(hole.die.to_string()), Level::Critical, b, None);
            }
            let near = fore.min(b.y - p.trim.y).min(p.trim.bottom() - b.bottom());
            if near < clear {
                let check = Check::DieCutTrim { die: hole.die.to_string(), distance: limits.mm(near) };
                issue(check, if near < 0. { Level::Critical } else { Level::Warning }, b, None);
            }
            let reach = (hole.clearance - 1.).max(0.);
            let around = Rect::new(b.x - reach, b.y - reach, b.width + 2. * reach, b.height + 2. * reach);
            let edge = polygons(&hole.path);
            let mut worst: Option<(f64, &(Rect, &PlacedLine, _))> = None;
            for line in lines.iter().filter(|(at, ..)| at.intersects(around)) {
                let d = distance(line.0, &edge);
                if (d == 0. || d < reach) && worst.is_none_or(|(old, _)| d < old) {
                    worst = Some((d, line))
                }
            }
            if let Some((d, &(rect, line, source))) = worst {
                let die = hole.die.to_string();
                let check = Check::DieCutText { die, distance: limits.mm(d), text: excerpt(line.text()) };
                issue(check, Level::Warning, rect, source);
            }
        }
        Ok(())
    }
}
