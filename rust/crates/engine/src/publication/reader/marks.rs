//! Rules of the passages inside the text: highlights, named styles and the
//! marks of East Asian text. Only those in use are written.
use super::{
    Book, Medium,
    css::{ratio, stack, token},
    nest::{self, Kind},
    text::legible,
};
use crate::{
    CharacterStyle, Color, Inline, Result, Styles, TextLength,
    markup::Text,
    paragraph::ruby_style,
    style::highlight::{LineShape, MarkStyle},
};
use std::{collections::BTreeSet, fmt::Write};

#[derive(Default)]
pub(super) struct Marks {
    /// Classes of the passages of each kind.
    classes: BTreeSet<(Kind, String)>,
    ruby: bool,
    code: bool,
    notes: bool,
}

const PREFIXES: [&str; 3] = ["", "-epub-", "-webkit-"];

fn em(length: TextLength, size: f64) -> super::N {
    ratio(match length {
        TextLength::Em(n) => n,
        TextLength::Pixels(px) => px / size,
    })
}

fn tint(out: &mut String, property: &str, ink: Option<Color>) -> Result<()> {
    if let Some(c) = ink {
        write!(out, "{property}:{};", c.css_hex())?;
    }
    Ok(())
}

impl Marks {
    pub fn record(&mut self, book: &Book<'_>, i: usize, t: &Text) -> Result<()> {
        for span in t.spans.iter() {
            match span.role {
                Inline::Ruby(..) => self.ruby = true,
                Inline::Code => self.code = true,
                Inline::Footnote(_) => self.notes = true,
                _ => (),
            }
        }
        let classes = &mut self.classes;
        nest::levels(book, i, t, |level| {
            for class in level.value.split(' ') {
                if matches!(level.kind, Kind::Short | Kind::Isolate) {
                    classes.insert((level.kind, String::new()));
                } else if !classes.contains(&(level.kind, class.to_owned())) {
                    classes.insert((level.kind, class.to_owned()));
                }
            }
        })
    }

    fn has(&self, kind: Kind) -> bool {
        self.classes.iter().any(|(k, _)| *k == kind)
    }
    fn class(&self, name: &str) -> bool {
        self.classes.iter().any(|(_, c)| c == name)
    }

    pub fn css(&self, out: &mut String, book: &Book<'_>, medium: Medium) -> Result<()> {
        let styles = book.view.styles();
        let body = &styles.body;
        if let Some(rules) = body.annotations.as_deref() {
            for mark in rules.marks.all() {
                let mut class = String::new();
                token(&mut class, "pt-mk-", &mark.id)?;
                if self.class(&class) {
                    highlight(out, &class, mark, styles)?;
                }
            }
        }
        if self.classes.contains(&(Kind::Mark, String::new())) {
            // A book without styles of the highlighter paints none, and the
            // readers have a yellow of their own.
            out.push_str("mark:not([class]){background:none;color:inherit}\n");
        }
        for own in body.characters.iter() {
            let mut class = String::new();
            token(&mut class, "pt-cs-", &own.id)?;
            if self.class(&class) {
                character(out, &class, own, styles)?;
            }
        }
        if self.class("pt-sc") {
            out.push_str(".pt-sc{font-variant-caps:small-caps}\n");
        }
        if self.has(Kind::Term) {
            out.push_str("dfn{font-style:inherit}\n");
        }
        if self.has(Kind::Short) {
            out.push_str("abbr[title]{text-decoration:none}\n");
        }
        if self.code {
            code(out, styles)?;
        }
        if self.notes {
            calls(out, styles)?;
        }
        self.eastern(out, styles, medium)
    }

    fn eastern(&self, out: &mut String, styles: &Styles, medium: Medium) -> Result<()> {
        let body = &styles.body;
        let size = body.text.size;
        // A color that is not that of the text.
        let own = |c: Color| (c != body.text.color).then(|| legible(styles, c));
        let ink = body.annotations.as_deref().and_then(|a| a.marks.ink).and_then(own);
        // Readers of books know the names of an older draft.
        let prefixes = if medium == Medium::Epub { &PREFIXES[..] } else { &PREFIXES[..1] };
        let all = |out: &mut String, property: &str, value: &str| -> Result<()> {
            for prefix in prefixes {
                write!(out, "{prefix}{property}:{value};")?;
            }
            Ok(())
        };
        if self.has(Kind::Dots) {
            out.push_str(".pt-dots{font-style:normal;");
            if let Some(c) = ink {
                all(out, "text-emphasis-color", &c.css_hex())?;
            }
            out.push_str("}\n.pt-dots em{font-style:normal}\n");
            for (_, class) in self.classes.iter().filter(|(k, _)| *k == Kind::Dots) {
                let Some(what) = class.strip_prefix("pt-dots-") else { continue };
                write!(out, ".{class}{{")?;
                match what {
                    "over" => all(out, "text-emphasis-position", "over right")?,
                    "under" => all(out, "text-emphasis-position", "under left")?,
                    shape => all(out, "text-emphasis-style", &shape.replace('-', " "))?,
                }
                out.push_str("}\n");
            }
        }
        let lines = [(Kind::Name, "pt-proper", ""), (Kind::Title, "pt-book", " wavy"), (Kind::Side, "pt-side", "")];
        for (_, class, shape) in lines.into_iter().filter(|(_, class, _)| self.class(class)) {
            write!(out, ".{class}{{text-decoration:underline{shape};text-decoration-skip-ink:none;")?;
            all(out, "text-underline-position", "under left")?;
            tint(out, "text-decoration-color", ink)?;
            out.push_str("}\n");
            if class != "pt-side" {
                writeln!(out, ".{class}+.{class}{{margin-inline-start:.1em}}")?;
            }
        }
        if self.class("pt-side-over") {
            out.push_str(".pt-side-over{text-decoration-line:overline}\n");
        }
        for shape in ["double", "dotted", "wavy"] {
            if self.class(&format!("pt-side-{shape}")) {
                writeln!(out, ".pt-side-{shape}{{text-decoration-style:{shape}}}")?;
            }
        }
        if self.class("pt-tcy") {
            out.push_str(".pt-tcy{text-combine-upright:all;");
            if medium == Medium::Epub {
                out.push_str("-epub-text-combine:horizontal;-webkit-text-combine:horizontal;");
            }
            out.push_str("}\n");
        }
        for way in ["upright", "sideways"] {
            if self.class(&format!("pt-{way}")) {
                write!(out, ".pt-{way}{{")?;
                all(out, "text-orientation", way)?;
                out.push_str("}\n");
            }
        }
        if self.has(Kind::Note)
            && let Some(fold) = body.annotations.as_deref().map(|a| &a.fold)
        {
            // Two rows of half the size in print, one row on a screen.
            let scale = match fold.size {
                Some(TextLength::Em(0.5)) | None => ratio(0.6),
                Some(size) => em(size, body.text.size),
            };
            write!(out, ".pt-warichu{{font-size:{scale}em;")?;
            tint(out, "color", fold.color.and_then(own))?;
            out.push_str("}\n");
        }
        if self.ruby {
            let t = ruby_style(body, "ruby")?.text;
            let scale = t.size / size;
            out.push_str("rt{");
            if t.family != body.text.family {
                stack(out, &t.family, &styles.settings)?;
                out.push_str("font-weight:400;font-style:normal;");
            }
            write!(out, "font-size:{}em;", ratio(scale))?;
            tint(out, "color", own(t.color))?;
            out.push_str("}\n");
            if self.class("pt-ruby-under") {
                out.push_str(".pt-ruby-under{");
                if medium == Medium::Epub {
                    out.push_str("-epub-ruby-position:under;-webkit-ruby-position:after;");
                }
                out.push_str("ruby-position:under}\n");
            }
            if self.class("pt-ruby-right") {
                out.push_str(".pt-ruby-right{ruby-position:inter-character}\n");
            }
            if self.class("pt-ruby-zhuyin") {
                writeln!(out, ".pt-ruby-zhuyin rt{{font-size:{}em;line-height:1}}", ratio(scale * 0.6))?;
            }
        }
        if self.has(Kind::Kunten) {
            let t = ruby_style(body, "kunten")?.text;
            out.push_str(".pt-kunten{white-space:nowrap}\n.pt-okuri,.pt-kaeri,.pt-tate{line-height:0;");
            write!(out, "font-size:{}em;", ratio(t.size / size))?;
            tint(out, "color", own(t.color))?;
            out.push_str("}\n.pt-okuri{vertical-align:super}\n.pt-kaeri{vertical-align:sub}\n");
        }
        Ok(())
    }
}

fn highlight(out: &mut String, class: &str, mark: &MarkStyle, styles: &Styles) -> Result<()> {
    let size = styles.body.text.size;
    write!(out, ".{class}{{background-color:")?;
    match mark.background {
        Some(c) => write!(out, "{};", c.css_hex())?,
        None => out.push_str("transparent;"),
    }
    // The band is the ground of the words on it.
    let ink = mark.color.map(|c| if mark.background.is_some() { c } else { legible(styles, c) });
    match ink {
        Some(c) => write!(out, "color:{};", c.css_hex())?,
        None => out.push_str("color:inherit;"),
    }
    let room = |length| ratio(em(length, size).0.max(0.));
    write!(out, "padding:{}em {}em {}em;", room(mark.above), room(mark.beside), room(mark.below))?;
    if room(mark.radius).0 > 0. {
        write!(out, "border-radius:{}em;", room(mark.radius))?;
    }
    if mark.whole {
        out.push_str("-webkit-box-decoration-break:clone;box-decoration-break:clone;");
    }
    if let Some(line) = &mark.line {
        let shape = match line.shape {
            LineShape::Solid => "solid",
            LineShape::Double => "double",
            LineShape::Dotted => "dotted",
            LineShape::Dashed => "dashed",
            LineShape::Wavy => "wavy",
        };
        write!(out, "text-decoration:{} {shape};", if line.through { "line-through" } else { "underline" })?;
        tint(out, "text-decoration-color", line.color)?;
        if let Some(depth) = line.thickness {
            write!(out, "text-decoration-thickness:{}em;", em(depth, size))?;
        }
    }
    out.push_str("}\n");
    if ink.is_some() {
        // The ink of a highlight wins over that of a named style, of code and
        // of a reference.
        writeln!(
            out,
            ".{class} strong,.{class} em,.{class} code,.{class} [class*=pt-cs-],.chapter .{class} a.pt-ref{{color:inherit}}"
        )?;
    }
    Ok(())
}

fn character(out: &mut String, class: &str, own: &CharacterStyle, styles: &Styles) -> Result<()> {
    let size = styles.body.text.size;
    write!(out, ".{class}{{")?;
    if let Some(family) = &own.family {
        stack(out, family, &styles.settings)?;
    }
    if let Some(length) = own.size {
        write!(out, "font-size:{}em;", em(length, size))?;
    }
    if let Some(weight) = own.weight {
        write!(out, "font-weight:{weight};")?;
    }
    if own.italic {
        out.push_str("font-style:italic;");
    }
    tint(out, "color", own.color.map(|c| legible(styles, c)))?;
    let letters = own.size.map_or(size, |s| s.pixels(size));
    for (property, length) in [("letter", own.tracking), ("word", own.word_spacing)] {
        if let Some(length) = length {
            write!(out, "{property}-spacing:{}em;", em(length, letters))?;
        }
    }
    if own.uppercase {
        out.push_str("text-transform:uppercase;");
    }
    if own.small_caps {
        out.push_str("font-variant-caps:small-caps;");
    }
    out.push_str("}\n");
    if own.color.is_some() {
        writeln!(out, ".{class} strong,.{class} em{{color:inherit}}")?;
    }
    Ok(())
}

/// Words of code have the face of the text unless the settings give them one.
fn code(out: &mut String, styles: &Styles) -> Result<()> {
    let Some(own) = styles.body.inline_code.as_deref() else {
        out.push_str("code{font:inherit}\n");
        return Ok(());
    };
    let size = own.size.pixels(styles.body.text.size);
    out.push_str(":not(pre)>code{");
    stack(out, &own.family, &styles.settings)?;
    write!(out, "font-size:{}em;", em(own.size, styles.body.text.size))?;
    if own.bold {
        out.push_str("font-weight:bold;");
    }
    if own.italic {
        out.push_str("font-style:italic;");
    }
    let filled = own.background.a != 0;
    tint(out, "color", own.color.map(|c| if filled { c } else { legible(styles, c) }))?;
    tint(out, "background-color", filled.then_some(own.background))?;
    if own.stroke.a != 0 {
        write!(out, "border:{}em solid {};", em(own.border, size), own.stroke.css_hex())?;
    }
    write!(out, "border-radius:{}em;", em(own.radius, size))?;
    writeln!(out, "padding:{}em {}em}}", em(own.padding_y, size), em(own.padding_x, size))?;
    Ok(())
}

/// The calls of the notes when they do not stand as superscripts.
fn calls(out: &mut String, styles: &Styles) -> Result<()> {
    let Some(marker) = styles.body.note_marker.as_deref() else {
        if styles.body.note_inline {
            out.push_str("a.pt-noteref sup{font-size:1em;vertical-align:baseline}\n");
        }
        return Ok(());
    };
    let scale = marker.scale();
    if marker.over {
        // In the gap over the line: a box of no width, with its text before
        // it and its base above the letters.
        writeln!(
            out,
            "a.pt-noteref{{display:inline-block;inline-size:0;direction:rtl;white-space:nowrap;line-height:0;\
             font-size:{}em;vertical-align:{}em}}\na.pt-noteref sup{{font-size:1em;vertical-align:baseline;\
             direction:ltr;unicode-bidi:isolate}}",
            ratio(scale),
            ratio(0.88 / scale + 0.12)
        )?;
    } else {
        let place = if marker.shift != 0. { "text-top" } else { "baseline" };
        writeln!(out, "a.pt-noteref sup{{font-size:{}em;vertical-align:{place};line-height:0}}", ratio(scale))?;
    }
    Ok(())
}
