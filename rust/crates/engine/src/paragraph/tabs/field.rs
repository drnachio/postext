//! Resolve one stop against the complete following field. Line decisions
//! refer to the unscaled measure, including the first-line displacement.
use super::{Context, Ink, TabLeader, TabLeaderKind, TabPlacement, Unit, blank, is_tab};
use crate::{Result, TabAlign, TabPosition, TabStop, Typesetter};
use std::sync::Arc;

const EPS: f64 = 0.01;

pub(super) enum Outcome {
    Placed(TabPlacement),
    Overrun(TabAlign),
    Space,
}

pub(super) struct Stops {
    ordered: Vec<(f64, usize)>,
    pub used: f64,
    last: f64,
    indent: f64,
    end: f64,
}

fn position(s: &TabStop, em: f64, end: f64) -> f64 {
    match s.position {
        TabPosition::Length(len) => len.pixels(em),
        TabPosition::Percent(p) => end * p / 100.,
        TabPosition::End => end,
    }
}

impl Stops {
    pub fn new(ctx: &Context<'_>, width: f64, indent: f64) -> Self {
        let end = width + indent;
        let mut last = f64::NEG_INFINITY;
        let mut ordered = vec![];
        if let Some(tabs) = ctx.style.tabs.as_deref() {
            for (i, s) in tabs.stops.iter().enumerate() {
                let x = position(s, ctx.style.text.size, end);
                if x.is_finite() {
                    last = last.max(x);
                    if x <= end + EPS {
                        ordered.push((x, i));
                    }
                }
            }
            ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        Self { ordered, used: f64::NEG_INFINITY, last, indent, end }
    }

    pub fn place(
        &self,
        ctx: &Context<'_>,
        field: &Field<'_>,
        pen: f64,
        worker: &mut Typesetter,
        ink: &mut Ink,
    ) -> Result<Outcome> {
        let em = ctx.style.text.size;
        let x = self.indent + pen;
        let aligned = |s: &TabStop, at: f64, worker: &mut Typesetter, ink: &mut Ink| -> Result<Option<TabPlacement>> {
            let gap = if s.leader.is_some() { s.gap.pixels(em).max(0.) } else { 0. };
            let anchor = match s.align {
                TabAlign::Start => 0.,
                TabAlign::End => field.width,
                TabAlign::Center => field.width / 2.,
                TabAlign::Decimal => field.decimal(ctx, s.decimal.as_deref(), worker, ink)?,
            };
            let advance = at - anchor - x;
            if advance < gap - EPS || (s.align == TabAlign::Start && advance <= EPS) {
                return Ok(None);
            }
            let end = pen + advance.max(0.);
            let leader = s.leader.as_ref().and_then(|pattern| {
                let start = pen + if pen > EPS { gap } else { 0. };
                let width = end - start - if field.width > 0. { gap } else { 0. };
                let kind =
                    if &**pattern == "rule" { TabLeaderKind::Rule } else { TabLeaderKind::Text(Arc::clone(pattern)) };
                (width > 0.).then_some(TabLeader { kind, start, width, x: start })
            });
            Ok(Some(TabPlacement { offset: field.offset, at, align: s.align, start: pen, end, leader }))
        };
        let idx = ctx.text.spans.partition_point(|s| s.range.end <= field.offset);
        if let Some(span) = ctx.text.spans.get(idx)
            && span.range.start == field.offset
            && let Some(stop) = TabStop::inline(&span.attrs, ctx.style.dpi)
        {
            let at = position(&stop, em, self.end);
            if at.is_finite() && at <= 1e8 {
                return Ok(aligned(&stop, at, worker, ink)?.map_or(Outcome::Overrun(stop.align), Outcome::Placed));
            }
        }
        let Some(tabs) = ctx.style.tabs.as_ref() else { return Ok(Outcome::Space) };
        let mut last = None;
        let begin = self.ordered.partition_point(|(x, _)| *x <= self.used + EPS);
        for &(at, i) in &self.ordered[begin..] {
            let stop = &tabs.stops[i];
            if let Some(placed) = aligned(stop, at, worker, ink)? {
                return Ok(Outcome::Placed(placed));
            }
            last = Some(stop.align);
        }
        if let Some(step) = tabs.interval.map(|t| t.pixels(em)).filter(|n| n.is_finite() && *n > 0.) {
            let from = x.max(self.last).max(self.used);
            let at = (((from + EPS) / step).floor() + 1.) * step;
            if at <= self.end + EPS {
                return Ok(Outcome::Placed(TabPlacement {
                    offset: field.offset,
                    at,
                    align: TabAlign::Start,
                    start: pen,
                    end: pen + at - x,
                    leader: None,
                }));
            }
            return Ok(Outcome::Overrun(last.unwrap_or_default()));
        }
        Ok(last.map_or(Outcome::Space, Outcome::Overrun))
    }
}

pub(super) struct Field<'a> {
    pub offset: usize,
    tokens: &'a [Unit],
    width: f64,
}

impl<'a> Field<'a> {
    pub fn new(ctx: &Context<'_>, tokens: &'a [Unit], tab: usize) -> Self {
        let offset = ctx.input.map[tokens[tab].piece.units.start] as usize;
        let rest = &tokens[tab + 1..];
        let mut end = rest.iter().position(|u| is_tab(ctx, u)).unwrap_or(rest.len());
        while end > 0 && blank(ctx, &rest[end - 1]) {
            end -= 1
        }
        let mut begin = 0;
        while begin < end && blank(ctx, &rest[begin]) {
            begin += 1
        }
        let tokens = &rest[begin..end];
        Self { offset, tokens, width: tokens.iter().map(|u| u.piece.width).sum() }
    }

    pub fn repeats(&self, ctx: &Context<'_>) -> u32 {
        let i = ctx.text.spans.partition_point(|s| s.range.end <= self.offset);
        match ctx.text.spans.get(i).map(|s| &s.role) {
            Some(crate::Inline::Tabs(n)) => *n,
            _ => 1,
        }
    }

    pub fn empty(&self) -> Self {
        Self { offset: self.offset, tokens: &[], width: 0. }
    }

    fn decimal(&self, ctx: &Context<'_>, mark: Option<&str>, worker: &mut Typesetter, ink: &mut Ink) -> Result<f64> {
        let mut buf = [0; 2];
        let other;
        let key = if let Some(mark) = mark.filter(|s| !s.is_empty()) {
            other = mark.encode_utf16().collect::<Vec<_>>();
            &other[..]
        } else {
            &*ctx.style.decimal.encode_utf16(&mut buf)
        };
        let mut before = 0.;
        for token in self.tokens {
            let p = &token.piece;
            let raw = &ctx.input.units[p.units.clone()];
            if !p.space
                && let Some(i) = raw.windows(key.len()).position(|v| v == key)
            {
                if i == 0 {
                    return Ok(before);
                }
                let mut head = p.clone();
                head.units.end = head.units.start + i;
                return Ok(before + ink.measure(worker, ctx, &head)?);
            }
            before += p.width;
        }
        Ok(self.width)
    }
}
