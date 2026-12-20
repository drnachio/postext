//! Invariant order for one grid of a resolved template. Text measures,
//! available areas and resulting rectangles belong to a single trial.
use super::{Template, array, references::anchor};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GridAnchor {
    /// Position relative to the primary member's unshifted design.
    Relative,
    /// Position directly against an earlier member of this cell.
    Local(usize),
    /// Resolve against the page or a named group during this trial.
    External,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct GridMember {
    pub index: usize,
    pub anchor: GridAnchor,
}

#[derive(Clone, Debug)]
pub(crate) struct GridOrder {
    source: Box<[usize]>,
    pub cells: Vec<Range<usize>>,
    pub members: Vec<GridMember>,
    pub independent: bool,
}

impl GridOrder {
    fn new(design: &Template, group: usize, source: &[usize]) -> Self {
        let mut order = Self {
            source: source.into(),
            cells: Vec::with_capacity(source.len()),
            members: Vec::with_capacity(source.len()),
            independent: !source.is_empty(),
        };
        let Some(items) = design.groups()[group]["items"].as_array() else {
            for &k in source {
                order.push(design, k);
                let n = order.members.len();
                order.cells.push(n - 1..n);
            }
            return order;
        };
        // A module uses page-relative indices. Limit the lookup to the
        // actual members of this step, excluding any collapsed siblings.
        let mut available = source
            .iter()
            .filter_map(|&i| Some((design.frames()[i]["name"].as_str()?, (i, usize::MAX))))
            .collect::<BTreeMap<_, _>>();
        for item in items {
            let at = order.members.len();
            for name in array(&item["frames"]).iter().filter_map(|v| v.as_str()) {
                if let Some((index, position)) = available.get_mut(name) {
                    order.independent &= *position == usize::MAX;
                    *position = order.members.len();
                    order.push(design, *index);
                }
            }
            let end = order.members.len();
            if end == at {
                continue;
            }
            let cell = &mut order.members[at..end];
            if cell.len() > 2 {
                cell[1..].sort_by_key(|m| design.placement_rank(m.index));
                for (offset, slot) in cell.iter().enumerate() {
                    if let Some(name) = design.frames()[slot.index]["name"].as_str()
                        && let Some((_, pos)) = available.get_mut(name)
                    {
                        *pos = at + offset;
                    }
                }
            }
            for (i, member) in cell.iter_mut().enumerate().skip(1) {
                let frame = &design.frames()[member.index];
                if let Some(name) = anchor(frame) {
                    let Some(&(k, pos)) = available.get(name).filter(|(_, pos)| (at..end).contains(pos)) else {
                        order.independent = false;
                        continue;
                    };
                    order.independent &= pos < at + i;
                    member.anchor = GridAnchor::Local(k);
                }
            }
            order.independent &= anchor(&design.frames()[cell[0].index]).is_none();
            order.cells.push(at..end);
        }
        order.independent &= order.members.len() == source.len();
        order
    }

    fn push(&mut self, design: &Template, index: usize) {
        let target =
            if anchor(&design.frames()[index]).is_some() { GridAnchor::External } else { GridAnchor::Relative };
        self.members.push(GridMember { index, anchor: target });
    }
}

impl Template {
    pub(crate) fn grid_order(&self, group: usize, members: &[usize]) -> Cow<'_, GridOrder> {
        let plans = self.grids.get_or_init(|| (0..self.groups().len()).map(|_| OnceLock::new()).collect());
        let plan = plans[group].get_or_init(|| Box::new(GridOrder::new(self, group, members)));
        if plan.source.as_ref() == members {
            Cow::Borrowed(plan)
        } else {
            // A transfer can hide a subset. Its temporary order never
            // changes the cached order for other sheets.
            Cow::Owned(GridOrder::new(self, group, members))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn gallery(anchor: &str) -> Template {
        Template::new(
            json!({"frames":[
                {"name":"body"},
                {"name":"note","placement":{"anchor":{"to":anchor}}},
                {"name":"caption","placement":{"anchor":{"to":"#body"}}},
                {"name":"title"}
            ],"groups":[{"kind":"grid","name":"cards","frames":["body","note","caption"],
                "items":[{"frames":["body","note","caption"]}]}]}),
            vec![],
        )
    }

    #[test]
    fn temporary_membership_cannot_overwrite_the_shared_order() {
        let design = gallery("#caption");
        let all = [0, 1, 2];
        let first = design.grid_order(0, &all);
        assert!(first.independent);
        assert_eq!(first.members.iter().map(|m| m.index).collect::<Vec<_>>(), [0, 2, 1]);
        assert_eq!(first.members[1].anchor, GridAnchor::Local(0));
        assert_eq!(first.members[2].anchor, GridAnchor::Local(2));
        let hidden = design.grid_order(0, &[0, 1]);
        assert!(!hidden.independent);
        assert_eq!(hidden.members[1].anchor, GridAnchor::External);
        let later = design.grid_order(0, &all);
        assert!(std::ptr::eq(first.as_ref(), later.as_ref()));
    }

    #[test]
    fn a_cycle_an_external_anchor_or_an_unclaimed_member_requires_the_general_placement() {
        for target in ["#title", "#note", "#missing"] {
            assert!(!gallery(target).grid_order(0, &[0, 1, 2]).independent);
        }
        let design = gallery("#caption");
        assert!(!design.grid_order(0, &[0, 1, 2, 3]).independent);
        assert!(design.grid_order(0, &[0, 1, 2]).independent);
    }
}
