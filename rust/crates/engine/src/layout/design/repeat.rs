//! A text of one line set again after itself, as the copies that a school
//! notebook gives to trace.
use crate::utf16::Utf16 as _;
use crate::{Line, Point, style::dim};
use serde_json::Value;

/// Set as many copies as there is room for, or as many as asked. They are
/// one line, aligned as a whole. Only the first one leads to the manuscript.
pub(super) fn repeat(line: &mut Line, setting: &Value, dpi: f64, em: f64, room: f64) {
    let gap = dim(&setting["gap"], dpi, em, em).max(0.);
    let width = line.natural;
    if width <= 0. || line.writing.vertical() {
        return;
    }
    let fits = ((room - width) / (width + gap) + 1e-9).floor() + 1.;
    let asked = setting["count"].as_f64().filter(|n| *n >= 1.).map_or(f64::INFINITY, f64::floor);
    let count = fits.min(asked).max(1.) as usize;
    if count < 2 {
        return;
    }
    let (step, bytes, units) = (width + gap, line.text.len() + 1, line.text.utf16_len() as u32 + 1);
    let (letters, words) = (line.glyphs.len(), line.runs.len());
    let mut glyphs = Vec::with_capacity(letters * count);
    let mut runs = Vec::with_capacity(words * count);
    let mut edges = Vec::with_capacity(line.letter_edges.len() * count);
    for at in 0..count {
        // The first copy is the one that is read first.
        let copy = if line.rtl { count - 1 - at } else { at };
        let (dx, unit, byte) = (at as f64 * step, copy as u32 * units, copy * bytes);
        for g in line.glyphs.iter() {
            let mut g = *g;
            g.origin.x += dx;
            g.pen += dx;
            g.cluster += unit;
            g.cluster_end += unit;
            if copy > 0 {
                (g.source_start, g.source_end) = (0, 0);
            }
            glyphs.push(g);
        }
        for r in line.runs.iter() {
            let mut r = r.clone();
            r.glyphs = at * letters + r.glyphs.start..at * letters + r.glyphs.end;
            r.text = byte + r.text.start..byte + r.text.end;
            r.ink = r.ink.map(|b| b.translate(Point::new(dx, 0.)));
            r.start += dx;
            runs.push(r);
        }
        edges.extend(line.letter_edges.iter().map(|(i, x)| (i + unit, x + dx)));
    }
    edges.sort_unstable_by_key(|e| e.0);
    line.text = vec![&*line.text; count].join(" ").into();
    line.plain.end += units as usize * (count - 1);
    line.glyphs = glyphs.into();
    line.runs = runs.into();
    line.letter_edges = edges.into();
    line.natural = count as f64 * width + (count - 1) as f64 * gap;
    line.advance = line.natural;
}
