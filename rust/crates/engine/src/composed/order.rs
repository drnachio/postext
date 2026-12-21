//! The dependency order for design previews differs from the order used
//! in layout. The latter must measure and move the members of a group
//! together, including before stacking any dependent groups.
use super::{
    Template, array, nonempty,
    references::{anchor, target},
};
use serde_json::Value;

/// One dependency-ordered production step. Indices address the arrays
/// of the resolved [Template]. A group's members retain group order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Group index, or `None` for one ungrouped frame.
    pub group: Option<usize>,
    /// Frame indices for this step.
    pub frames: Box<[usize]>,
}

pub(super) fn successor(f: &Value) -> Option<&str> {
    nonempty(&f["next"]).or_else(|| target(&f["overflow"]["continueIn"]))
}

fn visit(roots: impl Iterator<Item = usize>, dependencies: &[Vec<usize>]) -> Vec<usize> {
    let mut result = Vec::with_capacity(dependencies.len());
    let mut seen = vec![false; dependencies.len()];
    let mut stack = vec![];
    for start in roots {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push((start, 0));
        while let Some((id, next)) = stack.last_mut() {
            if let Some(&j) = dependencies[*id].get(*next) {
                *next += 1;
                if !seen[j] {
                    seen[j] = true;
                    stack.push((j, 0));
                }
            } else {
                result.push(*id);
                stack.pop();
            }
        }
    }
    result
}

impl Template {
    fn predecessors(&self) -> Vec<Option<usize>> {
        let mut previous = vec![None; self.frames().len()];
        for (i, f) in self.frames().iter().enumerate() {
            if let Some(&j) = successor(f).and_then(|n| self.frames.get(n))
                && previous[j].is_none()
            {
                previous[j] = Some(i);
            }
        }
        previous
    }
    fn roots(&self) -> impl Iterator<Item = usize> + '_ {
        self.frames()
            .iter()
            .enumerate()
            .filter(|(_, f)| f["exclude"] == "push")
            .map(|(i, _)| i)
            .chain(0..self.frames().len())
    }
    /// Indices for placing individual frame boxes before group reflow.
    pub fn frame_order(&self) -> &[usize] {
        self.frame_order.get_or_init(|| {
            let previous = self.predecessors();
            let mut deps = vec![Vec::new(); self.frames().len()];
            for (i, f) in self.frames().iter().enumerate() {
                let mut next = anchor(f);
                let mut depth = 0;
                while let Some(key) = next {
                    if let Some(&j) = self.frames.get(key) {
                        deps[i].push(j);
                        break;
                    }
                    let Some(group) = self.group(key) else {
                        break;
                    };
                    depth += 1;
                    if depth > self.groups().len() || group["grid"].is_object() {
                        break;
                    }
                    if group["placement"].is_object() {
                        next = anchor(group);
                    } else {
                        deps[i].extend(
                            array(&group["frames"])
                                .iter()
                                .filter_map(|s| self.frames.get(s.as_str()?).copied())
                                .filter(|&j| j != i),
                        );
                        break;
                    }
                }
                if let Some(j) = previous[i] {
                    deps[i].push(j);
                }
            }
            visit(self.roots(), &deps)
        })
    }

    pub(crate) fn placement_rank(&self, k: usize) -> usize {
        self.ranks.get_or_init(|| {
            let mut ranks = vec![0; self.frames().len()];
            for (i, &index) in self.frame_order().iter().enumerate() {
                ranks[index] = i
            }
            ranks
        })[k]
    }
    /// Cached work order including group and content dependencies.
    pub fn order(&self) -> &[Step] {
        self.order.get_or_init(|| self.compute_order(false))
    }

    fn compute_order(&self, local: bool) -> Vec<Step> {
        let previous = self.predecessors();
        let mut frame_step = vec![None; self.frames().len()];
        let mut group_step = vec![None; self.groups().len()];
        let mut steps = Vec::new();
        for (g, group) in self.groups().iter().enumerate() {
            if local && group["modules"] == true {
                continue;
            }
            let mut members = vec![];
            for f in array(&group["frames"]) {
                if let Some(&i) = f.as_str().and_then(|id| self.frames.get(id))
                    && frame_step[i].is_none()
                {
                    members.push(i);
                    frame_step[i] = Some(steps.len());
                }
            }
            if !members.is_empty() {
                group_step[g] = Some(steps.len());
                steps.push(Step { group: Some(g), frames: members.into_boxed_slice() });
            }
        }
        let frame_step = frame_step
            .into_iter()
            .enumerate()
            .map(|(i, at)| {
                at.unwrap_or_else(|| {
                    let id = steps.len();
                    steps.push(Step { group: None, frames: Box::new([i]) });
                    id
                })
            })
            .collect::<Vec<_>>();
        let mut deps = vec![Vec::new(); steps.len()];
        let mut add_target = |step: usize, edge: Option<&str>| {
            let Some(key) = edge else {
                return;
            };
            let mut next = vec![key];
            let mut hops = 0;
            while let Some(key) = next.pop() {
                if let Some(&i) = self.frames.get(key) {
                    if frame_step[i] != step {
                        deps[step].push(frame_step[i]);
                    }
                    continue;
                }
                let Some(&g) = self.groups.get(key) else {
                    continue;
                };
                hops += 1;
                if hops > self.groups().len() {
                    break;
                }
                let group = &self.groups()[g];
                if let Some(parent) = nonempty(&group["within"]) {
                    next.push(parent);
                } else if let Some(id) = group_step[g] {
                    if id != step {
                        deps[step].push(id);
                    }
                } else if !group["grid"].is_object() {
                    if group["placement"].is_object() {
                        next.extend(anchor(group));
                    } else {
                        next.extend(array(&group["frames"]).iter().rev().filter_map(Value::as_str));
                    }
                }
            }
        };
        for (i, f) in self.frames().iter().enumerate() {
            add_target(frame_step[i], anchor(f));
            if let Some(before) = previous[i] {
                add_target(frame_step[i], self.frames()[before]["name"].as_str());
            }
        }
        for (i, step) in steps.iter().enumerate() {
            if let Some(g) = step.group {
                add_target(i, anchor(&self.groups()[g]));
            }
        }
        let order = visit(self.roots().map(|i| frame_step[i]), &deps);
        let mut by_index = steps.into_iter().map(Some).collect::<Vec<_>>();
        order.into_iter().map(|i| by_index[i].take().expect("unique traversal")).collect()
    }
}

/// The outer order makes a module track one step. The inner order
/// groups each instance's frames without changing their indices.
#[derive(Debug, Default)]
pub(crate) struct Instance {
    pub root: usize,
    /// Groups inside the root, outermost first.
    pub path: Vec<usize>,
    pub steps: Vec<Step>,
}
impl Instance {
    pub fn frames(&self) -> impl Iterator<Item = usize> + '_ {
        self.steps.iter().flat_map(|s| s.frames.iter().copied())
    }
}
impl Template {
    pub(crate) fn instances(&self) -> &[Instance] {
        let records = array(&self.data["modules"]);
        if records.is_empty() {
            return &[];
        }
        self.instances.get_or_init(|| {
            let ids = records
                .iter()
                .enumerate()
                .filter_map(|(i, m)| Some((m["name"].as_str()?, i)))
                .collect::<std::collections::BTreeMap<_, _>>();
            let mut owners = vec![None; self.frames().len()];
            let mut instances = (0..records.len()).map(|_| Instance::default()).collect::<Vec<_>>();
            for (root, g) in self.groups().iter().enumerate().filter(|(_, g)| g["modules"] == true) {
                for item in array(&g["items"]) {
                    let Some(&i) = item["module"].as_str().and_then(|n| ids.get(n)) else { continue };
                    let inst = &mut instances[i];
                    inst.root = root;
                    let mut group = item["nested"].as_str();
                    while let Some(&k) = group.and_then(|n| self.groups.get(n)) {
                        if k == root || inst.path.len() >= self.groups().len() {
                            break;
                        }
                        inst.path.push(k);
                        group = self.groups()[k]["within"].as_str();
                    }
                    inst.path.reverse();
                    // A repeat may have expanded into new cells since the
                    // original instance record was generated.
                    for name in array(&item["frames"]).iter().filter_map(Value::as_str) {
                        if let Some(&k) = self.frames.get(name) {
                            owners[k] = Some(i);
                        }
                    }
                }
            }
            for step in self.compute_order(true) {
                if let Some(i) = step.frames.first().and_then(|&k| owners[k]) {
                    instances[i].steps.push(step);
                }
            }
            instances
        })
    }
}
// An ordinary group shares a picture fit request. A repeated grid
// shares it within one cell only. Ungrouped members of a module share
// it with one another, without reaching another copy of that module.
impl Template {
    pub(crate) fn picture_groups(&self) -> &[Option<usize>] {
        if self.groups().is_empty() {
            return &[];
        }
        self.picture_groups.get_or_init(|| {
            let mut owners = vec![None; self.frames().len()];
            self.assign_picture_groups(&mut owners, self.order(), false);
            for instance in self.instances() {
                self.assign_picture_groups(&mut owners, &instance.steps, true);
            }
            owners.into_boxed_slice()
        })
    }

    fn assign_picture_groups(&self, owners: &mut [Option<usize>], steps: &[Step], module: bool) {
        let mut fallback = None;
        for step in steps {
            let Some(g) = step.group else {
                if module {
                    for &k in &step.frames {
                        owners[k] = Some(*fallback.get_or_insert(k));
                    }
                }
                continue;
            };
            let group = &self.groups()[g];
            if group["modules"] == true {
                continue;
            }
            if group["kind"] == "grid" && group["items"].is_array() {
                let grid = self.grid_order(g, &step.frames);
                for cell in &grid.cells {
                    let members = &grid.members[cell.clone()];
                    for member in members {
                        owners[member.index] = Some(members[0].index);
                    }
                }
            } else {
                for &k in &step.frames {
                    owners[k] = Some(step.frames[0]);
                }
            }
        }
    }
}
