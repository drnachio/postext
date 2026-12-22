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
    if img.file.is_some() {
        let poster = Asset::read(doc, img)?;
        if poster.mime == "image/svg+xml" {
            return Err(Error::Unsupported("expected a video poster bitmap".into()));
        }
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
    video.paint_controls(|shape, brush| {
        path(&mut svg, shape, brush)?;
        if svg.len() > limit {
            return Err(Error::Limit("publication bytes"));
        }
        Ok(())
    })?;
    svg.push_str("</svg>");
    if svg.len() > limit {
        return Err(Error::Limit("publication bytes"));
    }
    Ok(svg)
}
