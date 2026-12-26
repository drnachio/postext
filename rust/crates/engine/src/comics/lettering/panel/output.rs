//! Materialize the chosen contours and measured text. Every shared
//! item carries source positions relative to the panel's source base.
use super::{
    super::{
        Body, BodyKind, LetterText, SetText, Style, TailOptions,
        placement::{Conflict, Pose, Reason, Scene, Target, Unit},
    },
    JoinMode, LetterItem, PanelPlan,
    plan::Group,
};
use crate::{CancellationToken, Error, PathElement, Point, Rect, Result, comics::Role};
use std::{ops::Range, sync::Arc};

/// The body, optional necks and tail of a group in page coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct BalloonShape {
    /// Combined unrounded drawing commands, in paint order.
    pub path: Vec<PathElement>,
    /// Dash and gap lengths in pixels.
    pub dash: Option<Arc<[f64]>>,
    /// Gap to the second outline if this is a double border.
    pub double_gap: Option<f64>,
}

/// Text printed in the main block, including a line feed between lines.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintedSource {
    /// Verified against the logical contents of the printed lines.
    pub text: String,
    /// Source offset per printed UTF-16 unit, relative to [`Lettered::base`].
    pub offsets: Vec<usize>,
}

/// One semantic output item. A joined group paints a single path from
/// the first item while retaining all of the individual text blocks.
#[derive(Clone, Debug, PartialEq)]
pub struct Balloon {
    /// Index in [`Lettered::inputs`], independent of the grouping or print order.
    pub input: usize,
    /// Original item identifier.
    pub id: Arc<str>,
    /// Script priority.
    pub order: usize,
    /// Speech, effect, note or caption.
    pub role: Role,
    /// Resolved paint and type settings, including individual overrides.
    pub style: Style,
    /// Speaker identity, when available.
    pub speaker: Option<Arc<str>>,
    /// Local UTF-16 range. Add [`Lettered::base`] or use [`Lettered::range`].
    pub source: Range<usize>,
    /// Paint group identifier, including the requested initial offset.
    pub group: usize,
    /// First item only, absent for unframed text.
    pub shape: Option<BalloonShape>,
    /// Page bounds of this item's body before any effect transform.
    pub bounds: Rect,
    /// End of a visible tail on the first item.
    pub tail_tip: Option<Point>,
    /// Rotation in degrees about the body centre.
    pub rotate: f64,
    /// Horizontal skew in degrees, applied before rotation.
    pub skew: f64,
    /// Input to the glyph painter. Source positions are panel-local
    /// when mapped, otherwise text-local.
    pub prepared: LetterText,
    /// Chosen lines, ruby, metrics and ink in page space.
    pub text: SetText,
    /// Printed correspondence, absent when there is no verified map.
    pub printed: Option<PrintedSource>,
}

/// One unsatisfied placement constraint group, in final diagnostic order.
#[derive(Clone, Debug, PartialEq)]
pub struct LetterConflict {
    /// First item in the affected group.
    pub item: Arc<str>,
    /// Constraint report with a local UTF-16 range.
    pub detail: Conflict,
}

#[derive(Debug, PartialEq)]
struct Output {
    index: usize,
    inputs: Box<[LetterItem]>,
    balloons: Vec<Balloon>,
    conflicts: Vec<LetterConflict>,
}

/// Fully composed panel. Clones and source relocations share the
/// selected text, vector paths and local correspondence.
#[derive(Clone, Debug, PartialEq)]
pub struct Lettered {
    pub(super) base: usize,
    data: Arc<Output>,
}
impl Lettered {
    /// The words of a panel that got no room on the page. None is set, and
    /// each is reported as outside.
    pub(crate) fn without_room(index: usize, items: &[LetterItem]) -> Self {
        let report = |(unit, item): (usize, &LetterItem)| LetterConflict {
            item: item.id.clone(),
            detail: Conflict {
                unit,
                panel: index,
                source: item.source.clone(),
                reasons: vec![Reason::Outside],
                fallbacks: Vec::new(),
            },
        };
        let conflicts = items.iter().enumerate().map(report).collect();
        Self { base: 0, data: Arc::new(Output { index, inputs: items.into(), balloons: Vec::new(), conflicts }) }
    }
    /// Physical panel number on the page.
    pub fn index(&self) -> usize {
        self.data.index
    }
    /// Add to local source positions for this result's document.
    pub fn base(&self) -> usize {
        self.base
    }
    /// Untransformed logical text, marks, options and styles in input order,
    /// including empty utterances. Source ranges and mapped text positions
    /// are relative to [`Self::base`]. Unmapped text keeps its original offsets.
    pub fn inputs(&self) -> &[LetterItem] {
        &self.data.inputs
    }
    /// Immutable semantic items in reading order.
    pub fn balloons(&self) -> &[Balloon] {
        &self.data.balloons
    }
    /// Unresolved conflicts in final search order.
    pub fn conflicts(&self) -> &[LetterConflict] {
        &self.data.conflicts
    }
    /// Absolute UTF-16 range for a given semantic item.
    pub fn range(&self, index: usize) -> Option<Range<usize>> {
        let r = &self.balloons().get(index)?.source;
        Some(r.start + self.base..r.end + self.base)
    }
    /// Absolute UTF-16 range of an outstanding diagnostic.
    pub fn conflict_range(&self, index: usize) -> Option<Range<usize>> {
        let r = &self.conflicts().get(index)?.detail.source;
        Some(r.start + self.base..r.end + self.base)
    }
    /// Absolute source position for a UTF-16 unit of the original logical
    /// text in [`Self::inputs`]. This includes controls and each surrogate
    /// of an astral scalar before casing or line selection.
    pub fn input_source_at(&self, input: usize, unit: usize) -> Option<usize> {
        let row = self.inputs().get(input)?;
        if !row.mapped {
            return None;
        }
        row.text.sources().get(unit).map(|p| p + self.base)
    }
    /// Absolute source position for a printed UTF-16 unit, including
    /// inserted line separators. Returns none for unmapped text.
    /// Uppercasing follows the exchange format and maps every emitted
    /// unit to the first source unit of the input scalar. Use
    /// [`Self::input_source_at`] to inspect original offsets.
    pub fn source_at(&self, index: usize, unit: usize) -> Option<usize> {
        self.balloons().get(index)?.printed.as_ref()?.offsets.get(unit).map(|p| p + self.base)
    }
    /// True for results sharing all geometry, even if the source moved.
    pub fn shares_layout(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.data, &other.data)
    }
}

fn correspondence(input: &LetterText, set: &SetText) -> Option<PrintedSource> {
    let raw: Vec<_> = input.text().encode_utf16().collect();
    if set.choice.lines.len() != set.block.lines.len() {
        return None;
    }
    let mut offsets = Vec::with_capacity(raw.len());
    let mut text = String::with_capacity(input.text().len());
    for (i, (line, printed)) in set.choice.lines.iter().zip(&set.block.lines).enumerate() {
        if i > 0 {
            text.push('\n');
            offsets.push(*input.sources().get(line.units.start)?);
        }
        let mut units = printed.text.encode_utf16();
        for k in line.units.clone() {
            if matches!(raw[k], 0x2066..=0x2069) {
                continue;
            }
            if raw[k] != units.next()? {
                return None;
            }
            offsets.push(input.sources()[k]);
        }
        if units.next().is_some() {
            return None;
        }
        text.push_str(&printed.text);
    }
    Some(PrintedSource { text, offsets })
}

fn outline(
    scene: &Scene<'_>,
    u: &Unit<'_>,
    g: &Group<'_>,
    bodies: &[Body],
) -> Result<(Option<BalloonShape>, Option<Point>)> {
    let style = &g.pieces[0].style;
    let centre = bodies[0].center();
    let mut tip = None;
    let mut main = None;
    let mut tail = Vec::new();
    if let Some(point) = scene.target(u.target, centre)? {
        let face = u.speaker.as_ref().and_then(|id| scene.panel().anchors.iter().find(|a| &a.id == id)?.face);
        let options = TailOptions {
            off_panel: matches!(u.target, Target::OffPanel { .. }),
            stroke_width: style.stroke_width,
            bend: if centre.x < point.x { -1. } else { 1. },
            face,
        };
        if let Some(t) = bodies[0].tail(point, style.tail, options)? {
            tip = Some(t.tip);
            main = t.body;
            tail = t.path;
        }
    }
    if style.outline.shape == BodyKind::None {
        return Ok((None, tip));
    }
    let mut path = main.unwrap_or_else(|| bodies[0].path().to_vec());
    for b in &bodies[1..] {
        path.extend_from_slice(b.path())
    }
    for i in 1..bodies.len() {
        if g.pieces[i].join == JoinMode::Connector {
            path.extend(bodies[i - 1].neck(&bodies[i], style.stroke_width)?);
        }
    }
    path.extend(tail);
    let double_gap =
        style.double.then(|| style.double_gap.unwrap_or_else(|| (1.5 * style.stroke_width).max(0.2 * style.size)));
    let shape = (!path.is_empty()).then(|| BalloonShape { path, dash: style.dashes(), double_gap });
    Ok((shape, tip))
}

impl Group<'_> {
    fn append(
        mut self,
        scene: &Scene<'_>,
        u: &Unit<'_>,
        pose: Pose,
        group: usize,
        base: usize,
        out: &mut Vec<Balloon>,
    ) -> Result<()> {
        let meta = self.parts.swap_remove(pose.variant);
        let mut bodies = Vec::with_capacity(self.pieces.len());
        let mut sets = Vec::with_capacity(self.pieces.len());
        for (i, p) in self.pieces.iter_mut().enumerate() {
            let shape = p.shapes.swap_remove(meta.indices[i]);
            let shift = meta.shifts[i];
            bodies.push(shape.body.translated(shift)?.translated(pose.at)?);
            sets.push(shape.text.translated(shift + pose.at)?);
        }
        let (mut shape, mut tip) = outline(scene, u, &self, &bodies)?;
        for ((p, body), text) in self.pieces.into_iter().zip(bodies).zip(sets) {
            let mut prepared = p.prepared;
            let item = p.item;
            let printed = if item.mapped {
                for source in &mut prepared.original {
                    *source = source.checked_sub(base).ok_or(Error::InvalidPosition)?;
                }
                correspondence(&prepared, &text)
            } else {
                None
            };
            out.push(Balloon {
                input: p.input,
                id: item.id.clone(),
                order: item.order,
                role: item.role,
                style: p.style,
                speaker: item.options.speaker.clone().filter(|a| !a.is_empty()),
                source: item.source.start - base..item.source.end - base,
                group,
                shape: shape.take(),
                bounds: body.bounds(),
                tail_tip: tip.take(),
                rotate: self.turn.rotate,
                skew: self.turn.skew,
                prepared,
                text,
                printed,
            });
        }
        Ok(())
    }
}

impl PanelPlan<'_> {
    /// Discard unused alternatives and materialize just the selected
    /// outlines, blocks and verified source correspondence.
    pub fn finish(self, cancel: &CancellationToken) -> Result<Lettered> {
        cancel.check()?;
        let mut balloons = Vec::with_capacity(self.groups.iter().map(|g| g.pieces.len()).sum());
        let mut groups: Vec<_> = self.groups.into_iter().map(Some).collect();
        for (i, pose) in self.result.placed.into_iter().enumerate() {
            cancel.check()?;
            let group = self.group_base.checked_add(i).ok_or(Error::Limit("lettering group number"))?;
            let g = groups[pose.unit].take().ok_or(Error::InvalidPosition)?;
            g.append(&self.scene, &self.units[pose.unit], pose, group, self.base, &mut balloons)?;
        }
        balloons.sort_by_key(|b| b.order);
        let conflicts = self
            .result
            .conflicts
            .into_iter()
            .map(|detail| LetterConflict { item: self.units[detail.unit].id.clone(), detail })
            .collect();
        let mut inputs: Box<[LetterItem]> = self.items.into();
        if self.base > 0 {
            for item in &mut inputs {
                item.source.start -= self.base;
                item.source.end -= self.base;
                if item.mapped {
                    for position in &mut item.text.original {
                        *position -= self.base
                    }
                }
            }
        }
        let data = Arc::new(Output { inputs, index: self.scene.panel().index, balloons, conflicts });
        cancel.check()?;
        Ok(Lettered { base: self.base, data })
    }
}
impl Balloon {
    /// Logical text of the selected lines for reading and speech. Do not
    /// synthesize a word space between adjacent East Asian characters.
    /// Include the shaped readings after the base text in source order.
    pub fn plain_text(&self) -> String {
        let east = |c: char| matches!(c as u32,0x2e80..=0x9fff|0xf900..=0xfaff|0xff00..=0xffef);
        let mut out = String::new();
        for block in std::iter::once(&self.text.block).chain(self.text.readings.iter().map(|r| &r.block)) {
            for line in &block.lines {
                let s = line.text.trim();
                let Some(first) = s.chars().next() else { continue };
                if let Some(last) = out.chars().next_back()
                    && !(east(last) && east(first))
                {
                    out.push(' ');
                }
                out.push_str(s);
            }
        }
        out
    }
}
