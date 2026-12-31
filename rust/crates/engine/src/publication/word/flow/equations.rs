//! Word keeps a numbered equation and its side label in separate
//! bookmarks. Only the equation itself is an editable source object.
use super::super::{inline::text_run, math};
use super::{Diagnostic, Fragment, Result, Story, Writer, twips};
use crate::{BlockId, Offset, SourceRange, math::numbering::labels};
use std::fmt::Write;

impl Writer<'_> {
    pub(super) fn display_equation(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        range: SourceRange,
        tex: &str,
        anchors: &[String],
    ) -> Result<()> {
        let numbering = &s.source.outline.numbering;
        let tagged = numbering.tagged(id).unwrap_or(tex);
        let expression = numbering.resolve_if_needed(tagged);
        // The labels of its rows are places too.
        let mut names = anchors.to_vec();
        for (_, key) in labels(tex) {
            if numbering.get(key).is_some_and(|t| t.block == id)
                && let Some(name) = self.anchors.get(key)
                && !names.contains(name)
            {
                names.push(name.clone());
            }
        }
        let equation = match math::display(&expression, &self.styles.body.math.macros, self.equation_size()) {
            Ok(eq) => eq,
            Err(error) => {
                self.warnings.push(
                    Diagnostic::warning("docxTexSource", format!("preserved display TeX as editable source: {error}"))
                        .at(range),
                );
                return self.raw_source(s, range, &names, "math");
            }
        };
        let mut f = Fragment::default();
        f.atom("math", "\u{fffc}", range.utf16(), self.review.math_hash(&equation.xml)?);
        self.body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="PostextEquation"/>"#);
        let mut lead = String::new();
        if equation.label.is_some() {
            let sheet = self.sheet(s);
            let page = &sheet.page;
            let col = page.frames(0, false).first().map_or_else(|| page.content_area(0).width, |r| r.width);
            // Plain Word uses A4 with 25 mm margins. Round the 160 mm
            // measure once, independently of the rounded section margins.
            let width = if self.plain { 9071 } else { twips(col, page.dpi).max(720) };
            write!(
                self.body,
                r#"<w:keepLines/><w:tabs><w:tab w:val="center" w:pos="{}"/><w:tab w:val="right" w:pos="{width}"/></w:tabs><w:jc w:val="left"/>"#,
                (width + 1) / 2
            )?;
            lead = self.generated_text(s, "\t")?;
        }
        self.body.push_str("</w:pPr>");
        let (open, close) = self.review.delimit(f, s.origin(range, "math", false), None)?;
        for name in &names {
            self.review.anchor(name, &mut self.body)?;
        }
        write!(self.body, "{lead}{open}{}{close}", equation.xml)?;
        if let Some(label) = equation.label {
            let last = self.generated_text(s, &format!("\t{label}"))?;
            self.body.push_str(&last);
        }
        self.body.push_str("</w:p>");
        Ok(())
    }

    pub(super) fn generated_text(&mut self, s: &mut Story<'_>, text: &str) -> Result<String> {
        self.generated_field(s, text, "number")
    }
    pub(super) fn generated_field(&mut self, s: &mut Story<'_>, text: &str, role: &str) -> Result<String> {
        self.generated_ink(s, text, role, "")
    }
    /// Words that the book does not have, with properties of their own.
    pub(super) fn generated_ink(&mut self, s: &mut Story<'_>, text: &str, role: &str, props: &str) -> Result<String> {
        let mut log = Fragment::default();
        log.text = text.into();
        for _ in text.encode_utf16() {
            log.unit(None)
        }
        let range = SourceRange { chapter: s.chapter, start: Offset::default(), end: Offset::default() };
        let origin = s.origin(range, role, false);
        let (mut xml, close) = self.review.delimit(log, origin, Some(serde_json::json!({"kind":"generated"})))?;
        text_run(&mut xml, text, props)?;
        xml.push_str(&close);
        Ok(xml)
    }

    /// An editable copy of an otherwise unrepresented source range.
    pub(super) fn raw_source(
        &mut self,
        s: &mut Story<'_>,
        mut r: SourceRange,
        names: &[String],
        kind: &'static str,
    ) -> Result<()> {
        let raw = s.source.document.chapter(r.chapter).unwrap().source.slice(r.bytes())?;
        let text = raw.trim_end_matches(['\n', '\r']);
        if text.is_empty() {
            return Ok(());
        }
        let mut f = Fragment::default();
        let mut at = r.start.utf16;
        for c in text.chars() {
            if c != '\r' {
                f.text.push(c);
                for i in 0..c.len_utf16() {
                    f.unit(Some(at + i))
                }
            }
            at += c.len_utf16();
        }
        r.end = r.start + Offset::len_of(text);
        self.controls += 1;
        write!(
            self.body,
            r#"<w:sdt><w:sdtPr><w:alias w:val="Postext source: {kind}"/><w:tag w:val="ptx:raw:{kind}"/><w:id w:val="{}"/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent><w:p><w:pPr><w:pStyle w:val="PostextSource"/></w:pPr>"#,
            self.controls
        )?;
        for name in names {
            self.review.anchor(name, &mut self.body)?;
        }
        let mut runs = String::new();
        text_run(&mut runs, &f.text, "")?;
        self.review.wrap(&mut self.body, &runs, f, s.origin(r, &format!("raw:{kind}"), false))?;
        self.body.push_str("</w:p></w:sdtContent></w:sdt>");
        Ok(())
    }
}
