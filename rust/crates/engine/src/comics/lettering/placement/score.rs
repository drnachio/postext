//! Costs and diagnostics. Scores are small values suitable for the
//! inner search loop. Request a breakdown only for inspected poses.

/// Unresolved constraint, in the order used by diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Reason {
    /// Covered a speaker's mouth.
    Anchor,
    /// Covered a protected zone.
    Avoid,
    /// Conflicted with a body or connector.
    Balloon,
    /// Covered a face.
    Face,
    /// Crossed the usable panel or page boundary.
    Outside,
}
impl Reason {
    /// Stable diagnostic spelling.
    pub fn name(self) -> &'static str {
        match self {
            Self::Anchor => "anchor",
            Self::Avoid => "avoid",
            Self::Balloon => "balloon",
            Self::Face => "face",
            Self::Outside => "outside",
        }
    }
}

/// One component of a placement score.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Term {
    /// Protected facial area.
    Face,
    /// Excluded art or an absolute exclusion strip.
    Avoid,
    /// Speech covering a mouth.
    Anchor,
    /// Samples beyond the outer edge.
    OffPage,
    /// Incursion into another panel.
    NeighbourConflict,
    /// Samples outside the lettering margin.
    Outside,
    /// Text or body overlap.
    Balloon,
    /// A previously drawn tail through the current body.
    ForeignTail,
    /// The new tail through an earlier panel's lettering.
    TailThroughForeign,
    /// A tail through another body in this panel.
    TailConflict,
    /// Alternative arrangement of joined bodies.
    Arrangement,
    /// Permitted coverage of a guard.
    CoverAvoid,
    /// Permitted coverage of protected artwork.
    CoverArt,
    /// Coverage of a different or adjacent speaker's figure.
    OtherFigure,
    /// Coverage of a weighted region.
    SoftAvoid,
    /// Permitted incursion into another panel.
    Neighbour,
    /// Permitted extension past a border.
    BreakBorder,
    /// Neighbouring bodies almost touch.
    Tangent,
    /// Conflict with reading order.
    Order,
    /// Intersecting or too close tails.
    Cross,
    /// Near miss within a second body's bounds.
    TailThrough,
    /// Tail through a joined body.
    OwnTail,
    /// Difference from the preferred speaker distance.
    Distance,
    /// Attachment too close to the speaker.
    TooClose,
    /// Excessive speaker distance.
    LongTail,
    /// Body below speaker.
    Below,
    /// Tip crossing a head.
    OtherFace,
    /// Tail crossing a torso.
    TailOverFigure,
    /// Distance to off-panel voice.
    Side,
    /// Displacement from the preferred effect position.
    EffectDistance,
    /// Vertical preference by role.
    Height,
    /// Distance of the first utterance from the leading edge.
    Start,
}

impl Term {
    const ALL: [Term; 32] = [
        Self::Face,
        Self::Avoid,
        Self::Anchor,
        Self::OffPage,
        Self::NeighbourConflict,
        Self::Outside,
        Self::Balloon,
        Self::ForeignTail,
        Self::TailThroughForeign,
        Self::TailConflict,
        Self::Arrangement,
        Self::CoverAvoid,
        Self::CoverArt,
        Self::OtherFigure,
        Self::SoftAvoid,
        Self::Neighbour,
        Self::BreakBorder,
        Self::Tangent,
        Self::Order,
        Self::Cross,
        Self::TailThrough,
        Self::OwnTail,
        Self::Distance,
        Self::TooClose,
        Self::LongTail,
        Self::Below,
        Self::OtherFace,
        Self::TailOverFigure,
        Self::Side,
        Self::EffectDistance,
        Self::Height,
        Self::Start,
    ];

    /// Name used for detailed placement inspection. A leading exclamation
    /// mark denotes an unresolved constraint.
    pub fn name(self) -> &'static str {
        match self {
            Self::Face => "!face",
            Self::Avoid => "!avoid",
            Self::Anchor => "!anchor",
            Self::OffPage => "!offPage",
            Self::NeighbourConflict => "!neighbour",
            Self::Outside => "!outside",
            Self::Balloon => "!balloon",
            Self::ForeignTail => "!foreignTail",
            Self::TailThroughForeign => "!tailThroughForeign",
            Self::TailConflict => "!tailThrough",
            Self::Arrangement => "arrangement",
            Self::CoverAvoid => "coverAvoid",
            Self::CoverArt => "coverArt",
            Self::OtherFigure => "otherFigure",
            Self::SoftAvoid => "softAvoid",
            Self::Neighbour => "neighbour",
            Self::BreakBorder => "breakBorder",
            Self::Tangent => "tangent",
            Self::Order => "order",
            Self::Cross => "cross",
            Self::TailThrough => "tailThrough",
            Self::OwnTail => "ownTail",
            Self::Distance => "distance",
            Self::TooClose => "tooClose",
            Self::LongTail => "longTail",
            Self::Below => "below",
            Self::OtherFace => "otherFace",
            Self::TailOverFigure => "tailOverFigure",
            Self::Side => "side",
            Self::EffectDistance => "sfxNear",
            Self::Height => "height",
            Self::Start => "start",
        }
    }

    /// The kind of constraint violated by this term, if any.
    pub fn reason(self) -> Option<Reason> {
        match self {
            Self::Anchor => Some(Reason::Anchor),
            Self::Avoid => Some(Reason::Avoid),
            Self::Balloon | Self::ForeignTail | Self::TailThroughForeign | Self::TailConflict => Some(Reason::Balloon),
            Self::Face => Some(Reason::Face),
            Self::OffPage | Self::NeighbourConflict | Self::Outside => Some(Reason::Outside),
            _ => None,
        }
    }
}

/// Optional allocation-free breakdown. A present zero is distinct from
/// an absent term, for example when a bounding box touches a soft zone
/// but no sample falls inside it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Terms {
    values: [f64; Term::ALL.len()],
    present: u32,
}

impl Terms {
    /// Accumulated contribution, if this term was evaluated.
    pub fn get(&self, term: Term) -> Option<f64> {
        (self.present & (1 << term as usize) != 0).then_some(self.values[term as usize])
    }
    /// Iterate over the contributions in stable enum order.
    pub fn iter(&self) -> impl Iterator<Item = (Term, f64)> + '_ {
        Term::ALL.into_iter().filter_map(|t| self.get(t).map(|v| (t, v)))
    }
}

/// Cost of a placement against the rest of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Score {
    /// Sum of unresolved constraint penalties.
    pub hard: f64,
    /// Sum of preferences and allowed relaxations.
    pub soft: f64,
    /// Reading-order part of the preference cost.
    pub order: f64,
    /// Total penalty for covering exclusion zones.
    pub cover: f64,
    /// Portion of coverage cost due to protected art.
    pub cover_art: f64,
    pub(super) other_face: f64,
    reasons: u8,
}

// Before the first neighbour, reading order and faces crossed by the
// outgoing tail still contribute zero. Omit those fields in scratch.
#[derive(Clone, Copy)]
pub(super) struct Prefix {
    hard: f64,
    soft: f64,
    cover: f64,
    cover_art: f64,
    reasons: u8,
}

impl From<Score> for Prefix {
    fn from(s: Score) -> Self {
        debug_assert_eq!(s.order, 0.);
        debug_assert_eq!(s.other_face, 0.);
        Self { hard: s.hard, soft: s.soft, cover: s.cover, cover_art: s.cover_art, reasons: s.reasons }
    }
}
impl From<Prefix> for Score {
    fn from(s: Prefix) -> Self {
        Self {
            hard: s.hard,
            soft: s.soft,
            cover: s.cover,
            cover_art: s.cover_art,
            reasons: s.reasons,
            ..Self::default()
        }
    }
}

impl Score {
    /// Whether this placement violates a particular constraint.
    pub fn violates(&self, reason: Reason) -> bool {
        self.reasons & (1 << reason as u8) != 0
    }

    /// Distinct reasons in diagnostic order.
    pub fn reasons(&self) -> impl Iterator<Item = Reason> + '_ {
        use Reason::*;
        [Anchor, Avoid, Balloon, Face, Outside].into_iter().filter(|&r| self.violates(r))
    }

    /// Combined cost before shape and position preferences.
    pub fn cost(&self) -> f64 {
        self.hard * 1000. + self.soft
    }
}

pub(super) struct Total<'a> {
    pub value: Score,
    pub detail: Option<&'a mut Terms>,
}

impl Total<'_> {
    pub fn add(&mut self, term: Term, x: f64) {
        let s = &mut self.value;
        if let Some(reason) = term.reason() {
            s.hard += x;
            s.reasons |= 1 << reason as u8;
        } else {
            s.soft += x;
            match term {
                Term::Order => s.order += x,
                Term::CoverAvoid => s.cover += x,
                Term::CoverArt => {
                    s.cover += x;
                    s.cover_art += x;
                }
                Term::OtherFace => s.other_face += x,
                _ => {}
            }
        }
        if let Some(t) = &mut self.detail {
            t.values[term as usize] += x;
            t.present |= 1 << term as usize;
        }
    }
}
