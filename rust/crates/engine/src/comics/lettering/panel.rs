//! Native panel lettering. Retain the worker to reuse measurement
//! buffers and the latest fully composed panels.
mod arrange;
mod item;
mod output;
mod piece;
mod plan;

use super::placement::PanelArea;
use crate::{CancellationToken, FontLibrary, Result, Typesetter};
pub use item::{ItemOptions, Join, JoinMode, LetterItem, PanelLimits, PanelPolicy, Voice};
pub use output::{Balloon, BalloonShape, LetterConflict, Lettered, PrintedSource};
pub use plan::PanelPlan;
use std::collections::VecDeque;

struct Cached {
    panel: PanelArea,
    policy: PanelPolicy,
    result: Lettered,
}

impl Cached {
    fn matches(&self, panel: &PanelArea, items: &[LetterItem], policy: &PanelPolicy, base: usize) -> bool {
        self.result.inputs().len() == items.len()
            && self.panel == *panel
            && self.policy == *policy
            && self.result.inputs().iter().zip(items).all(|(stored, item)| stored.matches(item, base))
    }
}

/// Reusable buffers for shaping and placing comic panel lettering.
/// The default worker retains at most 32 finished panels.
pub struct Letterer {
    fit: piece::Fitter,
    fonts: Option<FontLibrary>,
    capacity: usize,
    panels: VecDeque<Cached>,
}

impl Default for Letterer {
    fn default() -> Self {
        Self::new(32)
    }
}

impl Letterer {
    /// Retain the most recently used panels up to the supplied count.
    /// Use zero to keep only the reusable measurement buffers.
    pub fn new(capacity: usize) -> Self {
        Self { fit: piece::Fitter::default(), fonts: None, capacity, panels: VecDeque::new() }
    }

    /// Drop cached inputs and layouts. Results already handed to a
    /// caller remain valid.
    pub fn clear(&mut self) {
        self.panels.clear();
        self.fonts = None;
    }

    /// Construct and solve a panel, leaving every alternative available
    /// for inspection. This operation bypasses the final panel cache.
    pub fn plan<'a>(
        &mut self,
        worker: &mut Typesetter,
        panel: &'a PanelArea,
        items: &'a [LetterItem],
        policy: &PanelPolicy,
        cancel: &CancellationToken,
    ) -> Result<PanelPlan<'a>> {
        cancel.check()?;
        plan::Job { fit: &mut self.fit, worker, policy, cancel }.plan(
            panel,
            items,
            plan::origin(items, policy.limits, cancel)?,
        )
    }

    /// Return positioned text and unrounded paths for a complete panel.
    pub fn compose(
        &mut self,
        worker: &mut Typesetter,
        panel: &PanelArea,
        items: &[LetterItem],
        policy: &PanelPolicy,
    ) -> Result<Lettered> {
        self.compose_with(worker, panel, items, policy, &CancellationToken::new())
    }

    /// Like [`Self::compose`], with cancellation during measurement,
    /// search and output. Uniformly shifted source positions can reuse
    /// the same retained panel. The font inventory and policy must match.
    pub fn compose_with(
        &mut self,
        worker: &mut Typesetter,
        panel: &PanelArea,
        items: &[LetterItem],
        policy: &PanelPolicy,
        cancel: &CancellationToken,
    ) -> Result<Lettered> {
        cancel.check()?;
        let base = plan::origin(items, policy.limits, cancel)?;
        let same = self.fonts.as_ref().is_some_and(|f| f.same_catalog(worker.fonts()));
        if same && let Some(i) = self.panels.iter().position(|entry| entry.matches(panel, items, policy, base)) {
            cancel.check()?;
            let saved = self.panels.remove(i).unwrap();
            let mut result = saved.result.clone();
            result.base = base;
            self.panels.push_front(saved);
            return Ok(result);
        }
        let result =
            plan::Job { fit: &mut self.fit, worker, policy, cancel }.plan(panel, items, base)?.finish(cancel)?;
        if self.capacity > 0 {
            let entry = Cached { panel: panel.clone(), policy: policy.clone(), result: result.clone() };
            cancel.check()?;
            if !same {
                self.clear();
                self.fonts = Some(worker.fonts().clone());
            }
            if self.panels.len() == self.capacity {
                self.panels.pop_back();
            }
            self.panels.push_front(entry);
        }
        Ok(result)
    }
}
