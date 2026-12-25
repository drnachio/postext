//! Project files use compact media declarations. An editor or a Word
//! review consumes the corresponding nested resource. Preserve the raw
//! declaration on the document for saving and extension round trips.
use super::{Document, Resource, Value, json};
use crate::media::{ImageInfo, svg_size};
use std::borrow::Cow;

fn extension(path: &str) -> String {
    path.rsplit_once('.').map_or_else(String::new, |(_, ext)| ext.to_ascii_lowercase())
}

pub(super) fn bitmap(name: &str) -> Option<&'static str> {
    let (_, ext) = name.rsplit_once('.')?;
    if ext.eq_ignore_ascii_case("jpg") {
        return Some("jpeg");
    }
    ["png", "jpeg", "gif", "webp"].into_iter().find(|f| ext.eq_ignore_ascii_case(f))
}

pub(crate) fn video_format(file: &str) -> Option<&'static str> {
    let (_, ext) = file.rsplit_once('.')?;
    if ext.eq_ignore_ascii_case("m4v") {
        return Some("mp4");
    }
    ["mp4", "webm", "ogv", "mov"].into_iter().find(|f| ext.eq_ignore_ascii_case(f))
}
fn positive(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite() && *n > 0.)
}
fn dimension(n: f64) -> Value {
    if n.fract() == 0. && n >= 0. && n <= u32::MAX as f64 { (n as u32).into() } else { n.into() }
}
fn dimensions(doc: &Document, spec: &Value, file: &str, svg: bool) -> (Value, Value) {
    let w = positive(&spec["width"]);
    let h = positive(&spec["height"]);
    let read = || {
        let bytes = doc.file(file).ok()?;
        if svg {
            svg_size(&bytes)
        } else {
            let (w, h) = ImageInfo::read(&bytes)?.pixels?;
            Some((f64::from(w), f64::from(h)))
        }
    };
    let (a, b) = if w.is_none() || h.is_none() { read().unwrap_or_default() } else { (0., 0.) };
    (dimension(w.unwrap_or(a)), dimension(h.unwrap_or(b)))
}

impl Resource {
    /// Borrow the authored playback metadata without resolving either file.
    pub(crate) fn video_declaration(&self) -> Option<&Value> {
        let spec = self.metadata();
        (spec["kind"] == "video" || spec["file"].as_str().and_then(video_format).is_some()).then(|| &spec["video"])
    }

    pub(crate) fn has_video_poster(&self) -> bool {
        let spec = self.metadata();
        spec["video"]["poster"].is_object() || spec["poster"].as_str().and_then(bitmap).is_some()
    }
    /// Whether its declaration names the file of a picture.
    pub(crate) fn is_picture_file(&self) -> bool {
        let file = self.metadata()["file"].as_str().unwrap_or_default();
        extension(file) == "svg" || bitmap(file).is_some()
    }
    /// Resolve file-backed media to the editor's nested resource shape.
    /// Reads image headers through this edition only when the declaration
    /// lacks dimensions. Already expanded resources are borrowed. Missing
    /// files keep their identity for preflight and export diagnostics.
    /// The original declaration and any authored timestamps stay intact.
    pub fn editorial<'a>(&'a self, doc: &Document) -> Cow<'a, Value> {
        media_entry(self.metadata(), doc)
    }
}
pub(crate) fn media_entry<'a>(spec: &'a Value, doc: &Document) -> Cow<'a, Value> {
    let file = spec["file"].as_str().unwrap_or_default();
    let poster = spec["poster"].as_str().unwrap_or_default();
    if file.is_empty() && poster.is_empty() {
        return Cow::Borrowed(spec);
    }
    let svg = extension(file) == "svg";
    let movie = video_format(file);
    let kind = if movie.is_some() || spec["kind"] == "video" {
        "video"
    } else if svg {
        "svg"
    } else if bitmap(file).is_some() {
        "bitmap"
    } else {
        return Cow::Borrowed(spec);
    };
    let mut entry = spec.clone();
    let Some(fields) = entry.as_object_mut() else { return Cow::Borrowed(spec) };
    for key in
        ["file", "pdfFile", "printFile", "poster", "width", "height", "resolution", "fileResolution", "inlineFonts"]
    {
        fields.shift_remove(key);
    }
    entry["kind"] = kind.into();
    let mut data = spec[kind].as_object().cloned().map_or_else(|| json!({}), Value::Object);
    match kind {
        "video" => {
            let obj = data.as_object_mut().unwrap();
            obj.entry("source").or_insert_with(|| "file".into());
            if let Some(fmt) = movie {
                data["fileId"] = file.into();
                data["format"] = fmt.into();
            }
            if let Some(fmt) = bitmap(poster) {
                let (w, h) = dimensions(doc, spec, poster, false);
                data["poster"] = json!({"fileId":poster,"format":fmt,"width":w,"height":h});
            }
        }
        "svg" => {
            data["fileId"] = file.into();
            let (w, h) = dimensions(doc, spec, file, true);
            if positive(&w).is_some() && positive(&h).is_some() {
                data["width"] = w;
                data["height"] = h;
            }
            if let Some(master) = spec["pdfFile"].as_str()
                && matches!(extension(master).as_str(), "pdf" | "ai")
            {
                data["pdfFileId"] = master.into();
            }
            if spec["inlineFonts"] == false {
                data["inlineFonts"] = false.into();
            }
        }
        _ => {
            let (w, h) = dimensions(doc, spec, file, false);
            data["fileId"] = file.into();
            data["width"] = w;
            data["height"] = h;
            data["format"] = bitmap(file).unwrap().into();
            for key in ["resolution", "fileResolution"] {
                if positive(&spec[key]).is_some() {
                    data[key] = spec[key].clone();
                }
            }
            if let Some(print) = spec["printFile"].as_str() {
                let format = match extension(print).as_str() {
                    "tiff" | "tif" => Some("tiff"),
                    "psd" => Some("psd"),
                    _ => None,
                };
                if let Some(fmt) = format {
                    data["printFileId"] = print.into();
                    data["printFormat"] = fmt.into();
                }
            }
        }
    }
    entry[kind] = data;
    Cow::Owned(entry)
}

/// Write the whole numbers of a manifest without decimals: `171`, not `171.0`.
pub(crate) fn whole_numbers(value: &mut Value) {
    match value {
        Value::Number(number) => {
            // Up to here every whole number has a binary form of its own.
            let whole = number.as_f64().filter(|n| number.is_f64() && n.fract() == 0. && n.abs() < 9e15);
            if let Some(n) = whole {
                *number = (n as i64).into();
            }
        }
        Value::Array(list) => list.iter_mut().for_each(whole_numbers),
        Value::Object(fields) => fields.values_mut().for_each(whole_numbers),
        _ => (),
    }
}
