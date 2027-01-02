//! Text of a fixed page set by the reader program with the fonts of the
//! book, in place of outlines. It is for the characters of Chinese, Japanese
//! and Korean, whose outlines are long and different on each page.
//!
//! The reader has nothing to decide. Each face is written again with the
//! glyphs that the pages use, a character map to those very glyphs, metrics
//! known here and no rules of substitution or spacing. A character that asks
//! a face for two glyphs, and any run that is not one glyph for each
//! character, stays as an outline. [shapes] has the letters of Arabic.
pub(super) mod face;
mod shapes;
use super::N;
use crate::{
    CancellationToken, Color, Command, ExportOptions, FontId, Glyph, GlyphRun, Letters, Medium, Point, Rect, Snapshot,
    WritingMode, paragraph::Line, parallel, publication::svg::leave::Frames,
};
use postext_measure::cjk::classes::is_cjk_code_point;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Arc;

/// Height of the em over the baseline, for every face.
pub(super) const RISE: f64 = 0.88;
/// Browsers round the metrics of a face to whole pixels of the text, so it
/// is set larger than it shows.
const ZOOM: f64 = 10.;
/// Distance, in pixels of the page, that a letter can be from its place.
const NEAR: f64 = 0.04;

/// The rules of this text. Each face adds its own.
const CSS: &str = ".copy .v{display:block;position:absolute;white-space:pre;line-height:1;transform:scale(.1);\
transform-origin:0 0;text-orientation:upright;font-weight:400;font-style:normal;font-synthesis:none;font-kerning:none;\
font-variant-ligatures:none;text-spacing-trim:space-all;text-autospace:no-autospace;-webkit-text-size-adjust:none;\
-webkit-font-smoothing:antialiased;-moz-osx-font-smoothing:grayscale}\n\
.copy .v::selection{color:currentColor}\n.rest{pointer-events:none;-webkit-user-select:none;user-select:none}\n";

/// What one face draws, across the page or down it.
pub(super) struct Face {
    pub glyphs: BTreeMap<char, Cast>,
    pub file: String,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Copy)]
pub(super) struct Cast {
    glyph: u16,
    /// Advance across the line, in ems.
    pub wide: f64,
}

/// The glyph of each character, by face and direction.
type Used = BTreeMap<(FontId, bool), BTreeMap<char, u16>>;

/// The faces of a book that set its pages.
pub(in crate::publication) struct Live {
    faces: BTreeMap<(FontId, bool), Face>,
    shapes: shapes::Shapes,
}

/// One glyph for each character, all upright, with none of them moved,
/// stretched or replaced by a drawing.
fn letters<'a>(line: &'a Line, run: &'a GlyphRun) -> Option<impl Iterator<Item = (char, &'a Glyph)>> {
    let plain = run.chip.is_none()
        && !run.is_on_path()
        && run.equation.is_none()
        && !run.leader
        && !run.combined
        && !run.rtl()
        && run.rotation == 0
        && run.scale == Point::new(1., 1.)
        && run.size > 0.;
    if !plain || line.pen.is_some() {
        return None;
    }
    let (text, glyphs) = (&line.text[run.text.clone()], &line.glyphs[run.glyphs.clone()]);
    let mut at = line.text[..run.text.start].encode_utf16().count() as u32;
    let mut some = false;
    let mut left = glyphs.iter();
    for c in text.chars() {
        let g = left.next()?;
        let end = at + c.len_utf16() as u32;
        if g.id == 0 || (g.cluster, g.cluster_end) != (at, end) || c.is_control() {
            return None;
        }
        some |= is_cjk_code_point(c as u32, true);
        at = end;
    }
    (some && left.next().is_none()).then(|| text.chars().zip(glyphs))
}

impl Live {
    /// The faces that may go into the file. None of them, without fonts.
    pub fn new(view: &Snapshot, options: &ExportOptions, cancel: &CancellationToken) -> crate::Result<Option<Self>> {
        if !options.embed_fonts {
            return Ok(None);
        }
        let kindle = options.kindle_panel_view || shapes::for_kindle(view.document().config());
        let pages: Vec<_> = (0..view.page_count()).collect();
        let found = parallel::map(
            &pages,
            parallel::workers(),
            || (),
            |(), &n| -> crate::Result<(Used, shapes::Counts)> {
                cancel.check()?;
                let (mut frames, mut used, mut counts) = (Frames::default(), Used::new(), shapes::Counts::new());
                let (mut areas, mut spoiled) = (vec![], false);
                view.paint_for(Medium::Epub, n, None, |op| {
                    if spoiled {
                        return Ok(());
                    }
                    if let Some((line, area)) = frames.step(&op) {
                        let Command::Glyphs(own) = op else { return Ok(()) };
                        if !face::free(own.face) {
                            return Ok(());
                        }
                        if let Some(all) = letters(line, own.run) {
                            let glyphs = used.entry((own.run.font, line.writing.vertical())).or_default();
                            for (c, g) in all {
                                glyphs.entry(c).or_insert(g.id);
                            }
                        } else if kindle || !shapes::count(own.face, line, own.run, &mut counts) {
                            return Ok(());
                        }
                        areas.push(area);
                    } else {
                        spoiled = frames.over(&op, |mark| areas.iter().any(|a: &Rect| a.intersects(mark)));
                    }
                    Ok(())
                })?;
                // Such a page is drawn whole, and needs no letters here.
                Ok(if spoiled { Default::default() } else { (used, counts) })
            },
        );
        let (mut used, mut counts) = (Used::new(), shapes::Counts::new());
        for page in found {
            let (own, shapes) = page?;
            for (font, shapes) in shapes {
                let all = counts.entry(font).or_default();
                for (shape, n) in shapes {
                    *all.entry(shape).or_default() += n;
                }
            }
            for (key, glyphs) in own {
                let all = used.entry(key).or_default();
                for (c, g) in glyphs {
                    all.entry(c).or_insert(g);
                }
            }
        }
        let mut faces = BTreeMap::new();
        for (key, glyphs) in used {
            cancel.check()?;
            let Some(face) = view.fonts().get(key.0) else { continue };
            // A face that cannot be written again keeps its outlines.
            let name = format!("Pages {}", faces.len());
            if let Some(face) = face::write(face, &glyphs, key.1, &name, faces.len()) {
                faces.insert(key, face);
            }
        }
        let shapes = shapes::Shapes::new(view, counts, cancel)?;
        Ok((!faces.is_empty() || !shapes.is_empty()).then_some(Self { faces, shapes }))
    }

    /// Whether some letters show only where a style can take them from an
    /// attribute.
    pub fn needs_styles(&self) -> bool {
        !self.shapes.is_empty()
    }

    pub fn css(&self) -> String {
        let mut css = String::new();
        if !self.faces.is_empty() {
            css.push_str(CSS);
        }
        for (i, face) in self.faces.values().enumerate() {
            let _ = write!(
                css,
                "@font-face{{font-family:v{i};src:url(\"../{}\")}}\n.v{i}{{font-family:v{i}}}\n",
                face.file
            );
        }
        self.shapes.css(&mut css);
        css
    }

    /// The files of the faces, with their paths and types.
    pub fn files(&self) -> impl Iterator<Item = (&str, &'static str, &[u8])> {
        self.faces
            .values()
            .map(|f| (&*f.file, if f.file.ends_with("otf") { "font/otf" } else { "font/ttf" }, &f.bytes[..]))
            .chain(self.shapes.files())
    }

    /// Whether the reader draws these glyphs, and how.
    pub fn draws(&self, line: &Line, run: &GlyphRun) -> Option<Way> {
        if self.sets(line, run) {
            return Some(Way::Text);
        }
        self.shapes.draws(line, run).then_some(Way::Shapes)
    }
    fn sets(&self, line: &Line, run: &GlyphRun) -> bool {
        let Some(face) = self.faces.get(&(run.font, line.writing.vertical())) else { return false };
        letters(line, run)
            .is_some_and(|mut all| all.all(|(c, g)| face.glyphs.get(&c).is_some_and(|cast| cast.glyph == g.id)))
    }

    /// Writes a run in a box at `corner`. `scale` is a pixel of the page
    /// in those of the file.
    pub fn write(&self, out: &mut String, shown: &Shown, corner: Point, scale: f64) -> std::fmt::Result {
        let (line, origin) = (&*shown.line, shown.origin);
        let run = &line.runs[shown.run];
        let down = line.writing.vertical();
        let key = (run.font, down);
        let Some(place) = self.faces.keys().position(|k| *k == key) else { return Ok(()) };
        let face = &self.faces[&key];
        let all: Vec<_> = letters(line, run).into_iter().flatten().collect();
        // Corner of the em of a glyph, and its advance without any spacing.
        let em = |(c, g): (char, &Glyph)| {
            let wide = face.glyphs[&c].wide * run.size;
            let across = if down { (wide - run.size) / 2. } else { 0. };
            let at = Point::new(origin.x + g.origin.x + across, origin.y + g.origin.y - RISE * run.size);
            (at, if down { run.size } else { wide })
        };
        let along = |p: Point| if down { p.y } else { p.x };
        let aside = |p: Point| if down { p.x } else { p.y };
        let mut start = 0;
        while start < all.len() {
            let (first, step) = em(all[start]);
            let mut end = start + 1;
            let mut pen = along(first) + step;
            let mut spacing = 0.;
            while let Some(&next) = all.get(end) {
                let (at, wide) = em(next);
                if end == start + 1 {
                    spacing = along(at) - pen;
                }
                if (along(at) - pen - spacing).abs() > NEAR || (aside(at) - aside(first)).abs() > NEAR {
                    break;
                }
                pen += spacing + wide;
                end += 1;
            }
            // Two letters alone at an odd distance are not a rhythm.
            if spacing < -run.size / 2. {
                (end, spacing) = (start + 1, 0.);
            }
            let round = |v: f64| (v * 1e3).round() / 1e3;
            let px = |v: f64| N(round(v * scale));
            write!(
                out,
                r#"<span class="v v{place}" style="left:{}px;top:{}px;font-size:{}px;"#,
                px(first.x - corner.x),
                px(first.y - corner.y),
                px(run.size * ZOOM)
            )?;
            if (spacing * scale).abs() >= 5e-4 {
                write!(out, "letter-spacing:{}px;", px(spacing * ZOOM))?;
            }
            write!(out, "color:{}\">", shown.color.css_hex())?;
            for (c, _) in &all[start..end] {
                write!(out, "{}", super::Xml(c.encode_utf8(&mut [0; 4])))?;
            }
            out.push_str("</span>");
            start = end;
        }
        Ok(())
    }

    /// Writes the runs that no text of the page has.
    pub fn rest(&self, out: &mut String, left: &mut Left, scale: f64) -> std::fmt::Result {
        left.places.clear();
        self.shapes.write(out, &std::mem::take(&mut left.shapes), scale)?;
        let mut open = None;
        for shown in std::mem::take(&mut left.runs).into_iter().flatten() {
            let writing = shown.line.writing;
            if open != Some(writing) {
                out.push_str(if open.is_none() { "<div class=\"copy rest\" aria-hidden=\"true\">" } else { "</span>" });
                let mode = match writing {
                    WritingMode::VerticalRl => "vertical-rl",
                    WritingMode::VerticalLr => "vertical-lr",
                    WritingMode::Horizontal => "horizontal-tb",
                };
                write!(out, r#"<span class="line" style="left:0;top:0;writing-mode:{mode}">"#)?;
                open = Some(writing);
            }
            self.write(out, &shown, Point::default(), scale)?;
        }
        if open.is_some() {
            out.push_str("</span></div>");
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::publication) enum Way {
    /// Text of the page.
    Text,
    /// Private codes behind the text of the page.
    Shapes,
}

/// A run that a page leaves to the reader.
pub(in crate::publication) struct Shown {
    line: Arc<Line>,
    run: usize,
    /// Where the line starts on the page.
    origin: Point,
    color: Color,
    /// Its ink on the page.
    area: Rect,
}

/// The runs that the drawing of a page leaves out, in the order of the page.
#[derive(Default)]
pub(in crate::publication) struct Left {
    runs: Vec<Option<Shown>>,
    places: BTreeMap<(usize, u64, u64), usize>,
    /// Those that go behind the text, in their order.
    shapes: Vec<Shown>,
    /// Something lies over the letters, so the page has to be drawn.
    spoiled: bool,
}
impl Left {
    fn key(run: &GlyphRun, origin: Point) -> (usize, u64, u64) {
        (std::ptr::from_ref(run) as usize, origin.x.to_bits(), origin.y.to_bits())
    }
    /// Returns false for a run that is already in this place, or is not one
    /// of the line.
    pub fn add(&mut self, line: &Arc<Line>, letters: &Letters<'_>, area: Rect, way: Way) -> bool {
        let Some(run) = line.runs.iter().position(|r| std::ptr::eq(r, letters.run)) else { return false };
        let shown = Shown { line: line.clone(), run, origin: letters.origin, color: letters.color, area };
        if way == Way::Shapes {
            self.shapes.push(shown);
            return true;
        }
        let key = Self::key(letters.run, letters.origin);
        if self.places.contains_key(&key) {
            return false;
        }
        self.places.insert(key, self.runs.len());
        self.runs.push(Some(shown));
        true
    }
    pub fn has(&self, run: &GlyphRun, origin: Point) -> bool {
        self.places.contains_key(&Self::key(run, origin))
    }
    pub fn take(&mut self, run: &GlyphRun, origin: Point) -> Option<Shown> {
        self.places.remove(&Self::key(run, origin)).and_then(|i| self.runs[i].take())
    }
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty() && self.shapes.is_empty()
    }
    pub fn spoil(&mut self) {
        self.spoiled = true;
    }
    pub fn spoiled(&self) -> bool {
        self.spoiled
    }
    /// Whether a mark painted now would lie over one of them.
    pub fn under(&self, mark: Rect) -> bool {
        self.runs.iter().flatten().chain(&self.shapes).any(|s| s.area.intersects(mark))
    }
}
