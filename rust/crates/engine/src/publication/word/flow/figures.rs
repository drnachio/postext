//! Inline pictures and editable caption paragraphs. Reuse the manuscript
//! counters and place the generated label outside the description bookmark.
use super::super::{Xml, columns, inline::text_run, map::figure_range};
use super::{Fragment, Result, Story, Writer, twips};
use crate::markup::FigureWords;
use crate::utf16::Utf16 as _;
use crate::{BlockId, Document, Offset, Parser, Rect, Resource, SourceRange, Styles, style::dim, vdt::Image};
use serde_json::{Value, json};
use std::fmt::Write;

pub(super) fn range(chapter: usize, raw: &str) -> SourceRange {
    SourceRange { chapter, start: Offset::default(), end: Offset::len_of(raw) }
}
#[derive(Clone, Copy)]
pub(super) struct Figure<'a> {
    resource: &'a Resource,
    words: Option<&'a FigureWords>,
}
impl<'a> Figure<'a> {
    /// A resource as large as its place allows.
    pub(super) fn image(doc: &Document, resource: &Resource, sheet: &Styles, plain: bool) -> Image {
        Slot::new(doc, resource, sheet, plain, None).image
    }
    fn text(self, field: &str) -> &'a str {
        if let Some(words) = self.words
            && let Some(word) = if field == "note" { &words.note } else { &words.caption }
        {
            return &word.text;
        }
        let v = &self.resource.metadata()[field];
        v.as_str().or_else(|| v["text"].as_str()).unwrap_or_default()
    }
}

struct Slot {
    image: Image,
    align: Option<&'static str>,
    small: bool,
}
impl Slot {
    /// `inner` is the measure of the box that the picture stands in.
    fn new(doc: &Document, res: &Resource, styles: &Styles, plain: bool, inner: Option<f64>) -> Self {
        let entry = res.editorial(doc);
        let spec = entry.as_ref();
        let place = res.placement_in(doc);
        let placement = |key: &str| place.get(key);
        let page = &styles.page;
        let dpi = page.dpi;
        let page_width = page.content_area(0).width;
        let column = page.frames(0, false).first().map_or(page_width, |r| r.width);
        let width = match placement("span").as_str() {
            // A box has the width that its picture takes.
            span if inner.is_some() && span != Some("side") => inner.unwrap_or(column),
            _ if place.plate_area().is_some() || place.spans_page(columns::crossed(page), true) => page_width,
            Some("side") => page.side.map_or(column, |frac| page_width * frac),
            _ => column,
        }
        .max(1.);
        let measure = placement("width");
        let share = if place.plate_area().is_some() || place.clockwise().is_some() {
            1.
        } else if matches!(measure["unit"].as_str(), Some("mm" | "cm" | "in" | "pt"))
            && measure["value"].as_f64().is_some_and(|v| v > 0.)
        {
            (dim(measure, dpi, 1., width) / width).clamp(0.01, 1.)
        } else {
            measure.as_f64().filter(|v| *v > 0. && *v < 1.).unwrap_or(1.)
        };
        let slot = if plain { (width * share).min(dpi * 160. / 25.4) } else { width * share };
        let align = if plain || share >= 1. {
            None
        } else {
            Some(match placement("align").as_str() {
                Some("right" | "end") => "right",
                Some("center") => "center",
                _ => "left",
            })
        };
        let small = share < 0.5 && !plain;
        if spec["kind"] == "video" {
            let (mut image, _) = Image::video_poster(res.id(), spec, slot);
            image.video =
                Some(crate::vdt::Video::build(spec, &styles.settings["videoStyle"], dpi, Some(res), image.bounds));
            return Self { image, align, small };
        }
        let bitmap = spec["bitmap"].is_object();
        let data = if bitmap {
            &spec["bitmap"]
        } else if spec["video"]["poster"].is_object() {
            &spec["video"]["poster"]
        } else {
            &spec["svg"]
        };
        let positive =
            |key: &str, default: f64| data[key].as_f64().filter(|v| v.is_finite() && *v > 0.).unwrap_or(default);
        let w = positive("width", 800.);
        let h = positive("height", w * 0.75);
        let dw = if bitmap { (w * dpi / positive("resolution", dpi)).min(slot) } else { slot };
        let bounds = Rect::new(0., 0., dw.max(1.), (dw * h / w).max(1.));
        let image = Image {
            id: res.id().into(),
            file: data["fileId"].as_str().or_else(|| res.file()).map(Into::into),
            svg: spec["svg"].as_str().map(Into::into),
            alt: spec["altText"].as_str().or_else(|| spec["alt"].as_str()).unwrap_or("").into(),
            decorative: spec["decorative"] == true,
            crop: None,
            video: None,
            diagram: None,
            intrinsic: None,
            slices: None,
            labels: None,
            tint: None,
            bounds,
        };
        Self { image, align, small }
    }
}
/// The name that Word counts the resources of a type under.
pub(super) fn sequence(kind: &str) -> String {
    let name: String = kind.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if name.is_empty() { "Figure".into() } else { name }
}

impl Writer<'_> {
    fn figure_label(&mut self, s: &mut Story<'_>, res: &Resource, settings: &Value) -> Result<()> {
        let Some(label) = s.source.outline.resources.get(res.id()) else { return Ok(()) };
        self.numbered_label(s, label, res.type_id(), settings)
    }

    /// The label and the number before a caption, as made by the engine.
    pub(super) fn numbered_label(
        &mut self,
        s: &mut Story<'_>,
        label: &crate::layout::ResourceLabel,
        kind: &str,
        settings: &Value,
    ) -> Result<()> {
        if label.caption.is_empty() {
            return Ok(());
        }
        let number = label.number.as_str();
        let head = label.caption.strip_suffix(number).unwrap_or(&label.caption);
        let tail = label.separator(settings);
        let bold = settings["labelBold"] != false;
        let italic = settings["labelItalic"] == true;
        let mut props = String::new();
        let mut flags = String::new();
        if bold {
            props.push_str("<w:b/>");
            flags.push('b');
        }
        if italic {
            props.push_str("<w:i/>");
            flags.push('i');
        } else if !self.plain && settings["descriptionItalic"] == true {
            // The description supplies the paragraph style. Its italic
            // must not leak into the label or the SEQ field.
            props.push_str(r#"<w:i w:val="0"/><w:iCs w:val="0"/>"#);
        }
        // A part can have the label in a colour of its own.
        let part = match &self.tone {
            Some(tone) => Some(tone.styles.caption_style(s.source.document.type_for_resource(kind))?),
            None => None,
        };
        let ink = part.as_ref().map_or(&settings["labelColor"], |own| &own["labelColor"]);
        if !self.plain && *ink != settings["color"] && ink["hex"].is_string() {
            write!(props, r#"<w:color w:val="{}"/>"#, super::super::furniture::hex(ink))?;
        }
        let mut log = Fragment::default();
        log.text = format!("{head}{number}{tail}");
        for _ in 0..log.text.utf16_len() {
            log.unit(None);
        }
        log.format(0, &flags, None);
        let origin = s.origin(range(s.chapter, ""), "label", false);
        let (open, close) = self.review.delimit(log, origin, Some(json!({"kind":"generated"})))?;
        let body = &mut self.body;
        body.push_str(&open);
        text_run(body, head, &props)?;
        let seq = number == label.ordinal.to_string();
        let run = format!("<w:r><w:rPr>{props}</w:rPr>");
        if seq {
            let name = sequence(kind);
            write!(
                body,
                r#"{run}<w:fldChar w:fldCharType="begin"/></w:r>{run}<w:instrText xml:space="preserve"> SEQ {name} \* ARABIC </w:instrText></w:r>{run}<w:fldChar w:fldCharType="separate"/></w:r>"#
            )?;
        }
        text_run(body, number, &props)?;
        if seq {
            write!(body, r#"{run}<w:fldChar w:fldCharType="end"/></w:r>"#)?;
        }
        text_run(body, tail, &props)?;
        body.push_str(&close);
        Ok(())
    }

    fn caption_paragraph(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        figure: Figure<'_>,
        field: &str,
        settings: &Value,
        above: bool,
    ) -> Result<()> {
        let res = figure.resource;
        let key = res.id();
        let raw = figure.text(field);
        let is_note = field == "note";
        let numbered = !is_note && s.source.outline.resources.get(key).is_some_and(|l| !l.caption.is_empty());
        if raw.is_empty() && !numbered {
            return Ok(());
        }
        let kind = s.source.document.type_for_resource(res.type_id());
        let typed = kind.is_some_and(|k| k["captionStyle"].is_object());
        let style = if is_note {
            self.note_id(res.type_id(), settings, typed)?
        } else {
            self.caption_id(res.type_id(), settings)?
        };
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>"#)?;
        if is_note && above {
            self.body.push_str(r#"<w:keepNext w:val="0"/>"#);
        } else if !is_note && above {
            write!(self.body, r#"<w:keepNext/><w:spacing w:before="{}"/>"#, self.figure_gap())?;
        } else if !is_note && !figure.text("note").trim().is_empty() {
            self.body.push_str(r#"<w:keepNext/><w:spacing w:after="0"/>"#);
        }
        self.body.push_str("</w:pPr>");
        if numbered {
            self.figure_label(s, res, settings)?;
        }
        if !raw.is_empty() {
            let snippet = Parser::snippet(raw, s.source.document.config());
            let own = figure.words.and_then(|words| {
                let word = if is_note { &words.note } else { &words.caption };
                word.as_ref().map(|word| (words.owner, word))
            });
            let (owner, r, target) = if let Some((owner, word)) = own {
                let block = s.source.chapters[owner.chapter].range(owner.index);
                match figure_range(s.source.document, block, word) {
                    Some(r) => (owner, r, None),
                    None => (owner, range(s.chapter, raw), Some(json!({"kind":"generated"}))),
                }
            } else if s.local {
                let at = self.written(s, id, raw, &mut 0, |c| matches!(c, '"' | '\'' | ':' | '='))?;
                let target = at.is_none().then(|| json!({"kind":"generated"}));
                (id, at.unwrap_or(range(s.chapter, raw)), target)
            } else {
                (id, range(s.chapter, raw), Some(json!({"kind":"resource","resourceId":key,"field":field})))
            };
            s.citing = Some((key.into(), field.into()));
            let (runs, log) = self.runs_of(s, owner, r, raw, &snippet, false)?;
            s.citing = None;
            let place = if !s.local || target.is_some() {
                field.to_owned()
            } else if res.metadata()["table"].is_object() {
                format!("{field}:table")
            } else {
                format!("attr:fence:{field}")
            };
            let (open, close) = self.review.delimit(log, s.origin(r, &place, false), target)?;
            self.body.push_str(&open);
            self.body.push_str(&runs);
            self.body.push_str(&close);
        }
        self.body.push_str("</w:p>");
        Ok(())
    }
    pub(in crate::publication::word) fn figure_gap(&self) -> i64 {
        if self.plain { 253 } else { twips(self.styles.body.text.leading, self.styles.page.dpi).max(120) }
    }
    fn inline_picture(
        &mut self,
        (doc, sheet): (&Document, &Styles),
        figure: Figure<'_>,
        above: bool,
        max: Option<f64>,
    ) -> Result<()> {
        let res = figure.resource;
        let inner = max.filter(|_| !self.plain && !self.drawings.contains_key(res.id()));
        let side = res.placement_in(doc).get("span").as_str() == Some("side");
        let mut slot = Slot::new(doc, res, sheet, self.plain, inner);
        match self.drawings.get(res.id()) {
            Some(Some(drawing)) => slot.image = super::local::image(drawing),
            Some(None) => {
                let blank = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;
                slot.image.svg = Some(blank.into());
            }
            None => (),
        }
        if let Some(alt) = figure.words.and_then(|words| words.alt.as_ref()) {
            slot.image.alt = alt.text.clone();
        }
        let run = self.picture_run(doc, res, &slot.image, max.filter(|_| inner.is_none() || side))?;
        if run.is_empty() {
            return Ok(());
        }
        let gap = self.figure_gap();
        let xml = &mut self.body;
        xml.push_str(r#"<w:p><w:pPr><w:pStyle w:val="PostextFigure"/><w:keepNext/>"#);
        if !above && !slot.small {
            write!(xml, r#"<w:spacing w:before="{gap}"/>"#)?;
        }
        if let Some(align) = slot.align {
            write!(xml, r#"<w:jc w:val="{align}"/>"#)?;
        }
        write!(xml, "</w:pPr>{run}</w:p>")?;
        Ok(())
    }
    pub(super) fn cell_picture(&mut self, doc: &Document, cell: &Value, width: f64) -> Result<String> {
        let Some(key) = cell["image"]["resourceId"].as_str() else { return Ok(String::new()) };
        let Some(res) = doc.resource(key).filter(|r| matches!(r.metadata()["kind"].as_str(), Some("bitmap" | "svg")))
        else {
            self.warnings.push(crate::Diagnostic::warning("missing-resource", format!("missing table image {key}")));
            return Ok(String::new());
        };
        let fraction = cell["image"]["width"].as_f64().filter(|w| *w > 0.).unwrap_or(1.).min(1.);
        let slot = Slot::new(doc, res, &self.styles, self.plain, None);
        self.review.resource(doc, res)?;
        self.picture_run(doc, res, &slot.image, Some((width * fraction).max(1.)))
    }
    pub(super) fn picture_run(
        &mut self,
        doc: &Document,
        res: &Resource,
        image: &Image,
        max: Option<f64>,
    ) -> Result<String> {
        let dpi = self.styles.page.dpi;
        // The words of a diagram are in the faces that it was measured with.
        let view = self.drawings.get(res.id()).and_then(|d| Some(d.as_ref()?.view().clone()));
        // The digest counts what the book asks for, drawn or not.
        self.picture_ids.insert(res.id().into());
        let Some(pic) = self.picture(doc, view.as_ref(), image, dpi, None)? else { return Ok(String::new()) };
        self.drawing += 1;
        let i = self.drawing;
        let name = Xml(res.id());
        let alt = if image.decorative { "" } else { &image.alt };
        let scale = max.map_or(1., |width| {
            let ratio = width / image.bounds.width;
            if res.metadata()["kind"] == "svg" { ratio } else { ratio.min(1.) }
        });
        let emu = |x: f64| (x * scale * 914400. / dpi).round().max(1.) as i64;
        let (w, h) = (emu(image.bounds.width), emu(image.bounds.height));
        let mut xml = String::new();
        let properties = self.finish_picture_properties(image.video_link());
        write!(
            xml,
            r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:docPr id="{i}" name="{name}" descr="{}"{properties}<wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr><a:graphic>"#,
            Xml(alt)
        )?;
        pic.graphic(
            &mut xml,
            i,
            res.id(),
            None,
            super::super::media::PictureFrame { size: (w, h), ..Default::default() },
        )?;
        xml.push_str("</a:graphicData></a:graphic></wp:inline></w:drawing></w:r>");
        Ok(xml)
    }

    pub(super) fn figure(&mut self, s: &mut Story<'_>, id: BlockId, res: &Resource, explicit: bool) -> Result<()> {
        let no_indent = std::mem::take(&mut s.no_indent);
        s.in_resource = true;
        if !s.local {
            self.review.resource(s.source.document, res)?;
        }
        self.controls += 1;
        let doc = s.source.document;
        let chapter = &s.source.chapters[id.chapter];
        // An explicit fence keeps its own reading. A paragraph picture
        // placed at an earlier reference has no fence at its anchor.
        let words = if explicit {
            chapter.block(id.index).and_then(|b| b.figure.as_ref()).and_then(|f| f.authored.as_deref())
        } else {
            chapter.figure_words(res.id())
        };
        let figure = Figure { resource: res, words };
        let styles = self.styles.clone();
        let sheet = self.sheet(s);
        let settings = styles.caption_style(doc.type_for_resource(res.type_id()))?;
        let settings = settings.as_ref();
        let above = settings["position"] == "above";
        let gap = self.figure_gap();
        let placement = res.placement_in(doc);
        let piece = if placement.plate_area().is_some() {
            super::Piece::Page([true; 2])
        } else {
            super::Piece::Flow(placement.spans_page(columns::crossed(&sheet.page), true))
        };
        let crossing = self.band(s, id, piece)?;
        if let Some(name) = self.anchors.get(res.id())
            && (!explicit || s.source.outline.targets.get(res.id()).is_some_and(|t| t.block == id))
        {
            self.review.anchor(name, &mut self.body)?;
        }
        if crossing
            && res.metadata()["table"]["model"]["rows"].is_array()
            && (!above || figure.text("caption").is_empty())
        {
            self.gap_paragraph(((gap + 1) / 2).max(120))?;
        }
        write!(
            self.body,
            r#"<w:sdt><w:sdtPr><w:tag w:val="ptx:figure:{}"/><w:id w:val="{}"/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent>"#,
            Xml(res.id()),
            self.controls
        )?;
        let start = self.body.len();
        if above {
            self.caption_paragraph(s, id, figure, "caption", settings, above)?;
        }
        if res.metadata()["table"]["model"]["rows"].is_array() {
            self.flow_table(s, id, res, above)?;
        } else {
            self.inline_picture(
                (doc, &sheet),
                figure,
                above,
                s.inner().map(|w| w as f64 * self.styles.page.dpi / 1440.),
            )?;
            let chapter = &s.source.chapters[id.chapter];
            let owner =
                if explicit { Some(id.index) } else { chapter.labels.as_ref().and_then(|l| l.get(res.id()).copied()) };
            if let Some(index) = owner {
                self.figure_labels(s, BlockId { index, ..id })?;
            }
        }
        if !above {
            self.caption_paragraph(s, id, figure, "caption", settings, above)?;
        }
        self.caption_paragraph(s, id, figure, "note", settings, above)?;
        if self.body.len() == start {
            self.body.push_str("<w:p/>");
        }
        if !s.nested() {
            s.section.end_figure(&self.body);
        }
        self.body.push_str("</w:sdtContent></w:sdt>");
        s.in_resource = false;
        s.no_indent = no_indent;
        if !explicit || id.index + 1 >= s.source.chapters[id.chapter].len() {
            return Ok(());
        }
        if !s.nested() {
            s.section.gap(self.body.len());
        }
        self.gap_paragraph(gap)
    }

    /// The words on a picture as one paragraph under it, for Word does not
    /// set them over a picture that moves with the text.
    fn figure_labels(&mut self, s: &mut Story<'_>, id: BlockId) -> Result<()> {
        let chapter = &s.source.chapters[id.chapter];
        let Some(figure) = chapter.block(id.index).and_then(|b| b.figure.as_ref()) else { return Ok(()) };
        let block = chapter.range(id.index);
        let doc = s.source.document;
        let mut open = false;
        for label in figure.labels.iter().filter(|l| !l.text.value.trim().is_empty()) {
            let Some((block, words)) = block.and_then(|b| Some((b, b.units(doc, label.words.clone())?))) else {
                continue;
            };
            if open {
                let separator = self.generated_text(s, " · ")?;
                self.body.push_str(&separator);
            } else {
                self.body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="PostextFigurelabels"/></w:pPr>"#);
                self.labelled = true;
                open = true;
            }
            let (runs, log) = self.runs(s, id, block, &label.text, false)?;
            self.review.wrap(&mut self.body, &runs, log, s.origin(words, "figure:label", false))?;
        }
        if open {
            self.body.push_str("</w:p>");
        }
        Ok(())
    }

    fn gap_paragraph(&mut self, gap: i64) -> Result<()> {
        self.spacer(gap, false)
    }

    pub(super) fn spacer(&mut self, gap: i64, keep: bool) -> Result<()> {
        let next = if keep { "<w:keepNext/>" } else { "" };
        write!(
            self.body,
            r#"<w:p><w:pPr>{next}<w:spacing w:before="0" w:after="0" w:line="{gap}" w:lineRule="exact"/><w:ind w:firstLine="0"/><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:pPr></w:p>"#
        )?;
        Ok(())
    }
}
