//! What stands behind the text of a page: its colour, a picture, and the
//! band across its foot. They are pictures placed on the page, which every
//! editor draws there. A page has no colour of its own in Word.
use super::{Owner, Props, Result, Sheet, Story, Writer, hex, twips};
use crate::{
    Color, Rect,
    layout::heading_story::Content,
    publication::word::{Xml, flow::section::Foot, inline::text_run},
    vdt::Image,
};
use std::fmt::Write;

impl Writer<'_> {
    /// The ground of a design in the paragraph that starts its page.
    pub(super) fn grounds(&mut self, sheet: &Sheet, page: &mut &'static str) -> Result<()> {
        let Some(ground) = sheet.ground else { return Ok(()) };
        let mut boxes = vec![(sheet.page, sheet.fills[ground].color)];
        if let Some((i, _)) = &sheet.foot {
            boxes[0].0.height = sheet.fills[*i].bounds.y - sheet.page.y;
        }
        boxes.extend(sheet.loose.iter().map(|&i| (sheet.fills[i].bounds, sheet.fills[i].color)));
        for (b, _) in &mut boxes {
            (b.x, b.y) = (b.x - sheet.page.x, b.y - sheet.page.y);
        }
        self.painted(&boxes, std::mem::take(page))
    }

    /// Boxes of one colour behind the text. They are placed on the sheet.
    pub(in crate::publication::word::flow) fn painted(&mut self, boxes: &[(Rect, Color)], page: &str) -> Result<()> {
        let mut runs = String::new();
        for (bounds, color) in boxes {
            runs.push_str(&self.painted_run(*bounds, *color)?);
        }
        self.behind("ground", page, &runs)
    }

    /// A line of no height with what is drawn behind the text.
    fn behind(&mut self, name: &str, page: &str, runs: &str) -> Result<()> {
        self.controls += 1;
        write!(
            self.body,
            concat!(
                r#"<w:sdt><w:sdtPr><w:tag w:val="ptx:design:{}"/><w:id w:val="{}"/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent>"#,
                r#"<w:p><w:pPr><w:keepNext/>{}<w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/><w:ind w:firstLine="0"/>"#,
                r#"<w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:pPr>{}</w:p></w:sdtContent></w:sdt>"#
            ),
            Xml(name),
            self.controls,
            page,
            runs
        )?;
        Ok(())
    }

    pub(in crate::publication::word) fn painted_run(&mut self, bounds: Rect, color: Color) -> Result<String> {
        let dpi = self.styles.page.dpi;
        let emu = |px: f64| (px * 914400. / dpi).round() as i64;
        let bitmap = self.solid(color)?;
        self.drawing += 1;
        let (i, fill) = (self.drawing, hex(color));
        let (w, h) = (emu(bounds.width).max(1), emu(bounds.height).max(1));
        let mut xml = String::new();
        write!(
            xml,
            concat!(
                r#"<w:r><w:rPr><w:noProof/></w:rPr><w:drawing>{}<wp:extent cx="{w}" cy="{h}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/>"#,
                r#"<wp:docPr id="{i}" name="ground {fill}"><a:extLst><a:ext uri="{{C183D7F6-B498-43B3-948B-1728B52AA6E4}}"><adec:decorative xmlns:adec="http://schemas.microsoft.com/office/drawing/2017/decorative" val="1"/></a:ext></a:extLst></wp:docPr>"#,
                r#"<wp:cNvGraphicFramePr/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic>"#,
                r#"<pic:nvPicPr><pic:cNvPr id="{i}" name="ground {fill}"/><pic:cNvPicPr/></pic:nvPicPr>"#,
                r#"<pic:blipFill><a:blip r:embed="rIdImg{bitmap}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
                r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
                r#"</pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#
            ),
            anchor(i, emu(bounds.x), emu(bounds.y)),
            w = w,
            h = h,
            i = i,
            fill = fill,
            bitmap = bitmap
        )?;
        Ok(xml)
    }

    /// A picture that covers the page, behind the words printed on it.
    pub(super) fn backdrop(
        &mut self,
        sheet: &Sheet,
        s: &Story<'_>,
        image: &Image,
        bounds: Rect,
        page: &str,
    ) -> Result<()> {
        let doc = s.source.document;
        let Some(resource) = doc.resource(&image.id) else { return Ok(()) };
        let paper = &self.styles.page;
        let trim = paper.trim();
        let mut b = paper.flow_to_page(trim).bounds(bounds);
        (b.x, b.y) = (b.x - trim.x, b.y - trim.y);
        debug_assert!(sheet.page.width > 0.);
        let emu = |px: f64| (px * 914400. / paper.dpi).round() as i64;
        let (x, y) = (emu(b.x), emu(b.y));
        let whole = Image { bounds: b, ..image.clone() };
        let runs = self.picture_run(doc, resource, &whole, None)?;
        const INLINE: &str = r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#;
        const EXTENT: &str = r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#;
        let runs = runs
            .replacen(INLINE, &anchor(self.drawing, x, y), 1)
            .replacen(EXTENT, &format!("{EXTENT}<wp:wrapNone/>"), 1)
            .replacen("</wp:inline>", "</wp:anchor>", 1);
        if runs.is_empty() { Ok(()) } else { self.behind(&image.id, page, &runs) }
    }

    /// The band at the foot of a page as the running foot of that page,
    /// where every editor keeps it, however long the text above it is.
    pub(super) fn page_foot(&mut self, owner: &Owner<'_>, sheet: &Sheet) -> Result<Option<Foot>> {
        let Some((i, elements)) = &sheet.foot else { return Ok(None) };
        let dpi = self.styles.page.dpi;
        let fill = &sheet.fills[*i];
        let mut b = fill.bounds;
        (b.x, b.y) = (b.x - sheet.page.x, b.y - sheet.page.y);
        let run = self.painted_run(b, fill.color)?;
        // The document is set aside, since the running foot is another part.
        let at = self.body.len();
        self.thin("")?;
        let end = self.body.len() - "</w:p>".len();
        self.body.insert_str(end, &run);
        let width = twips(sheet.area.width, dpi);
        for e in elements {
            match &e.content {
                Content::Rule { color, thickness } => {
                    self.rule(sheet, (e, *color, *thickness), (None, width), Props::default())?;
                }
                Content::Label(label) => {
                    let style = self.design_style(owner.slot(), &e.key, label, None, e.on, false)?;
                    for line in label.text.lines().filter(|l| !l.trim().is_empty()) {
                        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>"#)?;
                        text_run(&mut self.body, line.trim(), "")?;
                        self.body.push_str("</w:p>");
                    }
                }
                _ => {}
            }
        }
        let xml = self.body.split_off(at);
        let bottom = elements.iter().map(|e| e.bounds.bottom()).fold(0., f64::max);
        Ok(Some(Foot { xml, distance: twips(sheet.page.bottom() - bottom, dpi).max(0) }))
    }
}

fn anchor(i: usize, x: i64, y: i64) -> String {
    format!(
        concat!(
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="{}" behindDoc="1" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionV>"#
        ),
        i, x, y
    )
}
