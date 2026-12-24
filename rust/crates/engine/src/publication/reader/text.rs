//! Rules of the running text of a reflowable publication: the body, emphasis,
//! quotations, lists and the paragraph styles in use.
use super::{
    Book,
    css::{lettering, margin, ratio, readable, stack, token, transform},
    inline::Link,
};
use crate::{
    Alignment, BlockKind, Color, Emphasis, ParagraphStyle, Result, WritingMode, markup::ListKind,
    publication::passages::style_of, style::ListSettings, vdt::Role,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    sync::Arc,
};

/// The width kept for the marker of an item, in ems of the text.
const HANG: f64 = 1.6;

/// An ink that shows on the page: that of the body if this one does not.
pub(super) fn legible(styles: &crate::Styles, c: Color) -> Color {
    let ink = readable(styles, c, None);
    if ink == c { c } else { readable(styles, styles.body.text.color, None) }
}

pub(super) fn align(a: Alignment) -> &'static str {
    match a {
        Alignment::Justify => "justify",
        Alignment::Center => "center",
        Alignment::Right | Alignment::End => "end",
        _ => "start",
    }
}

pub(super) fn hyphens(out: &mut String, on: bool) {
    let value = if on { "auto" } else { "manual" };
    for prefix in ["", "-epub-", "-webkit-"] {
        let _ = write!(out, "{prefix}hyphens:{value};");
    }
}

/// Bold and italic words of a passage. `around` is the passage whose rules
/// already apply to them. Without one, the rules are written in full.
pub(super) fn emphasis(
    out: &mut String,
    scope: &str,
    p: &ParagraphStyle,
    around: Option<&ParagraphStyle>,
    ink: impl Fn(Color) -> Color,
) -> Result<()> {
    // The color that the rule of a passage gives, or none if it inherits.
    let own = |p: &ParagraphStyle, c: Color| (c != p.text.color).then_some(c);
    let bold = |p: &ParagraphStyle| (own(p, p.text.bold_color), p.text.bold_weight);
    let slant = |p: &ParagraphStyle| match p.emphasis {
        Emphasis::Bold => (own(p, p.text.bold_color), Some(p.text.bold_weight)),
        _ => (own(p, p.text.italic_color), None),
    };
    let mut rule = |tags: [&str; 2], more: &str, color: Option<Option<Color>>, weight: Option<u16>| -> Result<()> {
        if more.is_empty() && color.is_none() && weight.is_none() {
            return Ok(());
        }
        write!(out, "{scope}{},{scope}{}{{{more}", tags[0], tags[1])?;
        match color {
            Some(Some(c)) => write!(out, "color:{};", ink(c).css_hex())?,
            Some(None) => out.push_str("color:inherit;"),
            None => (),
        }
        if let Some(weight) = weight {
            write!(out, "font-weight:{weight};")?;
        }
        out.push_str("}\n");
        Ok(())
    };
    let (color, weight) = bold(p);
    let was = around.map(bold);
    rule(
        ["strong", "b"],
        "",
        was.is_none_or(|w| w.0 != color).then_some(color),
        was.is_none_or(|w| w.1 != weight).then_some(weight),
    )?;
    let (color, weight) = slant(p);
    let was = around.map(slant);
    let more = match p.emphasis {
        _ if around.is_some() => "",
        Emphasis::Italic => "",
        Emphasis::Overline => "font-style:normal;text-decoration:overline;",
        _ => "font-style:normal;",
    };
    let color = was.is_none_or(|w| w.0 != color).then_some(color);
    // Strong words keep their color when they are emphasized too.
    let both = color.flatten().is_some();
    rule(["em", "i"], more, color, was.is_none_or(|w| w.1 != weight).then_some(weight).flatten())?;
    if both {
        writeln!(out, "{scope}strong em,{scope}b i{{color:inherit}}")?;
    }
    Ok(())
}

/// The style that the text of an item names, if the text is a paragraph.
fn named<'a>(book: &'a Book<'_>, i: usize) -> Option<&'a str> {
    let item = &book.items[i].read;
    let b = item.block;
    let plain = matches!(item.first.role, Role::Paragraph | Role::Quote | Role::ListItem(_));
    if !plain || item.first.generated.is_some() || item.first.object.is_some() || item.first.callout.is_some() {
        return None;
    }
    let name = style_of(b, book.passages.get(&item.id))?;
    book.view.styles().named.contains_key(name).then_some(name)
}

/// The alignment and the indents that the fence around a paragraph sets,
/// over those of its style.
pub(super) fn fenced(book: &Book<'_>, i: usize) -> Option<String> {
    let item = &book.items[i].read;
    if item.first.generated.is_some() || item.first.object.is_some() || item.block.verse {
        return None;
    }
    let attrs = &book.passages.get(&item.id)?.fence.attrs;
    let p = book.view.paragraph_style(item.id)?;
    let mut out = String::new();
    if attrs.contains_key("align") {
        let _ = write!(out, "text-align:{};", align(p.align));
        if !matches!(p.align, Alignment::Start | Alignment::Justify) {
            out.push_str("text-indent:0;");
        }
    }
    let end = p.end_inset.unwrap_or(p.inset);
    for (key, side, px) in [("indent", "start", p.inset), ("endIndent", "end", end)] {
        if attrs.contains_key(key) {
            let _ = write!(out, "margin-inline-{side}:{}em;", ratio(px / p.text.size));
        }
    }
    out.pop();
    (!out.is_empty()).then_some(out)
}

/// Whether the paragraph is followed by another of the same group.
fn grouped(book: &Book<'_>, i: usize, name: &str) -> bool {
    let (Some(a), Some(b)) = (book.items.get(i), book.items.get(i + 1)) else { return false };
    let (from, to) = (a.read.id, b.read.id);
    from.chapter == to.chapter
        && to.index == from.index + 1
        && a.read.parent == b.read.parent
        && named(book, i + 1) == Some(name)
}

/// Whether a paragraph starts at the edge, unlike others in its style.
fn flush(book: &Book<'_>, i: usize) -> bool {
    let item = &book.items[i].read;
    matches!(item.first.role, Role::Paragraph | Role::Quote)
        && !item.block.verse
        && item.first.generated.is_none()
        && (book.view.styles().body.first_indent != 0. || item.parent.is_some())
        && book.view.paragraph_style(item.id).is_some_and(|p| p.first_indent == 0. && p.indent == 0.)
}

/// The classes of the text of an item.
pub(super) fn classes(out: &mut String, book: &Book<'_>, i: usize, mut spaced: bool) -> Result<()> {
    let mut gap = |out: &mut String| {
        if std::mem::replace(&mut spaced, true) {
            out.push(' ');
        }
    };
    if let Some(name) = named(book, i) {
        gap(out);
        token(out, "ps-", name)?;
        if grouped(book, i, name) {
            out.push_str(" pt-ps-mid");
        }
    }
    if flush(book, i) {
        gap(out);
        out.push_str("pt-flush");
    }
    if let Some(class) = super::lists::class(book.items[i].read.first) {
        gap(out);
        out.push_str(class);
    }
    if matches!(book.items[i].read.first.role, Role::Formula) {
        gap(out);
        out.push_str("pt-math-display");
    }
    Ok(())
}
/// Whether an item has any of those classes.
pub(super) fn any(book: &Book<'_>, i: usize) -> bool {
    let first = book.items[i].read.first;
    let listed = super::lists::class(first).is_some();
    listed || named(book, i).is_some() || flush(book, i) || matches!(first.role, Role::Formula)
}

/// What the text of the publication uses.
#[derive(Default)]
pub(super) struct Passages {
    /// Paragraph styles, each with the boxes that contain them.
    named: BTreeMap<String, BTreeSet<Option<String>>>,
    /// Deepest level of the lists of each kind, bullets first.
    depth: [usize; 2],
    quotes: bool,
    verse: bool,
    formulas: bool,
    flush: bool,
    links: BTreeSet<Link>,
}

impl Passages {
    pub fn record(&mut self, book: &Book<'_>, i: usize) {
        let item = &book.items[i].read;
        if let BlockKind::ListItem(kind, level, _) = &item.block.kind {
            let depth = &mut self.depth[usize::from(matches!(kind, ListKind::Ordered))];
            *depth = (*depth).max(usize::from((*level).max(1)));
        }
        self.quotes |= matches!(item.first.role, Role::Quote);
        self.formulas |= matches!(item.first.role, Role::Formula);
        self.verse |= item.block.verse;
        self.flush |= flush(book, i);
        for text in [item.text, item.first.caption.as_deref()].into_iter().flatten() {
            self.links.extend(text.spans.iter().filter_map(Link::of));
        }
        if let Some(name) = named(book, i) {
            let parent = item.parent.and_then(|id| {
                let at = book.items[..i].iter().rposition(|o| o.read.id == id)?;
                Some(book.items[at].read.first.callout.as_ref()?.style.to_string())
            });
            self.named.entry(name.to_owned()).or_default().insert(parent);
        }
    }

    /// Rules of the body and the quotations, before those of anything else.
    pub fn base(&self, out: &mut String, book: &Book<'_>) -> Result<()> {
        let styles = book.view.styles();
        let (p, symbol) = (&*styles.body, &styles.settings["symbolFont"]);
        let t = &p.text;
        let em = |px: f64| ratio(px / t.size);
        let ink = |c: Color| legible(styles, c);
        out.push_str("body{");
        if !t.features.is_empty() {
            out.push_str(&t.numeric_css());
        }
        stack(out, &t.family, symbol)?;
        write!(out, "line-height:{};color:{};text-align:{};", em(t.leading), ink(t.color).css_hex(), align(p.align))?;
        if t.weight != 400 {
            write!(out, "font-weight:{};", t.weight)?;
        }
        if t.word_spacing != 0. {
            write!(out, "word-spacing:{}em;", em(t.word_spacing))?;
        }
        if p.hyphenate {
            hyphens(out, true);
        }
        // CSS counts the lines at the foot of a page as orphans.
        writeln!(out, "orphans:{};widows:{};{}}}", p.widows, p.orphans, line_breaks(&p.cjk))?;
        write!(out, "p{{margin:0;")?;
        if p.indent > 0. {
            write!(out, "padding-inline-start:{}em;", em(p.indent))?;
        }
        if p.first_indent != p.indent {
            write!(out, "text-indent:{}em;", em(p.first_indent - p.indent))?;
        }
        if p.after > 0. {
            write!(out, "margin-block-end:{}em;", em(p.after))?;
        }
        out.push_str("}\n");
        emphasis(out, "", p, None, ink)?;
        if self.quotes {
            let q = &*styles.quote;
            let half = t.leading / t.size / 2.;
            out.push_str("blockquote{");
            margin(out, styles.page.writing.vertical(), half, half, true)?;
            write!(out, "margin-inline-start:{}em;margin-inline-end:0;", em(q.inset))?;
            write!(out, "color:{};", ink(q.text.color).css_hex())?;
            lettering(out, &q.text, t, symbol)?;
            out.push_str("}\n");
            if (q.first_indent, q.indent) != (p.first_indent, p.indent) {
                let (indent, first) = (em(q.indent), em(q.first_indent - q.indent));
                writeln!(out, "blockquote p{{padding-inline-start:{indent}em;text-indent:{first}em}}")?;
            }
            if q.text.italic && q.emphasis == Emphasis::Italic {
                out.push_str("blockquote em{font-style:normal}\n");
            }
            emphasis(out, "blockquote ", q, Some(p), ink)?;
        }
        if self.depth != [0; 2] {
            self.lists(out, book)?;
        }
        Ok(())
    }

    fn lists(&self, out: &mut String, book: &Book<'_>) -> Result<()> {
        let styles = book.view.styles();
        let (body, symbol) = (&*styles.body, &styles.settings["symbolFont"]);
        let vertical = styles.page.writing != WritingMode::Horizontal;
        out.push_str(include_str!("lists.css"));
        for (ordered, tag) in [(false, "ul"), (true, "ol")] {
            let depth = self.depth[usize::from(ordered)];
            if depth == 0 {
                continue;
            }
            let settings = ListSettings::new(styles, ordered, None);
            let em = |name: &str| {
                let v = settings.dimension(name);
                (crate::style::dim(v, styles.page.dpi, body.text.size, 0.) / body.text.size).max(0.)
            };
            write!(out, ".chapter {tag}{{")?;
            margin(out, vertical, em("marginTop"), em("marginBottom"), false)?;
            out.push_str("}\n");
            let gap = em("itemSpacing");
            if gap > 0. {
                writeln!(out, "{tag}>li{{margin-block-start:{}em}}", ratio(gap))?;
            }
            let mut above = String::new();
            for level in 0..depth.min(5) {
                let face = settings.face(settings.level(level), body, styles)?.text;
                let mut own = String::new();
                lettering(&mut own, &face, &body.text, symbol)?;
                write!(own, "color:{};", legible(styles, face.color).css_hex())?;
                if face.size != body.text.size {
                    let hang = ratio(HANG * body.text.size / face.size);
                    write!(own, "min-width:{hang}em;margin-inline-start:-{hang}em;")?;
                }
                if own != above {
                    let deep = "li ".repeat(level);
                    writeln!(out, "{deep}{tag}>li>.pt-lbl:first-child{{{own}}}")?;
                }
                above = own;
            }
        }
        out.push_str(".chapter li ul,.chapter li ol{margin:0}\n");
        Ok(())
    }

    /// Rules of the paragraph styles and of what stands apart from the text
    /// around it, after those of the boxes.
    pub fn named(&self, out: &mut String, book: &Book<'_>) -> Result<()> {
        let styles = book.view.styles();
        for (name, places) in &self.named {
            let Some(own) = styles.named.get(name) else { continue };
            let declared = |v: &&Value| v["id"].as_str().or_else(|| v["name"].as_str()) == Some(name);
            let v = crate::style::array(&styles.settings["paragraphStyles"]).iter().rfind(declared);
            let v = v.unwrap_or(&Value::Null);
            let mut class = String::from(".");
            token(&mut class, "ps-", name)?;
            if places.contains(&None) {
                passage(out, &class, own, &styles.body, v, |c| legible(styles, c), styles)?;
            }
            for id in places.iter().flatten() {
                let frame = styles.settings["calloutStyles"].as_array().into_iter().flatten().find(|s| s["id"] == **id);
                let Some(frame) = frame else {
                    passage(out, &class, own, &styles.body, v, |c| legible(styles, c), styles)?;
                    continue;
                };
                let around = styles.callout_body(&frame["body"])?;
                let inner = styles.named_in(name, Some(&frame["body"]))?.unwrap_or_else(|| Arc::clone(own));
                let mut scope = String::from("aside.");
                token(&mut scope, "pt-callout-", id)?;
                write!(scope, " {class}")?;
                let filled = frame["backgroundEnabled"] != false;
                let ink = |c: Color| if filled { c } else { legible(styles, c) };
                passage(out, &scope, &inner, &around, v, ink, styles)?;
            }
        }
        if self.verse {
            out.push_str(".chapter p.verse{text-indent:0;padding-inline-start:0;text-align:start;hyphens:manual;");
            out.push_str("margin-block-end:1em}\n");
        }
        if self.formulas {
            out.push_str(".chapter .pt-math-display{text-align:center;text-indent:0;padding-inline-start:0;");
            out.push_str("margin:.5em 0;overflow-x:auto}\n");
        }
        if self.flush {
            out.push_str(".pt-flush{text-indent:0!important}\n");
        }
        // What has one color in print keeps it, also inside a box.
        let mut first = true;
        for around in ["h1", "h2", "h3", "h4", "h5", "h6", "th", "td", "figcaption", "caption", ".resource-note"] {
            for tag in ["strong", "b", "em", "i"] {
                write!(out, "{}.chapter {around} {tag}", if first { "" } else { "," })?;
                first = false;
            }
        }
        out.push_str("{color:inherit}\n");
        let t = &styles.body.text;
        let color = legible(styles, t.reference_color).css_hex();
        for link in &self.links {
            match link {
                Link::Reference => {
                    writeln!(out, ".chapter a.pt-ref{{color:{color};text-decoration:none}}")?;
                    writeln!(out, ".chapter a.pt-ref strong,.chapter a.pt-ref em{{color:inherit}}")?;
                }
                Link::Note => writeln!(out, "a.pt-noteref{{color:{color};text-decoration:none}}")?,
                Link::Citation => {
                    out.push_str("a.pt-cite{color:inherit;text-decoration:none;");
                    if styles.settings["citations"]["hyphenateNames"] != true {
                        hyphens(out, false);
                    }
                    out.push_str("}\n");
                }
                Link::Term => out.push_str("a.pt-gls-ref{color:inherit;text-decoration:none}\n"),
                Link::Page => out.push_str("a.pt-pageref{text-decoration:none}\n"),
                Link::Web => (),
            }
        }
        Ok(())
    }
}

/// The Japanese rules on the ends of lines, as CSS names them.
fn line_breaks(cjk: &Value) -> String {
    let mut out = String::new();
    if cjk["wordBreak"] == "keep-all" {
        out.push_str("word-break:keep-all;");
    }
    let level = match cjk["lineBreak"].as_str() {
        Some("ja-very-strict") => "strict",
        Some("ja-strict") => "normal",
        Some("ja-loose") => "loose",
        _ => "",
    };
    if !level.is_empty() {
        for prefix in ["", "-epub-", "-webkit-"] {
            let _ = write!(out, "{prefix}line-break:{level};");
        }
    }
    match cjk["hangingPunctuation"].as_str() {
        _ if cjk["region"] != "japan" => (),
        Some("force") => out.push_str("hanging-punctuation:force-end;"),
        Some("none") => (),
        _ => out.push_str("hanging-punctuation:allow-end;"),
    }
    out
}

/// A paragraph style under one selector.
fn passage(
    out: &mut String,
    name: &str,
    p: &ParagraphStyle,
    around: &ParagraphStyle,
    v: &Value,
    ink: impl Fn(Color) -> Color,
    styles: &crate::Styles,
) -> Result<()> {
    let t = &p.text;
    let em = |px: f64| ratio(px / t.size);
    write!(out, "{name}{{")?;
    lettering(out, t, &around.text, &styles.settings["symbolFont"])?;
    write!(out, "line-height:{};color:{};text-align:{};", em(t.leading), ink(t.color).css_hex(), align(p.align))?;
    if p.small_caps {
        out.push_str("font-variant-caps:small-caps;");
    }
    if p.uppercase {
        transform(out, true);
    }
    if p.hyphenate != styles.body.hyphenate {
        hyphens(out, p.hyphenate);
    }
    if let Some(value) = v["wordBreak"].as_str().filter(|v| matches!(*v, "normal" | "keep-all" | "break-all")) {
        write!(out, "word-break:{value};")?;
    }
    for (prop, px) in [("start", p.inset), ("end", p.end_inset.unwrap_or(0.))] {
        if px > 0. {
            write!(out, "margin-inline-{prop}:{}em;", em(px))?;
        }
    }
    if p.indent > 0. || around.indent > 0. {
        write!(out, "padding-inline-start:{}em;", em(p.indent))?;
    }
    write!(out, "text-indent:{}em;", em(p.first_indent - p.indent))?;
    if p.before > 0. {
        write!(out, "margin-block-start:{}em;", em(p.before))?;
    }
    writeln!(out, "margin-block-end:{}em}}", em(p.after))?;
    if p.between != p.after {
        writeln!(out, "{name}.pt-ps-mid{{margin-block-end:{}em}}", em(p.between))?;
    }
    if p.between != p.before {
        // The class of the style alone, after the one it follows.
        let own = name.rsplit(' ').next().unwrap_or(name);
        let above = &name[..name.len() - own.len()];
        writeln!(out, "{above}{own}.pt-ps-mid+{own}{{margin-block-start:{}em}}", em(p.between))?;
    }
    emphasis(out, &format!("{name} "), p, Some(around), ink)
}
