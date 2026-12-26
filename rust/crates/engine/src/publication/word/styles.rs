//! Flowing Word styles are resolved once per book. Retain the standard
//! paragraph and character style identifiers used by the importer.
use super::{Result, Writer, Xml, twips};
use crate::{Alignment, ParagraphStyle, TextStyle};
use std::{collections::BTreeSet, fmt::Write};

pub(super) const PAGE_FIELD: &str = concat!(
    r#"<w:p><w:pPr><w:pStyle w:val="Footer"/><w:jc w:val="center"/></w:pPr>"#,
    r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t xml:space="preserve">1</w:t></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#
);
pub(super) fn size(n: i64) -> String {
    let n = n.clamp(2, 3276);
    format!(r#"<w:sz w:val="{n}"/><w:szCs w:val="{n}"/>"#)
}
pub(super) fn fonts(family: &str) -> String {
    let f = Xml(family);
    format!(r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/>"#)
}
pub(super) fn text_style(t: &TextStyle, dpi: f64, plan: &super::fonts::Plan) -> String {
    let selected = plan.select(&t.family, t.weight, t.italic);
    let mut r = fonts(selected.name);
    if selected.bold {
        r.push_str("<w:b/><w:bCs/>");
    }
    if selected.italic {
        r.push_str("<w:i/><w:iCs/>");
    }
    let c = t.color;
    r.push_str(&format!(r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b));
    r.push_str(&size((t.size * 144. / dpi).round() as i64));
    r
}
fn leading(plan: &super::fonts::Plan, t: &TextStyle, dpi: f64, height: i64) -> String {
    let name = plan.select(&t.family, t.weight, t.italic).name;
    let sz = (t.size * 144. / dpi).round() as i64;
    match plan.multiple(name, sz, height) {
        Some(line) => format!(r#"w:line="{line}" w:lineRule="auto""#),
        None => format!(r#"w:line="{height}" w:lineRule="atLeast""#),
    }
}
/// The alignment of a paragraph in Word, where "left" is the side that the
/// text starts from.
pub(super) fn edge(align: Alignment, rtl: bool) -> &'static str {
    match align {
        Alignment::Left => side("left", rtl),
        Alignment::Right => side("right", rtl),
        Alignment::Start => "left",
        Alignment::End => "right",
        Alignment::Center => "center",
        Alignment::Justify => "both",
    }
}
/// Whether an ink is too close to its ground to be read.
pub(super) fn pale(ink: crate::Color, ground: crate::Color) -> bool {
    let (a, b) = (crate::quality::luminance(ink) + 0.05, crate::quality::luminance(ground) + 0.05);
    a.max(b) / a.min(b) < 2.
}
/// The name in Word of a side of the page.
pub(super) fn side(align: &'static str, rtl: bool) -> &'static str {
    match align {
        "left" if rtl => "right",
        "right" if rtl => "left",
        _ => align,
    }
}
/// How the first line stands to the others: the attribute and its twips.
pub(super) fn turned(p: &ParagraphStyle) -> (&'static str, i64) {
    let first = twips(p.first_indent, p.dpi) - twips(p.indent, p.dpi);
    (if first < 0 { "hanging" } else { "firstLine" }, first.abs())
}
pub(super) fn props(p: &ParagraphStyle, plan: &super::fonts::Plan) -> String {
    let jc = edge(p.align, p.rtl);
    let t = |v| twips(v, p.dpi);
    // The engine counts the first line from the edge of the text, and Word
    // from the edge of the other lines.
    let (first, by) = turned(p);
    let bidi = if p.rtl { "<w:bidi/>" } else { "" };
    let line = leading(plan, &p.text, p.dpi, t(p.text.leading));
    let mut inset = String::new();
    if p.indent + p.inset != 0. {
        inset += &format!(r#" w:left="{}""#, t(p.indent + p.inset));
    }
    if p.inset != 0. {
        inset += &format!(r#" w:right="{}""#, t(p.inset));
    }
    format!(
        r#"{bidi}<w:spacing w:before="{}" w:after="{}" {line}/><w:ind{inset} w:{first}="{}"/><w:jc w:val="{jc}"/>"#,
        t(p.before.max(0.)),
        t(p.after.max(0.)),
        by
    )
}

pub(super) fn style(s: &mut String, id: &str, name: &str, character: bool, p: &str, r: &str) -> Result<()> {
    based_style(s, id, name, character, p, r, "Normal")
}

pub(super) fn based_style(
    s: &mut String,
    id: &str,
    name: &str,
    character: bool,
    p: &str,
    r: &str,
    base: &str,
) -> Result<()> {
    let kind = if character { "character" } else { "paragraph" };
    let opt = if id == "Normal" {
        r#" w:default="1""#
    } else if id.starts_with("Postext") {
        r#" w:customStyle="1""#
    } else {
        ""
    };
    write!(s, r#"<w:style w:type="{kind}"{opt} w:styleId="{}"><w:name w:val="{}"/>"#, Xml(id), Xml(name))?;
    if !character && id != "Normal" {
        write!(s, r#"<w:basedOn w:val="{}"/>"#, Xml(base))?;
    }
    if character && id.starts_with("PostextChip") && id != "PostextChip" {
        s.push_str(r#"<w:basedOn w:val="PostextChip"/>"#);
    }
    if id.starts_with("Heading")
        || id == "Caption"
        || id.starts_with("PostextDesign")
        || id.starts_with("PostextHeading")
    {
        s.push_str(r#"<w:next w:val="Normal"/>"#);
    }
    s.push_str("<w:qFormat/>");
    if !p.is_empty() {
        write!(s, "<w:pPr>{p}</w:pPr>")?;
    }
    if !r.is_empty() {
        write!(s, "<w:rPr>{r}</w:rPr>")?;
    }
    s.push_str("</w:style>");
    Ok(())
}
pub(super) fn defaults(locale: &str) -> String {
    let lang = Xml(locale);
    let lang = if locale.is_empty() {
        String::new()
    } else {
        format!(r#"<w:lang w:val="{lang}" w:eastAsia="{lang}" w:bidi="{lang}"/>"#)
    };
    format!(
        r#"<w:docDefaults><w:rPrDefault><w:rPr>{lang}</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr/></w:pPrDefault></w:docDefaults>"#
    )
}
/// Gives each style a name of its own. Word joins two styles that share
/// one, as those of a box in the colours of two parts do.
fn own_names(sheet: &str) -> String {
    const NAME: &str = r#"<w:name w:val=""#;
    let mut seen = BTreeSet::new();
    let mut out = String::with_capacity(sheet.len() + 64);
    let mut parts = sheet.split(NAME);
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let (name, rest) = part.split_once('"').unwrap_or((part, ""));
        let mut own = name.to_owned();
        let mut n = 1;
        while !seen.insert(own.to_lowercase()) {
            n += 1;
            own = format!("{name} {n}");
        }
        out.push_str(NAME);
        out.push_str(&own);
        out.push('"');
        out.push_str(rest);
    }
    out
}

impl Writer<'_> {
    pub(super) fn formatted_face(&self, text: &TextStyle, uppercase: bool, small_caps: bool) -> Result<String> {
        let dpi = self.styles.page.dpi;
        let font = self.fonts.select(&text.family, text.weight, text.italic);
        let mut r = fonts(font.name);
        let (bold, italic) = (u8::from(font.bold), u8::from(font.italic));
        write!(r, r#"<w:b w:val="{bold}"/><w:bCs w:val="{bold}"/><w:i w:val="{italic}"/><w:iCs w:val="{italic}"/>"#)?;
        if uppercase {
            r.push_str("<w:caps/>");
        }
        if small_caps {
            r.push_str("<w:smallCaps/>");
        }
        let c = text.color;
        write!(r, r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)?;
        if text.tracking != 0. {
            write!(r, r#"<w:spacing w:val="{}"/>"#, twips(text.tracking, dpi))?;
        }
        r.push_str(&size((text.size * 144. / dpi).round() as i64));
        Ok(r)
    }

    /// A face in an ink that can be read on the paper. A design sets pale
    /// words on a band or a photograph that Word does not have there.
    pub(super) fn shown(&self, text: &TextStyle) -> TextStyle {
        let mut text = text.clone();
        let paper = self.styles.page.background;
        let paper = if paper.a == 0 || self.plain { crate::Color::WHITE } else { paper };
        if pale(text.color, paper) {
            text.color = self.styles.body.text.color;
        }
        text
    }

    /// Every style that the file defines.
    pub(super) fn style_sheet(&self) -> Result<String> {
        // A metadata fallback is not a request for a proofing dictionary.
        let language = if self.explicit_language { self.meta.language.as_str() } else { "" };
        if self.fixed {
            return super::fixed::styles::sheet(language);
        }
        let mut s = defaults(language);
        let plain = self.plain;
        let base = &self.styles;
        let dpi = base.page.dpi;
        let no_indent = r#"<w:ind w:firstLine="0"/>"#;
        let mono = if plain {
            "Courier New"
        } else {
            base.settings["codeStyle"]["fontFamily"].as_str().unwrap_or("Source Code Pro")
        };
        let body_size = if plain { 22 } else { (base.body.text.size * 144. / dpi).round() as i64 };
        let small = (body_size as f64 * 0.85).round() as i64;
        let base_height = twips(base.body.text.leading, dpi);
        let body_face = self.fonts.select(&base.body.text.family, base.body.text.weight, base.body.text.italic);
        let inherited = if !plain && self.fonts.multiple(body_face.name, body_size, base_height).is_some() {
            format!(r#"<w:spacing w:line="{base_height}" w:lineRule="atLeast"/>"#)
        } else {
            String::new()
        };
        let off = r#"<w:i w:val="0"/><w:iCs w:val="0"/>"#;
        let normal = if plain {
            // Leave East Asian type to the host's script fallback in a neutral manuscript.
            r#"<w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/>"#.to_string() + &size(22)
        } else {
            text_style(&base.body.text, dpi, &self.fonts)
        };
        let body = if plain {
            let bidi = if base.body.rtl { "<w:bidi/>" } else { "" };
            format!(
                r#"{bidi}<w:spacing w:before="0" w:after="120" w:line="276" w:lineRule="auto"/><w:ind w:firstLine="0"/><w:jc w:val="left"/>"#
            )
        } else {
            props(&base.body, &self.fonts)
        };
        style(&mut s, "Normal", "Normal", false, &body, &normal)?;
        for (i, n) in [40, 32, 28, 24, 22, 22].into_iter().enumerate() {
            let level = i + 1;
            let h = base.headings.get(i).unwrap_or(&base.body);
            let mut p = "<w:keepNext/><w:keepLines/>".to_owned();
            let breaking = (i == 0 || !plain)
                && matches!(
                    h.break_before,
                    crate::style::PageBreak::Page | crate::style::PageBreak::Odd | crate::style::PageBreak::Even
                );
            if breaking {
                p.push_str("<w:pageBreakBefore/>");
            }
            p.push_str("<w:suppressAutoHyphens/>");
            let r = if plain {
                write!(
                    p,
                    r#"<w:spacing w:before="{}" w:after="120"/>{no_indent}<w:jc w:val="left"/>"#,
                    match i {
                        0 if breaking => 0,
                        0 | 1 => 360,
                        _ => 240,
                    }
                )?;
                format!("<w:b/><w:bCs/>{off}{}", size(n))
            } else {
                let mut hp = h.as_ref().clone();
                if breaking {
                    hp.before = 0.;
                }
                p.push_str(&props(&hp, &self.fonts));
                self.formatted_face(&self.shown(&h.text), h.uppercase, h.small_caps)?
            };
            write!(p, r#"<w:outlineLvl w:val="{i}"/>"#)?;
            style(&mut s, &format!("Heading{level}"), &format!("heading {level}"), false, &p, &r)?;
        }
        if plain {
            style(&mut s, "Quote", "Quote", false, r#"<w:ind w:left="567" w:right="567"/>"#, off)?;
            style(
                &mut s,
                "FootnoteText",
                "footnote text",
                false,
                &format!(r#"<w:spacing w:after="40"/>{no_indent}<w:jc w:val="left"/>"#),
                &size(18),
            )?;
        } else {
            let q = &base.quote.text;
            let c = q.color;
            let italic = if q.italic { "<w:i/><w:iCs/>" } else { off };
            let qr = format!(r#"{italic}<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b);
            style(&mut s, "Quote", "Quote", false, &props(&base.quote, &self.fonts), &qr)?;
            style(
                &mut s,
                "FootnoteText",
                "footnote text",
                false,
                // The separator owns the space above the note area.
                // Repeating that margin on each note adds blank lines.
                &format!(
                    r#"<w:spacing w:after="{}" w:line="{}" w:lineRule="atLeast"/>{no_indent}"#,
                    twips(base.note.after, dpi),
                    twips(base.note.text.leading, dpi)
                ),
                &text_style(&base.note.text, dpi, &self.fonts),
            )?;
        }
        let caption = if plain {
            "<w:i/><w:iCs/>".to_owned() + &size(18)
        } else {
            let c = &base.settings["captionStyle"];
            let mut t = base.body.text.clone();
            t.size = crate::style::pixels(&c["fontSize"], dpi, t.size).unwrap_or(t.size);
            if let Some(f) = c["fontFamily"].as_str() {
                t.set_family(f);
            }
            t.color = crate::Color::read(&c["color"], t.color);
            text_style(&t, dpi, &self.fonts)
        };
        let c = &base.settings["captionStyle"];
        let cap_em = crate::style::dim(&c["fontSize"], dpi, base.body.text.size, base.body.text.size);
        let gap = if plain { 80 } else { twips(crate::style::dim(&c["gap"], dpi, cap_em, 0.), dpi) };
        let body_line = self.figure_gap();
        let above = !plain && c["position"] == "above";
        let (before, after) = if above { (body_line, gap) } else { (gap, body_line) };
        let mut p = String::new();
        if above {
            p.push_str("<w:keepNext/>");
        }
        p.push_str("<w:keepLines/>");
        if plain || c["hyphenation"] != true {
            p.push_str("<w:suppressAutoHyphens/>");
        }
        write!(p, r#"<w:spacing w:before="{before}" w:after="{after}""#)?;
        if !plain {
            let height = twips(crate::style::dim(&c["lineHeight"], dpi, cap_em, base.body.text.leading), dpi).max(1);
            let mut t = base.body.text.clone();
            t.size = cap_em;
            if let Some(name) = c["fontFamily"].as_str() {
                t.set_family(name);
            }
            write!(p, " {}", leading(&self.fonts, &t, dpi, height))?;
        }
        let align = if plain {
            "center"
        } else {
            match c["align"].as_str() {
                Some("right") => side("right", base.body.rtl),
                Some("center") => "center",
                Some("justify") => "both",
                _ => "left",
            }
        };
        write!(p, r#"/>{no_indent}<w:contextualSpacing/><w:jc w:val="{align}"/>"#)?;
        style(&mut s, "Caption", "caption", false, &p, &caption)?;
        if self.figures > 0 {
            let cap = &base.settings["captionStyle"];
            let note = &cap["note"];
            let em = crate::style::dim(&cap["fontSize"], dpi, base.body.text.size, base.body.text.size);
            let px = crate::style::dim(&note["fontSize"], dpi, em, em);
            let gap = if plain { 40 } else { twips(crate::style::dim(&note["gap"], dpi, px, 0.), dpi) };
            let align = if plain {
                "center"
            } else {
                match note["align"].as_str() {
                    Some("right") => side("right", base.body.rtl),
                    Some("center") => "center",
                    _ => "left",
                }
            };
            let n = if plain { 18 } else { (px * 144. / dpi).round() as i64 };
            let italic = if !plain && note["italic"] == true { "<w:i/><w:iCs/>" } else { off };
            let color = if plain {
                String::new()
            } else {
                format!(r#"<w:color w:val="{}"/>"#, super::furniture::hex(&note["color"]))
            };
            write!(
                s,
                r#"<w:style w:type="paragraph" w:styleId="PostextCaptionnote" w:customStyle="1"><w:name w:val="Postext Caption note"/><w:basedOn w:val="Caption"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:before="{gap}"/><w:jc w:val="{align}"/></w:pPr><w:rPr>{italic}{color}{}</w:rPr></w:style>"#,
                size(n)
            )?;
        }
        if self.labelled {
            s.push_str(r#"<w:style w:type="paragraph" w:styleId="PostextFigurelabels" w:customStyle="1"><w:name w:val="Postext Figure labels"/><w:basedOn w:val="Caption"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="60"/></w:pPr></w:style>"#);
        }
        style(&mut s, "ListParagraph", "List Paragraph", false, &format!("{no_indent}<w:contextualSpacing/>"), "")?;
        style(&mut s, "FootnoteReference", "footnote reference", true, "", r#"<w:vertAlign w:val="superscript"/>"#)?;
        let link = if plain { "" } else { r#"<w:color w:val="295AA3"/>"# };
        style(&mut s, "Hyperlink", "Hyperlink", true, "", &format!(r#"{link}<w:u w:val="single"/>"#))?;
        for name in ["Header", "Footer"] {
            let props =
                if plain { no_indent.to_owned() } else { format!(r#"{inherited}{no_indent}<w:jc w:val="center"/>"#) };
            style(&mut s, name, &name.to_lowercase(), false, &props, &size(small))?;
        }
        let ref_style = if plain {
            String::new()
        } else {
            let t = &base.settings["bodyText"];
            let c = base.body.text.reference_color;
            let b = if t["referenceBold"] == true { "<w:b/><w:bCs/>" } else { "" };
            let i = if t["referenceItalic"] == true { "<w:i/><w:iCs/>" } else { "" };
            format!(r#"{b}{i}<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)
        };
        for name in ["Source", "Code"] {
            let frame = crate::style::listing::frame(base);
            let shading = if name == "Source" {
                r#"<w:shd w:val="clear" w:color="auto" w:fill="EDEDED"/>"#.to_owned()
            } else if plain || frame["backgroundEnabled"] == false {
                String::new()
            } else {
                format!(
                    r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#,
                    super::furniture::hex(&frame["background"])
                )
            };
            let spacing = if name == "Source" {
                r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#.to_owned()
            } else if plain {
                r#"<w:spacing w:before="120" w:after="120"/>"#.to_owned()
            } else {
                let em = base.code.text.size;
                let gap = |key: &str| twips(crate::style::dim(&frame[key], dpi, em, em * 0.75).max(0.), dpi);
                format!(
                    r#"<w:spacing w:before="{}" w:after="{}" w:line="{}" w:lineRule="atLeast"/>"#,
                    gap("marginTop"),
                    gap("marginBottom"),
                    twips(base.code.text.leading, dpi)
                )
            };
            let p = format!(
                r#"{shading}<w:suppressAutoHyphens/>{}{spacing}{no_indent}<w:jc w:val="left"/>"#,
                if base.body.rtl { r#"<w:bidi w:val="0"/>"# } else { "" }
            );
            let mut code = if name == "Source" {
                fonts("Courier New") + r#"<w:color w:val="595959"/>"#
            } else {
                fonts(self.fonts.select(mono, 400, false).name)
            };
            // Code among the words of the text keeps the ink and the weight of
            // the text.
            let face = if name == "Source" || plain {
                code.clone()
            } else {
                let text = &base.code.text;
                let face = self.fonts.select(mono, text.weight, false);
                let bold = if face.bold { "<w:b/><w:bCs/>" } else { "" };
                let c = text.color;
                format!(r#"{}{bold}<w:color w:val="{:02X}{:02X}{:02X}"/>"#, fonts(face.name), c.r, c.g, c.b)
            };
            let n = if name == "Source" {
                small.max(16)
            } else if plain {
                20
            } else if base.settings["codeStyle"]["fontSize"].is_null() {
                small
            } else {
                (base.code.text.size * 144. / dpi).round() as i64
            };
            style(&mut s, &format!("Postext{name}"), &format!("Postext {name}"), false, &p, &(face + &size(n)))?;
            if name == "Source" {
                code.push_str(&shading);
            } else {
                let title = r#"<w:keepNext/><w:spacing w:after="0"/>"#;
                let bold = "<w:b/><w:bCs/>";
                based_style(&mut s, "PostextCodeTitle", "Postext Code Title", false, title, bold, "PostextCode")?;
            }
            style(&mut s, &format!("Postext{name}Char"), &format!("Postext {name} Char"), true, "", &code)?;
        }
        let first = base.body.annotations.as_deref().and_then(|a| a.marks.all().next());
        let marked = match first.filter(|_| !plain) {
            Some(mark) => super::passages::highlighter(mark),
            None => r#"<w:shd w:val="clear" w:color="auto" w:fill="FFF0A0"/>"#.to_owned(),
        };
        for name in ["Reference", "Citation", "Mark", "Chip"] {
            style(
                &mut s,
                &format!("Postext{name}"),
                &format!("Postext {name}"),
                true,
                "",
                match name {
                    "Reference" => &ref_style,
                    "Mark" => &marked,
                    _ => "",
                },
            )?;
        }
        for name in ["Equation", "Figure", "Verse", "Part", "BoxTitle"] {
            let keep = match name {
                "Part" if !plain => "<w:keepNext/><w:pageBreakBefore/>",
                "BoxTitle" if !plain => "<w:keepNext/>",
                "Figure" => "<w:keepNext/>",
                _ => "",
            };
            let line = if matches!(name, "Part" | "Figure" | "Equation") { &*inherited } else { "" };
            let center = if matches!(name, "Equation" | "Figure" | "Part") { r#"<w:jc w:val="center"/>"# } else { "" };
            style(
                &mut s,
                &format!("Postext{name}"),
                &format!("Postext {}", if name == "BoxTitle" { "Box Title" } else { name }),
                false,
                &format!(
                    "{keep}{line}{no_indent}{center}{}",
                    if name == "Part" { r#"<w:outlineLvl w:val="0"/>"# } else { "" }
                ),
                &match name {
                    "Part" => "<w:b/><w:bCs/>".to_owned() + &size(body_size * 2),
                    "BoxTitle" => "<w:b/><w:bCs/>".into(),
                    _ => String::new(),
                },
            )?;
        }
        s.push_str(&self.callouts.definitions);
        for (_, style) in self.paragraph_styles.values() {
            s.push_str(style);
        }
        for style in self.design_styles.values().chain(self.table_styles.values()) {
            s.push_str(style);
        }
        for (_, _, style) in self.lists.values() {
            s.push_str(style);
        }
        for (_, style) in self.chips.values() {
            s.push_str(style);
        }
        Ok(own_names(&s))
    }
}
