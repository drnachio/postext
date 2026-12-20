//! A linked story has a single text scale. Retry its own slots only
//! after the final receiver overflows. As in the ordinary fit ladder,
//! try the smallest scale first and bisect toward the largest fit.
use super::{Content, Item};
use serde_json::Value;

#[derive(Default)]
pub(super) struct Search {
    steps: Vec<f64>,
    current: usize,
    lo: usize,
    hi: usize,
}
impl Search {
    pub fn scale(&self) -> Option<f64> {
        self.steps.get(self.current).copied()
    }
    pub fn retry(&mut self, story: &[Item], fit: &Value, overflow: f64) -> bool {
        let short = overflow > 0.5;
        if self.steps.is_empty() {
            if !short
                || fit["shrinkText"] == false
                || !story.iter().all(|i| matches!(i.content, Content::Text { .. } | Content::Control(_)))
            {
                return false;
            }
            self.steps = super::super::trials::scales(fit["minScale"].as_f64().unwrap_or(0.9).clamp(0.1, 1.));
            if self.steps.is_empty() {
                return false;
            }
            self.current = self.steps.len() - 1;
            self.hi = self.current;
            return true;
        }
        if self.lo == self.hi || (short && self.current == self.hi) {
            return false;
        }
        if short {
            self.lo = self.current + 1;
        } else {
            self.hi = self.current;
        }
        let next = (self.lo + self.hi) / 2;
        if next == self.current {
            return false;
        }
        self.current = next;
        true
    }
}
