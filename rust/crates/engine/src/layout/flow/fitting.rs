//! Accepted inline sizes belong to a particular cut. Fitting a trial
//! cannot modify a shared display or leak a smaller object to the next
//! column, pass, retained composition or old snapshot.
use super::{Content, Error, Item, Result};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Trials {
    accepted: BTreeMap<(usize, u64), Box<Item>>,
    error: Option<Error>,
}

impl Trials {
    pub fn measure(&mut self, items: &[Item], index: usize, room: f64) -> Option<f64> {
        if self.error.is_some() {
            return None;
        }
        let item = items.get(index)?;
        let Content::Display(d) = &item.content else { return None };
        let fitted = match d.picture_fit.as_ref()?.trial(d, room) {
            Ok(Some(fit)) => fit,
            Ok(None) => return None,
            Err(error) => {
                self.error = Some(error);
                return None;
            }
        };
        let height = fitted.depth;
        self.accepted
            .insert((index, height.to_bits()), Box::new(Item { content: Content::Display(fitted), ..item.clone() }));
        Some(height)
    }

    pub fn check(&mut self) -> Result<()> {
        self.error.take().map_or(Ok(()), Err)
    }

    pub fn take(&mut self, index: usize, depth: f64) -> Result<Box<Item>> {
        self.accepted
            .remove(&(index, depth.to_bits()))
            .ok_or_else(|| Error::Layout("missing fitted illustration".into()))
    }
}
