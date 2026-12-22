//! Page-absolute DrawingML geometry. Keep calculations in the VDT's
//! coordinate space until the final conversion to English metric units.
use super::{PageWriter, Result};
use crate::{Color, Rect, xml::Xml};
use std::fmt::Write;

pub(super) enum Shape<'a> {
    Text { role: &'a str, xml: &'a str, vertical: bool },
    Box { color: Color, border: Option<(Color, f64)>, radius: f64 },
    Rule(Color, f64),
    Panel(Color),
}
fn paint(xml: &mut String, c: Color) -> Result<()> {
    if c.a == 0 {
        xml.push_str("<a:noFill/>");
        return Ok(());
    }
    write!(xml, r#"<a:solidFill><a:srgbClr val="{:02X}{:02X}{:02X}">"#, c.r, c.g, c.b)?;
    if c.a < 255 {
        write!(xml, r#"<a:alpha val="{}"/>"#, (u32::from(c.a) * 100_000 + 127) / 255)?;
    }
    xml.push_str("</a:srgbClr></a:solidFill>");
    Ok(())
}
pub(super) fn emu(px: f64, dpi: f64) -> i64 {
    (px * 914400. / dpi).round() as i64
}

impl PageWriter<'_, '_> {
    pub(super) fn start_anchor(
        &mut self,
        role: &str,
        r: Rect,
        description: &str,
        foreground: bool,
        href: Option<&str>,
    ) -> Result<(i64, i64)> {
        *self.drawing += 1;
        let id = *self.drawing;
        let z = 251658240 + id;
        // Word has two stacking planes. A rule or illustration that
        // crosses existing foreground ink must remain above it.
        let behind = !foreground && !self.foreground.iter().any(|ink| ink.intersects(r));
        if !behind {
            self.foreground.push(r);
        }
        let x = emu(r.x, self.dpi);
        let y = emu(r.y, self.dpi);
        let w = emu(r.width, self.dpi).max(0);
        let h = emu(r.height, self.dpi).max(0);
        let properties = self.writer.finish_picture_properties(href);
        let xml = &mut self.writer.body;
        write!(
            xml,
            concat!(
                r#"<w:r><w:rPr><w:noProof/><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr><w:drawing>"#,
                r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="{}" behindDoc="{}" locked="1" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>"#,
                r#"<wp:positionH relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionV>"#,
                r#"<wp:extent cx="{}" cy="{}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/><wp:docPr id="{}" name="ptx {} {}""#
            ),
            z,
            u8::from(behind),
            x,
            y,
            w,
            h,
            id,
            Xml(role),
            id
        )?;
        if !description.is_empty() {
            write!(xml, r#" descr="{}""#, Xml(description))?;
        }
        xml.push_str(&properties);
        xml.push_str("<wp:cNvGraphicFramePr/><a:graphic>");
        Ok((w, h))
    }
    pub(super) fn end_anchor(&mut self) {
        self.writer.body.push_str("</a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>");
    }
    pub(super) fn rule(&mut self, mut r: Rect, c: Color) -> Result<()> {
        if c.a == 0 {
            return Ok(());
        }
        let width = r.width.min(r.height);
        if r.width < r.height {
            r.x += r.width / 2.;
            r.width = 0.;
        } else {
            r.y += r.height / 2.;
            r.height = 0.;
        }
        self.shape(r, 0., Shape::Rule(c, width))
    }
    pub(super) fn shape(&mut self, r: Rect, turn: f64, kind: Shape<'_>) -> Result<()> {
        let (role, fill, border, radius, geom) = match kind {
            Shape::Text { role, .. } => (role, Color::CLEAR, None, 0., "rect"),
            Shape::Box { color, border, radius } => {
                ("box", color, border, radius, if radius > 0. { "roundRect" } else { "rect" })
            }
            Shape::Panel(color) => ("path", color, None, 0., "path"),
            Shape::Rule(color, width) => ("rule", Color::CLEAR, Some((color, width)), 0., "line"),
        };
        let (w, h) = self.start_anchor(role, r, "", matches!(kind, Shape::Text { .. }), None)?;
        let xml = &mut self.writer.body;
        xml.push_str(
            r#"<a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp>"#,
        );
        xml.push_str(if matches!(kind, Shape::Text { .. }) { r#"<wps:cNvSpPr txBox="1"/>"# } else { "<wps:cNvSpPr/>" });
        xml.push_str("<wps:spPr><a:xfrm");
        if turn.abs() > 1e-8 {
            write!(xml, r#" rot="{}""#, (turn * 60000.).round() as i64)?;
        }
        write!(xml, r#"><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>"#)?;
        if geom == "path" {
            write!(
                xml,
                r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="{w}" h="{h}"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>"#
            )?;
            for (x, y) in [(w, 0), (w, h), (0, h), (0, 0)] {
                write!(xml, r#"<a:lnTo><a:pt x="{x}" y="{y}"/></a:lnTo>"#)?;
            }
            xml.push_str("<a:close/></a:path></a:pathLst></a:custGeom>");
        } else {
            write!(xml, r#"<a:prstGeom prst="{geom}">"#)?;
            if radius > 0. {
                let adj = (100000. * radius / r.width.min(r.height)).round().clamp(0., 50000.) as i64;
                write!(xml, r#"<a:avLst><a:gd name="adj" fmla="val {adj}"/></a:avLst>"#)?;
            } else {
                xml.push_str("<a:avLst/>");
            }
            xml.push_str("</a:prstGeom>");
        }
        paint(xml, fill)?;
        if let Some((c, width)) = border.filter(|(c, w)| c.a > 0 && *w > 0.) {
            write!(xml, r#"<a:ln w="{}">"#, emu(width, self.dpi).max(1))?;
            paint(xml, c)?;
            xml.push_str("</a:ln>");
        } else {
            xml.push_str("<a:ln><a:noFill/></a:ln>");
        }
        xml.push_str("</wps:spPr>");
        let mut vert = "horz";
        if let Shape::Text { xml: text, vertical, .. } = kind {
            if vertical {
                vert = "eaVert";
            }
            write!(xml, "<wps:txbx><w:txbxContent>{text}</w:txbxContent></wps:txbx>")?;
        }
        write!(
            xml,
            r#"<wps:bodyPr rot="0" vert="{vert}" wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t" anchorCtr="0" upright="0"><a:noAutofit/></wps:bodyPr></wps:wsp>"#
        )?;
        self.end_anchor();
        Ok(())
    }
}
