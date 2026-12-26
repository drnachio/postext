//! Paragraph styles are keyed by both the design identity and the final look.
//! Sanitizing a user-supplied name must not alias a different heading.
use super::{Result, Writer, twips};
use crate::{Color, ParagraphStyle, layout::heading_story::Label, publication::word::styles, style::PageBreak};
use std::fmt::Write;

impl Writer<'_> {
    pub(super) fn register_design(&mut self, raw: &str, parent: &str, p: &str, r: &str) -> Result<String> {
        let id: String = raw.chars().filter(char::is_ascii_alphanumeric).take(100).collect();
        let mut i = 1;
        loop {
            let key = if i == 1 { id.clone() } else { format!("{id}{i}") };
            let mut xml = String::new();
            styles::based_style(&mut xml, &key, raw, false, p, r, parent)?;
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

    /// The style of a heading, one of its own when the book names it.
    pub(in crate::publication::word::flow) fn heading_base(
        &mut self,
        level: u8,
        named: Option<(&str, &ParagraphStyle)>,
    ) -> Result<String> {
        let base = format!("Heading{level}");
        let Some((name, own)) = named else { return Ok(base) };
        let mut p = String::new();
        let r = if self.plain {
            let sizes = [40, 32, 28, 24, 22, 22];
            let size = sizes.get(level.saturating_sub(1) as usize).copied().unwrap_or(22);
            write!(p, r#"<w:outlineLvl w:val="{}"/>"#, level.saturating_sub(1))?;
            styles::size(size)
        } else {
            let mut own = own.clone();
            let breaks = matches!(own.break_before, PageBreak::Page | PageBreak::Odd | PageBreak::Even);
            if breaks {
                own.before = 0.;
            }
            write!(p, r#"<w:pageBreakBefore w:val="{}"/>"#, u8::from(breaks))?;
            p.push_str(&styles::props(&own, &self.fonts));
            self.formatted_face(&self.shown(&own.text), own.uppercase, own.small_caps)?
        };
        self.register_design(&format!("Postext Heading {name} {level}"), &base, &p, &r)
    }

    pub(in crate::publication::word::flow) fn design_style(
        &mut self,
        slot: &str,
        key: &str,
        label: &Label,
        base: Option<(&str, u8)>,
        on: Option<Color>,
    ) -> Result<String> {
        let id = format!("Postext Design {slot} {key}");
        let no_indent = r#"<w:ind w:firstLine="0"/>"#;
        if self.plain {
            return self.register_design(&id, "Normal", no_indent, "");
        }
        let text = &label.style.text;
        let dpi = self.styles.page.dpi;
        let line = twips(text.leading, dpi).max(240);
        let after = twips(text.size * 0.35, dpi).max(0);
        let mut p = format!(
            r#"<w:keepNext/><w:keepLines/><w:suppressAutoHyphens/><w:spacing w:before="0" w:after="{after}" w:line="{line}" w:lineRule="atLeast"/>{no_indent}<w:jc w:val="{}"/>"#,
            styles::side(label.align, self.styles.body.rtl)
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
