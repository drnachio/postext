//! A decorative run is empty in logical coordinates. Preserve a Unicode
//! reading for each distinct painted glyph before collapsing its clusters.
//! This also covers ligatures that have no one-scalar cmap equivalent.
use super::{Line, TabPlacement};
use crate::FontId;
use std::collections::{BTreeMap, btree_map::Entry};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Fields {
    pub(super) stops: Box<[TabPlacement]>,
    pub(super) em: f64,
    pub(super) ink: LeaderCodes,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct LeaderCodes(BTreeMap<(FontId, u16), Vec<u16>>);

impl LeaderCodes {
    pub(super) fn include(&mut self, line: &Line) {
        let units: Vec<_> = line.text.encode_utf16().collect();
        for r in line.runs.iter() {
            for g in &line.glyphs[r.glyphs.clone()] {
                if let Entry::Vacant(slot) = self.0.entry((r.font, g.id))
                    && let Some(s) = units.get(g.cluster as usize..g.cluster_end as usize)
                    && !s.is_empty()
                {
                    slot.insert(s.to_vec());
                }
            }
        }
    }
}

impl Line {
    pub(crate) fn retain_leader(&mut self, shape: &Line) {
        Arc::make_mut(self.fields.get_or_insert_with(Default::default)).ink.include(shape);
    }

    /// The original UTF-16 cluster for a painted leader glyph, if any.
    /// Use this to map decorative glyphs in a subset font. The text belongs
    /// to the pattern only. Keep the leader outside reading order and copy.
    pub fn leader_units(&self, face: FontId, glyph: u16) -> Option<&[u16]> {
        self.fields.as_ref()?.ink.0.get(&(face, glyph)).map(Vec::as_slice)
    }
}
