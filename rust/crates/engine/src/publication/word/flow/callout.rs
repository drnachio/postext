//! Emit callouts in story order. Children use the regular prose, list,
//! figure and equation writers with a narrower containing width.
mod catalog;
mod frame;

use super::{Block, BlockId, Diagnostic, Fragment, Result, Story, Writer, twips};
use crate::{
    Error,
    publication::word::{Xml, inline::text_run},
};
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
                self.units += text.encode_utf16().count();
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

struct Field<'a> {
    key: &'static str,
    style: &'a str,
    extra: &'a str,
    fallback: &'a str,
}

impl Writer<'_> {
    fn callout_field(&mut self, s: &mut Story<'_>, id: BlockId, b: &Block, field: Field<'_>) -> Result<()> {
        let Field { key, style, extra, fallback } = field;
        let text = b.attrs.get(key).map_or(fallback, String::as_str);
        if text.is_empty() {
            return Ok(());
        }
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{extra}</w:pPr>"#)?;
        let source = &s.source.document.chapter(id.chapter).unwrap().source;
        if let Some(at) = s.source.chapters[id.chapter].container_attribute(source, id.index, key)? {
            let mut f = Fragment::default();
            f.text.push_str(text);
            for (i, _) in text.encode_utf16().enumerate() {
                f.unit(Some(at.start.utf16 + i));
            }
            let role = format!("attr:callout:{key}");
            let (open, close) = self.review.delimit(f, s.origin(at, &role, false), None)?;
            self.body.push_str(&open);
            text_run(&mut self.body, text, "")?;
            self.body.push_str(&close);
        } else {
            let generated = self.generated_field(s, text, &format!("style:callout:{key}"))?;
            self.body.push_str(&generated);
        }
        self.body.push_str("</w:p>");
        Ok(())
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
        if !design.known() {
            let mut d = Diagnostic::warning("unknownBoxStyle", format!("using an unstyled Word box for {kind}"));
            d.source = s.source.chapters[id.chapter].range(id.index);
            self.warnings.push(d);
        }
        let span = attr("span").map_or(design.cfg["span"] == "page", |v| v == "page");
        self.band(s, id, super::Piece::Flow(span))?;
        let frame = Frame::new(self, &design, s.boxes.last().map(|o| o.inner), span, attr("label").unwrap_or(""))?;
        if frame.before >= 20 {
            self.spacer(frame.before, true)?;
        }
        self.controls += 1;
        self.body.push_str("<w:sdt><w:sdtPr>");
        // Discard oversize aliases before allocating the JSON string.
        // Count at least six bytes of punctuation per attribute. A
        // UTF-16 unit encodes at most three UTF-8 bytes.
        let min_bytes = b.attrs.iter().map(|(k, v)| k.len() + v.len() + 6).sum::<usize>();
        if !b.attrs.is_empty() && min_bytes <= 3 * 255 {
            let alias = serde_json::to_string(&b.attrs).map_err(|e| Error::Export(e.to_string()))?;
            if alias.encode_utf16().count() <= 255 {
                write!(self.body, r#"<w:alias w:val="{}"/>"#, Xml(&alias))?;
            }
        }
        write!(
            self.body,
            r#"<w:tag w:val="ptx:box:{}"/><w:id w:val="{}"/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent>"#,
            Xml(kind),
            self.controls
        )?;
        let row = frame.begin(&mut self.body)?;
        let measured = self.body.len();
        if let Some(parent) = s.boxes.last_mut() {
            parent.height.add(&self.body[parent.measured..measured]);
        }
        for name in anchors {
            self.review.anchor(name, &mut self.body)?;
        }
        if let Some((style, _)) = &design.label {
            self.callout_field(s, id, b, Field { key: "label", style, extra: &frame.plate, fallback: "" })?;
        }
        self.callout_field(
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
        if !self.body.ends_with("</w:p>") && !self.body.ends_with("<w:p/>") {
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
        } else {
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
