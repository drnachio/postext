//! Keep the script on the same conditional, substitution and index projection
//! as prose. Ranges stay local so moving a block does not visit its panels.
use super::{delta, rewrite::Projection};
use crate::{
    Error, Offset, Result, Source,
    comics::{Properties, Script, SplitList},
};
use std::{ops::Range, sync::Arc};

impl Projection<'_> {
    pub(super) fn comic(&self, source: &Source, front: Offset, at: Offset, len: Offset) -> Result<Option<Script>> {
        let raw = self.text.get(at.utf8..at.utf8 + len.utf8).ok_or(Error::InvalidPosition)?;
        let Some(mut page) = Script::parse(raw)? else { return Ok(None) };
        if !self.changed() {
            return Ok(Some(page));
        }
        let origin = self.original(at.utf16);
        let unit = |n: usize| self.original(at.utf16 + n).saturating_sub(origin);
        let pos = |n: usize| source.at_utf16(front.utf16 + origin + n);
        let range = |r: &mut Range<usize>| *r = unit(r.start)..unit(r.end);
        page.length = delta(pos(0)?, pos(unit(page.length.utf16))?);
        if let Some(r) = page.properties.sources.get("split") {
            let start = unit(r.start);
            let base = pos(start)?;
            let restore = |v: Offset| -> Result<Offset> { Ok(delta(base, pos(unit(r.start + v.utf16))?)) };
            let restore = |v: &mut Range<Offset>| -> Result<()> {
                *v = restore(v.start)?..restore(v.end)?;
                Ok(())
            };
            split(&mut page.split.tree, &restore)?;
            for issue in &mut page.split.issues {
                restore(&mut issue.source)?;
            }
        }
        let props = |p: &mut Properties| {
            if let Some(r) = &mut p.range {
                range(r);
            }
            p.sources.values_mut().for_each(range);
        };
        props(&mut page.properties);
        page.stray.iter_mut().for_each(range);
        for panel in &mut page.panels {
            props(&mut panel.properties);
            range(&mut panel.source);
            range(&mut panel.header);
            if let Some(r) = &mut panel.text {
                range(r);
            }
            for item in &mut panel.items {
                props(&mut item.properties);
                range(&mut item.label);
                let from = item.content.start;
                range(&mut item.content);
                let map = |i: usize| unit(from + i).saturating_sub(item.content.start);
                let old = item.text.clone();
                item.text.set_map((0..old.units()).map(|i| map(old.original(i).unwrap())));
                if old.jumps.iter().any(|j| j.escaped || j.reading) {
                    for j in Arc::make_mut(&mut item.text.jumps) {
                        if let Ok(index) = old.jumps.binary_search_by_key(&j.display, |j| j.display) {
                            j.reading = old.jumps[index].reading;
                            j.escaped = old.jumps[index].escaped;
                        }
                    }
                }
                if old.spans.iter().any(|s| s.replacement.is_some()) {
                    for s in Arc::make_mut(&mut item.text.spans) {
                        if let Some(r) = &mut s.replacement {
                            *r = map(r.start)..map(r.end);
                        }
                    }
                }
            }
        }
        Ok(Some(page))
    }
}
fn split(list: &mut SplitList, range: &impl Fn(&mut Range<Offset>) -> Result<()>) -> Result<()> {
    range(&mut list.source)?;
    for item in &mut list.items {
        range(&mut item.token)?;
        range(&mut item.source)?;
        if let Some(children) = &mut item.children {
            split(children, range)?;
        }
    }
    Ok(())
}
