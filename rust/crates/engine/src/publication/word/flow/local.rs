//! What the text sets by itself, without an entry in the catalog: a table
//! or an image in Markdown, a diagram in a fence and a score.
use super::{
    super::inline::text_run, Block, BlockId, BlockKind, Diagnostic, Fragment, Result, SourceRange, Story, Writer,
    can_place,
};
use crate::{
    CancellationToken, Resource,
    diagrams::{DiagramDrawing, DrawOptions},
    engraving::ScoreStyle,
    publication::Manuscript,
    vdt::Image,
};
use std::{collections::BTreeMap, fmt::Write, sync::Arc};

impl Manuscript<'_> {
    /// Scores needed by an editable Word export, before pagination.
    /// Hosts may provide the systems with [crate::Session::engrave].
    pub fn word_scores(&self) -> Result<Vec<crate::ScoreRequest>> {
        let styles = self.document.resolved_styles()?;
        let page = &styles.page;
        let width = page.frames(0, false).first().map_or(page.content_area(0).width, |r| r.width);
        let mut scores = vec![];
        for block in self.chapters.iter().flat_map(|c| c.blocks()) {
            let (BlockKind::Score(_), Some(model)) = (&block.kind, block.model.as_deref()) else { continue };
            let style = ScoreStyle::of(&styles, block.attrs.get("style").map(String::as_str));
            if style.engraving(self.document, model, width).is_none()
                && let Some(request) = style.request(model, width)
                && !scores.contains(&request)
            {
                scores.push(request);
            }
        }
        Ok(scores)
    }
}

/// The diagrams of a book by their names.
/// A blank one has no drawing.
pub(in crate::publication::word) type Drawings = BTreeMap<Arc<str>, Option<DiagramDrawing>>;

/// Draws the diagrams of a book in its faces. Without faces they stay as
/// they are written.
pub(in crate::publication::word) fn drawings(
    source: &Manuscript<'_>,
    warnings: &mut Vec<Diagnostic>,
    cancel: &CancellationToken,
) -> Result<Drawings> {
    let doc = source.document;
    let mut out = Drawings::new();
    let mut found = source.diagrams().peekable();
    if found.peek().is_none() {
        return Ok(out);
    }
    if source.sketch {
        return Ok(found.map(|diagram| (diagram.id, None)).collect());
    }
    let Some(fonts) = source.fonts else {
        let text = "the diagrams stay as source, since the export has no fonts to draw them with";
        warnings.push(Diagnostic::warning("docxDiagram", text));
        return Ok(out);
    };
    let engine = crate::Engine::with_fonts(fonts.clone());
    for diagram in found {
        cancel.check()?;
        if out.contains_key(&diagram.id) {
            continue;
        }
        let drawing = engine.draw_diagram(doc, &diagram, &DrawOptions::default())?;
        if drawing.failed {
            let mut d = Diagnostic::warning("docxDiagram", format!("diagram {} could not be drawn", diagram.id));
            d.source = diagram.range;
            warnings.push(d);
        } else {
            out.insert(diagram.id.clone(), Some(drawing));
        }
    }
    Ok(out)
}

/// The drawing of a diagram as a picture of the text.
pub(super) fn image(drawing: &DiagramDrawing) -> Image {
    let (width, height) = drawing.size();
    Image {
        id: drawing.id.clone(),
        file: None,
        svg: Some(drawing.svg.clone()),
        alt: drawing.alt.clone(),
        decorative: false,
        crop: None,
        video: None,
        diagram: Some(drawing.info.clone()),
        intrinsic: None,
        slices: None,
        labels: None,
        tint: None,
        bounds: crate::Rect::new(0., 0., width.max(1.), height.max(1.)),
    }
}

impl Writer<'_> {
    /// Whether Word can show a resource of the book.
    pub(super) fn can_show(&self, resource: &Resource) -> bool {
        can_place(resource) || self.drawings.contains_key(resource.id())
    }

    /// The table, the image or the diagram that a block sets by itself.
    pub(super) fn local(&self, doc: &crate::Document, b: &Block) -> Option<Resource> {
        let model = b.model.as_deref().filter(|m| m["kind"] != "figure")?;
        if model["kind"] == "image" && doc.picture(model["file"].as_str()?).is_none() {
            return None;
        }
        let spec = doc.block_resource(b)?.into_owned();
        let resource = Resource::local(spec)?;
        self.can_show(&resource).then_some(resource)
    }

    /// Where the words of a table or a caption stand in the source of their
    /// block, after a place in it. `before` tells what they can follow.
    pub(super) fn written(
        &self,
        s: &Story<'_>,
        id: BlockId,
        words: &str,
        from: &mut usize,
        before: impl Fn(char) -> bool,
    ) -> Result<Option<SourceRange>> {
        let source = &s.source.document.chapter(id.chapter).unwrap().source;
        let Some(r) = s.source.chapters[id.chapter].range(id.index) else { return Ok(None) };
        let raw = source.slice(r.bytes())?;
        let found = raw[*from..]
            .match_indices(words)
            .map(|(at, _)| *from + at)
            .find(|&at| raw[..at].chars().rev().find(|c| !matches!(c, ' ' | '\t')).is_none_or(&before));
        let Some(at) = found else { return Ok(None) };
        *from = at + words.len();
        let at = r.start.utf8 + at;
        Ok(Some(SourceRange {
            chapter: id.chapter,
            start: source.at_byte(at)?,
            end: source.at_byte(at + words.len())?,
        }))
    }

    /// What the design prints for a thematic break: its ornament, or empty
    /// lines. The file for review always shows a mark.
    pub(super) fn section_break(
        &mut self,
        s: &mut Story<'_>,
        r: SourceRange,
        b: &Block,
        anchors: &[String],
    ) -> Result<()> {
        s.no_indent = false;
        let ornament = b.text.value.trim();
        if ornament.is_empty() && !self.plain {
            let lines = b.attrs.get("lines").and_then(|n| n.parse::<f64>().ok()).unwrap_or(1.);
            let line = super::twips(self.styles.body.text.leading, self.styles.page.dpi) as f64;
            return self.spacer((line * lines).round() as i64, false);
        }
        let ornament = if ornament.is_empty() { "* * *" } else { ornament };
        let props = r#"<w:spacing w:before="0" w:after="0"/><w:ind w:firstLine="0"/><w:jc w:val="center"/>"#;
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="Normal"/>{props}</w:pPr>"#)?;
        for name in anchors {
            self.review.anchor(name, &mut self.body)?;
        }
        let mut f = Fragment::default();
        f.atom("break", ornament, r.utf16(), None);
        let mut runs = String::new();
        text_run(&mut runs, ornament, "")?;
        self.review.wrap(&mut self.body, &runs, f, s.origin(r, "break", false))?;
        self.body.push_str("</w:p>");
        Ok(())
    }

    /// A score that the host has engraved: a picture for each system.
    /// Without it the notation stays as it is written.
    pub(super) fn score(&mut self, s: &mut Story<'_>, b: &Block) -> Result<bool> {
        let (BlockKind::Score(_), Some(model)) = (&b.kind, b.model.as_deref()) else { return Ok(false) };
        let sheet = self.sheet(s);
        let page = &sheet.page;
        let column = page.frames(0, false).first().map_or(page.content_area(0).width, |r| r.width);
        let style = ScoreStyle::of(&sheet, b.attrs.get("style").map(String::as_str));
        let doc = s.source.document;
        let Some(engraving) = style.engraving(doc, model, column) else { return Ok(false) };
        let title = engraving.name();
        let alt = b.attrs.get("alt").map(|a| a.trim()).filter(|a| !a.is_empty()).unwrap_or(&title);
        let room = s.inner().map_or(column, |w| (w as f64 * page.dpi / 1440.).min(column));
        self.control("ptx:score", None)?;
        let count = engraving.systems.len();
        for (i, system) in engraving.systems.iter().enumerate() {
            let scale = (room / system.width).min(1.);
            // Counted drawn or not, as the digest of the pictures is.
            let name = format!("score {}", self.picture_ids.len() + 1);
            let Some(res) = Resource::local(serde_json::json!({"id":name,"kind":"score"})) else { continue };
            let image = Image {
                id: name.as_str().into(),
                file: None,
                svg: Some(style.picture(&[(0., system)], system.width, system.height)),
                alt: if i == 0 { alt.into() } else { "".into() },
                decorative: i > 0,
                crop: None,
                video: None,
                diagram: None,
                intrinsic: None,
                slices: None,
                labels: None,
                tint: None,
                bounds: crate::Rect::new(0., 0., system.width * scale, system.height * scale),
            };
            let run = self.picture_run(doc, &res, &image, None)?;
            let keep = if i + 1 < count { "<w:keepNext/>" } else { "" };
            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="PostextFigure"/>{keep}</w:pPr>{run}</w:p>"#)?;
        }
        self.body.push_str("</w:sdtContent></w:sdt>");
        s.last_list = None;
        Ok(true)
    }
}
