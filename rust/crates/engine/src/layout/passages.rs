//! `:::paragraphs` containers. Each fence resolves once to the style of
//! its paragraphs, the style of a paragraph that closes it and the space
//! due around it. The fence itself is not a block: its margins act on the
//! space already pending between the blocks around it.
use super::{Content, Item, inset::length};
use crate::{Alignment, Block, BlockKind, ParagraphStyle, Result, Styles, vdt::Role};
use serde_json::Value;
use std::sync::Arc;

/// A length written on a fence or heading. A bare number counts characters.
pub(crate) fn extent(raw: &str, dpi: f64, em: f64) -> Option<f64> {
    match raw.trim().parse::<f64>() {
        Ok(n) if n >= 0. && n.is_finite() => Some(n * em),
        _ => length(raw, dpi, em),
    }
}

pub(super) struct Container {
    pub style: Arc<ParagraphStyle>,
    /// Space below a paragraph that closes the container.
    pub tail: f64,
    pub before: f64,
    /// The authored margin, for a container that closes on another block.
    pub after: f64,
    pub snap: bool,
    pub snap_top: bool,
    pub collapse: bool,
}

/// Where a paragraph stands between the fences of its container.
#[derive(Clone, Copy)]
pub(super) struct Seat {
    /// Right under the opening fence.
    pub opens: bool,
    /// Right above the closing one.
    pub closes: bool,
    /// The nearest fences around it are those of the container.
    pub own: bool,
    /// In the columns of the page, not in a box or a frame.
    pub flowing: bool,
}

impl Container {
    pub fn of(style: Arc<ParagraphStyle>) -> Self {
        Self {
            tail: if style.after < 0. { style.after } else { style.after.max(style.between) },
            before: style.before,
            after: style.after,
            snap: style.snap_container,
            snap_top: style.snap_top == Some(true),
            collapse: style.collapse_containers,
            style,
        }
    }

    /// The spaces of a paragraph of the container, in the style `s` it is
    /// set in. `after` is the space the text around the container leaves.
    pub fn space(&self, s: &mut ParagraphStyle, seat: Seat, after: f64) {
        let collapse = self.collapse && self.tail >= 0.;
        s.after = match (seat.closes, collapse) {
            (false, _) => self.style.between,
            (true, true) => self.tail.max(after),
            (true, false) => self.tail,
        };
        if seat.flowing {
            // The margin above acts on the space already pending when the
            // fence opens. See Margins.
            s.before = 0.;
            s.snap = seat.closes && self.snap;
            s.carry_after = s.snap && collapse;
            s.snap_top = Some(seat.own && self.snap_top && seat.opens);
        } else {
            // Only the first paragraph of the passage takes it.
            s.before = if seat.opens { self.before } else { 0. };
        }
    }

    /// The container that `b` opens, or None for a fence that leaves the
    /// text as it was. `outer` is the innermost container around it and
    /// `frame` the text settings of the box they stand in.
    pub fn open(
        styles: &Styles,
        b: &Block,
        body: &ParagraphStyle,
        outer: Option<&Arc<Self>>,
        frame: Option<&Value>,
    ) -> Result<Option<Arc<Self>>> {
        if !matches!(&b.kind, BlockKind::Begin(name) if name.as_ref() == "paragraphs") {
            return Ok(None);
        }
        let style = b.attrs.get("style");
        let layout = |p: &mut ParagraphStyle| {
            let mut any = false;
            let align = b.attrs.get("align").and_then(|v| match v.trim().to_ascii_lowercase().as_str() {
                "start" | "left" => Some(Alignment::Start),
                "end" | "right" => Some(Alignment::End),
                "center" | "centre" => Some(Alignment::Center),
                "justify" => Some(Alignment::Justify),
                _ => None,
            });
            if let Some(align) = align {
                any = true;
                p.align = align;
                // Ragged text does not hyphenate as justified text does,
                // unless its style has a zone of its own.
                if align != Alignment::Justify && p.zone.is_none() {
                    p.hyphenate = false;
                }
            }
            for (name, end) in [("indent", false), ("endIndent", true)] {
                let Some(raw) = b.attrs.get(name) else { continue };
                any = true;
                let px = extent(raw, p.dpi, p.text.size);
                if let Some(px) = px {
                    // Without an end inset the start one serves both sides.
                    let other = p.end_inset.unwrap_or(p.inset);
                    p.end_inset = Some(if end { px } else { other });
                    if !end {
                        p.inset = px;
                    }
                }
            }
            any
        };
        if let Some(key) = style {
            let Some(mut style) = styles.named_in(key, frame)? else { return Ok(None) };
            let mut own = style.as_ref().clone();
            if layout(&mut own) {
                style = Arc::new(own);
            }
            return Ok(Some(Arc::new(Self::of(style))));
        }
        // Attributes alone: the text around the fence, with no margins of
        // the fence's own.
        let mut own = outer.map_or(body, |c| &c.style).clone();
        if !layout(&mut own) {
            return Ok(None);
        }
        if outer.is_none() {
            own.between = own.after;
        }
        Ok(Some(Arc::new(Self {
            tail: outer.map_or(own.after, |c| c.tail),
            before: 0.,
            after: 0.,
            snap: outer.is_none_or(|c| c.snap),
            snap_top: outer.is_some_and(|c| c.snap_top),
            collapse: outer.map_or(own.collapse_containers, |c| c.collapse),
            style: Arc::new(own),
        })))
    }
}

/// Container margins met since the last block of the flow. A positive one
/// collapses with the space already pending and a negative one is added to
/// it, in the order written.
pub(super) struct Margins {
    at: usize,
    pull: f64,
    floor: f64,
}

impl Default for Margins {
    fn default() -> Self {
        Self { at: 0, pull: 0., floor: f64::NEG_INFINITY }
    }
}

impl Margins {
    pub fn push(&mut self, next: usize, margin: f64) {
        if self.is_empty() {
            self.at = next;
        }
        if margin < 0. {
            self.pull += margin;
            self.floor += margin;
        } else {
            self.floor = self.floor.max(margin);
        }
    }
    pub fn is_empty(&self) -> bool {
        self.pull == 0. && self.floor == f64::NEG_INFINITY
    }
    /// Give the margins to the first block of the flow after the fences.
    /// Notes and floats take no room here, and a break drops them.
    pub fn settle(&mut self, list: &mut [Item]) {
        if self.is_empty() {
            return;
        }
        let next = list.iter_mut().skip(self.at).find(|item| {
            !matches!(item.role, Role::Note(_))
                && !matches!(&item.content, Content::Display(d) if d.floating.is_some())
                && !matches!(item.content, Content::HeadingAnchor(_))
        });
        let Some(item) = next else { return };
        if !matches!(item.content, Content::Control(_)) {
            let style = Arc::make_mut(&mut item.style);
            style.before = style.before.max(self.floor);
            style.pull = self.pull;
        }
        *self = Self::default();
    }
}
