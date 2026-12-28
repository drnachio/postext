//! Ideographs of a label in a vertical line. The label is set along its own
//! line and turned as a whole, so each of them turns back in its square.
use super::CENTRAL;
use crate::paragraph::{GlyphRun, Line, ink::orientation::mark};
use crate::{Point, Rect};
use postext_measure::CjkRegion;
use postext_measure::cjk::classes::is_vertical_cell;
use std::sync::Arc;

pub(in crate::paragraph) fn stand(line: &mut Arc<Line>, region: CjkRegion) {
    let stands = |c: char| is_vertical_cell(u32::from(c)) && mark(c, region).is_none();
    if !line.text.chars().any(stands) {
        return;
    }
    let units: Vec<u16> = line.text.encode_utf16().collect();
    let line = Arc::make_mut(line);
    let mut runs: Vec<GlyphRun> = vec![];
    for run in line.runs.iter() {
        let square = |i: usize| {
            let g = &line.glyphs[i];
            let own =
                units.get(g.cluster as usize..g.cluster_end as usize).map(|u| char::decode_utf16(u.iter().copied()));
            g.advance > run.size * 0.75
                && own
                    .is_some_and(|mut own| own.next().and_then(|c| c.ok()).is_some_and(stands) && own.next().is_none())
        };
        if run.rotation != 0 || run.rtl() || run.chip.is_some() || !run.glyphs.clone().any(square) {
            runs.push(run.clone());
            continue;
        }
        let byte =
            |unit: u32| run.text.end.min(crate::source::byte_of(&line.text, unit as usize).unwrap_or(run.text.end));
        let mut from = run.glyphs.start;
        while from < run.glyphs.end {
            let up = square(from);
            let to = (from..run.glyphs.end).find(|&i| square(i) != up).unwrap_or(run.glyphs.end);
            let mut part = run.clone();
            part.glyphs = from..to;
            let start = if from == run.glyphs.start { run.text.start } else { byte(line.glyphs[from].cluster) };
            let end = if to == run.glyphs.end { run.text.end } else { byte(line.glyphs[to].cluster) };
            part.text = start..end;
            part.start = line.glyphs[from].pen;
            part.advance = line.glyphs[from..to].iter().map(|g| g.advance).sum();
            if up {
                part.rotation = 3;
                part.ink = Some(Rect::new(part.start, line.baseline - 0.88 * run.size, part.advance, run.size));
            }
            runs.push(part);
            from = to;
        }
    }
    let baseline = line.baseline;
    for run in runs.iter().filter(|r| r.rotation == 3) {
        for g in &mut Arc::make_mut(&mut line.glyphs)[run.glyphs.clone()] {
            let half = g.advance * 0.5;
            g.origin = Point::new(g.pen + half + CENTRAL * run.size, baseline - CENTRAL * run.size + half);
        }
    }
    line.runs = runs.into();
}
