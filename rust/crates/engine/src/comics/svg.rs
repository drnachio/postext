//! Inline and standalone SVG panel pictures. No graphics device or I/O.
use super::{BorderStyle, PanelBox, PlacedPicture};
use crate::{Color, Error, Point, Rect, Result, xml::Xml};
use std::{
    borrow::Cow,
    fmt::{self, Write},
};

/// Destination of a panel picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SvgTarget {
    /// An inline SVG occupying its containing block.
    #[default]
    Embedded,
    /// An independent XML document. A width override preserves aspect.
    Standalone {
        /// Output width in pixels, defaulting to the panel's own width.
        width: Option<f64>,
    },
}

/// Options for an SVG panel in HTML or a reflowable publication.
#[derive(Clone, Copy, Debug)]
pub struct PanelSvg<'a> {
    /// Unique clip identifier in the enclosing document.
    pub clip_id: &'a str,
    /// A named image when present. An empty label marks a decorative graphic.
    pub label: Option<&'a str>,
    /// Optional class on the outer SVG element.
    pub class: Option<&'a str>,
    /// Inline or standalone representation.
    pub target: SvgTarget,
    /// Include the frame's border, enabled by default.
    pub border: bool,
    /// Include foreground art, enabled by default.
    pub overlay: bool,
}
impl<'a> PanelSvg<'a> {
    /// Inline, decorative picture, including the border and foreground.
    pub fn new(clip_id: &'a str) -> Self {
        Self { clip_id, label: None, class: None, target: SvgTarget::Embedded, border: true, overlay: true }
    }
}

/// Publisher-supplied image reference. No file or URL is opened.
#[derive(Clone, Debug)]
pub struct SvgImage<'a> {
    /// Publisher-controlled relative path, HTTP(S) URL or base64 raster data URL.
    pub href: Cow<'a, str>,
    /// Optional opacity in the closed interval from zero to one.
    pub opacity: Option<f64>,
}
impl<'a> SvgImage<'a> {
    /// Create a link with no additional style.
    pub fn new(href: impl Into<Cow<'a, str>>) -> Self {
        Self { href: href.into(), opacity: None }
    }
}

fn valid_link(url: &str) -> bool {
    if url.trim() != url || url.contains(|c: char| c.is_control() || c == '\\') {
        return false;
    }
    let prefix = url.split(['/', '?', '#']).next().unwrap_or_default();
    if let Some((scheme, _)) = prefix.split_once(':') {
        return scheme.eq_ignore_ascii_case("https")
            || scheme.eq_ignore_ascii_case("http")
            || matches!(
                url.split_once(','),
                Some((
                    "data:image/png;base64"
                        | "data:image/jpeg;base64"
                        | "data:image/gif;base64"
                        | "data:image/webp;base64"
                        | "data:image/avif;base64",
                    _
                ))
            );
    }
    true
}

// Round ties toward positive infinity, including negative page positions.
// A value rounded to zero must never become "-0" in a path or attribute.
#[derive(Clone, Copy)]
struct N(f64);
impl fmt::Display for N {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        digits::<1000>(self.0, f)
    }
}

/// Lettering uses a separate two-place exchange precision.
pub(super) struct Hundredths(pub f64);
impl fmt::Display for Hundredths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        digits::<100>(self.0, f)
    }
}

fn digits<const SCALE: u16>(value: f64, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let v = value * f64::from(SCALE);
    let lower = v.floor();
    let n = if v - lower >= 0.5 { lower + 1. } else { lower };
    // Emit those digits once, without an extra floating-point
    // division and a general shortest-decimal conversion per vertex.
    if n == 0. {
        return f.write_str("0");
    }
    if !n.is_finite() || n.abs() >= 1e15 {
        return write!(f, "{}", n / f64::from(SCALE));
    }
    let scaled = n.abs() as u64;
    let mut whole = scaled / u64::from(SCALE);
    let mut fraction = (scaled % u64::from(SCALE)) as u16;
    let mut buf = [0u8; 18];
    let mut start = 14;
    loop {
        start -= 1;
        buf[start] = b'0' + (whole % 10) as u8;
        whole /= 10;
        if whole == 0 {
            break;
        }
    }
    if n < 0. {
        start -= 1;
        buf[start] = b'-';
    }
    let mut end = 14;
    if fraction != 0 {
        buf[14] = b'.';
        end = 15;
        let mut divisor = SCALE / 10;
        while fraction != 0 {
            buf[end] = b'0' + (fraction / divisor) as u8;
            fraction %= divisor;
            end += 1;
            divisor /= 10;
        }
    }
    f.write_str(std::str::from_utf8(&buf[start..end]).map_err(|_| fmt::Error)?)
}

fn polygon(points: &[Point]) -> String {
    let mut out = String::with_capacity(points.len() * 16 + 1);
    let mut op = 'M';
    for p in points {
        write!(out, "{op}{} {}", N(p.x), N(p.y)).unwrap();
        op = 'L';
    }
    if !out.is_empty() {
        out.push('Z');
    }
    out
}

fn box_attrs(out: &mut String, b: Rect) {
    write!(out, r#"x="{}" y="{}" width="{}" height="{}""#, N(b.x), N(b.y), N(b.width), N(b.height)).unwrap();
}

fn image(out: &mut String, art: &PlacedPicture, url: &SvgImage<'_>, standalone: bool) -> Result<()> {
    if !valid_link(&url.href) {
        return Err(Error::Layout("invalid SVG image reference".into()));
    }
    let b = art.placement.bounds;
    let prefix = if standalone { "xlink:" } else { "" };
    write!(out, r#"<image {prefix}href="{}" "#, Xml(&url.href)).unwrap();
    box_attrs(out, b);
    out.push_str(r#" preserveAspectRatio="none""#);
    if art.placement.mirrored {
        write!(out, r#" transform="translate({} 0) scale(-1 1)""#, N(2. * b.x + b.width)).unwrap();
    }
    if let Some(opacity) = url.opacity {
        if !(0. ..=1.).contains(&opacity) {
            return Err(Error::Layout("invalid SVG image opacity".into()));
        }
        write!(out, r#" style="opacity:{opacity}""#).unwrap();
    }
    out.push_str("/>");
    Ok(())
}

impl PanelBox {
    /// SVG shape in page coordinates. Retains circular arcs for rounded corners.
    pub fn path_data(&self) -> String {
        let radius = self.radius;
        if radius <= 0. {
            return polygon(&self.polygon);
        }
        let b = self.bounds;
        let (x, y, w, h) = (N(b.x), N(b.y), N(b.right()), N(b.bottom()));
        let (x0, y0, x1, y1) = (N(b.x + radius), N(b.y + radius), N(b.right() - radius), N(b.bottom() - radius));
        let r = N(radius);
        format!(
            "M{x0} {y}H{x1}A{r} {r} 0 0 1 {w} {y0}V{y1}A{r} {r} 0 0 1 {x1} {h}H{x0}A{r} {r} 0 0 1 {x} {y1}V{y0}A{r} {r} 0 0 1 {x0} {y}Z"
        )
    }

    /// SVG stroke data, empty for an unpainted edge. The script starts at
    /// the specified absolute UTF-16 position.
    pub fn border_data(&self, script_start: usize) -> Result<String> {
        match self.border_style {
            BorderStyle::None => Ok(String::new()),
            _ if self.border_width <= 0. => Ok(String::new()),
            BorderStyle::Solid => Ok(self.path_data()),
            BorderStyle::Rough => Ok(polygon(&self.rough_border(script_start)?)),
        }
    }

    /// Generate one SVG picture. The caller supplies links exclusively
    /// from trusted publication resources. A missing main image produces
    /// a placeholder. Missing foreground art is omitted. Pass the absolute
    /// UTF-16 start of the script to reproduce rough borders.
    pub fn svg<'a>(
        &self,
        script_start: usize,
        options: PanelSvg<'_>,
        mut resolve: impl FnMut(&PlacedPicture) -> Option<SvgImage<'a>>,
    ) -> Result<String> {
        let clip = options.clip_id;
        if clip.is_empty() || !clip.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')) {
            return Err(Error::Layout("invalid comic clip identifier".into()));
        }
        let b = self.bounds;
        if !b.is_valid()
            || !self.radius.is_finite()
            || !self.border_width.is_finite()
            || self.polygon.iter().any(|p| !p.x.is_finite() || !p.y.is_finite())
        {
            return Err(Error::Layout("invalid SVG panel coordinates".into()));
        }
        let link = self.art.as_ref().and_then(&mut resolve).filter(|s| !s.href.is_empty());
        let pop = self.overlay.as_ref().filter(|_| options.overlay).and_then(resolve).filter(|s| !s.href.is_empty());
        let mut out = String::with_capacity(896);
        out.push_str("<svg");
        let (width, height) = match options.target {
            SvgTarget::Embedded => (b.width, b.height),
            SvgTarget::Standalone { width } => {
                out.push_str(r#" xmlns="http://www.w3.org/2000/svg""#);
                if link.is_some() || pop.is_some() {
                    out.push_str(r#" xmlns:xlink="http://www.w3.org/1999/xlink""#);
                }
                let w = width.unwrap_or(b.width);
                let h = if b.width > 0. { w * b.height / b.width } else { b.height };
                if !w.is_finite() || w < 0. || !h.is_finite() {
                    return Err(Error::Layout("invalid SVG panel size".into()));
                }
                (w, h)
            }
        };
        let standalone = options.target != SvgTarget::Embedded;
        if let Some(class) = options.class.filter(|s| !s.is_empty()) {
            write!(out, r#" class="{}""#, Xml(class)).unwrap();
        }
        write!(
            out,
            r#" width="{}" height="{}" viewBox="{} {} {} {}""#,
            N(width),
            N(height),
            N(b.x),
            N(b.y),
            N(b.width),
            N(b.height)
        )
        .unwrap();
        if let Some(label) = options.label.filter(|s| !s.is_empty()) {
            write!(out, r#" role="img" aria-label="{}""#, Xml(label)).unwrap();
        } else {
            out.push_str(r#" aria-hidden="true""#);
        }
        if !standalone {
            out.push_str(
                r#" focusable="false" style="position:absolute;left:0;top:0;width:100%;height:100%;overflow:visible;""#,
            );
        }
        let outline = self.path_data();
        write!(out, r#"><defs><clipPath id="{clip}"><path d="{outline}"/></clipPath></defs>"#).unwrap();
        if self.background.is_some() || self.art.is_some() {
            write!(out, r#"<g clip-path="url(#{clip})">"#).unwrap();
            if let Some(fill) = &self.background {
                if Color::from_hex(fill).is_none() {
                    return Err(Error::Layout("invalid SVG panel fill".into()));
                }
                out.push_str("<rect ");
                box_attrs(&mut out, b);
                write!(out, r#" fill="{fill}"/>"#).unwrap();
            }
            if let Some(art) = &self.art {
                if let Some(href) = link {
                    image(&mut out, art, &href, standalone)?;
                } else {
                    out.push_str("<rect ");
                    box_attrs(&mut out, b);
                    out.push_str(r##" fill="#a0a0a0" fill-opacity="0.15"/>"##);
                }
            }
            out.push_str("</g>");
        }
        if options.border && self.border_style != BorderStyle::None && self.border_width > 0. {
            let path = if self.border_style == BorderStyle::Solid { outline } else { self.border_data(script_start)? };
            if !path.is_empty() {
                if Color::from_hex(&self.border_color).is_none() {
                    return Err(Error::Layout("invalid SVG panel stroke".into()));
                }
                write!(
                    out,
                    r#"<path d="{path}" fill="none" stroke="{}" stroke-width="{}" stroke-linejoin="round"/>"#,
                    self.border_color,
                    N(self.border_width)
                )
                .unwrap();
            }
        }
        if let (Some(art), Some(href)) = (&self.overlay, pop) {
            image(&mut out, art, &href, standalone)?;
        }
        out.push_str("</svg>");
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::N;

    #[test]
    fn exact_digits_survive_small_large_and_negative_coordinates() {
        for base in [0., 1., 97., 9999., 99_999_999_999.] {
            for thousandths in 0..1000 {
                for sign in [1., -1.] {
                    let scaled = (base * 1000. + f64::from(thousandths)) * sign;
                    let v = scaled / 1000.;
                    let expected = if scaled == 0. { "0".to_owned() } else { v.to_string() };
                    assert_eq!(N(v).to_string(), expected);
                }
            }
        }
        assert_eq!(N(1e14).to_string(), "100000000000000");
    }
}
