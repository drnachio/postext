//! Paragraph styles are keyed by both the design identity and the final look.
//! Sanitizing a user-supplied name must not alias a different heading.
use super::{Result, Writer, twips};
use crate::{layout::heading_story::Label, publication::word::styles};
use std::fmt::Write;

impl Writer<'_> {
    fn register_design(&mut self, raw: &str, parent: &str, p: &str, r: &str) -> Result<String> {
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

    pub(super) fn heading_base(&mut self, level: u8, named: Option<&str>) -> Result<String> {
        let base = format!("Heading{level}");
        let Some(name) = named else { return Ok(base) };
        let mut p = String::new();
        let mut r = String::new();
        if self.plain {
            let sizes = [40, 32, 28, 24, 22, 22];
            let size = sizes.get(level.saturating_sub(1) as usize).copied().unwrap_or(22);
            write!(p, r#"<w:outlineLvl w:val="{}"/>"#, level.saturating_sub(1))?;
            r = styles::size(size);
        }
        self.register_design(&format!("Postext Heading {name} {level}"), &base, &p, &r)
    }

    pub(super) fn design_style(
        &mut self,
        slot: &str,
        key: &str,
        label: &Label,
        base: Option<(&str, u8)>,
    ) -> Result<String> {
        let id = format!("Postext Design {slot} {key}");
        let no_indent = r#"<w:ind w:firstLine="0"/>"#;
        if self.plain {
            return self.register_design(&id, "Normal", no_indent, "");
        }
        let text = &label.style.text;
        let dpi = self.styles.page.dpi;
        let line = twips(text.leading, dpi).max(20);
        let after = twips(text.size * 0.35, dpi).max(0);
        let mut p = format!(
            r#"<w:keepNext/><w:keepLines/><w:suppressAutoHyphens/><w:spacing w:before="0" w:after="{after}" w:line="{line}" w:lineRule="atLeast"/>{no_indent}<w:jc w:val="{}"/>"#,
            label.align
        );
        if let Some((_, level)) = base {
            write!(p, r#"<w:outlineLvl w:val="{level}"/>"#)?;
        }
        let r = self.formatted_face(text, label.uppercase, false)?;
        self.register_design(&id, base.map_or("Normal", |b| b.0), &p, &r)
    }
}
