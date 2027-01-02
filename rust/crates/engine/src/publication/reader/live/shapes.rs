//! Letters of Arabic and of other scripts from right to left, as the engine
//! shaped them. The reader does not shape them again.
//!
//! Each shape is a glyph with its shift from the pen and its advance. It has
//! a glyph of its own in a face for these pages, under a private code, so a
//! line is a string of codes with nothing else to place. The codes mean
//! nothing outside of the face. They are the value of an attribute that a
//! style shows, never text of the page, in a layer that is hidden from
//! assistive technology. The text to read, copy and find is the clear one.
use super::{
    super::{N, Xml},
    CancellationToken, NEAR, RISE, Shown, face,
};
use crate::{
    FontFace, FontId, Glyph, GlyphRun, Point, Snapshot,
    font::collection::{Directory, Tables},
    paragraph::Line,
    publication::pdf::fonts::subset_face,
};
use face::{put, put32};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Arc;
use unicode_script::{Script, UnicodeScript};

/// Private codes, in the order in which they are given.
const CODES: [std::ops::RangeInclusive<u32>; 2] = [0xe000..=0xf8fe, 0xf_0000..=0xf_fffd];
/// The most shapes that one face has. A rarer one stays as an outline.
const MOST: usize = 50_000;
/// Every line is set at this size and then scaled. Its metrics are whole
/// pixels, so no browser has to round where the baseline falls.
const SIZE: f64 = 200.;

pub(super) const CSS: &str = ".shapes{position:absolute;inset:0;overflow:hidden;white-space:pre;pointer-events:none;\
-webkit-user-select:none;user-select:none}\n\
.shapes span{display:block;position:absolute;font-size:200px;line-height:1;transform-origin:0 0;font-weight:400;\
font-style:normal;font-synthesis:none;font-kerning:none;font-variant-ligatures:none;-webkit-text-size-adjust:none;\
-webkit-font-smoothing:antialiased;-moz-osx-font-smoothing:grayscale}\n\
.shapes span::before{content:attr(data-g)}\n";

/// A glyph with its shift from the pen and its advance, in units of its face.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Shape {
    glyph: u16,
    x: i16,
    y: i16,
    wide: u16,
}

/// Whether the book goes to Kindle, whose format has no `::before` (KF8) and
/// would show no letters. The settings have no switch for it: these are the
/// ones that only that store needs.
pub(super) fn for_kindle(config: &Value) -> bool {
    let settings = &config["epubGeneration"];
    let fee = ["marketplace", "ratePerMb", "royaltyRate", "vatRate", "listPrices"];
    let print = &config["production"];
    let name = |binding: &Value| {
        let id = binding.as_str().or_else(|| binding["id"].as_str());
        id.is_some_and(|id| id.starts_with("kdp-"))
    };
    settings["images"]["convertWebp"] == true
        || fee.iter().any(|key| !settings["delivery"][key].is_null())
        || print["versions"].as_array().is_some_and(|all| all.iter().any(|v| name(&v["binding"])))
}

/// How often each shape comes, by face.
pub(super) type Counts = BTreeMap<FontId, BTreeMap<Shape, u32>>;

/// A face with a glyph for each shape.
struct Cut {
    /// None for a shape without ink, which only moves the pen.
    codes: BTreeMap<Shape, Option<char>>,
    upem: f64,
    /// Advance of the space, in ems.
    space: f64,
    file: String,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Shapes(BTreeMap<FontId, Cut>);

/// Whether the letters go with a script from right to left, all of them
/// plain and upright.
fn plain(line: &Line, run: &GlyphRun) -> bool {
    let right = |c: char| matches!(c.script(), Script::Arabic | Script::Hebrew | Script::Syriac | Script::Thaana);
    run.chip.is_none()
        && !run.is_on_path()
        && run.equation.is_none()
        && !run.leader
        && !run.combined
        && run.rotation == 0
        && run.scale == Point::new(1., 1.)
        && run.size > 0.
        && line.pen.is_none()
        && !line.writing.vertical()
        && (line.rtl || run.rtl() || line.text[run.text.clone()].chars().any(right))
}

fn shape(line: &Line, run: &GlyphRun, g: &Glyph, upem: f64) -> Option<Shape> {
    let units = |v: f64| (v * upem / run.size).round();
    let shift = |v: f64| (units(v).abs() <= 16_000.).then(|| units(v) as i16);
    // A font cannot take the pen back. The letter after it starts anew.
    let wide = units(g.advance).max(0.);
    (g.id != 0 && wide <= 32_000.).then_some(())?;
    Some(Shape { glyph: g.id, x: shift(g.origin.x - g.pen)?, y: shift(line.baseline - g.origin.y)?, wide: wide as u16 })
}

/// Counts the shapes of a run. False if it is not one of these runs.
pub(super) fn count(face: &FontFace, line: &Line, run: &GlyphRun, all: &mut Counts) -> bool {
    if !plain(line, run) {
        return false;
    }
    let upem = f64::from(face.metrics().units_per_em);
    let own = all.entry(run.font).or_default();
    for g in &line.glyphs[run.glyphs.clone()] {
        if let Some(shape) = shape(line, run, g, upem) {
            *own.entry(shape).or_default() += 1;
        }
    }
    true
}

impl Shapes {
    pub fn new(view: &Snapshot, all: Counts, cancel: &CancellationToken) -> crate::Result<Self> {
        let mut faces = BTreeMap::new();
        for (font, counts) in all {
            cancel.check()?;
            // The commonest first, whose codes are the shortest.
            let mut shapes: Vec<_> = counts.into_iter().collect();
            shapes.sort_by_key(|&(shape, n)| (std::cmp::Reverse(n), shape));
            shapes.truncate(MOST);
            let shapes: Vec<_> = shapes.into_iter().map(|s| s.0).collect();
            if let Some(cut) = view.fonts().get(font).and_then(|f| cut(f, &shapes, faces.len())) {
                faces.insert(font, cut);
            }
        }
        Ok(Self(faces))
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn css(&self, css: &mut String) {
        if self.is_empty() {
            return;
        }
        css.push_str(CSS);
        for (i, cut) in self.0.values().enumerate() {
            let _ =
                writeln!(css, "@font-face{{font-family:s{i};src:url(\"../{}\")}}\n.s{i}{{font-family:s{i}}}", cut.file);
        }
    }
    pub fn files(&self) -> impl Iterator<Item = (&str, &'static str, &[u8])> {
        self.0.values().map(|c| (&*c.file, "font/ttf", &c.bytes[..]))
    }
    pub fn draws(&self, line: &Line, run: &GlyphRun) -> bool {
        self.0.get(&run.font).is_some_and(|cut| {
            let known = |g| shape(line, run, g, cut.upem).is_some_and(|s| cut.codes.contains_key(&s));
            plain(line, run) && line.glyphs[run.glyphs.clone()].iter().all(known)
        })
    }

    /// Writes the runs of a page, in the order of the page.
    pub fn write(&self, out: &mut String, all: &[Shown], scale: f64) -> std::fmt::Result {
        if all.is_empty() {
            return Ok(());
        }
        out.push_str("<div class=\"shapes\" dir=\"ltr\" aria-hidden=\"true\">");
        let look = |s: &Shown| {
            let run = &s.line.runs[s.run];
            (run.font, run.size.to_bits(), s.color, s.origin.x.to_bits(), s.origin.y.to_bits())
        };
        let joined = |a: &Shown, b: &Shown| Arc::ptr_eq(&a.line, &b.line) && look(a) == look(b);
        for some in all.chunk_by(joined) {
            let run = &some[0].line.runs[some[0].run];
            let Some(place) = self.0.keys().position(|k| *k == run.font) else { continue };
            self.0[&run.font].write(out, some, place, scale)?;
        }
        out.push_str("</div>");
        Ok(())
    }
}

/// Codes to write one after another, with the same space in each gap.
struct Piece {
    text: String,
    start: f64,
    pen: f64,
    gap: Option<f64>,
}

impl Cut {
    /// Writes runs of one line that look the same.
    fn write(&self, out: &mut String, all: &[Shown], place: usize, scale: f64) -> std::fmt::Result {
        let (line, origin) = (&*all[0].line, all[0].origin);
        let size = line.runs[all[0].run].size;
        let space = self.space * size;
        let mut pieces: Vec<Piece> = vec![];
        for shown in all {
            let run = &line.runs[shown.run];
            for g in &line.glyphs[run.glyphs.clone()] {
                let Some(shape) = shape(line, run, g, self.upem) else { continue };
                let Some(&Some(code)) = self.codes.get(&shape) else { continue };
                let wide = f64::from(shape.wide) * size / self.upem;
                if let Some(p) = pieces.last_mut() {
                    let gap = g.pen - p.pen;
                    if gap.abs() > NEAR {
                        let known = *p.gap.get_or_insert(gap);
                        if gap > 0. && (gap - known).abs() <= NEAR {
                            p.text.push(' ');
                            p.pen += known;
                        }
                    }
                    if (g.pen - p.pen).abs() <= NEAR {
                        p.text.push(code);
                        p.pen += wide;
                        continue;
                    }
                }
                pieces.push(Piece { text: code.into(), start: g.pen, pen: g.pen + wide, gap: None });
            }
        }
        let px = |v: f64| N((v * scale * 1e3).round() / 1e3);
        let factor = N((size * scale / SIZE * 1e6).round() / 1e6);
        for p in &pieces {
            write!(
                out,
                r#"<span class="s{place}" style="left:{}px;top:{}px;transform:scale({factor});"#,
                px(origin.x + p.start),
                px(origin.y + line.baseline - RISE * size)
            )?;
            if let Some(gap) = p.gap.filter(|_| p.text.contains(' ')) {
                write!(out, "word-spacing:{}px;", N(((gap - space) / size * SIZE * 1e3).round() / 1e3))?;
            }
            write!(out, "color:{}\" data-g=\"{}\"></span>", all[0].color.css_hex(), Xml(&p.text))?;
        }
        Ok(())
    }
}

fn number(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}
fn set(data: &mut [u8], at: usize, v: i32) {
    data[at..at + 2].copy_from_slice(&(v as u16).to_be_bytes());
}

/// Writes a face with a glyph for each shape, made of the glyph of the font
/// at its shift. None if the face cannot be cut, or has no TrueType outlines.
fn cut(face: &FontFace, shapes: &[Shape], index: usize) -> Option<Cut> {
    if !face::free(face) {
        return None;
    }
    let font = face.open().ok()?;
    let mut mapper = subsetter::GlyphRemapper::new();
    let mut old: Vec<u16> = shapes.iter().map(|s| s.glyph).collect();
    old.sort_unstable();
    old.dedup();
    let new: BTreeMap<u16, u16> = old.iter().map(|&g| (g, mapper.remap(g))).collect();
    let bytes = subset_face(face, &mapper).ok()?;
    let parts = Directory::read(&bytes, 0)?;
    let mut tables: Tables<'_> = parts.entries().map(|(tag, data)| Some((tag, data?))).collect::<Option<_>>()?;
    let (mut glyf, loca) = (tables.get(b"glyf")?.to_vec(), *tables.get(b"loca")?);
    let own = |tag, least| tables.get(tag).filter(|t| t.len() >= least).map(|t| t.to_vec());
    let (mut head, mut hhea, mut maxp) = (own(b"head", 54)?, own(b"hhea", 36)?, own(b"maxp", 32)?);
    let widths = *tables.get(b"hmtx")?;
    let count = usize::from(number(&maxp, 4)?);
    let mut places: Vec<u32> = if number(&head, 50)? == 0 {
        loca.as_chunks::<2>().0.iter().map(|b| u32::from(u16::from_be_bytes(*b)) * 2).collect()
    } else {
        loca.as_chunks::<4>().0.iter().map(|b| u32::from_be_bytes(*b)).collect()
    };
    places.truncate(count + 1);
    // Every glyph with its own advance.
    let long = usize::from(number(&hhea, 34)?).checked_sub(1)?;
    let mut hmtx = vec![];
    for g in 0..count {
        let side = if g <= long { g * 4 + 2 } else { long * 4 + 2 + (g - long) * 2 };
        put(&mut hmtx, &[number(widths, g.min(long) * 4)?.into(), number(widths, side)?.into()]);
    }
    glyf.resize(glyf.len().next_multiple_of(4), 0);
    let start = usize::try_from(*places.last()?).ok().filter(|_| places.len() == count + 1)?;
    glyf.truncate(start.next_multiple_of(4));
    *places.last_mut()? = glyf.len() as u32;

    let upem = i32::from(font.units_per_em());
    let space = upem / 4;
    let mut area = [0; 4];
    for (i, v) in area.iter_mut().enumerate() {
        *v = i32::from(number(&head, 36 + 2 * i)? as i16);
    }
    let mut widest = i32::from(number(&hhea, 10)?).max(space);
    let mut map = vec![(u32::from(' '), count as u16)];
    put(&mut hmtx, &[space, 0]);
    places.push(glyf.len() as u32);
    let mut free = CODES.into_iter().flatten().filter_map(char::from_u32);
    let mut codes = BTreeMap::new();
    for shape in shapes {
        let part = new[&shape.glyph];
        let range = [places[usize::from(part)], places[usize::from(part) + 1]].map(|v| v as usize);
        if range[0] == range[1] {
            codes.insert(*shape, None);
            continue;
        }
        let shift = [shape.x, shape.y].map(i32::from);
        let mut ends = [0; 4];
        for (i, v) in ends.iter_mut().enumerate() {
            *v = i32::from(number(&glyf, range[0] + 2 + 2 * i)? as i16) + shift[i % 2];
            i16::try_from(*v).ok()?;
            area[i] = if i < 2 { area[i].min(*v) } else { area[i].max(*v) };
        }
        // One part, at two distances of 16 bits.
        put(&mut glyf, &[-1, ends[0], ends[1], ends[2], ends[3], 3, part.into(), shift[0], shift[1], 0]);
        put(&mut hmtx, &[shape.wide.into(), ends[0]]);
        widest = widest.max(shape.wide.into());
        let code = free.next()?;
        map.push((code.into(), u16::try_from(places.len() - 1).ok()?));
        codes.insert(*shape, Some(code));
        places.push(glyf.len() as u32);
    }
    let total = places.len() as i32 - 1;
    for (i, v) in area.into_iter().enumerate() {
        set(&mut head, 36 + 2 * i, v);
    }
    set(&mut head, 50, 1);
    set(&mut hhea, 10, widest);
    set(&mut hhea, 34, total);
    set(&mut maxp, 4, total);
    // A part can have parts.
    for (whole, simple) in [(10, 6), (12, 8)] {
        let most = number(&maxp, whole)?.max(number(&maxp, simple)?);
        set(&mut maxp, whole, most.into());
    }
    let (parts, depth) = (number(&maxp, 28)?.max(1), number(&maxp, 30)? + 1);
    set(&mut maxp, 28, parts.into());
    set(&mut maxp, 30, depth.into());
    let mut loca = vec![];
    put32(&mut loca, &places);
    for (tag, data) in
        [(b"glyf", &glyf), (b"loca", &loca), (b"hmtx", &hmtx), (b"head", &head), (b"hhea", &hhea), (b"maxp", &maxp)]
    {
        tables.insert(*tag, data);
    }
    let kind: [u8; 4] = bytes[..4].try_into().ok()?;
    Some(Cut {
        codes,
        upem: upem.into(),
        space: f64::from(space) / f64::from(upem),
        file: format!("fonts/shapes-{}.ttf", index + 1),
        bytes: face::finish(&font, kind, &tables, &map, &format!("Shapes {index}"))?,
    })
}
