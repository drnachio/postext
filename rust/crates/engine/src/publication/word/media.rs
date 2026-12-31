//! Share parts between inline pictures and page anchors. The index is
//! local to a single OPC package and never holds a remote URL.
use super::{Diagnostic, Document, Error, Result, Snapshot, Writer, Xml};
#[cfg(feature = "raster")]
use crate::FontLibrary;
use crate::{Rect, publication::media::Asset, vdt::Image};
use std::{collections::BTreeMap, fmt::Write, sync::Arc};

#[derive(Default)]
pub(super) struct Catalog {
    pub parts: Vec<Part>,
    by_content: BTreeMap<(&'static str, Arc<[u8]>), usize>,
    bytes: usize,
    #[cfg(feature = "raster")]
    drafts: Vec<Draft>,
    #[cfg(feature = "raster")]
    drawn: BTreeMap<Drawing, Vec<Drawn>>,
}

/// The bytes of a drawing and the size of its preview.
#[cfg(feature = "raster")]
type Drawing = (Arc<[u8]>, (u32, u32));

/// A drawing whose pixels wait for the end of the text.
#[cfg(feature = "raster")]
struct Draft {
    part: usize,
    source: Arc<[u8]>,
    tree: Box<resvg::usvg::Tree>,
    pixels: (u32, u32),
}

/// The words of a drawing depend on the faces of its book.
#[cfg(feature = "raster")]
struct Drawn {
    faces: Option<(FontLibrary, String)>,
    part: usize,
}

/// The preview of a vector picture.
enum Preview {
    Png(Arc<[u8]>),
    #[cfg(feature = "raster")]
    Draft(Box<resvg::usvg::Tree>, (u32, u32)),
}

pub(super) struct Part {
    pub ext: &'static str,
    pub mime: &'static str,
    pub data: Arc<[u8]>,
    /// Part number for the bytes. A late preview may equal an image
    /// already written into the story under a different relationship.
    pub target: usize,
}

impl Catalog {
    fn add(&mut self, data: Arc<[u8]>, mime: &'static str, limit: usize) -> Result<usize> {
        let ext = match mime {
            "image/png" => "png",
            "image/jpeg" => "jpeg",
            "image/gif" => "gif",
            "image/svg+xml" => "svg",
            _ => return Err(Error::Unsupported("Word picture type".into())),
        };
        let key = (mime, data);
        if let Some(&n) = self.by_content.get(&key) {
            return Ok(n);
        }
        let bytes =
            self.bytes.checked_add(key.1.len()).filter(|n| *n <= limit).ok_or(Error::Limit("Word picture parts"))?;
        self.bytes = bytes;
        let n = self.parts.len() + 1;
        self.parts.push(Part { ext, mime, data: key.1.clone(), target: n });
        self.by_content.insert(key, n);
        Ok(n)
    }

    /// Reserve the part of a drawing. The same drawing at the same size,
    /// with the same faces, has one part.
    #[cfg(feature = "raster")]
    fn draft(
        &mut self,
        svg: Arc<[u8]>,
        (tree, pixels): (Box<resvg::usvg::Tree>, (u32, u32)),
        faces: Option<(&FontLibrary, &str)>,
    ) -> usize {
        let known = self.drawn.entry((svg.clone(), pixels)).or_default();
        let same = |d: &&Drawn| match (&d.faces, faces) {
            (Some((a, body)), Some((b, name))) => a.same_faces(b) && body == name,
            (None, None) => true,
            _ => false,
        };
        if let Some(d) = known.iter().find(same) {
            return d.part;
        }
        let part = self.parts.len() + 1;
        self.parts.push(Part { ext: "png", mime: "image/png", data: Arc::default(), target: part });
        known.push(Drawn { faces: faces.map(|(f, body)| (f.clone(), body.to_owned())), part });
        self.drafts.push(Draft { part, tree, pixels, source: svg });
        part
    }

    #[cfg(feature = "raster")]
    pub(super) fn previews(&self) -> impl Iterator<Item = (&[u8], u32, u32)> {
        self.drafts.iter().map(|d| (&*d.source, d.pixels.0, d.pixels.1))
    }

    #[cfg(feature = "raster")]
    pub(super) fn supply(&mut self, index: usize, png: &[u8], limit: usize, max_pixels: u64) -> Result<()> {
        let draft = self.drafts.get(index).ok_or_else(|| Error::Configuration("unknown Word preview".into()))?;
        let part = &mut self.parts[draft.part - 1];
        if !part.data.is_empty() || !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(Error::Configuration("expected one PNG per Word preview".into()));
        }
        if png.len() > limit {
            return Err(Error::Limit("Word picture parts"));
        }
        crate::publication::raster::codec::decode(png, max_pixels)?;
        self.rendered(draft.part, png.into(), limit)
    }

    #[cfg(feature = "raster")]
    fn rendered(&mut self, n: usize, data: Arc<[u8]>, limit: usize) -> Result<()> {
        let key = ("image/png", data);
        let part = &mut self.parts[n - 1];
        if let Some(((.., bytes), &target)) = self.by_content.get_key_value(&key) {
            part.target = target;
            part.data = bytes.clone();
        } else {
            self.bytes = self
                .bytes
                .checked_add(key.1.len())
                .filter(|v| *v <= limit)
                .ok_or(Error::Limit("Word picture parts"))?;
            part.data = key.1.clone();
            self.by_content.insert(key, n);
        }
        Ok(())
    }

    /// Draw and compress what waits, a few large pictures at a time.
    #[cfg(feature = "raster")]
    pub fn settle(&mut self, pixels: u64, limit: usize, cancel: &crate::CancellationToken) -> Result<()> {
        use crate::{parallel, publication::raster::codec};
        /// Pixels in memory at the same time, unless one picture has more.
        const TOGETHER: u64 = 64 << 20;
        self.drawn.clear();
        let mut drafts = std::mem::take(&mut self.drafts);
        drafts.retain(|d| self.parts[d.part - 1].data.is_empty());
        let mut rest = &drafts[..];
        while !rest.is_empty() {
            cancel.check()?;
            let mut sum = 0;
            let size = |d: &Draft| u64::from(d.pixels.0) * u64::from(d.pixels.1);
            let fit = rest.iter().take_while(|d| {
                sum += size(d);
                sum <= TOGETHER
            });
            let (now, later) = rest.split_at(fit.count().max(1));
            rest = later;
            let made = parallel::map(
                now,
                parallel::workers(),
                || (),
                |(), d| -> Result<Vec<u8>> {
                    cancel.check()?;
                    let bitmap = codec::render_svg(&d.tree, d.pixels.0, d.pixels.1, pixels)?;
                    bitmap.encode_png().map_err(|e| Error::Export(e.to_string()))
                },
            );
            for (d, png) in now.iter().zip(made) {
                self.rendered(d.part, png?.into(), limit)?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(super) struct Picture {
    bitmap: usize,
    vector: Option<usize>,
}

/// Rasterize in the same coordinate system as the image on the page.
/// Run the shared pixel guard before reserving the target buffer.
#[cfg(feature = "raster")]
fn fallback(
    doc: &Document,
    image: &Image,
    svg: &[u8],
    view: Option<&Snapshot>,
    faces: Option<(&FontLibrary, &str)>,
    dpi: f64,
    limit: u64,
) -> Result<Preview> {
    use crate::publication::raster::{codec, poster};
    // A crop shows a part of the picture at the size of the image.
    let mut size = image.bounds;
    if let Some(c) = image.crop.filter(|c| image.video.is_none() && c.width > 0. && c.height > 0.) {
        (size.width, size.height) = (size.width / c.width, size.height / c.height);
    }
    // At most one of these paths decodes bytes. An authored SVG still
    // uses the restricted SVG reader and its original aspect ratio.
    let tree = if image.video.is_none() { Some(codec::read_svg(faces, svg, limit)?) } else { None };
    let (w, h) = if view.is_some() {
        let w = (size.width * 600. / dpi).ceil().max(1.);
        let h = tree
            .as_ref()
            .map_or_else(
                || w * size.height / size.width,
                |t| w * f64::from(t.size().height()) / f64::from(t.size().width()),
            )
            .round()
            .max(1.);
        let scale = (w.max(h) / 6000.).max(1.);
        (w / scale, h / scale)
    } else {
        (size.width * 300. / dpi, size.height * 300. / dpi)
    };
    let pixels = (w.round().max(1.) as u32, h.round().max(1.) as u32);
    if let Some(tree) = tree {
        codec::guard(pixels.0, pixels.1, limit)?;
        return Ok(Preview::Draft(Box::new(tree), pixels));
    }
    let video = image.video.as_ref().expect("a drawing or a video");
    let bitmap = poster(doc, image, video, pixels, limit)?;
    Ok(Preview::Png(bitmap.encode_png().map_err(|e| Error::Export(e.to_string()))?.into()))
}

impl Writer<'_> {
    /// A picture of one colour. Stretched, it is a box.
    pub(super) fn solid(&mut self, c: crate::Color) -> Result<usize> {
        let data = crate::cover::shape::png(8, 8, &[c.r, c.g, c.b, 255].repeat(64));
        self.media.add(data.into(), "image/png", self.options.max_bytes)
    }

    pub(super) fn picture(
        &mut self,
        doc: &Document,
        view: Option<&Snapshot>,
        image: &Image,
        dpi: f64,
        page: Option<usize>,
    ) -> Result<Option<Picture>> {
        let label = image.file.as_deref().unwrap_or(&image.id);
        let mut hosted;
        let image = if let Some(path) = self.editor.and_then(|editor| editor.files.get(label)) {
            hosted = image.clone();
            hosted.file = Some(path.clone());
            &hosted
        } else {
            image
        };
        let mut warn = |fixed_code, flow_code, reason: &str| {
            let code = if self.fixed { fixed_code } else { flow_code };
            let mut warning = Diagnostic::warning(code, format!("Picture {label}: {reason}"));
            warning.page = page;
            self.warnings.push(warning);
        };
        if image.absent(doc) {
            warn("picture-missing", "pictureMissing", "resource not available");
            return Ok(None);
        }
        let source = match Asset::artwork(doc, image, self.styles.figure_ink(), self.options.max_bytes) {
            Ok(asset) => asset,
            Err(Error::Unsupported(_)) => {
                warn("picture-format", "pictureFormat", "unsupported image format");
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        if !self.fixed
            && image.video.is_none()
            && let Some(resource) = doc.resource(&image.id)
        {
            let metadata = resource.editorial(doc);
            let bitmap = metadata.get("bitmap").or_else(|| metadata["video"].get("poster"));
            if let Some(bitmap) = bitmap {
                if source.mime == "image/svg+xml" {
                    warn("picture-format", "pictureFormat", "expected a bitmap, received SVG");
                    return Ok(None);
                }
                if let Some(declared) = bitmap["format"].as_str() {
                    let actual = source.mime.strip_prefix("image/").unwrap_or(source.mime);
                    let name = declared.to_ascii_lowercase();
                    let name = name.strip_prefix("image/").unwrap_or(&name);
                    if name != actual && !(actual == "jpeg" && name == "jpg") {
                        warn(
                            "picture-format",
                            "pictureFormat",
                            &format!("declared {declared}, using {actual} from the file"),
                        );
                    }
                }
            }
        }
        let max = self.options.max_bytes;
        match source.mime {
            "image/png" | "image/jpeg" | "image/gif" => {
                let bitmap = self.media.add(source.bytes, source.mime, max)?;
                Ok(Some(Picture { bitmap, vector: None }))
            }
            "image/svg+xml" => {
                if let Err(e) = source.check_standalone() {
                    warn("picture-format", "pictureFormat", &e.to_string());
                    return Ok(None);
                }
                // A flow has no pages, but its pictures can have letters.
                #[cfg(feature = "raster")]
                let faces = view
                    .map(|v| (v.fonts(), &*v.styles().body.text.family))
                    .or_else(|| Some((self.faces.as_ref()?, &*self.styles.body.text.family)));
                #[cfg(feature = "raster")]
                let vector;
                #[cfg(feature = "raster")]
                let preview = if self.editor.is_some() && image.video.is_some() && image.file.is_none() {
                    // Without a poster the whole picture is a drawing.
                    // Give hosts the same optional preview as any SVG.
                    vector = Image { video: None, ..image.clone() };
                    &vector
                } else {
                    image
                };
                #[cfg(feature = "raster")]
                let png = match fallback(doc, preview, &source.bytes, view, faces, dpi, self.options.max_pixels) {
                    Ok(png) => Some(png),
                    Err(e @ Error::Limit(_)) => return Err(e),
                    Err(e) => {
                        warn("svg-raster-failed", "svgWithoutFallback", &e.to_string());
                        None
                    }
                };
                #[cfg(not(feature = "raster"))]
                let png: Option<Preview> = {
                    let _ = (view, dpi, &self.faces);
                    warn("svg-no-fallback", "svgWithoutFallback", "PNG preview requires the raster feature");
                    None
                };
                #[cfg(feature = "raster")]
                let svg = source.bytes.clone();
                let part = |media: &mut Catalog, png| match png {
                    Preview::Png(png) => media.add(png, "image/png", max),
                    #[cfg(feature = "raster")]
                    Preview::Draft(tree, pixels) => Ok(media.draft(svg, (tree, pixels), faces)),
                };
                if self.fixed || image.video.is_some() {
                    use base64::{Engine as _, engine::general_purpose::STANDARD};
                    // Preserve the SVG even in a vector-only build. The blank
                    // preview keeps the package usable by pre-SVG readers.
                    let vector = Some(self.media.add(source.bytes, source.mime, max)?);
                    const CLEAR: &str =
                        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVR42mNgAAIAAAUAAen63NgAAAAASUVORK5CYII=";
                    let clear = || Preview::Png(STANDARD.decode(CLEAR).expect("built-in fallback PNG").into());
                    let bitmap = part(&mut self.media, png.unwrap_or_else(clear))?;
                    Ok(Some(Picture { bitmap, vector }))
                } else if let Some(png) = png {
                    let bitmap = part(&mut self.media, png)?;
                    let vector = Some(self.media.add(source.bytes, source.mime, max)?);
                    Ok(Some(Picture { bitmap, vector }))
                } else {
                    Ok(None)
                }
            }
            _ => {
                warn("picture-format", "pictureFormat", "unsupported Word image format");
                Ok(None)
            }
        }
    }
}

/// Placement belongs to the individual drawing. Reusing an image
/// part does not share its rotation or crop with another occurrence.
#[derive(Default)]
pub(super) struct PictureFrame {
    pub size: (i64, i64),
    pub crop: Option<Rect>,
    pub turn: f64,
}

impl Picture {
    /// Write the graphic data. The caller owns the inline or anchored
    /// drawing and the matching closing graphicData tag.
    pub(super) fn graphic(
        self,
        xml: &mut String,
        id: usize,
        name: &str,
        alt: Option<&str>,
        frame: PictureFrame,
    ) -> Result<()> {
        let PictureFrame { size: (w, h), crop, turn } = frame;
        write!(
            xml,
            r#"<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{id}" name="{}""#,
            Xml(name)
        )?;
        if let Some(alt) = alt {
            if !alt.is_empty() {
                write!(xml, r#" descr="{}""#, Xml(alt))?;
            }
            xml.push_str(r#"/><pic:cNvPicPr><a:picLocks noChangeAspect="1"/></pic:cNvPicPr>"#);
        } else {
            xml.push_str("/><pic:cNvPicPr/>");
        }
        write!(xml, r#"</pic:nvPicPr><pic:blipFill><a:blip r:embed="rIdImg{}">"#, self.bitmap)?;
        if let Some(vector) = self.vector {
            write!(
                xml,
                r#"<a:extLst><a:ext uri="{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}"><asvg:svgBlip r:embed="rIdImg{vector}"/></a:ext></a:extLst>"#
            )?;
        }
        xml.push_str("</a:blip>");
        if let Some(r) = crop {
            let pct = |v: f64| (v * 100_000.).round() as i64;
            write!(
                xml,
                r#"<a:srcRect l="{}" t="{}" r="{}" b="{}"/>"#,
                pct(r.x),
                pct(r.y),
                pct(1. - r.right()),
                pct(1. - r.bottom())
            )?;
        }
        xml.push_str("<a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm");
        if turn.abs() > 1e-8 {
            write!(xml, r#" rot="{}""#, (turn * 60000.).round() as i64)?;
        }
        write!(
            xml,
            r#"><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#
        )?;
        Ok(())
    }
}
