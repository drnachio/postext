//! Frames of composed pages that do not hold their content, and what would
//! make them hold it.
use crate::utf16::Utf16 as _;
use crate::{
    ComposedPage, FitChange, FitStep, Page, ReflowChange, Snapshot, SourceRange,
    vdt::{LineRole, Shortfall},
};
use std::sync::Arc;

/// Content that passes the foot of a frame, where it is printed.
#[derive(Clone, Debug, PartialEq)]
pub struct OversetNotice {
    /// Zero-based physical page.
    pub page: usize,
    /// Template of the page.
    pub template: Arc<str>,
    /// Zero-based ordinal of the page fence within its chapter.
    pub fence: usize,
    /// Name of the frame.
    pub frame: Arc<str>,
    /// JSON pointer to the frame in the configuration.
    pub path: Arc<str>,
    /// What does not fit, in millimetres.
    pub excess: f64,
    /// What was tried, in order.
    pub steps: Box<[FitStep]>,
    /// The scale at which its text was left.
    pub scale: f64,
    /// The scale at which its pictures were left, if they got smaller.
    pub pictures: Option<f64>,
    /// Changes that make it fit. All but the shorter text were tried on the
    /// page.
    pub changes: Vec<FitChange>,
    /// The content of the frame.
    pub source: Option<SourceRange>,
    /// The name of the template on the page fence.
    pub template_source: Option<SourceRange>,
}

impl Snapshot {
    /// The frames that are short of their content, page by page. A frame on
    /// the last page that its content can go on to is a diagnostic instead.
    pub fn overset_notices(&self) -> Vec<OversetNotice> {
        let limits = self.diagnostics().iter().filter(|d| d.code == "frameContinuationLimit");
        let last: std::collections::BTreeSet<_> = limits.filter_map(|d| d.page).collect();
        let mut out = vec![];
        for page in self.pages() {
            let Some(sheet) = page.composed.as_deref() else { continue };
            for &i in &sheet.overflows {
                let frame = &sheet.frames[i];
                let received = frame.continued_from.is_some() || (sheet.modules.is_some() && frame.fence.is_some());
                if received && last.contains(&page.index) {
                    continue;
                }
                out.push(self.overset(page, sheet, i));
            }
        }
        out
    }

    fn overset(&self, page: &Page, sheet: &ComposedPage, i: usize) -> OversetNotice {
        let frame = &sheet.frames[i];
        let mm = self.styles().page.dpi / 25.4;
        let mut known = sheet.shortfalls.0.as_deref().unwrap_or_default().iter();
        let found = known.find(|s| s.frame == frame.name).cloned();
        let Shortfall { steps, changes, .. } = found.unwrap_or_else(|| Shortfall {
            frame: frame.name.clone(),
            steps: [FitStep::Free].into(),
            changes: Default::default(),
        });
        let mut changes = changes.into_vec();
        changes.extend(self.shorter(page, sheet, i));
        let pictures = sheet.log.iter().filter(|e| e.frame == frame.name).find_map(|e| match e.change {
            ReflowChange::Pictures { scale } => Some(scale),
            _ => None,
        });
        OversetNotice {
            page: page.index,
            template: sheet.template.clone(),
            fence: sheet.index,
            frame: frame.name.clone(),
            path: frame.config_path.clone(),
            excess: (frame.overflow / mm * 10. + 0.5).floor() / 10.,
            steps,
            scale: frame.scale,
            pictures,
            changes,
            source: self.frame_source(page.index, &frame.name),
            template_source: self.page_attribute(page.index, "template"),
        }
    }

    /// The lines that do not fit, at the characters of a full line.
    fn shorter(&self, page: &Page, sheet: &ComposedPage, i: usize) -> Option<FitChange> {
        let frame = &sheet.frames[i];
        let words = |i: usize| match page.heading_band(i) {
            Some(title) => &title.ordinary,
            None => &page.fragments[i].lines,
        };
        let fragments = frame.fragments.clone().filter(|&i| page.fragments[i].object.is_none());
        let lines: Vec<_> = fragments
            .flat_map(|i| words(i).iter().map(move |l| (&page.fragments[i], l)))
            .filter(|(_, l)| matches!(l.role, LineRole::Body | LineRole::Generated) && !l.text().is_empty())
            .collect();
        let full: Vec<_> = lines.iter().filter(|(_, l)| !l.line.last).collect();
        let length = |&&(f, l): &&(&_, &_)| self.exchange_line_text(f, l).as_ref().utf16_len();
        let (total, count) = if full.is_empty() {
            (lines.iter().map(|l| length(&l)).sum::<usize>(), lines.len())
        } else {
            (full.iter().map(length).sum(), full.len())
        };
        let depth = lines.iter().map(|(_, l)| l.line.height).sum::<f64>() / lines.len() as f64 * frame.scale;
        if lines.is_empty() || depth <= 0. {
            return None;
        }
        let over = (frame.overflow / depth - 1e-6).ceil();
        let characters = (over * total as f64 / count as f64).ceil() as usize;
        Some(FitChange::Shorter { characters })
    }
}
