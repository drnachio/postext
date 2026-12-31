//! Write a source heading and its surrounding design in reading order.
//! A story never measures a page and never consults a graphical backend.
mod attributes;
mod columns;
mod design;
mod style;
pub(super) use design::{Body, Face, Opens, Owner};

use super::{Fragment, Result, Story, Writer, twips};
use crate::{
    Block, BlockId, BlockKind, Error, ParagraphStyle, SourceRange,
    layout::heading_story::{Content, Element, HeadingSource, Projected},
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

pub(super) struct Heading<'a> {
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
        room: Option<i64>,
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
        let available = room.or_else(|| s.inner()).map_or(area.width, |w| w as f64 * page.dpi / 1440.);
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
        let role = named.map_or_else(|| format!("heading:{level}"), |name| format!("heading:{level}:{name}"));
        let h = Heading { id, block, range, anchors, outline, role, base, slot: String::new() };
        let plate = badge.map(|(b, _)| self.plate(b)).transpose()?;
        let number = badge.map(|(_, n)| n);
        let prefix = s.source.outline.number(id).filter(|_| badge.is_none()).unwrap_or_default().to_owned();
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

    /// The words of the Markdown that a design prints, without the design.
    fn words_only(&mut self, s: &mut Story<'_>, owner: &Owner<'_>, plan: Projected, breaking: bool) -> Result<()> {
        let Owner::Heading(h, envelope) = owner else { return Ok(()) };
        let title = |e: &Element| matches!(e.content, Content::Title { .. });
        let look = |before, props, hidden| Look {
            style: &h.base,
            props,
            hidden,
            before,
            after: "",
            generated: "number",
            plate: None,
        };
        let missing = !plan.elements.iter().any(title);
        if missing {
            self.heading_title(s, h, look(&plan.prefix, if breaking { CONTINUE } else { "" }, plan.hidden))?;
        }
        let moved = breaking && !missing && !plan.elements.first().is_some_and(title);
        let area = self.styles.page.content_area(0);
        let gap = self.styles.page.dpi * 3. / 25.4;
        let depth = |e: &Element| if e.bounds.y < area.bottom() { e.bounds.height + gap } else { 0. };
        let mut below = plan.elements.iter().map(depth).sum::<f64>();
        for (i, e) in plan.elements.iter().enumerate() {
            below -= depth(e);
            s.cancel.check()?;
            let props = if moved && i == 0 { PAGE } else { "" };
            match &e.content {
                Content::Title { prefix, .. } => {
                    self.heading_title(s, h, look(prefix, if moved { CONTINUE } else { "" }, false))?;
                }
                Content::Label(label) => {
                    let style = self.design_style(&h.slot, &e.key, label, None, None, false)?;
                    let own = label.field.as_ref();
                    let field = own.and_then(|(key, r)| Some((key, envelope.units(s.source.document, r.clone())?)));
                    let lines = if let Some((key, src)) = field {
                        self.design_field(s, src, key, &Face::default())?
                    } else {
                        let role = format!("design:{}", e.key);
                        let lines = label.text.lines().filter(|l| !l.trim().is_empty());
                        lines.map(|text| self.generated_field(s, text, &role)).collect::<Result<_>>()?
                    };
                    for (j, runs) in lines.into_iter().enumerate() {
                        let first = if j == 0 { props } else { "" };
                        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{first}</w:pPr>{runs}</w:p>"#)?;
                    }
                }
                Content::Image(image) => self.design_picture(s, image, props, below.max(0.), None)?,
                Content::Rule { .. } => {}
            }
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
            labels: None,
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
        let mut envelope = range;
        let source = &s.source.document.chapter(id.chapter).ok_or(Error::InvalidPosition)?.source;
        envelope.end = s.source.chapters[id.chapter].range(id.index + 1).map_or_else(|| source.len(), |r| r.start);
        let owner = Owner::Heading(&heading, envelope);
        let breaking = matches!(style.break_before, PageBreak::Page | PageBreak::Odd | PageBreak::Even);
        if self.plain {
            self.words_only(s, &owner, plan, breaking)?;
            return Ok(true);
        }
        let opens = match breaking {
            false => Opens::Here,
            // The section already starts the page of a heading outside
            // every scope.
            true if s.nested() => Opens::Page,
            true => Opens::Section,
        };
        self.design(s, &owner, plan, opens, None)?;
        Ok(true)
    }
}
