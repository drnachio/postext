//! Write a source heading and its surrounding design in reading order.
//! A story never measures a page and never consults a graphical backend.
mod attributes;
mod columns;
mod style;

use super::{Fragment, Result, Story, Writer, twips};
use crate::{
    Block, BlockId, BlockKind, Error, ParagraphStyle, SourceRange,
    layout::heading_story::{Content, HeadingSource, Projected},
    publication::word::Xml,
    style::PageBreak,
};
use std::fmt::Write;

const PAGE: &str = r#"<w:pageBreakBefore/>"#;
const CONTINUE: &str = r#"<w:pageBreakBefore w:val="0"/>"#;
const HIDDEN_SPACING: &str = r#"<w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>"#;

// Add the run property to the writer's own XML. Text runs are already
// escaped. Preserve formatting, bookmark ownership and inline hyperlinks.
fn hide(runs: &str) -> String {
    let mut pieces = runs.split("<w:r>");
    let mut xml = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        xml.push_str("<w:r><w:rPr><w:vanish/>");
        if let Some(tail) = piece.strip_prefix("<w:rPr>") {
            xml.push_str(tail);
        } else {
            xml.push_str("</w:rPr>");
            xml.push_str(piece);
        }
    }
    xml
}

struct Heading<'a> {
    id: BlockId,
    block: &'a Block,
    range: SourceRange,
    anchors: &'a [String],
    outline: u8,
    role: String,
    base: String,
    slot: String,
}
struct Look<'a> {
    style: &'a str,
    props: &'a str,
    hidden: bool,
    before: &'a str,
    after: &'a str,
    generated: &'a str,
    /// A number and the properties of its run.
    plate: Option<(&'a str, &'a str)>,
}

impl Writer<'_> {
    fn heading_title(&mut self, s: &mut Story<'_>, h: &Heading<'_>, look: Look<'_>) -> Result<()> {
        let (runs, f) = self.runs(s, h.id, h.range, &h.block.text, false)?;
        write!(
            self.body,
            r#"<w:p><w:pPr><w:pStyle w:val="{}"/>{}{}{}<w:outlineLvl w:val="{}"/></w:pPr>"#,
            look.style,
            if look.hidden { "<w:keepNext/>" } else { "" },
            look.props,
            if look.hidden { HIDDEN_SPACING } else { "" },
            h.outline
        )?;
        for name in h.anchors {
            self.review.anchor(name, &mut self.body)?;
        }
        if let Some((number, props)) = look.plate {
            let mark = self.plated(s, number, props)?;
            self.body.push_str(&mark);
        }
        if !look.before.is_empty() {
            let prefix = self.generated_field(s, look.before, look.generated)?;
            if look.hidden {
                self.body.push_str(&hide(&prefix));
            } else {
                self.body.push_str(&prefix);
            }
        }
        let visible = if look.hidden { hide(&runs) } else { runs };
        self.review.wrap(&mut self.body, &visible, f, s.origin(h.range, &h.role, false))?;
        if !look.after.is_empty() {
            let suffix = self.generated_field(s, look.after, look.generated)?;
            self.body.push_str(&suffix);
        }
        self.body.push_str("</w:p>");
        Ok(())
    }

    pub(super) fn design_picture(
        &mut self,
        s: &mut Story<'_>,
        image: &crate::vdt::Image,
        props: &str,
        below: f64,
    ) -> Result<()> {
        let doc = s.source.document;
        let Some(resource) = doc.resource(&image.id) else { return Ok(()) };
        let page = &self.styles.page;
        let area = page.content_area(0);
        let max_h = if self.plain {
            area.height * 0.5
        } else if page.writing.vertical() {
            area.height * 0.55
        } else {
            (area.height * 0.55).max(area.height - below - page.dpi * 15. / 25.4)
        };
        let available = s.inner().map_or(area.width, |w| w as f64 * page.dpi / 1440.);
        let width = available.min(image.bounds.width).min(max_h * image.bounds.width / image.bounds.height);
        let runs = self.picture_run(doc, resource, image, Some(width))?;
        if runs.is_empty() {
            return Ok(());
        }
        self.controls += 1;
        write!(
            self.body,
            concat!(
                r#"<w:sdt><w:sdtPr><w:tag w:val="ptx:design:{}"/><w:id w:val="{}"/><w15:appearance w15:val="hidden"/></w:sdtPr>"#,
                r#"<w:sdtContent><w:p><w:pPr><w:pStyle w:val="PostextFigure"/><w:keepNext/>{}</w:pPr>{}</w:p></w:sdtContent></w:sdt>"#
            ),
            Xml(&image.id),
            self.controls,
            props,
            runs
        )?;
        Ok(())
    }

    /// The title of a composed page on the ground of its template.
    pub(super) fn band_title(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        page: &str,
        badge: Option<(&crate::layout::around::Badge, &str)>,
        anchors: &[String],
    ) -> Result<()> {
        let block = s.source.chapters[id.chapter].block(id.index).unwrap();
        let range = s.source.chapters[id.chapter].range(id.index).unwrap();
        let BlockKind::Heading(level) = block.kind else { return Ok(()) };
        let tone = self.tone().clone();
        let own = tone.of(block);
        let named = crate::math::numbering::heading_style(block, &tone.settings).and_then(|(_, v)| v["id"].as_str());
        let base = self.heading_base(level, named.map(|name| (name, &*own)))?;
        let face =
            if self.plain { String::new() } else { self.formatted_face(&own.text, own.uppercase, own.small_caps)? };
        let style = self.register_design(
            &format!("Postext Page title {page} {level} {}", named.unwrap_or_default()),
            &base,
            r#"<w:keepNext/><w:pageBreakBefore w:val="0"/><w:spacing w:before="0" w:after="0"/>"#,
            &face,
        )?;
        let outline = if s.source.outline.listed_heading(id) { level.saturating_sub(1).min(8) } else { 9 };
        let role = format!("heading:{level}");
        let h = Heading { id, block, range, anchors, outline, role, base, slot: String::new() };
        let plate = badge.map(|(b, _)| self.plate(b)).transpose()?;
        let number = badge.map(|(_, n)| n);
        let prefix = s.source.outline.prefixes.get(&id).filter(|_| badge.is_none()).cloned().unwrap_or_default();
        let look = Look {
            style: &style,
            props: "",
            hidden: false,
            before: &prefix,
            after: "",
            generated: "number",
            plate: number.zip(plate.as_deref()),
        };
        self.heading_title(s, &h, look)
    }

    /// A number on a plate, and the space after it.
    fn plated(&mut self, s: &mut Story<'_>, number: &str, props: &str) -> Result<String> {
        let text = format!("\u{a0}{number}\u{a0}");
        let mut log = Fragment::default();
        log.text = format!("{text} ");
        text.encode_utf16().for_each(|_| log.unit(None));
        if props.contains(r#"<w:b w:val="1"/>"#) {
            log.format(0, "b", None);
        }
        log.unit(None);
        let at = super::figures::range(s.chapter, "");
        let origin = s.origin(at, "number", false);
        let (mut xml, close) = self.review.delimit(log, origin, Some(serde_json::json!({"kind":"generated"})))?;
        crate::publication::word::inline::text_run(&mut xml, &text, props)?;
        crate::publication::word::inline::text_run(&mut xml, " ", "")?;
        xml.push_str(&close);
        Ok(xml)
    }

    fn story_elements(&mut self, s: &mut Story<'_>, h: &Heading<'_>, plan: Projected, breaking: bool) -> Result<()> {
        let mut envelope = h.range;
        let source = &s.source.document.chapter(h.id.chapter).ok_or(Error::InvalidPosition)?.source;
        envelope.end = s.source.chapters[h.id.chapter].range(h.id.index + 1).map_or_else(|| source.len(), |r| r.start);
        let missing = !plan.elements.iter().any(|e| matches!(e.content, Content::Title { .. }));
        let starts_table = plan.columns.first().is_some_and(|group| group.start == 0);
        let moved = breaking
            && !missing
            && (starts_table || !matches!(plan.elements.first().map(|e| &e.content), Some(Content::Title { .. })));
        if missing && self.plain {
            self.heading_title(
                s,
                h,
                Look {
                    style: &h.base,
                    props: if breaking { CONTINUE } else { "" },
                    hidden: plan.hidden,
                    before: &plan.prefix,
                    after: "",
                    generated: "number",
                    plate: None,
                },
            )?;
        }
        let area = self.styles.page.content_area(0);
        let gap = self.styles.page.dpi * 3. / 25.4;
        let depth = |e: &crate::layout::heading_story::Element| {
            if e.bounds.y < area.bottom() { e.bounds.height + gap } else { 0. }
        };
        let breaks = columns::boundaries(&plan.columns, area.width, self.styles.page.dpi, moved)?;
        let mut below = plan.elements.iter().map(depth).sum::<f64>();
        for (i, e) in plan.elements.iter().enumerate() {
            below -= depth(e);
            s.cancel.check()?;
            if let Some(boundary) = breaks.get(&i) {
                self.body.push_str(boundary);
            }
            // The section start already moves a top-level designed
            // heading. Its title can follow a label or an illustration.
            let props = if moved && i == 0 && !starts_table && (s.nested() || self.plain) { PAGE } else { "" };
            let role = format!("design:{}", e.key);
            match &e.content {
                Content::Title { label, prefix, suffix } => {
                    let style = if self.plain {
                        h.base.clone()
                    } else {
                        self.design_style(&h.slot, "title", label, Some((&h.base, h.outline)))?
                    };
                    self.heading_title(
                        s,
                        h,
                        Look {
                            style: &style,
                            props: if moved { CONTINUE } else { "" },
                            hidden: false,
                            before: prefix,
                            after: suffix,
                            generated: if self.plain { "number" } else { &role },
                            plate: None,
                        },
                    )?;
                }
                Content::Label(label) => {
                    let style = self.design_style(&h.slot, &e.key, label, None)?;
                    if let Some((key, range)) = &label.field
                        && let Some(src) = envelope.units(s.source.document, range.clone())
                    {
                        // Every print owns the same typed field. The reader
                        // reconciles any competing edits before application.
                        self.design_field(s, src, key, &style, props)?;
                    } else {
                        for (j, text) in label.text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
                            let runs = self.generated_field(s, text, &role)?;
                            let first = if j == 0 { props } else { "" };
                            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{first}</w:pPr>{runs}</w:p>"#)?;
                        }
                    }
                }
                Content::Image(image) => self.design_picture(s, image, props, below.max(0.))?,
                Content::Rule { color, thickness } => {
                    let width = (thickness * 576. / self.styles.page.dpi).round().clamp(2., 96.) as i64;
                    write!(
                        self.body,
                        concat!(
                            r#"<w:p><w:pPr>{}<w:pBdr><w:top w:val="single" w:sz="{}" w:space="0" w:color="{:02X}{:02X}{:02X}"/></w:pBdr>"#,
                            r#"<w:spacing w:before="0" w:after="0" w:line="100" w:lineRule="exact"/><w:ind w:left="0" w:right="0" w:firstLine="0"/>"#,
                            r#"<w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:pPr></w:p>"#
                        ),
                        props, width, color.r, color.g, color.b
                    )?;
                }
            }
        }
        if let Some(boundary) = breaks.get(&plan.elements.len()) {
            self.body.push_str(boundary);
        }
        if missing && !self.plain {
            self.heading_title(
                s,
                h,
                Look {
                    style: &h.base,
                    props: if plan.elements.is_empty() { "" } else { CONTINUE },
                    hidden: true,
                    before: &plan.prefix,
                    after: "",
                    generated: "number",
                    plate: None,
                },
            )?;
        }
        Ok(())
    }

    pub(super) fn designed_heading(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        block: &Block,
        range: SourceRange,
        anchors: &[String],
        style: &ParagraphStyle,
    ) -> Result<bool> {
        let BlockKind::Heading(level) = block.kind else { return Ok(false) };
        let tone = self.tone().clone();
        let source = HeadingSource {
            doc: s.source.document,
            chapters: &s.source.chapters,
            outline: &s.source.outline,
            styles: &tone,
        };
        let Some(plan) = source.story(id, style, self.plain)? else { return Ok(false) };
        s.last_list = None;
        s.no_indent = true;
        let base = self.heading_base(level, plan.name.as_deref().map(|name| (name, style)))?;
        let role =
            if let Some(name) = &plan.name { format!("heading:{level}:{name}") } else { format!("heading:{level}") };
        let slot = plan.name.clone().unwrap_or_else(|| format!("L{level}"));
        let outline = if plan.listed && !plan.hidden { level.saturating_sub(1).min(8) } else { 9 };
        let heading = Heading { id, block, range, anchors, outline, role, base, slot };
        self.story_elements(
            s,
            &heading,
            plan,
            matches!(style.break_before, PageBreak::Page | PageBreak::Odd | PageBreak::Even),
        )?;
        Ok(true)
    }
}
