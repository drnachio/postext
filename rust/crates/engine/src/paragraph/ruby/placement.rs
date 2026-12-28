use super::super::{Line, ink::Context};
use super::{Reading, ReadingRun, RubyPosition, Seed, prepare::CENTRAL};
use crate::{Point, Rect, WritingMode};
use postext_measure::cjk::ruby::{Base, Placement};
use std::sync::Arc;

fn mid(line: &Line) -> f64 {
    line.runs
        .iter()
        .filter_map(|r| r.ink)
        .reduce(Rect::union)
        .map_or(line.height * 0.65, |r| line.baseline - r.center().y)
}

impl ReadingRun {
    /// A shaped mark of size `rt` at a displacement from the start of its
    /// base and from the baseline of the line.
    pub(super) fn place(line: &Line, g: &Arc<Line>, start: f64, (dx, dy): (f64, f64), rt: f64, upright: bool) -> Self {
        // A prohibited left overhang can produce -0. Store a single
        // zero in the VDT, including for JSON transports that lose
        // the sign. Preserve every nonzero displacement exactly.
        let dx = if dx == 0. { 0. } else { dx };
        let dy = if dy == 0. { 0. } else { dy };
        let origin = if line.writing.vertical() {
            // The interchange uses alphabetic baselines. Convert to
            // physical central axes before applying the frame matrix.
            let side = if line.writing == WritingMode::VerticalRl { -1. } else { 1. };
            let base_axis = line.alphabetic_baseline() - line.baseline;
            let reading_axis = if g.writing.vertical() { g.alphabetic_baseline() - g.baseline } else { CENTRAL * rt };
            let center = line.baseline + side * (dy + base_axis - reading_axis);
            if upright {
                Point::new(center - g.advance * 0.5, start + dx + (0.5 + CENTRAL) * rt - g.baseline)
            } else {
                Point::new(center - g.baseline, start + dx)
            }
        } else {
            Point::new(start + dx, line.baseline + dy - g.baseline)
        };
        Self { line: g.clone(), origin, dx, dy, upright }
    }
}

impl Seed {
    fn positioned(&self, line: &Line, start: f64, b: &Base, p: &Placement, em: f64) -> Reading {
        let mut runs = Vec::new();
        let vertical = line.writing.vertical();
        let rt = if self.zhuyin { 0.6 * self.size } else { self.size };
        let put = |runs: &mut Vec<ReadingRun>, g: &Arc<Line>, dx: f64, dy: f64, upright: bool| {
            runs.push(ReadingRun::place(line, g, start, (dx, dy), rt, upright));
        };
        let axis = -CENTRAL * em;
        let dot = if self.dot.is_some() { em * 0.1 } else { 0. };
        if self.side == RubyPosition::Right {
            let x = b.width + em * 0.04;
            let n = self.cells.len().max(1) as f64;
            let y = axis - (n * rt + dot) * 0.5;
            for (i, g) in self.cells.iter().enumerate() {
                put(&mut runs, g, x + (rt - g.advance) * 0.5, y + dot + (i as f64 + 0.5 + CENTRAL) * rt, false);
            }
            if let Some(t) = &self.tone {
                put(&mut runs, t, x + rt, y + dot + (n - 1.) * rt + mid(t), false);
            }
            if let Some(t) = &self.dot {
                put(&mut runs, t, x + (rt - t.advance) * 0.5, y + dot * 0.5 + mid(t), false);
            }
        } else {
            // A non-Japanese reading must remain within the composed
            // line, including asymmetric punctuation and justified gaps.
            let mut dx = p.dx;
            if self.jis.is_none() {
                if start + dx < 0. {
                    dx = -start;
                } else if start + dx + b.reading > line.advance + 1e-6 {
                    dx = line.advance - start - b.reading;
                }
            }
            if p.gap > 1e-6 {
                let mut x = dx;
                for g in &self.cells {
                    put(&mut runs, g, x, self.dy, false);
                    x += g.advance + p.gap;
                }
            } else if let Some(g) = &self.whole {
                put(&mut runs, g, dx, self.dy, false);
            }
            let side = if self.side == RubyPosition::Under { 1. } else { -1. };
            let axis = self.dy - CENTRAL * rt;
            let upright = |at: f64, g: &Line| at - (0.5 + CENTRAL) * rt + mid(g);
            if let Some(t) = &self.tone {
                let (x, y) = if vertical {
                    let top = dx + self.cells.last().map_or(0., |g| b.reading - g.advance);
                    (upright(top, t), self.dy + side * (rt + t.advance) * 0.5)
                } else {
                    (dx + b.reading - t.advance * 0.5, axis + side * rt * 0.5 + mid(t))
                };
                put(&mut runs, t, x, y, vertical);
            }
            if let Some(t) = &self.dot {
                let (x, y) = if vertical {
                    (upright(dx - dot * 0.5, t), self.dy)
                } else {
                    (dx - (dot + t.advance) * 0.5, axis + mid(t))
                };
                put(&mut runs, t, x, y, vertical);
            }
        }
        Reading {
            text: self.text.clone(),
            span: self.span as u32,
            base: self.base.clone(),
            source: self.source.clone(),
            id: self.ordinal,
            group: self.group,
            jukugo: self.jis.is_some_and(|j| j.word != 0),
            japanese: self.jis.is_some(),
            position: self.side,
            language: self.language.clone(),
            start,
            base_width: b.width,
            exchange_base_width: if self.jis.is_some() {
                b.width
            } else {
                p.width - p.inset * 2. - if self.side == RubyPosition::Right { b.reading } else { 0. }
            },
            width: p.width,
            reading_width: b.reading,
            inset: p.inset,
            tracking: p.tracking,
            runs: runs.into(),
        }
    }
}

pub(in crate::paragraph) fn attach(
    line: &mut Arc<Line>,
    ctx: &Context<'_>,
    seeds: &[Seed],
    bases: &[Base],
    placements: &[Placement],
) {
    if bases.is_empty() {
        return;
    }
    let mut readings = Vec::new();
    let a = seeds.partition_point(|s| s.base.end <= line.plain.start);
    let mut runs = line.runs.iter();
    let mixed = line.rtl || line.runs.iter().any(|r| r.level > 0);
    for seed in &seeds[a..] {
        if seed.base.start >= line.plain.end {
            break;
        }
        let at = ctx.input.unit(seed.base.start) as u32;
        let Ok(i) = bases.binary_search_by_key(&at, |b| b.start) else {
            continue;
        };
        let Some(p) = placements.get(i) else {
            continue;
        };
        let target = Some(seed.span as u32);
        let run = if mixed {
            line.runs.iter().find(|r| r.span == target && !r.text.is_empty())
        } else {
            runs.find(|r| r.span == target && !r.text.is_empty())
        };
        let Some(run) = run else { continue };
        let mut r = seed.positioned(line, run.start, &bases[i], p, ctx.style.text.size);
        if bases[i].graphemes == 1 && r.tracking == 0. && run.advance > p.width + 1e-8 {
            r.tracking = run.advance - p.width;
        }
        readings.push(r);
    }
    if !readings.is_empty() {
        Arc::make_mut(line).readings = Some(Arc::new(readings));
    }
}
