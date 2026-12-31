use super::{
    FigureFormat,
    document::Writer,
    metadata::{first, list, s, scalar},
    xml::{escape, group, node, tag, text},
};
use crate::{Block, Companion, Error, Result, publication::media::identify};
use serde_json::Value;
pub(super) fn media_type(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "tiff" | "tif" => "image/tiff",
        "psd" => "image/vnd.adobe.photoshop",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}
fn extension(bytes: &[u8], path: &str, spec: &Value) -> String {
    let mime = identify(bytes).unwrap_or_else(|| s(&spec["bitmap"]["format"]));
    let ext = if mime.is_empty() {
        path.rsplit_once('.').map_or("bin", |(_, e)| e)
    } else {
        mime.strip_prefix("image/").unwrap_or(mime)
    };
    normalized_extension(ext)
}
fn normalized_extension(ext: &str) -> String {
    let v = ext.strip_prefix("image/").unwrap_or(ext).to_ascii_lowercase();
    match v.as_str() {
        "jpeg" => "jpg".into(),
        "tiff" => "tif".into(),
        "svg+xml" => "svg".into(),
        s if s.is_empty() || s.len() > 12 || !s.bytes().all(|c| c.is_ascii_alphanumeric()) => "bin".into(),
        _ => v,
    }
}
impl Writer<'_> {
    #[cfg(feature = "raster")]
    fn convert_graphic(
        &self,
        raw: &[u8],
        svg: bool,
        dimensions: [Option<f64>; 2],
        plane: Option<(u32, u32)>,
        want: &str,
    ) -> Result<Option<Vec<u8>>> {
        use crate::{Format, publication::raster::codec};
        let image = if let Some((width, height)) = plane {
            if raw.len() != codec::guard(width, height, self.options.max_pixels)? {
                return Err(Error::Export("wrong RGBA length".into()));
            }
            crate::publication::raster::Bitmap { x: 0, y: 0, width, height, rgba: raw.to_vec() }
        } else if self.pictures.is_some() {
            return Ok(None);
        } else {
            match codec::illustration(raw, svg, dimensions, self.options.max_pixels) {
                Ok(image) => image,
                Err(e @ Error::Limit(_)) => return Err(e),
                Err(_) => return Ok(None),
            }
        };
        self.cancel.check()?;
        if want == "tif" {
            if image.rgba.len() / 4 * 3 + 180 > self.asset_budget {
                return Err(Error::Limit("publication bytes"));
            }
            Ok(Some(image.encode_tiff(300)?))
        } else {
            Ok(Some(image.encode(Format::Png, 90)?))
        }
    }
    #[cfg(not(feature = "raster"))]
    fn convert_graphic(
        &self,
        _raw: &[u8],
        _svg: bool,
        _dimensions: [Option<f64>; 2],
        plane: Option<(u32, u32)>,
        _want: &str,
    ) -> Result<Option<Vec<u8>>> {
        if plane.is_some() {
            return Err(Error::Export("host pixels require the raster feature".into()));
        }
        Ok(None)
    }

    fn graphic(&mut self, key: &str, id: &str, spec: &Value, alt: &str) -> Result<String> {
        let art = &spec["bitmap"];
        let mut path = spec["file"]
            .as_str()
            .or_else(|| art["fileId"].as_str())
            .or_else(|| spec["svg"]["fileId"].as_str())
            .unwrap_or("");
        let image = if let Some(pictures) = self.pictures {
            pictures.get(key).map(|p| (p.data.clone(), normalized_extension(&p.format), p.pixels))
        } else {
            let original = if self.settings.figure_format == FigureFormat::Tiff && art["printFormat"] == "tiff" {
                art["printFileId"].as_str().and_then(|p| self.book.document.file(p).ok().inspect(|_| path = p))
            } else {
                None
            };
            original.or_else(|| (!path.is_empty()).then(|| self.book.document.file(path).ok()).flatten()).map(|raw| {
                let ext = extension(&raw, path, spec);
                (raw, ext, None)
            })
        };
        let Some((raw, ext, plane)) = image else {
            self.warn(
                "figureMissing",
                format!("The file of the picture \"{key}\" is not in the book: the figure has no graphic"),
                Some(key),
            );
            self.warn("figureMissing", format!("The figure \"{key}\" has no file to name"), Some(key));
            return Ok(String::new());
        };
        let wanted = match self.settings.figure_format {
            FigureFormat::Original => None,
            FigureFormat::Png => Some("png"),
            FigureFormat::Tiff => Some("tif"),
        };
        if plane.is_some() && wanted.is_none() {
            return Err(Error::Export("a host raster requires an output format".into()));
        }
        let mut converted = None;
        let mut final_ext = ext.as_str();
        if let Some(want) = wanted.filter(|w| plane.is_some() || *w != ext) {
            let dimensions = ["width", "height"]
                .map(|k| art[k].as_f64().or_else(|| spec["svg"][k].as_f64()).or_else(|| spec[k].as_f64()));
            converted = self.convert_graphic(&raw, ext == "svg", dimensions, plane, want)?;
            if converted.is_some() {
                final_ext = want;
            } else {
                self.warn(
                    "figureFormatKept",
                    format!(
                        "The picture \"{key}\" could not be drawn as {}: it is kept as {}",
                        want.to_uppercase(),
                        ext.to_uppercase()
                    ),
                    Some(key),
                );
            }
        }
        let count = converted.as_ref().map_or(raw.len(), Vec::len);
        self.asset_budget = self.asset_budget.checked_sub(count).ok_or(Error::Limit("publication bytes"))?;
        let bytes = converted.unwrap_or_else(|| raw.to_vec());
        let ext = final_ext;
        let mime = media_type(ext);
        let (ty, sub) = mime.split_once('/').unwrap();
        let dir = self.settings.asset_dir.trim_end_matches('/');
        let path = if dir.is_empty() { format!("{id}.{ext}") } else { format!("{dir}/{id}.{ext}") };
        super::validate_path(&path)?;
        let xml = tag("graphic", &[("xlink:href", &path), ("mimetype", ty), ("mime-subtype", sub)], alt);
        self.assets.push(Companion { name: path, mime, bytes });
        self.asset_keys.push(key.into());
        Ok(xml)
    }
    fn cell(&mut self, cell: &Value, header: bool) -> Result<String> {
        let name = if cell["isHeader"].as_bool().unwrap_or(header) { "th" } else { "td" };
        let size = |k: &str| cell[k].as_u64().filter(|n| *n > 1).map(|n| n.to_string()).unwrap_or_default();
        let align = match s(&cell["align"]) {
            "start" | "left" => "left",
            "end" | "right" => "right",
            "center" => "center",
            "justify" => "justify",
            _ => "",
        };
        let valign = match s(&cell["verticalAlign"]) {
            v @ ("top" | "middle" | "bottom") => v,
            _ => "",
        };
        let body = self.snippet(if cell.is_string() { s(cell) } else { s(&cell["content"]) }, "<break/>")?;
        Ok(tag(
            name,
            &[("colspan", &size("colSpan")), ("rowspan", &size("rowSpan")), ("align", align), ("valign", valign)],
            body,
        ))
    }
    fn table(&mut self, model: &Value) -> Result<String> {
        let data = list(&model["rows"]);
        let heads = crate::layout::header_rows(model, data);
        let mut cols = 1;
        let mut head = String::new();
        let mut body = String::new();
        for (i, row) in data.iter().enumerate() {
            let mut cells = String::new();
            let mut n = 0u64;
            for cell in list(row).iter().filter(|c| c["hiddenBy"].is_null()) {
                n = n.saturating_add(cell["colSpan"].as_u64().unwrap_or(1));
                cells += &self.cell(cell, i < heads)?;
            }
            cols = cols.max(n);
            if i < heads {
                head += &node("tr", cells);
            } else {
                body += &node("tr", cells);
            }
            self.guard(head.len() + body.len())?;
        }
        let mut widths = String::new();
        let weights = list(&model["columnWidths"]);
        if weights.len() as u64 == cols && weights.iter().all(|x| x.as_f64().is_some_and(|x| x > 0.)) {
            let total = weights.iter().filter_map(Value::as_f64).sum::<f64>();
            for w in weights.iter().filter_map(Value::as_f64) {
                let value = (w / total * 1000.).round() / 10.;
                widths += &tag("col", &[("width", &format!("{value}%"))], "");
            }
        }
        if body.is_empty() {
            body = node("tr", node("td", ""));
        }
        Ok(tag(
            "table",
            &[("frame", "hsides"), ("rules", "groups")],
            group("colgroup", widths) + &group("thead", head) + &node("tbody", body),
        ))
    }
    pub fn resource(&mut self, key: &str, block: Option<&Block>) -> Result<String> {
        if self.placed.contains(key) {
            return Ok(String::new());
        }
        let doc = self.book.document;
        let model = block.and_then(|b| doc.block_resource(b));
        let Some(r) = model.as_deref().or_else(|| doc.resource(key).map(|r| r.metadata())) else {
            self.warn("resourceUnsupported", format!("Unknown resource \"{key}\""), Some(key));
            return Ok(String::new());
        };
        self.placed.insert(key.into());
        let id = self.ids.assign("res", key);
        let kind = s(&r["kind"]);
        let mut v = String::new();
        if !self.authoring
            && let Some(label) = self.book.outline.resources.get(key)
            && !label.caption.is_empty()
            && !label.number.is_empty()
        {
            let name = label.caption.strip_suffix(&*label.number).unwrap_or(&label.caption);
            v += &text("label", &format!("{} {}", name.trim(), label.number));
        }
        let alt = text("alt-text", first(r, &["altText", "alt"]).trim());
        // The formulas and notes of a caption are numbered after those under it.
        let words = |w: &mut Self| -> Result<String> {
            let place = super::references::Address::Resource(key, "caption");
            let caption = w.snippet_at(&scalar(&r["caption"]), " ", place)?;
            Ok(if caption.is_empty() { caption } else { node("caption", node("p", caption)) })
        };
        if kind == "table" || r["table"].is_object() {
            let table = self.table(&r["table"]["model"])?;
            let place = super::references::Address::Resource(key, "note");
            let foot = match r["note"].as_str().filter(|n| !n.is_empty()) {
                // A paragraph cannot hold a break, so each line is one.
                Some(note) => node("table-wrap-foot", node("p", self.snippet_at(note, "</p><p>", place)?)),
                None => String::new(),
            };
            v += &words(self)?;
            return Ok(tag("table-wrap", &[("id", &id)], v + &alt + &table + &foot));
        }
        let image = match kind {
            "bitmap" | "svg" | "image" => {
                let source = block.and_then(|b| doc.markdown_picture(b)).map_or(key, |p| p.id());
                self.graphic(source, &id, r, &alt)?
            }
            "video" if r["video"]["url"].is_string() => {
                tag("media", &[("xlink:href", s(&r["video"]["url"])), ("mimetype", "video")], &alt)
            }
            "diagram" | "score" => {
                self.warn(
                    "resourceUnsupported",
                    format!("The {kind} \"{key}\" is written as its source text: export it as a picture for a graphic"),
                    Some(key),
                );
                tag("preformat", &[("preformat-type", s(&r[kind]["format"]))], escape(s(&r[kind]["source"])))
            }
            "video" => String::new(),
            _ => {
                self.warn(
                    "resourceUnsupported",
                    format!("The resource \"{key}\" ({kind}) has no JATS form and is left out"),
                    Some(key),
                );
                return Ok(String::new());
            }
        };
        let place = super::references::Address::Resource(key, "note");
        let attrib = match r["note"].as_str().filter(|n| !n.is_empty() && !self.authoring) {
            Some(note) => node("attrib", self.snippet_at(note, "; ", place)?),
            None => String::new(),
        };
        v += &words(self)?;
        if image.is_empty() || image.starts_with("<preformat") {
            v += &alt;
        }
        v += &image;
        v += &attrib;
        Ok(tag("fig", &[("id", &id), ("fig-type", if kind == "video" { "video" } else { "" })], v))
    }
}
