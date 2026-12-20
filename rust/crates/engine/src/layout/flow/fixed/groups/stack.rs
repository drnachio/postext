//! Stacks share a physical foot. Fitting one story can displace an
//! empty answer space, change its neighbours' limits or cross a pin.
use super::{Areas, Rect, Sizing, Template, Value, dim, distribute};

pub(super) const EPS: f64 = 0.5;
struct Member {
    index: usize,
    rect: Rect,
    fixed: bool,
    floor: f64,
    protected: f64,
    priority: f64,
    weight: f64,
}
struct Stack<'a> {
    members: Vec<Member>,
    pins: &'a [Rect],
    gap: f64,
    start: f64,
    foot: f64,
}
impl Stack<'_> {
    // Keep positions for the latest attempt. A shorter member may no
    // longer hit the same pinned band. Recompute the downstream y's.
    fn arrange(&mut self, heights: &[f64], lead: f64, extra: f64) -> f64 {
        let mut y = self.start + lead;
        let mut bottom = self.start;
        for (it, &height) in self.members.iter_mut().zip(heights) {
            let r = &mut it.rect;
            for _ in 0..self.pins.len() {
                let before = y;
                for o in self.pins {
                    if r.x < o.right() && o.x < r.right() && y - self.gap < o.bottom() && o.y < y + height + self.gap {
                        y = y.max(o.bottom() + self.gap);
                    }
                }
                if y == before {
                    break;
                }
            }
            r.y = y;
            r.height = height;
            bottom = bottom.max(r.bottom());
            y = r.bottom() + self.gap + extra;
        }
        self.foot - bottom
    }
    fn resolve(&mut self, sizes: &mut [f64], grow: &[f64], maxima: &[f64], align: Option<&str>) {
        let mut spare = self.arrange(sizes, 0., 0.);
        if spare < -EPS {
            let mut tiers = self.members.iter().filter(|m| m.weight > 0.).map(|m| m.priority).collect::<Vec<_>>();
            tiers.sort_by(f64::total_cmp);
            tiers.dedup();
            if !tiers.is_empty() {
                let lower = self.members.iter().map(|m| m.protected).collect::<Vec<_>>();
                let mut weights = vec![0.; sizes.len()];
                for tier in tiers {
                    for (dst, m) in weights.iter_mut().zip(&self.members) {
                        *dst = if m.priority == tier { m.weight } else { 0. };
                    }
                    distribute(sizes, &weights, &lower, spare, EPS);
                    spare = self.arrange(sizes, 0., 0.);
                    if spare >= -EPS {
                        break;
                    }
                }
            }
        }
        // A fixed box can surrender reserved height via an explicit
        // weight. The last-resort pass respects the remaining reserve.
        for i in (0..sizes.len()).rev() {
            if spare >= -EPS {
                break;
            }
            let m = &self.members[i];
            if m.fixed && m.floor <= EPS {
                continue;
            }
            let give = (-spare).min(sizes[i] - m.floor);
            if give > EPS {
                sizes[i] -= give;
                if self.pins.is_empty() {
                    spare += give;
                } else {
                    spare = self.arrange(sizes, 0., 0.);
                }
            }
        }
        if self.pins.is_empty() && self.members.iter().zip(sizes.iter()).any(|(m, &s)| s != m.rect.height) {
            spare = self.arrange(sizes, 0., 0.);
        }
        if spare < -EPS {
            for m in &mut self.members {
                let r = &mut m.rect;
                r.y = r.y.min(self.foot);
                r.height = r.height.min((self.foot - r.y).max(0.));
            }
        } else if spare > EPS
            && let Some(align) = align
        {
            if grow.iter().any(|&v| v > 0.) {
                distribute(sizes, grow, maxima, spare, EPS);
                spare = self.arrange(sizes, 0., 0.);
            }
            if self.pins.is_empty() && spare > EPS {
                let (lead, extra) = match align {
                    "end" => (spare, 0.),
                    "center" => (spare / 2., 0.),
                    "space-between" if sizes.len() > 1 => (0., spare / (sizes.len() - 1) as f64),
                    _ => return,
                };
                self.arrange(sizes, lead, extra);
            }
        }
    }
}

pub(super) struct Context<'a> {
    pub areas: Areas,
    pub template: &'a Template,
    pub sizing: &'a Sizing,
    pub pins: &'a [Rect],
}
impl Context<'_> {
    pub fn stack(
        &self,
        group: usize,
        members: &[usize],
        bounds: Rect,
        placed: &mut [Option<Rect>],
        short: &mut std::collections::BTreeMap<usize, f64>,
    ) {
        let g = &self.template.groups()[group];
        let px = |v: &Value, d| dim(v, self.areas.dpi, self.areas.em, d);
        let all = self.sizing.redistribute.contains(&group);
        let mut flow = Vec::with_capacity(members.len());
        let mut sizes = Vec::with_capacity(members.len());
        let mut grow = Vec::with_capacity(members.len());
        let mut maxima = Vec::with_capacity(members.len());
        for &i in members {
            let f = &self.template.frames()[i];
            if f["pin"] == true {
                continue;
            }
            let own = placed[i].unwrap();
            let floor = self.sizing.grown.get(&i).copied().unwrap_or_else(|| px(&f["minHeight"], 0.));
            let max = px(&f["maxHeight"], f64::INFINITY).max(floor);
            let fill = f["height"] == "fill";
            let auto = self.sizing.grown.contains_key(&i)
                || (f["height"] == "auto"
                    && (!f["grid"].is_object()
                        || f["fieldPaths"].get("height").is_some()
                        || f["placement"]["size"].get("height").is_some()));
            let fixed = !auto && !fill;
            let natural = self.sizing.height(i);
            let want = if fill {
                floor
            } else if auto {
                natural
            } else {
                own.height
            };
            let size = want.max(floor).min(max);
            let weight = f["shrink"].as_f64().unwrap_or_default();
            let priority = f["priority"].as_f64().unwrap_or_default();
            let leaving = self.sizing.leaving(i);
            let protected = if all && !leaving { floor.max(natural).min(size) } else { floor };
            flow.push(Member {
                index: i,
                rect: own,
                fixed,
                floor,
                protected,
                priority: if leaving { f64::NEG_INFINITY } else { priority },
                weight: if leaving {
                    weight.max(1.)
                } else if all && weight == 0. {
                    1.
                } else {
                    weight
                },
            });
            sizes.push(size);
            grow.push(f["grow"].as_f64().unwrap_or_default().max(if fill { 1. } else { 0. }));
            maxima.push(max);
        }
        if flow.is_empty() {
            return;
        }
        let mut stack =
            Stack { members: flow, pins: self.pins, gap: px(&g["gap"], 0.), start: bounds.y, foot: bounds.bottom() };
        let align = super::declared(g).then(|| g["align"].as_str().unwrap_or("start"));
        stack.resolve(&mut sizes, &grow, &maxima, align);
        for m in stack.members {
            let least = if m.fixed && m.floor <= EPS { placed[m.index].unwrap().height } else { m.floor };
            let missing = least - m.rect.height;
            if missing > EPS {
                short.insert(m.index, missing);
            }
            placed[m.index] = Some(m.rect);
        }
    }
}
