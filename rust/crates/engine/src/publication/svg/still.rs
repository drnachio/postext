//! A standalone illustration for publications that take an image in a
//! frame. The body is a viewport. Crop the bitmap once before adding
//! the controls. Keep the link outside the standalone SVG.
use super::{BoxAttrs, N, Xml, path};
use crate::{
    Brush, Document, Error, Path, Point, Rect, Result, Winding,
    publication::media::Asset,
    vdt::{Image, Video},
};
use std::fmt::Write;

pub(crate) fn still(doc: &Document, img: &Image, video: &Video, limit: usize) -> Result<String> {
    let b = img.bounds;
    let (width, height) = (N(b.width), N(b.height));
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{width}" height="{height}" viewBox="0 0 {width} {height}" overflow="hidden">"#
    );
    let alt = img.alternative(doc);
    if !alt.is_empty() {
        write!(svg, "<title>{}</title>", Xml(alt))?;
    }
    if img.file.is_some() && !img.absent(doc) {
        let poster = Asset::poster(doc, img)?;
        let dest = img.destination().translate(Point::new(-b.x, -b.y));
        write!(svg, r#"<image {} preserveAspectRatio="none" xlink:href=""#, BoxAttrs(dest))?;
        if poster.bytes.len().div_ceil(3).saturating_mul(4) > limit.saturating_sub(svg.len()) {
            return Err(Error::Limit("publication bytes"));
        }
        poster.append_url(&mut svg);
        svg.push_str("\"/>");
    } else {
        path(
            &mut svg,
            Path::Rect(Rect::new(0., 0., b.width, b.height)),
            Brush::Fill(Video::FALLBACK, Winding::NonZero),
        )?;
    }
    let draw = |svg: &mut String, shape: Path<'_>, brush: Brush| -> Result<()> {
        path(svg, shape, brush)?;
        if svg.len() > limit {
            return Err(Error::Limit("publication bytes"));
        }
        Ok(())
    };
    video.plates(|shape, brush, _| draw(&mut svg, shape, brush))?;
    if let Some(qr) = &video.qr {
        // Keep the joins between adjacent QR modules opaque in Word
        // and in hosts rendering this drawing at an arbitrary scale.
        svg.push_str(r#"<g shape-rendering="crispEdges">"#);
        qr.ink().paths(|shape, brush| draw(&mut svg, shape, brush))?;
        svg.push_str("</g>");
    }
    svg.push_str("</svg>");
    if svg.len() > limit {
        return Err(Error::Limit("publication bytes"));
    }
    Ok(svg)
}
