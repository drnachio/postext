//! Prepare primary shapes, search once and create spare shapes only
//! when the original threshold requests another pass.
use super::{
    super::{
        Body, Dash, TailKind,
        placement::{PanelArea, Position, Scene, SearchOptions, Solution, Target, Unit},
    },
    JoinMode, LetterItem, PanelLimits, PanelPolicy, Voice,
    arrange::{self, Parts, Turn},
    piece::{Fitter, Piece},
};
use crate::{
    CancellationToken, Error, Rect, Result, Typesetter,
    comics::{Placement, Role, point_in_polygon},
};

fn target(panel: &PanelArea, p: &Piece<'_>) -> Target {
    let opts = &p.item.options;
    if p.item.role != Role::Speech || p.style.tail.kind == TailKind::None {
        return Target::None;
    }
    let outside = |toward| Target::OffPanel { toward, side: None };
    match opts.voice {
        Voice::Silent => Target::None,
        Voice::At(q) => {
            if point_in_polygon(&panel.polygon, q) {
                Target::Point(q)
            } else {
                outside(Some(q))
            }
        }
        Voice::Side(side) => Target::OffPanel { toward: None, side: Some(side) },
        Voice::Speaker => {
            let Some(name) = opts.speaker.as_deref().filter(|s| !s.is_empty()) else { return Target::None };
            let Some((i, a)) = panel.anchors.iter().enumerate().find(|(_, a)| &*a.id == name) else {
                return outside(None);
            };
            let (point, link) = if p.style.head
                && let Some(head) = a.head
            {
                (head, Target::Head(i))
            } else {
                (a.mouth, Target::Mouth(i))
            };
            if a.visible && point_in_polygon(&panel.polygon, point) { link } else { outside(Some(point)) }
        }
    }
}

pub(super) struct Group<'a> {
    pub pieces: Vec<Piece<'a>>,
    pub parts: Vec<Parts>,
    pub turn: Turn,
}

impl<'a> Group<'a> {
    fn new(first: Piece<'a>) -> Result<Self> {
        let turn = Turn::new(&first)?;
        Ok(Self { pieces: vec![first], parts: Vec::new(), turn })
    }

    fn unit(&mut self, scene: &Scene<'_>, base: usize, strict: bool) -> Unit<'static> {
        let first = &self.pieces[0];
        let item = first.item;
        let mut u = Unit::new(item.id.clone(), item.order, item.role, first.style.size, Vec::new());
        u.target = target(scene.panel(), first);
        u.pin = item.options.pin;
        u.position = item.options.position.or_else(|| match first.style.position {
            Some(Placement::Keyword(key)) => Position::keyword(key),
            _ => None,
        });
        u.butt = first.style.butt;
        u.break_border = item.options.break_border;
        u.speaker = item.options.speaker.clone().filter(|a| !a.is_empty());
        u.source = item.source.start - base..self.pieces.last().unwrap().item.source.end - base;
        if item.role == Role::Sound {
            u.near = scene.panel().anchors.iter().find(|a| &*a.id == "sfx").map(|a| a.mouth)
        }
        let count = self.pieces.iter().map(|p| p.main).max().unwrap();
        for k in 0..count {
            let indices: Vec<_> = self.pieces.iter().map(|p| k.min(p.main - 1)).collect();
            self.add(&mut u, &indices, false, k > 0, strict, scene.forward());
        }
        u
    }

    fn add(&mut self, u: &mut Unit<'static>, indices: &[usize], spare: bool, reshaped: bool, strict: bool, fwd: f64) {
        for &arr in arrange::arrangements(self.pieces.len() == 1, self.pieces[0].vertical, spare) {
            let (shape, parts) = arrange::build(&self.pieces, indices, arr, reshaped, self.turn, strict, fwd);
            u.variants.push(shape);
            self.parts.push(parts);
        }
    }

    fn extend(&mut self, u: &mut Unit<'static>, room: Rect, job: &mut Job<'_>, forward: f64) -> Result<()> {
        if u.role == Role::Sound || self.pieces.iter().any(|p| p.shapes.len() > p.main) {
            return Ok(());
        }
        let single = self.pieces.len() == 1;
        let vertical = self.pieces[0].vertical;
        let span = if vertical { room.height } else { room.width };
        let mut sets = vec![Vec::with_capacity(self.pieces.len()); if single { 3 } else { 4 }];
        for p in &mut self.pieces {
            job.cancel.check()?;
            let along = p.along();
            let padding = p.style.outline.padding * 2.;
            let lengths = if single {
                [0.7, 0.5, 0.36, 0.].map(|f| f * (along - padding))
            } else {
                [0.82, 0.7, 0.6, 0.45].map(|f| if along > f * span { f * span - padding } else { 0. })
            };
            let picks = job.fit.spare(job.worker, p, job.policy, &lengths[..sets.len()], job.cancel)?;
            for (set, pick) in sets.iter_mut().zip(picks) {
                set.push(pick)
            }
        }
        for (i, set) in sets.iter().enumerate() {
            if (single && set[0] < self.pieces[0].main) || sets[..i].contains(set) {
                continue;
            }
            self.add(u, set, true, true, job.policy.strict, forward);
        }
        Ok(())
    }
}

pub(super) fn origin(items: &[LetterItem], limits: PanelLimits, cancel: &CancellationToken) -> Result<usize> {
    if items.len() > limits.items {
        return Err(Error::Limit("lettering item count"));
    }
    let mut left = limits.units;
    let mut base = usize::MAX;
    for item in items {
        cancel.check()?;
        left = left.checked_sub(item.text.sources().len()).ok_or(Error::Limit("panel text length"))?;
        if item.source.end < item.source.start {
            return Err(Error::InvalidPosition);
        }
        base = base.min(item.source.start);
        if item.mapped
            && let Some(&first) = item.text.sources().iter().min()
        {
            base = base.min(first)
        }
        let o = &item.options;
        let s = &item.style;
        let length = |v: f64| v.is_finite() && v >= 0.;
        if ![o.scale, o.rotate, o.skew].into_iter().flatten().all(f64::is_finite)
            || !length(s.stroke_width)
            || !length(s.outline.halo)
            || !s.double_gap.is_none_or(length)
            || (s.double && s.double_gap.is_none() && !(1.5 * s.stroke_width).is_finite())
            || matches!(&s.dash, Some(Dash::Pattern(d)) if !d.iter().copied().all(length))
            || matches!(s.dash,Some(Dash::Standard)if !(3.*s.stroke_width).is_finite())
            || o.pin.is_some_and(|p| !p.x.is_finite() || !p.y.is_finite())
            || matches!(o.voice,Voice::At(p) if !p.x.is_finite()||!p.y.is_finite())
        {
            return Err(Error::Layout("invalid lettering item".into()));
        }
    }
    Ok(if items.is_empty() { 0 } else { base })
}

pub(super) struct Job<'a> {
    pub fit: &'a mut Fitter,
    pub worker: &'a mut Typesetter,
    pub policy: &'a PanelPolicy,
    pub cancel: &'a CancellationToken,
}

/// Inspect a panel before materializing the selected path and blocks.
/// The plan borrows the original script items. Drop it after inspection
/// to release unused shape alternatives.
pub struct PanelPlan<'a> {
    pub(super) scene: Scene<'a>,
    pub(super) items: &'a [LetterItem],
    pub(super) groups: Vec<Group<'a>>,
    pub(super) base: usize,
    pub(super) group_base: usize,
    pub(super) units: Vec<Unit<'static>>,
    pub(super) result: Solution,
    primary: Vec<usize>,
}

impl<'a> PanelPlan<'a> {
    /// Measured local alternatives in reading order, including any
    /// requested spares. Their source ranges are relative to [`Self::base`].
    pub fn units(&self) -> &[Unit<'_>] {
        &self.units
    }
    /// Number of original shape variants for each unit.
    pub fn primary(&self) -> &[usize] {
        &self.primary
    }
    /// Clockwise rotation and horizontal skew in degrees, before the
    /// translation of a selected variant. Both are zero for ordinary speech.
    pub fn effect(&self, unit: usize) -> Option<(f64, f64)> {
        self.groups.get(unit).map(|g| (g.turn.rotate, g.turn.skew))
    }
    /// Selected origins and outstanding conflicts.
    pub fn selection(&self) -> &Solution {
        &self.result
    }
    /// UTF-16 position of the local source origin in the caller's document.
    pub fn base(&self) -> usize {
        self.base
    }
    /// Derived panel geometry against which all positions were tested.
    pub fn scene(&self) -> &Scene<'_> {
        &self.scene
    }
    /// One local body for offscreen preview or inspection of an
    /// alternative. This materializes just the requested vector path.
    pub fn body(&self, unit: usize, variant: usize, part: usize) -> Result<Body> {
        let group = self.groups.get(unit).ok_or(Error::InvalidPosition)?;
        let parts = group.parts.get(variant).ok_or(Error::InvalidPosition)?;
        let &k = parts.indices.get(part).ok_or(Error::InvalidPosition)?;
        group.pieces[part].shapes[k].body.clone().translated(parts.shifts[part])
    }
}

impl Job<'_> {
    pub fn plan<'a>(&mut self, panel: &'a PanelArea, items: &'a [LetterItem], base: usize) -> Result<PanelPlan<'a>> {
        self.cancel.check()?;
        let scene = panel.scene()?;
        let room = scene.shape_room()?;
        let mut order: Vec<_> = items.iter().enumerate().collect();
        order
            .sort_by(|(_, a), (_, b)| a.order.cmp(&b.order).then_with(|| a.id.encode_utf16().cmp(b.id.encode_utf16())));
        let mut groups: Vec<Group<'a>> = Vec::new();
        for (i, &(_, item)) in order.iter().enumerate() {
            if order[..i].iter().any(|(_, p)| p.id == item.id) {
                return Err(Error::Layout("duplicate lettering item".into()));
            }
        }
        for (index, item) in order {
            let Some(mut piece) = self.fit.piece(self.worker, panel, (index, item), self.policy, room, self.cancel)?
            else {
                continue;
            };
            if let Some(last) = groups.last_mut() {
                piece.join = item.join_to(last.pieces.last().unwrap().item, self.policy.join);
                if piece.join != JoinMode::Separate {
                    last.pieces.push(piece);
                    continue;
                }
            }
            groups.push(Group::new(piece)?);
        }
        let mut units = Vec::with_capacity(groups.len());
        let mut primary = Vec::with_capacity(groups.len());
        for group in &mut groups {
            self.cancel.check()?;
            let u = group.unit(&scene, base, self.policy.strict);
            primary.push(u.variants.len());
            units.push(u);
        }
        let mut options = SearchOptions {
            passes: self.policy.passes,
            max_evaluations: self.policy.limits.evaluations,
            cancel: Some(self.cancel),
            ..Default::default()
        };
        let mut result = scene.contest(&units)?.solve(options)?;
        if result.requested_more {
            for (g, u) in groups.iter_mut().zip(&mut units) {
                self.cancel.check()?;
                g.extend(u, room, self, scene.forward())?;
            }
            if units.iter().zip(&primary).any(|(u, &n)| u.variants.len() > n) {
                options.max_evaluations -= result.evaluations;
                let mut next = scene.contest(&units)?.solve(options)?;
                let evaluations = result.evaluations + next.evaluations;
                if next.cost < result.cost - 1e-9 {
                    next.requested_more = true;
                    result = next;
                }
                result.evaluations = evaluations;
            }
        }
        Ok(PanelPlan { scene, items, groups, base, group_base: self.policy.group_base, units, result, primary })
    }
}
