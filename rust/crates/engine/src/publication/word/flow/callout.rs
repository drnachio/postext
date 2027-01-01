//! Emit callouts in story order. Children use the regular prose, list,
//! figure and equation writers with a narrower containing width.
mod catalog;
mod frame;

use super::{Block, BlockId, Diagnostic, Fragment, Result, Story, Writer, heading::Face, twips};
use crate::utf16::Utf16 as _;
use crate::{SourceRange, publication::word::inline::text_run};
pub(crate) use catalog::Catalog;
use catalog::Design;
use frame::Frame;
use std::{fmt::Write, sync::Arc};

pub(super) struct Open {
    pub end: usize,
    pub inner: i64,
    pub design: Arc<Design>,
    pub body_start: usize,
    row: usize,
    after: i64,
    measured: usize,
    height: Height,
}

// Follow the editable Word projection's estimate, including text from
// nested tables and the physical height of pictures. Account for each
// piece once even when many controls are nested.
#[derive(Default)]
struct Height {
    blocks: usize,
    units: usize,
    emu: f64,
    stacked: bool,
}
impl Height {
    fn add(&mut self, xml: &str) {
        for node in xml.split('<').skip(1) {
            if node.starts_with("w:p>")
                || node.starts_with("w:p ")
                || node.starts_with("w:p/>")
                || node.starts_with("w:tr>")
                || node.starts_with("w:tr ")
            {
                self.blocks += 1;
            } else if (node.starts_with("w:t>") || node.starts_with("w:t "))
                && let Some((_, text)) = node.split_once('>')
            {
                self.units += text.utf16_len();
            } else if node.starts_with("wp:extent ")
                && let Some((_, y)) = node.split_once(" cy=\"")
                && let Some((cy, _)) = y.split_once('"')
                && let Ok(n) = cy.parse::<u64>()
            {
                self.emu += n as f64;
            } else if node.starts_with(r#"w:tag w:val="ptx:columns""#) {
                self.stacked = true;
            }
        }
    }

    fn keep(&self, writer: &Writer<'_>, together: bool) -> bool {
        if writer.plain {
            return false;
        }
        let page = &writer.styles.page;
        let line = twips(writer.styles.body.text.leading, page.dpi).max(200) as f64;
        let height = (self.blocks as f64 + self.units as f64 / 70.) * line + self.emu / 635.;
        height <= 0.8 * twips(page.content_area(0).height, page.dpi) as f64
            && (together && !self.stacked || height <= 14. * line)
    }
}

pub(super) struct Field<'a> {
    pub key: &'a str,
    pub style: &'a str,
    pub extra: &'a str,
    pub fallback: &'a str,
}

impl Writer<'_> {
    /// An attribute of a scope as a paragraph, with its source, or as text of
    /// the style when the author wrote none.
    pub(super) fn attribute(&mut self, s: &mut Story<'_>, id: BlockId, b: &Block, field: Field<'_>) -> Result<()> {
        let Field { key, style, extra, fallback } = field;
        let crate::BlockKind::Begin(scope) = &b.kind else { return Ok(()) };
        let text = b.attrs.get(key).map_or(fallback, String::as_str);
        if text.is_empty() {
            return Ok(());
        }
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{extra}</w:pPr>"#)?;
        let source = &s.source.document.chapter(id.chapter).unwrap().source;
        let own = b.attrs.contains_key(key);
        let at = if own { s.source.chapters[id.chapter].container_attribute(source, id.index, key)? } else { None };
        if let Some(at) = at {
            self.mapped_words(s, at, text, &format!("attr:{scope}:{key}"))?;
        } else {
            let generated = self.generated_field(s, text, &format!("style:{scope}:{key}"))?;
            self.body.push_str(&generated);
        }
        self.body.push_str("</w:p>");
        Ok(())
    }

    /// Words that stand in the source as they are printed.
    pub(super) fn mapped_words(&mut self, s: &mut Story<'_>, at: SourceRange, text: &str, role: &str) -> Result<()> {
        let runs = self.mapped_run(s, at, text, role, &Face::default())?;
        self.body.push_str(&runs);
        Ok(())
    }

    pub(super) fn mapped_run(
        &mut self,
        s: &mut Story<'_>,
        at: SourceRange,
        text: &str,
        role: &str,
        face: &Face,
    ) -> Result<String> {
        let mut f = Fragment::default();
        let mut end = at.start.utf16;
        let mut piece = |words: &str, from: usize, _: Option<&str>| {
            if from > end {
                // In a part title a hard break owns both slashes and any
                // adjacent padding. Keep them together on the way back.
                f.atom("break", "\n", end..from, None);
            }
            f.text.push_str(words);
            end = from + words.utf16_len();
            for unit in from..end {
                f.unit(Some(unit));
            }
        };
        if role == "attr:part:title" {
            crate::markup::part::pieces(text, at.start.utf16, piece);
        } else {
            piece(text, at.start.utf16, None);
        }
        f.format(0, face.flags(), None);
        let mut runs = String::new();
        text_run(&mut runs, &f.text, &face.props)?;
        let mut out = String::new();
        self.review.wrap(&mut out, &runs, f, s.origin(at, role, false))?;
        Ok(out)
    }

    pub(super) fn open_callout(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        b: &Block,
        end: usize,
        anchors: &[String],
    ) -> Result<()> {
        let attr = |k: &str| b.attrs.get(k).map(String::as_str);
        let kind = attr("type").unwrap_or("");
        let design = self.box_style(kind)?;
        let span = attr("span").map_or(design.cfg["span"] == "page", |v| v == "page");
        self.open_box(s, id, b, (kind, &format!("ptx:box:{kind}"), span), end, anchors)
    }

    /// A scope as a box in one of the box styles of the book.
    pub(super) fn open_box(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        b: &Block,
        (kind, tag, span): (&str, &str, bool),
        end: usize,
        anchors: &[String],
    ) -> Result<()> {
        let attr = |k: &str| b.attrs.get(k).map(String::as_str);
        let design = self.box_style(kind)?;
        if !design.known() {
            let mut d = Diagnostic::warning("unknownBoxStyle", format!("using an unstyled Word box for {kind}"));
            d.source = s.source.chapters[id.chapter].range(id.index);
            self.warnings.push(d);
        }
        self.band(s, id, super::Piece::Flow(span))?;
        let frame = Frame::new(self, &design, s, span, attr("label").unwrap_or(""))?;
        if frame.before >= 20 {
            self.spacer(frame.before, true)?;
        }
        self.control(tag, Some(b))?;
        let row = frame.begin(&mut self.body)?;
        let measured = self.body.len();
        if let Some(parent) = s.boxes.last_mut() {
            parent.height.add(&self.body[parent.measured..measured]);
        }
        for name in anchors {
            self.review.anchor(name, &mut self.body)?;
        }
        if let Some((style, _)) = &design.label {
            self.attribute(s, id, b, Field { key: "label", style, extra: &frame.plate, fallback: "" })?;
        }
        self.attribute(
            s,
            id,
            b,
            Field {
                key: "title",
                style: &design.title,
                extra: "",
                fallback: design.cfg["title"].as_str().unwrap_or(""),
            },
        )?;
        s.last_list = None;
        s.no_indent = false;
        s.boxes.push(Open {
            end,
            inner: frame.inner,
            design,
            body_start: self.body.len(),
            row,
            after: frame.after,
            measured,
            height: Height::default(),
        });
        Ok(())
    }

    pub(super) fn close_callout(&mut self, s: &mut Story<'_>) -> Result<()> {
        let mut open = s.boxes.pop().expect("paired opening control");
        if super::group::ends_with_table(&self.body) || self.body.ends_with("</w:tcPr>") {
            self.body.push_str("<w:p/>");
        }
        open.height.add(&self.body[open.measured..]);
        if open.height.keep(self, open.design.cfg["keepTogether"] == true) {
            self.body.insert_str(open.row, "<w:trPr><w:cantSplit/></w:trPr>");
        }
        self.body.push_str("</w:tc></w:tr></w:tbl></w:sdtContent></w:sdt>");
        if let Some(parent) = s.boxes.last_mut() {
            parent.height.blocks += open.height.blocks;
            parent.height.units += open.height.units;
            parent.height.emu += open.height.emu;
            parent.height.stacked |= open.height.stacked;
            parent.measured = self.body.len();
        } else if !s.nested() {
            s.section.end_table(self.body.len());
        }
        if open.after >= 20 {
            self.spacer(open.after, false)?;
        }
        s.no_indent = false;
        s.last_list = None;
        Ok(())
    }
}
