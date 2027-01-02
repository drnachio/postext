//! Optional exchange data for renderers without access to the font library.
//! Keep searchable words and offsets in the ordinary line. The display
//! list and the native VDT need no outline serialization at all.
use super::{Record, hex, single_family, value::Value};
use crate::{GlyphCache, Line, Snapshot, paint::letter};
use std::collections::BTreeMap;

pub(super) fn write(book: &Snapshot, line: &Line) -> Value {
    let mut cache = GlyphCache::new(book.fonts(), 0);
    let mut lookup = BTreeMap::new();
    let mut outlines = vec![];
    let mut glyphs = Vec::with_capacity(line.glyphs.len());
    for r in &*line.runs {
        let Some(face) = book.fonts().get(r.font) else { continue };
        let units = face.metrics().units_per_em;
        for g in &line.glyphs[r.glyphs.clone()] {
            let shape = *lookup.entry((r.font, g.id)).or_insert_with(|| {
                if r.space || !face.embedding().outlines {
                    return None;
                }
                let path = cache.outline(r.font, g.id).ok()?;
                if path.is_empty() {
                    return None;
                }
                let index = outlines.len();
                outlines.push(letter::outline(&path));
                Some(index)
            });
            let mut out = Record::default();
            out.set("start", g.cluster)
                .set("end", g.cluster_end)
                .set("id", g.id)
                .set("color", hex(r.color))
                .set("matrix", r.placement(g, units).0)
                .some("outline", shape);
            if shape.is_none() && !r.space {
                // A restricted or bitmap face must be supplied by the host.
                out.set("font", single_family(&face.descriptor().family, r.weight, r.italic, units.into()));
            }
            glyphs.push(out);
        }
    }
    let mut out = Record::default();
    out.set("outlines", outlines).set("glyphs", glyphs);
    out.into()
}
