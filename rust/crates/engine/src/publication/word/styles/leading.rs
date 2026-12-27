//! The leading of the styles as every reader sets it. Google Docs turns "at
//! least" into a multiple of 1.2 ems of a line that most faces draw taller,
//! so a style whose lines are at least those of its face says so in lines of
//! that face. Only where the text is in the face and the size of the style:
//! a row of the contents mixes several, and a figure holds a picture.
use crate::publication::word::fonts::Plan;
use std::collections::BTreeMap;

const FLOWING: [&str; 14] = [
    "Normal",
    "Quote",
    "Caption",
    "ListParagraph",
    "FootnoteText",
    "Heading",
    "PostextHeading",
    "PostextBox",
    "PostextList",
    "PostextPara",
    "PostextCaption",
    "PostextCode",
    "PostextVerse",
    "PostextTable",
];

#[derive(Clone, Copy, PartialEq)]
struct Line<'a> {
    twips: i64,
    rule: &'a str,
}
struct Style<'a> {
    base: Option<&'a str>,
    font: Option<&'a str>,
    size: Option<i64>,
    line: Option<Line<'a>>,
    paragraph: bool,
}

fn value<'a>(xml: &'a str, open: &str) -> Option<&'a str> {
    xml.split_once(open)?.1.split('"').next()
}

impl<'a> Style<'a> {
    fn read(xml: &'a str) -> Option<(&'a str, Self)> {
        let line = value(xml, r#" w:line=""#).and_then(|n| n.parse().ok());
        let rule = value(xml, r#" w:lineRule=""#).unwrap_or("auto");
        let style = Self {
            base: value(xml, r#"<w:basedOn w:val=""#),
            font: value(xml, r#"<w:rFonts w:ascii=""#),
            size: value(xml, r#"<w:sz w:val=""#).and_then(|n| n.parse().ok()),
            line: line.map(|twips| Line { twips, rule }),
            paragraph: xml.contains(r#"w:type="paragraph""#),
        };
        Some((value(xml, r#" w:styleId=""#)?, style))
    }
}

struct Sheet<'a> {
    styles: BTreeMap<&'a str, Style<'a>>,
    plan: &'a Plan,
}
impl<'a> Sheet<'a> {
    fn through<T>(&self, id: &str, read: impl Fn(&Style<'a>) -> Option<T>) -> Option<T> {
        let mut style = self.styles.get(id)?;
        for _ in 0..16 {
            if let Some(found) = read(style) {
                return Some(found);
            }
            style = self.styles.get(style.base?)?;
        }
        None
    }

    /// The leading that a style ends up with, as it is written.
    fn written(&self, id: &str) -> Option<Line<'a>> {
        let line = self.through(id, |s| s.line)?;
        let cell = id.starts_with("PostextTable");
        if !FLOWING.iter().any(|f| id.starts_with(f)) || line.rule == "auto" || line.rule == "exact" && !cell {
            return Some(line);
        }
        let multiple = self
            .through(id, |s| s.font)
            .zip(self.through(id, |s| s.size))
            .and_then(|(font, size)| self.plan.multiple(font, size, line.twips));
        Some(multiple.map_or(line, |twips| Line { twips, rule: "auto" }))
    }
}

/// Some styles with the leading of each.
pub(super) fn set(sheet: &str, plan: &Plan) -> String {
    const END: &str = "</w:style>";
    let read = |xml| Style::read(xml);
    let all = Sheet { styles: sheet.split_inclusive(END).filter_map(read).collect(), plan };
    let mut out = String::with_capacity(sheet.len() + 256);
    for xml in sheet.split_inclusive(END) {
        let changed = Style::read(xml).and_then(|(id, own)| {
            let line = all.written(id).filter(|_| own.paragraph)?;
            let said = own.line.or_else(|| all.written(own.base?));
            (said != Some(line)).then_some(line)
        });
        match changed {
            Some(line) => out.push_str(&replaced(xml, line)),
            None => out.push_str(xml),
        }
    }
    out
}

fn replaced(xml: &str, line: Line<'_>) -> String {
    let own = format!(r#" w:line="{}" w:lineRule="{}""#, line.twips, line.rule);
    let Some(at) = xml.find("<w:spacing w:before=").or_else(|| xml.find("<w:spacing w:after=")).or_else(|| {
        // The spacing of letters has the same name.
        xml.find("<w:spacing w:line=")
    }) else {
        // Where the schema has it: before the indents.
        let spacing = format!("<w:spacing{own}/>");
        for next in ["<w:ind", "<w:contextualSpacing", "<w:jc", "<w:outlineLvl", "</w:pPr>"] {
            if let Some(at) = xml.find(next) {
                return format!("{}{spacing}{}", &xml[..at], &xml[at..]);
            }
        }
        return xml.replacen("<w:qFormat/>", &format!("<w:qFormat/><w:pPr>{spacing}</w:pPr>"), 1);
    };
    let end = at + xml[at..].find("/>").unwrap_or(0);
    let tag = &xml[at..end];
    let tag = tag.split(" w:line=").next().unwrap_or(tag);
    format!("{}{tag}{own}{}", &xml[..at], &xml[end..])
}

#[cfg(test)]
mod tests {
    use super::{Line, replaced};

    #[test]
    fn a_leading_goes_into_the_space_of_the_style() {
        let line = Line { twips: 264, rule: "auto" };
        let own = |xml: &str| replaced(xml, line);
        let set = r#" w:line="264" w:lineRule="auto""#;
        assert_eq!(
            own(r#"<w:pPr><w:spacing w:after="60" w:line="200" w:lineRule="atLeast"/><w:jc/></w:pPr>"#),
            format!(r#"<w:pPr><w:spacing w:after="60"{set}/><w:jc/></w:pPr>"#)
        );
        assert_eq!(own(r#"<w:pPr><w:jc/></w:pPr>"#), format!("<w:pPr><w:spacing{set}/><w:jc/></w:pPr>"));
        assert_eq!(
            own(r#"<w:qFormat/><w:rPr><w:spacing w:val="20"/></w:rPr>"#),
            format!(r#"<w:qFormat/><w:pPr><w:spacing{set}/></w:pPr><w:rPr><w:spacing w:val="20"/></w:rPr>"#)
        );
    }
}
