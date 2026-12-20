//! Inline math and scores retain the original vector bytes. The local
//! origin is the lower left of the object on the line baseline.
use super::{
    Writer,
    colors::Paint,
    geometry::polygon,
    input::Inline,
    markup::{Attr, N},
};
use crate::{Point, media::svg_size};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::fmt::Write;

const ANCHOR: &str = r#"<AnchoredObjectSetting AnchoredPosition="InlinePosition" SpineRelative="false" LockPosition="false" PinPosition="true" AnchorPoint="BottomRightAnchor" HorizontalAlignment="LeftAlign" HorizontalReferencePoint="TextFrame" VerticalAlignment="TopAlign" VerticalReferencePoint="LineBaseline" AnchorXoffset="0""#;

fn outline(w: f64, h: f64) -> String {
    polygon(&[Point::new(0., -h), Point::ZERO, Point::new(w, 0.), Point::new(w, -h)], false)
}
pub(super) fn corners(out: &mut String, r: f64) {
    if r > 0. {
        for c in ["TopLeft", "TopRight", "BottomLeft", "BottomRight"] {
            write!(out, r#" {c}CornerOption="RoundedCorner" {c}CornerRadius="{}""#, N(r)).expect("String writer")
        }
    }
}
impl Writer<'_> {
    pub(super) fn inline(&mut self, item: &Inline) -> Option<String> {
        if item.kind == "chip" || !self.options.inline_objects {
            return None;
        }
        let width = item.width_px * self.k;
        if item.kind == "swatch" {
            let s = item.swatch.as_ref()?;
            if !s["icon"].is_null() && s["icon"] != false {
                return None;
            }
            let side = s["side"].as_f64().unwrap_or(item.height_px) * self.k;
            let fill = s["color"].as_str().and_then(|v| self.colors.paint(v));
            let border = s["borderWidth"].as_f64().unwrap_or(0.);
            let stroke = s["ink"].as_str().filter(|_| border > 0.).and_then(|v| self.colors.paint(v));
            let weight = if stroke.is_some() { border * self.k } else { 0. };
            let mut out = format!(
                r#"<Rectangle Self="{}" ContentType="Unassigned" ItemTransform="1 0 0 1 0 0" AppliedObjectStyle="ObjectStyle/$ID/[None]" FillColor="{}" StrokeColor="{}" StrokeWeight="{}""#,
                self.ids.next(),
                Attr(Paint::id(fill.as_ref())),
                Attr(Paint::id(stroke.as_ref())),
                N(weight)
            );
            if stroke.is_some() {
                out.push_str(r#" StrokeAlignment="InsideAlignment""#)
            }
            corners(&mut out, s["radius"].as_f64().unwrap_or(0.) * self.k);
            Paint::overprint(&mut out, fill.as_ref(), stroke.as_ref());
            write!(
                out,
                r#">{}{ANCHOR} AnchorYoffset="0" AnchorSpaceAbove="0"/></Rectangle>"#,
                outline(if width > 0. { width.min(side) } else { side }, side)
            )
            .expect("String writer");
            return Some(out);
        }
        let svg = item.svg.as_ref().filter(|s| !s.is_empty())?;
        let height = item.height_px * self.k;
        if width <= 0. || height <= 0. {
            return None;
        }
        let descent = (height - item.ascent_px.unwrap_or(item.height_px) * self.k).max(0.);
        self.inline_count += 1;
        let ordinal = self.media.len() + self.inline_count;
        let kind = Attr(&item.kind);
        let id = self.ids.next();
        let image = self.ids.next();
        let link = self.ids.next();
        // Object presence affects the style tally. Encoding does not.
        if !self.styles.ready {
            return Some(String::new());
        }
        let (pw, ph) = svg_size(svg.as_bytes()).unwrap_or((width, height));
        let mut out = format!(
            r#"<Rectangle Self="{id}" ContentType="GraphicType" ItemTransform="1 0 0 1 0 0" AppliedObjectStyle="ObjectStyle/$ID/[None]" FillColor="Swatch/None" StrokeColor="Swatch/None" StrokeWeight="0" Name="{kind}">{}{ANCHOR} AnchorYoffset="{}" AnchorSpaceAbove="0"/><Image Self="{image}" ItemTransform="{} 0 0 {} 0 {}"><Properties><Contents><![CDATA["#,
            outline(width, height),
            N(-descent),
            N(width / pw),
            N(height / ph),
            N(-height)
        );
        STANDARD.encode_string(svg.as_bytes(), &mut out);
        write!(out,r#"]]></Contents><GraphicBounds Left="0" Top="0" Right="{}" Bottom="{}"/></Properties><Link Self="{link}" LinkResourceURI="file:Links/{kind}-{ordinal}.svg" StoredState="Embedded" LinkClassID="35906" LinkClientID="257" LinkResourceModified="false" ShowInUI="true" CanEmbed="true" CanUnembed="true" CanPackage="true" ImportPolicy="NoAutoImport" ExportPolicy="NoAutoExport"/></Image></Rectangle>"#,N(pw),N(ph)).expect("String writer");
        Some(out)
    }
}
