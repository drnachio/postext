//! Rules of the boxes that a reflowable publication uses. Each style becomes
//! a class. Lengths are ems of the text of the box, so that they follow the
//! size its reader chooses, and thin lines are CSS pixels.
use super::{
    Book, ExportOptions, N, Xml,
    css::{lettering, margin, ratio, readable, stack, token},
    symbols,
};
use crate::{
    Alignment, BlockKind, CancellationToken, Color, ParagraphStyle, Rect, Result, WritingMode,
    layout::{Look, icon_present},
    paint::GradientLine,
    quality::luminance,
    style::{array, dim},
    vdt::{Callout, HeadingContent, HeadingElement, Image},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    sync::Arc,
};

/// How the names of the boxes of exercises start.
const OWN: &str = "__postext-ex-";

/// The styles in use, each with an item that has it, and what they need.
#[derive(Default)]
pub(super) struct Boxes {
    used: BTreeMap<String, usize>,
    turned: bool,
}

/// The icon of a box, drawn before its title.
pub(super) fn icon(frame: &Callout) -> Option<&HeadingElement> {
    frame.art.as_ref()?.elements.iter().find(|e| &*e.id == "icon")
}

/// The picture of the icon, if it is one.
pub(super) fn picture(frame: &Callout) -> Option<&Image> {
    match &icon(frame)?.content {
        HeadingContent::Image(img) => Some(img),
        _ => None,
    }
}

fn turned(book: &Book<'_>, i: usize) -> bool {
    book.items[i].read.block.attrs.get("turn").is_some_and(|v| v == "180")
}

/// Classes of a box.
pub(super) fn classes(out: &mut String, book: &Book<'_>, i: usize, frame: &Callout) -> Result<()> {
    out.push_str("pt-callout ");
    token(out, "pt-callout-", &frame.style)?;
    if turned(book, i) {
        out.push_str(" pt-turned");
    }
    Ok(())
}

impl super::Reader<'_> {
    /// The icon of a box. It is a decoration, and the style sheet puts it on
    /// the stripe, on a corner or in a column of its own.
    pub(super) fn box_icon(&self, out: &mut String, frame: &Callout) -> Result<()> {
        let Some(mark) = icon(frame) else { return Ok(()) };
        let open = r#"<span class="pt-callout-icon" aria-hidden="true">"#;
        match &mark.content {
            HeadingContent::Image(img) => {
                let Some(&file) = self.assets.symbols.get(&*symbols::key(img)) else { return Ok(()) };
                write!(out, "{open}<img ")?;
                self.source(out, file, "")?;
            }
            HeadingContent::Text { lines, .. } => {
                let art = frame.art.as_ref().map_or(&[][..], |art| &art.lines);
                out.push_str(open);
                for line in art.get(lines.clone()).unwrap_or_default() {
                    write!(out, "{}", Xml(line.text()))?;
                }
            }
            _ => out.push_str(open),
        }
        out.push_str("</span>\n");
        Ok(())
    }
}

/// Where the sides of a box lie on a page that may be vertical or run from
/// right to left. The settings name them along the text.
#[derive(Clone, Copy)]
struct Sides {
    writing: WritingMode,
    mirror: bool,
}

impl Sides {
    /// From top, right, bottom and left of the text to those of the page.
    fn place<T: Copy>(self, [t, r, b, l]: [T; 4]) -> [T; 4] {
        match self.writing {
            WritingMode::VerticalRl => [l, t, r, b],
            WritingMode::VerticalLr => [l, b, r, t],
            WritingMode::Horizontal if self.mirror => [t, l, b, r],
            WritingMode::Horizontal => [t, r, b, l],
        }
    }
    /// The same for corners, clockwise from the start of the first line.
    fn corners<T: Copy>(self, [a, b, c, d]: [T; 4]) -> [T; 4] {
        match self.writing {
            WritingMode::VerticalRl => [d, a, b, c],
            WritingMode::VerticalLr => [a, d, c, b],
            WritingMode::Horizontal if self.mirror => [b, a, d, c],
            WritingMode::Horizontal => [a, b, c, d],
        }
    }
    /// A point of a box one unit wide and high.
    fn point(self, (x, y): (f64, f64)) -> (f64, f64) {
        match self.writing {
            WritingMode::VerticalRl => (1. - y, x),
            WritingMode::VerticalLr => (y, x),
            WritingMode::Horizontal if self.mirror => (1. - x, y),
            WritingMode::Horizontal => (x, y),
        }
    }
}

/// Four values as short as CSS allows.
fn four(out: &mut String, name: &str, values: [f64; 4]) -> Result<()> {
    let [t, r, b, l] = values;
    let count = if l != r {
        4
    } else if b != t {
        3
    } else if r != t {
        2
    } else {
        1
    };
    write!(out, "{name}:")?;
    for (i, v) in values[..count].iter().enumerate() {
        out.push_str(if i > 0 { " " } else { "" });
        if *v == 0. {
            out.push('0');
        } else {
            write!(out, "{}em", ratio(*v))?;
        }
    }
    out.push(';');
    Ok(())
}

/// Whether a side is the end of the lines. A book without sheets shows what
/// a right-hand page does.
fn at_end(side: &Value) -> bool {
    matches!(side.as_str(), Some("right" | "end" | "outer"))
}

/// Declaration of a box that prints an exercise. No setting has its name.
fn exercise(book: &Book<'_>, id: &str) -> Result<Option<Arc<Value>>> {
    if !id.starts_with(OWN) {
        return Ok(None);
    }
    let found = book.view.exercises();
    let styles: BTreeSet<_> = found.all().iter().map(|e| &e.style).collect();
    for style in styles {
        let looks = found.looks(style, book.view.styles(), &book.meta.language)?;
        let frame = id.strip_prefix(&looks.id("")).map(|name| looks.frame(name));
        if let Some(frame) = frame.filter(|f| f["id"] == id) {
            return Ok(Some(frame.clone()));
        }
    }
    Ok(None)
}

struct Rules<'a> {
    cfg: Value,
    lists: Value,
    text: ParagraphStyle,
    look: Look,
    /// Selector of the box.
    name: String,
    sides: Sides,
    /// CSS pixels of a pixel of the layout.
    pixel: f64,
    book: &'a Book<'a>,
}

impl Boxes {
    pub fn record(&mut self, book: &Book<'_>, i: usize) {
        let Some(frame) = &book.items[i].read.first.callout else { return };
        if !self.used.contains_key(&*frame.style) {
            self.used.insert(frame.style.to_string(), i);
        }
        self.turned |= turned(book, i);
    }

    pub fn css(
        &self,
        out: &mut String,
        book: &Book<'_>,
        options: &ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<()> {
        if self.used.is_empty() {
            return Ok(());
        }
        out.push_str(include_str!("boxes.css"));
        if self.turned {
            out.push_str(".pt-turned{transform:rotate(180deg)}\n");
        }
        for (id, &i) in &self.used {
            cancel.check()?;
            book.validate_size(out.len(), options)?;
            Rules::read(book, id, i)?.write(out)?;
        }
        Ok(())
    }
}

impl<'a> Rules<'a> {
    fn read(book: &'a Book<'a>, id: &str, i: usize) -> Result<Self> {
        let styles = book.view.styles();
        let block = book.items[i].read.block;
        let model = block.model.clone().filter(|_| matches!(block.kind, BlockKind::Begin(_)));
        let model = model.map_or_else(|| exercise(book, id), |m| Ok(Some(m)))?;
        let named = || array(&styles.settings["calloutStyles"]).iter().find(|s| s["id"] == id);
        let (cfg, lists) = styles.callout_configuration(model.as_deref().or_else(named));
        let text = styles.callout_body(&cfg["body"])?;
        let page = &styles.page;
        let em = text.text.size;
        let look = Look::passage(&cfg, Color::CLEAR, (Color::BLACK, 0.), |v, whole| dim(v, page.dpi, em, whole));
        let mut name = String::from("aside.");
        token(&mut name, "pt-callout-", id)?;
        let sides = Sides { writing: page.writing, mirror: styles.body.rtl && !page.writing.vertical() };
        Ok(Self { cfg, lists, text, look, name, sides, pixel: 96. / page.dpi, book })
    }

    fn em(&self, v: &Value) -> f64 {
        let size = self.text.text.size;
        dim(v, self.book.view.styles().page.dpi, size, 0.) / size
    }

    /// Ink of words that stand on the box, or on the bare page without one.
    fn ink(&self, c: Color) -> Color {
        if self.look.fill.color.a == 0 { readable(self.book.view.styles(), c, None) } else { c }
    }

    fn write(&self, out: &mut String) -> Result<()> {
        self.surface(out)?;
        self.words(out)?;
        self.headings(out)?;
        self.heads(out)?;
        self.icon(out)
    }

    fn surface(&self, out: &mut String) -> Result<()> {
        let styles = self.book.view.styles();
        let (cfg, look) = (&self.cfg, &self.look);
        write!(out, "{}{{", self.name)?;
        if look.fill.color.a != 0 {
            write!(out, "background-color:{};", look.fill.color.css_hex())?;
        }
        if let Some(g) = look.fill.gradient(Rect::new(0., 0., 1., 1.)) {
            let at = |p: crate::Point| self.sides.point((p.x, p.y));
            match g.line {
                GradientLine::Linear(a, b) => {
                    let ((ax, ay), (bx, by)) = (at(a), at(b));
                    let angle = (bx - ax).atan2(ay - by).to_degrees().rem_euclid(360.);
                    write!(out, "background-image:linear-gradient({}deg", N((angle * 100.).round() / 100.))?;
                }
                GradientLine::Radial { center, .. } => {
                    let (x, y) = at(center);
                    write!(
                        out,
                        "background-image:radial-gradient(circle at {}% {}%",
                        ratio(x * 100.),
                        ratio(y * 100.)
                    )?;
                }
            }
            for stop in g.stops.iter() {
                write!(out, ",{} {}%", stop.color.css_hex(), ratio(stop.offset * 100.))?;
            }
            out.push_str(");");
        }
        let borders = self.sides.place(look.borders);
        let line = |out: &mut String, name: &str, (c, w): (Color, f64)| {
            write!(out, "{name}:{}px solid {};", ratio(w * self.pixel), c.css_hex())
        };
        if let Some(first) = borders[0].filter(|b| borders.iter().all(|o| *o == Some(*b))) {
            line(out, "border", first)?;
        } else {
            for (side, border) in ["top", "right", "bottom", "left"].iter().zip(borders) {
                if let Some(border) = border {
                    line(out, &format!("border-{side}"), border)?;
                }
            }
        }
        if let Some((side, width)) = self.stripe() {
            let color = Color::read(&cfg["stripe"]["color"], Color::BLACK);
            line(out, side, (color, width))?;
        }
        let size = self.text.text.size;
        if look.radii.iter().any(|r| *r > 0.) {
            four(out, "border-radius", self.sides.corners(look.radii.map(|r| r / size)))?;
        }
        let padding = ["top", "right", "bottom", "left"].map(|k| self.em(&cfg["padding"][k]).max(0.));
        four(out, "padding", self.sides.place(padding))?;
        if padding[2] == 0. {
            // The last margin stays inside.
            out.push_str("display:flow-root;");
        }
        let (before, after) = (self.em(&cfg["marginTop"]).max(0.), self.em(&cfg["marginBottom"]).max(0.));
        margin(out, self.sides.writing.vertical(), before, after, false)?;
        lettering(out, &self.text.text, &styles.body.text, &styles.settings["symbolFont"])?;
        write!(out, "color:{};", self.ink(self.text.text.color).css_hex())?;
        if self.text.small_caps {
            out.push_str("font-variant-caps:small-caps;");
        }
        let align = match self.text.align {
            Alignment::Justify => "justify",
            Alignment::Center => "center",
            Alignment::Right | Alignment::End => "end",
            _ => "start",
        };
        writeln!(out, "text-align:{align}}}")?;
        Ok(())
    }

    /// The side of the stripe and its width.
    fn stripe(&self) -> Option<(&'static str, f64)> {
        let v = &self.cfg["stripe"];
        let width = self.em(&v["width"]) * self.text.text.size;
        (v["enabled"] == true && width > 0.).then_some((
            match v["side"].as_str() {
                Some("top") => "border-block-start",
                _ if at_end(&v["side"]) => "border-inline-end",
                _ => "border-inline-start",
            },
            width,
        ))
    }

    fn words(&self, out: &mut String) -> Result<()> {
        let (p, name) = (&self.text, &self.name);
        let t = &p.text;
        let em = |px: f64| ratio(px / t.size);
        write!(out, "{name} p{{")?;
        if p.indent > 0. {
            write!(out, "padding-inline-start:{}em;", em(p.indent))?;
        }
        let first = p.first_indent - p.indent;
        writeln!(
            out,
            "text-indent:{}em;margin-block-end:{}em;line-height:{}}}",
            em(first),
            em(p.after),
            ratio(t.leading / t.size)
        )?;
        if first > 0. && self.flush() {
            let after = [">p:first-child", ">.pt-callout-title+p", ">.pt-callout-label+p", ">.pt-callout-icon+p"];
            for (i, rest) in after.iter().enumerate() {
                write!(out, "{}{name}{rest}", if i > 0 { "," } else { "" })?;
            }
            out.push_str("{text-indent:0}\n");
        }
        for (tags, color, weight) in [
            (["strong", "b"], t.bold_color, (t.bold_weight != 700).then_some(t.bold_weight)),
            (["em", "i"], t.italic_color, None),
        ] {
            if color == t.color && weight.is_none() {
                continue;
            }
            write!(out, "{name} {},{name} {}{{", tags[0], tags[1])?;
            if color != t.color {
                write!(out, "color:{};", self.ink(color).css_hex())?;
            }
            if let Some(weight) = weight {
                write!(out, "font-weight:{weight};")?;
            }
            out.push_str("}\n");
        }
        let own = &self.lists["color"];
        let base = &self.book.view.styles().settings["unorderedLists"]["color"];
        let color = Color::read(own, Color::read(base, t.color));
        if color != t.color {
            write!(out, "{name} ul>li::marker")?;
            if own.is_object() {
                // The numbers take only the color that the box sets itself.
                write!(out, ",{name} ol>li::marker")?;
            }
            writeln!(out, "{{color:{}}}", self.ink(color).css_hex())?;
        }
        Ok(())
    }

    /// Whether the first paragraph starts at the edge.
    fn flush(&self) -> bool {
        match &self.book.view.document().config()["bodyText"]["indentFirstInBox"] {
            Value::Bool(indent) => !indent,
            _ => self.book.view.styles().settings["bodyText"]["indentAfterHeading"] == false,
        }
    }

    /// Light headings are darkened for a white page, but not on a dark box.
    fn headings(&self, out: &mut String) -> Result<()> {
        let fill = self.look.fill.color;
        if fill.a == 0 || luminance(fill) >= 0.45 {
            return Ok(());
        }
        let styles = self.book.view.styles();
        let name = &self.name;
        for (i, p) in styles.headings.iter().enumerate() {
            let (level, color) = (i + 1, p.text.color);
            if readable(styles, color, None) != color {
                writeln!(out, "{name} h{level},{name} .pt-hl-{level}{{color:{}}}", color.css_hex())?;
            }
        }
        for v in array(&styles.settings["headingStyles"]).iter().filter(|v| !v["color"].is_null()) {
            let Some(id) = v["id"].as_str() else { continue };
            let Some(p) = styles.named_headings.get(id).and_then(|levels| levels.first()) else { continue };
            let paper = v["palette"]["paper"].as_str().and_then(Color::from_hex);
            if readable(styles, p.text.color, paper) != p.text.color {
                write!(out, "{name} .")?;
                token(out, "hs-", id)?;
                writeln!(out, "{{color:{}}}", p.text.color.css_hex())?;
            }
        }
        Ok(())
    }

    /// The title and the words of the tab, each in its own style.
    fn heads(&self, out: &mut String) -> Result<()> {
        let styles = self.book.view.styles();
        let (cfg, name, body) = (&self.cfg, &self.name, &self.text.text);
        let symbol = &styles.settings["symbolFont"];
        let v = &cfg["titleStyle"];
        let title = self.text.overlay(v, &styles.page)?.text;
        let px = |v: &Value| dim(v, styles.page.dpi, title.size, 0.);
        write!(out, "{name}>.pt-callout-title{{")?;
        lettering(out, &title, body, symbol)?;
        let indent = px(&v["indent"]).max(0.);
        if indent > 0. {
            write!(out, "padding-inline-start:{}em;", ratio(indent / title.size))?;
        }
        writeln!(
            out,
            "line-height:{};color:{};margin-block-end:{}em}}",
            ratio(title.leading / title.size),
            self.ink(title.color).css_hex(),
            ratio(px(&v["gap"]).max(0.) / title.size)
        )?;
        let v = &cfg["label"];
        let Some(label) = styles.callout_label(v)? else { return Ok(()) };
        let text = &label.paragraph.text;
        write!(out, "{name}>.pt-callout-label{{")?;
        lettering(out, text, body, symbol)?;
        // A joined tab without a color of its own continues the box.
        let fill = label.background;
        let paper = if self.look.fill.color.a == 0 { Color::WHITE } else { self.look.fill.color };
        if (v["joined"] != true || v["ownBackground"] == true) && fill.a != 0 && fill != paper {
            write!(out, "display:inline-block;background-color:{};", fill.css_hex())?;
            let x = if label.padding > 0. { label.padding / text.size } else { 0.45 };
            four(out, "padding", self.sides.place([0.15, x, 0.15, x]))?;
            let radii = crate::layout::radii(&v["borderRadius"], |v| dim(v, styles.page.dpi, text.size, 0.));
            if radii.iter().any(|r| *r > 0.) {
                four(out, "border-radius", self.sides.corners(radii.map(|r| r / text.size)))?;
            }
            write!(out, "color:{};", text.color.css_hex())?;
        } else {
            write!(out, "color:{};", self.ink(text.color).css_hex())?;
        }
        writeln!(out, "margin-block-end:{}em}}", ratio(px(&cfg["titleStyle"]["gap"]).max(0.) / text.size))?;
        Ok(())
    }

    /// The icon is a float whose margins leave no width, so that the text
    /// keeps its measure. Horizontal books use physical sides, which every
    /// reading system knows.
    fn icon(&self, out: &mut String) -> Result<()> {
        let v = &self.cfg["icon"];
        if !icon_present(v) {
            return Ok(());
        }
        let (cfg, name, writing) = (&self.cfg, &self.name, self.sides.writing);
        let em = |v: &Value| self.em(v).max(0.);
        let size = em(&v["size"]);
        let width = em(&v["width"]).max(size);
        let px = self.text.text.size * self.pixel;
        let [top, right, _, left] = self.look.borders.map(|b| b.map_or(0., |(_, w)| w * self.pixel));
        let stripe = self.stripe().map(|(side, w)| (side, w * self.pixel));
        let head = stripe.filter(|(side, _)| *side == "border-block-start").map(|s| s.1);
        let beside = stripe.filter(|(side, _)| *side != "border-block-start");
        let pad = |end: bool| em(&cfg["padding"][if end { "right" } else { "left" }]);
        // Padding grows with the text, borders do not. The icon crosses them
        // by an offset in pixels.
        let (mut above, mut shift, mut rise) = (0., 0., 0.);
        let (end, lead);
        write!(out, "{name}{{display:flow-root")?;
        if v["position"] == "corner" {
            end = at_end(v.get("cornerSide").unwrap_or(&Value::from("right")));
            lead = -(pad(end) + width / 2.);
            let edge = beside.filter(|(side, _)| (*side == "border-inline-end") == end).map(|s| s.1);
            shift = edge.unwrap_or(if end { right } else { left });
            above = -em(&cfg["padding"]["top"]);
            rise = head.unwrap_or(top);
        } else if let Some((side, w)) = beside {
            end = side == "border-inline-end";
            lead = -(pad(end) + width / 2.);
            shift = w / 2.;
        } else {
            end = false;
            let styles = self.book.view.styles();
            let title = self.text.overlay(&cfg["titleStyle"], &styles.page)?.text.size;
            let gap = dim(&cfg["titleStyle"]["gap"], styles.page.dpi, title, 0.) / self.text.text.size;
            lead = -(width + gap);
            let side = if writing.vertical() {
                "inline-start"
            } else if self.sides.mirror {
                "right"
            } else {
                "left"
            };
            write!(out, ";padding-{side}:{}em", ratio(pad(false) + width + gap))?;
        }
        out.push_str("}\n");
        // The lengths of a character are ems of its own size.
        let glyph = v["kind"] == "glyph";
        let own = if glyph { size.max(0.01) } else { 1. };
        let e = |v: f64| ratio(v / own);
        let logical = writing.vertical();
        let (near, far) = match (logical, end != self.sides.mirror) {
            (true, _) if end => ("inline-end", "inline-start"),
            (true, _) => ("inline-start", "inline-end"),
            (false, true) => ("right", "left"),
            (false, false) => ("left", "right"),
        };
        let (w, h) = if logical { ("inline-size", "block-size") } else { ("width", "height") };
        write!(out, "{name}>.pt-callout-icon{{display:block;float:{near};")?;
        if glyph {
            write!(out, "font-size:{}em;", ratio(size))?;
        }
        write!(out, "{w}:{}em;{h}:{}em;", e(width), e(size))?;
        write!(out, "margin-{near}:{}em;margin-{far}:{}em;", e(lead), e(-width - lead))?;
        if above != 0. {
            write!(out, "margin-{}:{}em;", if logical { "block-start" } else { "top" }, e(above))?;
        }
        if shift > 0. || rise > 0. {
            out.push_str("position:relative;");
        }
        let inset = if logical { "inset-" } else { "" };
        if shift > 0. {
            write!(out, "{inset}{near}:{}px;", ratio(-shift))?;
        }
        if rise > 0. {
            write!(out, "{}:{}px;", if logical { "inset-block-start" } else { "top" }, ratio(-rise))?;
        }
        let color = Color::read(&v["color"], Color::BLACK).css_hex();
        match v["kind"].as_str() {
            Some("glyph") => {
                let symbol = &self.book.view.styles().settings["symbolFont"];
                stack(out, v["fontFamily"].as_str().unwrap_or(&self.text.text.family), symbol)?;
                let weight = v["fontWeight"].as_u64().unwrap_or(400).clamp(1, 1000);
                write!(out, "font-weight:{weight};font-style:normal;letter-spacing:0;")?;
                write!(out, "text-indent:0;line-height:1;text-align:center;color:{color}")?;
            }
            Some("shape") => {
                let stroke = if v["strokeWidth"].is_null() { size / 8. } else { em(&v["strokeWidth"]) };
                out.push_str("border-radius:50%;");
                if v["shape"] == "dot" || stroke >= size / 2. {
                    write!(out, "background-color:{color}")?;
                } else {
                    write!(out, "box-sizing:border-box;border:{}px solid {color}", ratio(stroke * px))?;
                }
            }
            _ => write!(out, "}}{name}>.pt-callout-icon>img{{display:block;width:100%;height:100%;object-fit:contain")?,
        }
        out.push_str("}\n");
        Ok(())
    }
}
