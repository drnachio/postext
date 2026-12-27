//! What each glyph of a cluster reads as, and right-to-left words shown so
//! that a reader finds them as they were written.
//!
//! Readers put a right-to-left word back in order from the places of its
//! glyphs. They take a replacement text for visual order when it has several
//! characters and turn it round. So a word is read through /ToUnicode, and
//! only a cluster that the map cannot give stands in a span of its own.
use super::super::file::{Num, string};
use super::Font;
use crate::{Error, Glyph, Letters, Result};
use std::fmt::Write;
use std::ops::Range;

/// U+0640, which lengthens the letters of a justified line.
const TATWEEL: u16 = 0x640;

/// The characters that each glyph of a cluster stands for. The glyphs come in
/// logical order. A glyph that the face gives to one of the characters takes
/// it. The others take one each, and the last one all that are left. A glyph
/// of a right-to-left run has several of them in visual order.
fn characters(font: &Font<'_>, ids: &[u16], text: &[u16], rtl: bool) -> Vec<Vec<u16>> {
    let mut left: Vec<char> = char::decode_utf16(text.iter().copied()).flatten().collect();
    let mut own = vec![Vec::new(); ids.len()];
    if ids.len() > 1 {
        for (out, &id) in own.iter_mut().zip(ids) {
            if let Some(k) = left.iter().position(|&c| font.sfnt.glyph_index(c).is_some_and(|g| g.0 == id)) {
                out.push(left.remove(k));
            }
        }
    }
    let mut free: Vec<usize> = (0..ids.len()).filter(|&i| own[i].is_empty()).collect();
    if free.is_empty() && !left.is_empty() {
        free.push(0);
    }
    for (k, &i) in free.iter().enumerate() {
        let count = if k + 1 == free.len() { left.len() } else { left.len().min(1) };
        let mut taken: Vec<char> = left.drain(..count).collect();
        if rtl {
            taken.reverse();
        }
        own[i].extend(taken);
    }
    let units = |chars: Vec<char>| chars.into_iter().collect::<String>().encode_utf16().collect();
    own.into_iter().map(units).collect()
}

/// The end of the cluster that starts at glyph `a`.
fn end(glyphs: &[Glyph], a: usize) -> usize {
    let same = |g: &&Glyph| (g.cluster, g.cluster_end) == (glyphs[a].cluster, glyphs[a].cluster_end);
    a + glyphs[a..].iter().take_while(same).count()
}
fn text<'u>(units: &'u [u16], g: &Glyph) -> Result<&'u [u16]> {
    units
        .get(g.cluster as usize..g.cluster_end as usize)
        .ok_or_else(|| Error::Export("invalid glyph cluster in PDF".into()))
}

/// The characters of every glyph of a run with clusters of several glyphs.
/// Any other run needs no table, since a glyph has the text of its cluster.
pub(in super::super) fn shared(font: &Font<'_>, r: &Letters<'_>, units: &[u16]) -> Result<Option<Vec<Vec<u16>>>> {
    let glyphs = r.glyphs;
    if glyphs.windows(2).all(|g| g[0].cluster != g[1].cluster) {
        return Ok(None);
    }
    let rtl = r.run.rtl();
    let mut out = Vec::with_capacity(glyphs.len());
    let mut a = 0;
    while a < glyphs.len() {
        let b = end(glyphs, a);
        let mut ids: Vec<u16> = glyphs[a..b].iter().map(|g| g.id).collect();
        if rtl {
            ids.reverse();
        }
        let mut own = characters(font, &ids, text(units, &glyphs[a])?, rtl);
        if rtl {
            own.reverse();
        }
        out.append(&mut own);
        a = b;
    }
    Ok(Some(out))
}

struct Cluster {
    glyphs: Range<usize>,
    /// Part of the text of the line, in UTF-16 units.
    text: Range<usize>,
    blank: bool,
    /// It needs a span to be read.
    span: bool,
}

/// Where a glyph stands along its line, and across it, larger below the line.
/// A word turned on its side runs down the page.
#[derive(Clone, Copy)]
struct Axis {
    turned: bool,
}
impl Axis {
    fn along(self, g: &Glyph) -> f64 {
        if self.turned { g.origin.y } else { g.origin.x }
    }
    fn across(self, g: &Glyph) -> f64 {
        if self.turned { -g.origin.x } else { g.origin.y }
    }
}

/// The clusters of a run in visual order. Its glyphs get their characters.
fn clusters(font: &mut Font<'_>, r: &Letters<'_>, units: &[u16], (axis, base): (Axis, f64)) -> Result<Vec<Cluster>> {
    let (glyphs, rtl) = (r.glyphs, r.run.rtl());
    let tatweel = font.sfnt.glyph_index('\u{640}').map(|g| g.0);
    let mut out = vec![];
    let mut a = 0;
    while a < glyphs.len() {
        let b = end(glyphs, a);
        let first = &glyphs[a];
        let own = text(units, first)?;
        let text = first.cluster as usize..first.cluster_end as usize;
        let raised = glyphs[a..b].iter().any(|g| axis.across(g) != base);
        let blank = !own.is_empty() && char::decode_utf16(own.iter().copied()).flatten().all(char::is_whitespace);
        if b == a + 1 && own.len() == 1 {
            let span = raised || !font.matches_mapping(first.id, own);
            font.cid(first.id, own);
            out.push(Cluster { glyphs: a..b, text, blank, span });
            a = b;
            continue;
        }
        let mut ids: Vec<u16> = glyphs[a..b].iter().map(|g| g.id).collect();
        if rtl {
            ids.reverse();
        }
        // Justification adds a tatweel that the text of the line has not.
        let added = rtl && (own.is_empty() || !own.contains(&TATWEEL) && ids.iter().any(|&id| Some(id) == tatweel));
        let read = if added {
            let whole: Vec<u16> = std::iter::once(TATWEEL).chain(own.iter().copied()).collect();
            characters(font, &ids, &whole, rtl)
        } else {
            characters(font, &ids, own, rtl)
        };
        // Readers set a raised mark on a line of its own.
        let mut span = added || raised;
        for (&id, read) in ids.iter().zip(&read) {
            span |= !font.matches_mapping(id, read);
            font.cid(id, read);
        }
        out.push(Cluster { glyphs: a..b, text, blank, span });
        a = b;
    }
    Ok(out)
}

/// The line that the letters of a run stand on: where most of the glyphs with
/// an advance are.
fn baseline(glyphs: &[Glyph], axis: Axis) -> f64 {
    let wide = || glyphs.iter().filter(|g| g.advance != 0.).map(|g| axis.across(g));
    let mut best = (0, axis.across(&glyphs[0]));
    for y in wide() {
        if y == best.1 && best.0 != 0 {
            continue;
        }
        let count = wide().filter(|&other| other == y).count();
        if count > best.0 {
            best = (count, y);
        }
    }
    best.1
}

/// Show a level run of a line with both directions inside an open text object.
/// The words go in logical order and the glyphs of each word from left to
/// right.
pub(in super::super) fn show(
    data: &mut String,
    font: &mut Font<'_>,
    r: &Letters<'_>,
    line: &[u16],
    scale: f64,
) -> Result<()> {
    let axis = Axis { turned: r.run.rotation == 1 };
    let base = baseline(r.glyphs, axis);
    let clusters = clusters(font, r, line, (axis, base))?;
    if !r.run.rtl() {
        return word(data, font, r, line, &clusters, (axis, base, scale));
    }
    let mut stop = clusters.len();
    while stop > 0 {
        let blank = clusters[stop - 1].blank;
        let start = clusters[..stop].iter().rposition(|c| c.blank != blank).map_or(0, |i| i + 1);
        word(data, font, r, line, &clusters[start..stop], (axis, base, scale))?;
        stop = start;
    }
    Ok(())
}

/// A row of glyphs that is being written.
#[derive(Default)]
struct Row {
    open: bool,
}
impl Row {
    fn glyph(&mut self, data: &mut String, cid: u16, adjustment: f64) -> Result<()> {
        let moved = adjustment.abs() > 0.000000005;
        match (self.open, moved) {
            (false, false) => data.push_str("[<"),
            (false, true) => write!(data, "[{} <", Num(adjustment))?,
            (true, false) => (),
            (true, true) => write!(data, "> {} <", Num(adjustment))?,
        }
        self.open = true;
        write!(data, "{cid:04X}")?;
        Ok(())
    }
    fn close(&mut self, data: &mut String) {
        if std::mem::take(&mut self.open) {
            data.push_str(">] TJ\n");
        }
    }
}

fn word(
    data: &mut String,
    font: &mut Font<'_>,
    r: &Letters<'_>,
    line: &[u16],
    clusters: &[Cluster],
    (axis, base, scale): (Axis, f64, f64),
) -> Result<()> {
    let em = f64::from(r.face.metrics().units_per_em);
    let mut row = Row::default();
    let mut previous: Option<&Glyph> = None;
    let mut rise = 0.;
    let mut at = 0;
    while at < clusters.len() {
        let span = clusters[at].span;
        // A lengthened join reads as nothing. It shares the span of the
        // letter on its right, so that no reader cuts the word at the gap.
        let mut stop = at + 1;
        while span && stop < clusters.len() && clusters[stop - 1].text.is_empty() {
            stop += 1;
        }
        let mut opened = false;
        for cluster in &clusters[at..stop] {
            // The glyphs on the line go first: a reader puts the text of a
            // span where its first glyph is.
            let own = &r.glyphs[cluster.glyphs.clone()];
            let level = own.iter().filter(|g| axis.across(g) == base);
            for glyph in level.chain(own.iter().filter(|g| axis.across(g) != base)) {
                let [a, b, c, d, x, y] = r.placement(glyph).0;
                let [a, b, c, d] = [a, b, c, d].map(|v| v * em / r.run.size);
                let up = base - axis.across(glyph);
                if previous.is_none() {
                    let (x, y) = if axis.turned { (x - up, y) } else { (x, y + up) };
                    let [a, b, c, d, x, y] = [a, b, c, d, x * scale, y * scale].map(Num);
                    write!(data, "{a} {b} {c} {d} {x} {y} Tm ")?;
                }
                if span && !opened {
                    row.close(data);
                    let read = String::from_utf16_lossy(&line[clusters[stop - 1].text.clone()]);
                    writeln!(data, "/Span << /ActualText {} >> BDC", string(&read))?;
                    opened = true;
                }
                if up != rise {
                    row.close(data);
                    writeln!(data, "{} Ts", Num(up * scale / if axis.turned { c } else { -d }))?;
                    rise = up;
                }
                let adjustment = previous.map_or(0., |last| {
                    font.width(last.id)
                        - (axis.along(glyph) - axis.along(last)) * 1000.
                            / (if axis.turned { b } else { a } * r.run.size)
                });
                row.glyph(data, font.remap(glyph.id), adjustment)?;
                previous = Some(glyph);
            }
        }
        if span {
            row.close(data);
            data.push_str("EMC\n");
        }
        at = stop;
    }
    row.close(data);
    if rise != 0. {
        data.push_str("0 Ts\n");
    }
    Ok(())
}
