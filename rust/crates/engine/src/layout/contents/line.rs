//! Combine independently shaped title, leader and folio. The tail has
//! a fixed physical order even when the title has embedded bidi runs.
use super::format::Format;
use crate::{Composer, Error, Glyph, GlyphRun, Line, Point, Result, style::dim};
use std::sync::Arc;

pub(super) fn reserve(format: &Format<'_>, em: f64) -> (f64, f64) {
    let c = format.settings;
    let dpi = format.label.dpi;
    (dim(&c["pageNumber"]["width"], dpi, em, 2. * em), dim(&c["leader"]["gap"], dpi, em, 0.5 * em))
}

fn leader(worker: &mut Composer, format: &Format<'_>, room: f64) -> Result<Option<Arc<Line>>> {
    let setting = &format.settings["leader"];
    let pattern = setting["char"].as_str().unwrap_or(".");
    if room <= 0. || setting["enabled"] == false || pattern.is_empty() {
        return Ok(None);
    }
    let size = (room * 2.).clamp(1., 1e8);
    let Some(one) = worker.mark(pattern, &format.leader, size)? else { return Ok(None) };
    if one.natural <= 0. {
        return Ok(None);
    }
    let n = (room / one.natural).floor() as usize;
    if n < 3 {
        return Ok(None);
    }
    if n.saturating_mul(pattern.len()) > 65536 {
        return Err(Error::Limit("contents leader"));
    }
    // A font may kern the unit against itself. Check the shaped run
    // and narrow the count if its advance exceeds the available space.
    let mut lo = 3;
    let mut hi = n;
    let mut best = None;
    let mut count = n;
    while lo <= hi {
        let Some(line) = worker.mark(&pattern.repeat(count), &format.leader, size)? else { break };
        if line.natural <= room + 0.01 {
            best = Some(line);
            lo = count + 1;
        } else {
            hi = count - 1;
        }
        count = (lo + hi).div_ceil(2);
    }
    Ok(best)
}

#[derive(Clone, Copy)]
enum Part {
    Title,
    Leader,
    Folio,
}
struct Row {
    runs: Vec<GlyphRun>,
    glyphs: Vec<Glyph>,
    edges: Vec<(u32, f64)>,
    bytes: usize,
    units: u32,
    baseline: f64,
}

impl Row {
    fn append(&mut self, line: &Line, part: Part, start: f64) {
        let dy = self.baseline - line.baseline;
        let delta = if line.writing.vertical() { Point::new(dy, start) } else { Point::new(start, dy) };
        let base = self.glyphs.len();
        for g in line.glyphs.iter() {
            let mut glyph = *g;
            glyph.origin = glyph.origin + delta;
            glyph.pen += start;
            match part {
                Part::Title => (),
                Part::Folio => {
                    glyph.cluster += self.units + 1;
                    glyph.cluster_end += self.units + 1;
                }
                Part::Leader => {
                    glyph.cluster = self.units;
                    glyph.cluster_end = self.units;
                }
            }
            self.glyphs.push(glyph);
        }
        for r in line.runs.iter() {
            let mut run = r.clone();
            run.glyphs = base + r.glyphs.start..base + r.glyphs.end;
            run.ink = r.ink.map(|b| b.translate(delta));
            run.start += start;
            if !matches!(part, Part::Title) {
                run.span = None;
                run.link_span = None;
                if matches!(part, Part::Leader) {
                    run.leader = true;
                    run.text = self.bytes..self.bytes;
                } else {
                    run.text = self.bytes + 1 + r.text.start..self.bytes + 1 + r.text.end;
                }
            }
            self.runs.push(run);
        }
        if !matches!(part, Part::Leader) {
            let add = if matches!(part, Part::Title) { 0 } else { self.units + 1 };
            self.edges.extend(line.letter_edges.iter().map(|(i, x)| (i + add, x + start)));
        }
    }
}

pub(super) fn finish(
    worker: &mut Composer,
    format: &Format<'_>,
    title: &mut Line,
    label: &str,
    em: f64,
    width: f64,
) -> Result<Option<Arc<str>>> {
    let Some(folio) = worker.mark(label, &format.label, width.max(1.))? else { return Ok(None) };
    let (reserved, gap) = reserve(format, em);
    let edge = width - reserved;
    let dots = leader(worker, format, edge - title.advance - gap)?;
    let pen = width - folio.advance;
    let leader_pen = edge - dots.as_ref().map_or(0., |l| l.advance);
    let mut row = Row {
        runs: Vec::with_capacity(title.runs.len() + folio.runs.len() + dots.as_ref().map_or(0, |l| l.runs.len())),
        glyphs: Vec::with_capacity(
            title.glyphs.len() + folio.glyphs.len() + dots.as_ref().map_or(0, |l| l.glyphs.len()),
        ),
        edges: Vec::with_capacity(title.letter_edges.len() + folio.letter_edges.len()),
        bytes: title.text.len(),
        units: title.text.encode_utf16().count() as u32,
        baseline: title.baseline,
    };
    if title.rtl {
        row.append(&folio, Part::Folio, 0.);
        if let Some(dots) = &dots {
            row.append(dots, Part::Leader, reserved);
        }
        row.append(title, Part::Title, width - title.advance);
        row.edges.sort_unstable_by_key(|e| e.0);
    } else {
        row.append(title, Part::Title, 0.);
        if let Some(dots) = &dots {
            row.append(dots, Part::Leader, leader_pen);
        }
        row.append(&folio, Part::Folio, pen);
    }
    title.plain.end += 1 + folio.text.encode_utf16().count();
    title.text = format!("{} {}", title.text, folio.text).into();
    title.runs = row.runs.into();
    title.glyphs = row.glyphs.into();
    title.letter_edges = row.edges.into();
    title.alignment = 0.;
    title.overfull |= title.advance > pen + 0.01;
    title.natural = width;
    title.advance = width;
    title.measure = width;
    Ok(dots.map(|v| v.text.clone()))
}
