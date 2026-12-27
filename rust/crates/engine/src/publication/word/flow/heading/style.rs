//! Paragraph styles are keyed by both the design identity and the final look.
//! Sanitizing a user-supplied name must not alias a different heading.
use super::{Result, Writer, twips};
use crate::{Color, ParagraphStyle, layout::heading_story::Label, publication::word::styles, style::PageBreak};
use std::fmt::Write;

impl Writer<'_> {
    pub(super) fn register_design(&mut self, raw: &str, parent: &str, p: &str, r: &str) -> Result<String> {
        self.named_design(raw, raw, (p, r), parent)
    }

    fn named_design(&mut self, raw: &str, name: &str, (p, r): (&str, &str), parent: &str) -> Result<String> {
        let id: String = raw.chars().filter(char::is_ascii_alphanumeric).take(100).collect();
        let mut i = 1;
        loop {
            let key = if i == 1 { id.clone() } else { format!("{id}{i}") };
            let mut xml = String::new();
            styles::based_style(&mut xml, &key, name, false, p, r, parent)?;
            if let Some(old) = self.design_styles.get(&key) {
                if *old == xml {
                    return Ok(key);
                }
                i += 1;
            } else {
                self.design_styles.insert(key.clone(), xml);
                return Ok(key);
            }
        }
    }

    /// The style of a heading without a name, in the colour of its part.
    pub(in crate::publication::word::flow) fn heading_in_part(&mut self, level: u8) -> Result<String> {
        let base = format!("Heading{level}");
        let of = |styles: &crate::Styles| styles.headings.get(usize::from(level.max(1)) - 1).map(|h| h.text.color);
        let own = self.tone.as_ref().and_then(|t| of(&t.styles));
        let own = own.filter(|c| Some(*c) != of(&self.styles) && !styles::pale(*c, Color::WHITE));
        let Some(c) = own.filter(|_| !self.plain) else { return Ok(base) };
        let ink = format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b);
        self.register_design(&format!("Postext {base} {ink}"), &base, "", &format!(r#"<w:color w:val="{ink}"/>"#))
    }

    /// The style of a heading, one of its own when the book names it.
    pub(in crate::publication::word::flow) fn heading_base(
        &mut self,
        level: u8,
        named: Option<(&str, &ParagraphStyle)>,
    ) -> Result<String> {
        let base = format!("Heading{level}");
        let Some((name, own)) = named else { return Ok(base) };
        let list = crate::style::array(&self.styles.settings["headingStyles"]);
        let label = list.iter().find(|s| s["id"] == *name).and_then(|s| s["name"].as_str());
        let label = label.filter(|s| !s.is_empty()).unwrap_or(name).to_owned();
        let mut p = String::new();
        let r = if self.plain {
            let sizes = [40, 32, 28, 24, 22, 22];
            let size = sizes.get(level.saturating_sub(1) as usize).copied().unwrap_or(22);
            write!(p, r#"<w:outlineLvl w:val="{}"/>"#, level.saturating_sub(1))?;
            styles::size(size)
        } else {
            let mut own = own.clone();
            let breaks = matches!(own.break_before, PageBreak::Page | PageBreak::Odd | PageBreak::Even);
            styles::centred(&mut own);
            if breaks {
                own.before = 0.;
            }
            let level_breaks = self
                .styles
                .headings
                .get(usize::from(level.saturating_sub(1)))
                .is_some_and(|h| matches!(h.break_before, PageBreak::Page | PageBreak::Odd | PageBreak::Even));
            p.push_str("<w:keepNext/><w:keepLines/>");
            if breaks || level_breaks {
                p.push_str(if breaks { "<w:pageBreakBefore/>" } else { r#"<w:pageBreakBefore w:val="0"/>"# });
            }
            own.rtl = false;
            write!(
                p,
                r#"<w:suppressAutoHyphens/>{}<w:outlineLvl w:val="{}"/>"#,
                styles::props(&own),
                level.saturating_sub(1)
            )?;
            self.formatted_face(&self.shown(&own.text), own.uppercase, own.small_caps)?
        };
        self.named_design(
            &format!("Postext Heading {name}{level}"),
            &format!("Heading {level}: {label}"),
            (&p, &r),
            &base,
        )
    }

    pub(in crate::publication::word::flow) fn design_style(
        &mut self,
        slot: &str,
        key: &str,
        label: &Label,
        base: Option<(&str, u8)>,
        on: Option<Color>,
        keep: bool,
    ) -> Result<String> {
        let id = format!("Postext Design {slot} {key}");
        let no_indent = r#"<w:ind w:firstLine="0"/>"#;
        if self.plain {
            return self.register_design(&id, "Normal", no_indent, "");
        }
        let text = &label.style.text;
        let dpi = self.styles.page.dpi;
        let line = twips(text.leading, dpi).max(240);
        let after = (text.size * 0.35 * (1440. / dpi)).round() as i64;
        let next = if keep { "<w:keepNext/>" } else { "" };
        let mut p = format!(
            r#"{next}<w:keepLines/><w:suppressAutoHyphens/><w:spacing w:before="0" w:after="{after}" w:line="{line}" w:lineRule="atLeast"/>{no_indent}<w:jc w:val="{}"/>"#,
            styles::side(label.align, self.styles.body.rtl && !label.mirrored)
        );
        if let Some((_, level)) = base {
            write!(p, r#"<w:outlineLvl w:val="{level}"/>"#)?;
        }
        let r = self.design_face(label, on)?;
        self.register_design(&id, base.map_or("Normal", |b| b.0), &p, &r)
    }

    /// The type of a text of a design, on the box that it is printed on.
    pub(super) fn design_face(&self, label: &Label, on: Option<Color>) -> Result<String> {
        let pill = self.pill(label);
        let text = &label.style.text;
        let own = if on.is_some() || pill.is_some() { text.clone() } else { self.shown(text) };
        let mut r = self.formatted_face(&own, label.uppercase, false)?;
        if let Some((c, width)) = label.line {
            let size = (width * 576. / self.styles.page.dpi).round().clamp(2., 96.);
            write!(
                r,
                r#"<w:bdr w:val="single" w:sz="{size}" w:space="1" w:color="{:02X}{:02X}{:02X}"/>"#,
                c.r, c.g, c.b
            )?;
        }
        if let Some(c) = pill {
            write!(r, r#"<w:shd w:val="clear" w:color="auto" w:fill="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)?;
        }
        Ok(r)
    }
}
