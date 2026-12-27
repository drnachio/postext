//! Formulas as 1.x writes them: the drawing for the eye and the MathML for
//! who listens or reads braille, or one of the two, as `math.output` says.
use super::super::book::Book;
use super::{N, Reader, Xml, css::ratio};
use crate::{
    BlockId, BlockKind, Equation, GlyphCache, GlyphRun, Medium, PathElement, Point, Result, Snapshot,
    math::{MathFill, Names},
    vdt::Role,
    xml::DoubleQuoted,
};
use std::collections::HashMap;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Both,
    MathMl,
    Drawing,
}

/// The formulas that the pages set, with the size of the text around them.
pub(super) struct Formulas<'a> {
    mode: Mode,
    names: Names,
    /// By TeX and display: of each block, and the first of all as `None`.
    laid: HashMap<(&'a str, bool), HashMap<Option<BlockId>, &'a GlyphRun>>,
    any: bool,
}

/// What a text of the book is written in.
#[derive(Clone, Copy)]
pub(super) struct Place<'r, 'a> {
    pub reader: &'r Reader<'a>,
    pub item: usize,
}

impl<'a> Formulas<'a> {
    pub fn new(view: &'a Snapshot, medium: Medium) -> Self {
        let math = &view.styles().settings["math"];
        let output = if medium == Medium::Html { "html" } else { "epub" };
        let mode = match math["output"][output].as_str() {
            Some("mathml") => Mode::MathMl,
            Some("svg") => Mode::Drawing,
            _ => Mode::Both,
        };
        let mut laid = HashMap::<_, HashMap<_, _>>::new();
        let mut any = false;
        for f in view.pages().flat_map(|p| p.fragments.iter()) {
            any |= matches!(f.role, Role::Formula);
            let head = f.callout.iter().flat_map(|c| c.header.iter());
            let runs = f.lines.iter().chain(head).flat_map(|l| l.line.runs.iter());
            let boxed = |r: &'a GlyphRun| r.chip.iter().flat_map(|c| &c.label).flat_map(|l| l.line.runs.iter());
            for run in runs.flat_map(|r| std::iter::once(r).chain(boxed(r))) {
                if let Some(eq) = &run.equation {
                    let all = laid.entry((eq.authored(), eq.formula.display())).or_default();
                    all.entry(None).or_insert(run);
                    all.entry(Some(f.block)).or_insert(run);
                }
            }
        }
        any |= !laid.is_empty();
        Self { mode, names: Names::of(view), laid, any }
    }
    /// The formula of a block, or the same one of another.
    fn of(&self, block: BlockId, tex: &str, display: bool) -> Option<(&'a Equation, f64)> {
        let all = self.laid.get(&(tex, display))?;
        let run = all.get(&Some(block)).or_else(|| all.get(&None))?;
        Some((run.equation.as_deref()?, run.size))
    }
    /// Whether some document has formulas as MathML, and whether some
    /// formula is described: in words, or by the name of its drawing.
    pub fn written(&self, texts: &[Vec<&str>]) -> (bool, bool) {
        let has = |name| texts.iter().flatten().any(|n| *n == name);
        let described = || match self.names {
            Names::None => false,
            _ if !has("mathml") => !self.laid.is_empty(),
            Names::Tex => false,
            Names::Words(..) => {
                let mut runs = self.laid.values().filter_map(|all| all.get(&None)?.equation.as_deref());
                runs.any(|eq| self.names.name(eq) != eq.formula.tex())
            }
        };
        (has("mathml"), described())
    }
    /// The rules of the formulas.
    pub fn css(&self, out: &mut String, fixed: bool) {
        if !self.any {
            return;
        }
        out.push_str(if fixed {
            ".copy .pt-math{display:inline-block;position:relative;block-size:1em}\n"
        } else {
            include_str!("formulas.css")
        });
        // Read and not seen. It stands in the box of its formula, and never
        // makes what scrolls longer.
        out.push_str(
            ".pt-sr{position:absolute;left:0;top:0;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;\
             clip:rect(0 0 0 0);clip-path:inset(50%);white-space:nowrap;border:0}\n",
        );
    }
}

/// The source of a display formula that is not drawn: the book has no
/// formulas, or it could not be read.
pub(super) fn source<'a>(book: &Book<'a>, i: usize) -> Option<&'a str> {
    let read = &book.items[i].read;
    if !matches!(read.first.role, Role::Formula) {
        return None;
    }
    let mut equations = read.first.lines.iter().filter_map(|l| l.line.display_equation());
    match &read.block.kind {
        BlockKind::Math(tex) if !tex.trim().is_empty() && equations.next().is_none_or(|eq| eq.error.is_some()) => {
            Some(tex)
        }
        _ => None,
    }
}

impl<'a> Place<'_, 'a> {
    /// Writes the formula of a run of the text.
    pub fn formula(self, out: &mut String, tex: &str) -> Result<()> {
        let read = &self.reader.book.items[self.item].read;
        let display = matches!(read.first.role, Role::Formula);
        if let Some((eq, size)) = self.reader.formulas.of(read.id, tex, display) {
            return self.reader.formula(out, eq, size);
        }
        // No page sets it.
        let styles = self.reader.book.view.styles();
        let style = if display { styles.body.equation(&styles.settings["math"]) } else { (*styles.body).clone() };
        let size = style.text.size;
        self.reader.formula(out, &Equation::new(tex, &style, 30. * size)?, size)
    }
}

impl<'a> Reader<'a> {
    pub(super) fn place(&self, item: usize) -> Place<'_, 'a> {
        Place { reader: self, item }
    }
    /// Writes a formula. `size` is that of the text around it.
    pub(super) fn formula(&self, out: &mut String, eq: &Equation, size: f64) -> Result<()> {
        // An empty one has no ink, and nothing to say.
        let tex = eq.formula.tex();
        if tex.trim().is_empty() {
            return Ok(());
        }
        let display = eq.formula.display();
        let name = self.formulas.names.name(eq);
        let mathml = || {
            let mathml = eq.formula.valid_mathml();
            if name.is_empty() || name == tex {
                return mathml;
            }
            let name = format!("alttext=\"{}\"", DoubleQuoted(&name));
            mathml.replacen(&format!("alttext=\"{}\"", DoubleQuoted(tex)), &name, 1)
        };
        let mode = match self.formulas.mode {
            _ if eq.error.is_some() => Mode::Drawing,
            // The lines of a page are measured with the drawing.
            Mode::MathMl if self.fixed => Mode::Both,
            mode => mode,
        };
        let inline = !display && !self.fixed;
        if self.fixed {
            // The picture has the ink. Its place can be a link.
            write!(out, "<span class=\"pt-math\" style=\"inline-size:{}em\">", ratio(eq.layout.width / size))?;
        } else if inline {
            out.push_str("<span class=\"pt-math\">");
        }
        match mode {
            Mode::MathMl => out.push_str(&mathml()),
            Mode::Both => {
                self.formula_drawing(out, eq, size)?;
                write!(out, "<span class=\"pt-sr\">{}</span>", mathml())?;
            }
            Mode::Drawing if !name.is_empty() => {
                write!(out, "<span role=\"math\" aria-label=\"{}\">", Xml(&name))?;
                self.formula_drawing(out, eq, size)?;
                out.push_str("</span>");
            }
            Mode::Drawing => self.formula_drawing(out, eq, size)?,
        }
        if self.fixed {
            out.push_str("</span>");
        } else if inline {
            // No line starts with the comma after a formula.
            out.push_str("</span>\u{2060}");
        }
        Ok(())
    }

    /// The words of a box on a fixed page, with its formulas.
    pub(super) fn chip_words(&self, out: &mut String, chip: &crate::Chip) -> Result<()> {
        let (text, mut at) = (chip.text(), 0);
        let mut runs: Vec<_> =
            chip.label.iter().flat_map(|l| l.line.runs.iter()).filter(|r| r.equation.is_some()).collect();
        runs.sort_by_key(|r| r.text.start);
        for run in runs {
            if let (Some(eq), Some(before)) = (&run.equation, text.get(at..run.text.start)) {
                write!(out, "{}", Xml(before))?;
                self.formula(out, eq, run.size)?;
                at = run.text.end;
            }
        }
        write!(out, "{}", Xml(text.get(at..).unwrap_or_default()))?;
        Ok(())
    }

    /// The drawing in the size and the colour of the text. A page that is
    /// fixed has it in its picture.
    fn formula_drawing(&self, out: &mut String, eq: &Equation, size: f64) -> Result<()> {
        if self.fixed {
            return Ok(());
        }
        let (l, b) = (&eq.layout, eq.layout.view_box);
        let em = |v: f64| ratio(v / size);
        // Parts of a unit that are a ten-thousandth of an em. The drawing of
        // a numbered formula is in pixels.
        let grain = 10_f64.powf((l.width / b.width / size * 1e4).log10().ceil());
        write!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" width="{}em" height="{}em""#,
            N(b.x),
            N(b.y),
            N(b.width),
            N(b.height),
            em(l.width),
            em(l.height())
        )?;
        if !eq.formula.display() {
            write!(out, r#" style="vertical-align:{}em""#, em(-l.depth))?;
        }
        out.push_str(r#" fill="currentColor" aria-hidden="true" focusable="false">"#);
        let (mut texts, mut index) = (l.fallback_text(), 0);
        let mut cache = None;
        // In the order of the texts.
        let mut glyphs = &eq.fallback[..];
        l.visit(|fill, path| -> Result<()> {
            if let Some(path) = path {
                return contour(out, fill, grain, path.iter().copied());
            }
            let text = texts.next();
            let (own, rest) = glyphs.split_at(glyphs.partition_point(|g| g.index <= index));
            glyphs = rest;
            for glyph in own.iter().filter(|g| g.embeddable) {
                let cache = cache.get_or_insert_with(|| GlyphCache::new(self.book.view.fonts(), 64 * 1024));
                let outline = cache.outline(glyph.face, glyph.id)?;
                contour(out, fill, grain, outline.iter().map(|&p| mapped(p, |p| glyph.transform.apply(p))))?;
            }
            // The reader has to find a face for the others.
            if !own.iter().any(|g| g.embeddable)
                && let Some(t) = text
            {
                write!(out, r#"<text x="{}" y="{}" font-size="{}""#, N(t.origin.x), N(t.origin.y), N(t.em))?;
                ink(out, fill)?;
                write!(out, r#" font-family="serif">{}</text>"#, Xml(t.scalar.encode_utf8(&mut [0; 4])))?;
            }
            index += 1;
            Ok(())
        })?;
        out.push_str("</svg>");
        Ok(())
    }
}

fn ink(out: &mut String, fill: MathFill) -> Result<()> {
    match fill {
        MathFill::Foreground => (),
        MathFill::Error => out.push_str(r##" fill="#ff0000""##),
        MathFill::Rgb([r, g, b]) => write!(out, r##" fill="#{r:02x}{g:02x}{b:02x}""##)?,
    }
    Ok(())
}

fn mapped(e: PathElement, map: impl Fn(Point) -> Point) -> PathElement {
    use PathElement::*;
    match e {
        Move(p) => Move(map(p)),
        Line(p) => Line(map(p)),
        Quad(p, q) => Quad(map(p), map(q)),
        Cubic(p, q, r) => Cubic(map(p), map(q), map(r)),
        Close => Close,
    }
}

/// A path in coordinates of `grain` parts of a unit.
fn contour(out: &mut String, fill: MathFill, grain: f64, path: impl Iterator<Item = PathElement>) -> Result<()> {
    let near = |v: f64| (v * grain).round() / grain;
    let path: Vec<_> = path.map(|e| mapped(e, |p| Point::new(near(p.x), near(p.y)))).collect();
    if path.is_empty() {
        return Ok(());
    }
    out.push_str("<path d=\"");
    super::svg::contours(out, &path)?;
    out.push('"');
    ink(out, fill)?;
    out.push_str("/>");
    Ok(())
}
