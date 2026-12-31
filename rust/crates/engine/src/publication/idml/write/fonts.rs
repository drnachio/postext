//! Resolve design names once per face. The font descriptor controls
//! redistribution independently of the face's OS/2 bits.
use super::{
    input::Run,
    markup::{Attr, part},
};
use crate::{Diagnostic, FontLibrary, publication::Companion};
use indexmap::IndexMap;
use std::{collections::HashMap, fmt::Write, sync::Arc};

#[derive(Clone, Debug)]
pub(super) struct Face {
    pub family: Arc<str>,
    pub style: Arc<str>,
    pub size: f64,
}
struct Details {
    ps: String,
    full: String,
    kind: &'static str,
}
type FaceKey = (Arc<str>, u16, bool);
type FontName = (Arc<str>, Arc<str>);
type Family = IndexMap<Arc<str>, Option<Details>>;

#[derive(Default)]
pub(super) struct Fonts<'a> {
    families: IndexMap<Arc<str>, Family>,
    cache: HashMap<Arc<str>, [Option<Face>; 4]>,
    names: HashMap<FaceKey, FontName>,
    pub library: Option<&'a FontLibrary>,
    pub collect: bool,
    pub files: IndexMap<String, Arc<[u8]>>,
    pub diagnostics: Vec<Diagnostic>,
}

pub(super) fn parse(font: &str) -> (&str, u16, bool, f64) {
    let mut weight = 400;
    let mut italic = false;
    let mut value = font;
    while !value.is_empty() {
        value = value.trim_start();
        let (token, rest) = value.split_at(value.find(char::is_whitespace).unwrap_or(value.len()));
        if let Some(size) =
            token.strip_suffix("px").and_then(|s| s.parse::<f64>().ok()).filter(|n| n.is_finite() && *n > 0.)
        {
            let family = rest.split(',').next().unwrap_or("").trim().trim_matches(['\'', '"']);
            return (if family.is_empty() { "Times" } else { family }, weight, italic, size);
        }
        match token {
            "italic" | "oblique" => italic = true,
            "bold" => weight = 700,
            s => {
                if let Ok(n) = s.parse::<u16>() {
                    weight = n
                }
            }
        }
        value = rest;
    }
    ("Times", 400, false, 16.)
}
fn style(weight: u16, italic: bool) -> Arc<str> {
    let s = match (u32::from(weight) + 50) / 100 {
        1 => "Thin",
        2 => "ExtraLight",
        3 => "Light",
        5 => "Medium",
        6 => "SemiBold",
        7 => "Bold",
        8 => "ExtraBold",
        9 => "Black",
        _ => "Regular",
    };
    if !italic {
        s.into()
    } else if s == "Regular" {
        "Italic".into()
    } else {
        format!("{s} Italic").into()
    }
}
fn names(face: &crate::FontFace) -> Option<(Arc<str>, Arc<str>, Details)> {
    use postext_shaping::ttf_parser::name_id;
    let font = face.open().ok()?;
    let read = |id| {
        font.names()
            .into_iter()
            .filter(|n| n.name_id == id)
            .filter_map(|n| n.to_string().map(|s| (n.language_id, s.trim().to_owned())))
            .filter(|(_, name)| !name.is_empty())
            .min_by_key(|(lang, _)| *lang != 0x0409)
            .map(|(_, v)| v)
    };
    let family = read(name_id::TYPOGRAPHIC_FAMILY).or_else(|| read(name_id::FAMILY))?;
    let style =
        read(name_id::TYPOGRAPHIC_SUBFAMILY).or_else(|| read(name_id::SUBFAMILY)).unwrap_or_else(|| "Regular".into());
    let ps = read(name_id::POST_SCRIPT_NAME).unwrap_or_default();
    let full = read(name_id::FULL_NAME).unwrap_or_default();
    let data = font.tables();
    let kind = if face.bytes().starts_with(b"OTTO") {
        "OpenTypeCFF"
    } else if data.gpos.is_some() || data.gsub.is_some() {
        "OpenTypeTT"
    } else {
        "TrueType"
    };
    Some((family.into(), style.into(), Details { ps, full, kind }))
}

impl Fonts<'_> {
    /// IDML selects an editable family and style. Report the coordinates
    /// that this name cannot express, once per requested face (#2761).
    fn named_style(&mut self, face: &crate::FontFace, family: &str, fallback: Arc<str>) -> Arc<str> {
        let (style, coordinates) = match crate::font::instances::nearest_named(face) {
            Some((name, at)) => (Arc::from(name), at),
            None => (fallback, Default::default()),
        };
        let mut missing = Vec::new();
        let mut labels = Vec::new();
        for (tag, &requested) in &face.descriptor().axes {
            let exported = coordinates.get(tag).copied();
            if exported.is_some_and(|n| (n - requested).abs() <= 1. / 65536.) {
                continue;
            }
            let tag = String::from_utf8_lossy(tag);
            labels.push(format!("{tag}={requested}"));
            missing.push(serde_json::json!({"tag":tag, "requested":requested, "exported":exported}));
        }
        if !missing.is_empty() {
            self.diagnostics.push(
                Diagnostic::warning(
                    "idml.font.instance",
                    format!("The IDML style {family} {style} cannot retain {}", labels.join(", ")),
                )
                .with("family", family)
                .with("style", style.as_ref())
                .with("axes", missing),
            );
        }
        style
    }

    pub fn face(&mut self, run: &Run) -> Face {
        let slot = usize::from(run.bold) * 2 + usize::from(run.italic);
        if let Some(result) = self.cache.get(&run.font_string).and_then(|r| r[slot].as_ref()) {
            return result.clone();
        }
        let (family, mut weight, italic, size) = parse(&run.font_string);
        if run.bold && weight < 600 {
            weight = 700
        }
        let italic = italic || run.italic;
        let key = (Arc::<str>::from(family), weight, italic);
        let (family, style) = if let Some(pair) = self.names.get(&key) {
            pair.clone()
        } else {
            let mut family = key.0.clone();
            let mut style = style(weight, italic);
            let mut details = None;
            if let Some(lib) = self.library
                && let Some(face) = lib.select(&family, weight, italic).and_then(|id| lib.get(id))
                && let Some((f, s, info)) = names(face)
            {
                family = f;
                // The names of a variable file are those of its ordinary instance.
                if !face.descriptor().axes.is_empty() {
                    style = self.named_style(face, &family, style);
                } else {
                    style = s;
                }
                if self.collect {
                    let rights = face.embedding();
                    let d = face.descriptor();
                    if !d.redistributable || !rights.outlines || !rights.editable {
                        self.diagnostics.push(
                            Diagnostic::warning(
                                "idml.font.restricted",
                                format!("{family} {style} omitted from Document fonts because editable redistribution is unavailable"),
                            )
                            .with("family", d.family.as_ref()),
                        );
                    } else if face.bytes().starts_with(b"ttcf") {
                        self.diagnostics.push(Diagnostic::warning(
                            "idml.font.collection",
                            format!("{family} {style} is a collection member and needs a separate font file"),
                        ));
                    } else {
                        let ext = if info.kind == "OpenTypeCFF" { "otf" } else { "ttf" };
                        let file = if info.ps.is_empty() { format!("{family}-{style}") } else { info.ps.clone() };
                        let clean: String = file
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                            .collect();
                        let basename = if clean.is_empty() { "Font" } else { &clean };
                        let mut path = format!("Document fonts/{basename}.{ext}");
                        let mut i = 2usize;
                        while self.files.get(&path).is_some_and(|b| b != face.bytes()) {
                            path = format!("Document fonts/{basename}-{i}.{ext}");
                            i += 1;
                        }
                        self.files.entry(path).or_insert_with(|| face.bytes().clone());
                    }
                }
                details = Some(info);
            }
            let entry = self.families.entry(family.clone()).or_default().entry(style.clone()).or_default();
            if details.is_some() {
                *entry = details
            }
            self.names.insert(key, (family.clone(), style.clone()));
            (family, style)
        };
        let face = Face { family, style, size };
        self.cache.entry(run.font_string.clone()).or_default()[slot] = Some(face.clone());
        face
    }
    pub fn companions(&self) -> impl Iterator<Item = Companion> {
        self.files.iter().map(|(name, data)| Companion {
            name: name.clone(),
            mime: if name.ends_with(".otf") { "font/otf" } else { "font/ttf" },
            bytes: data.to_vec(),
        })
    }
    pub fn xml(&self) -> String {
        let mut out = part("Fonts");
        for (i, (family, styles)) in self.families.iter().enumerate() {
            let id = format!("di{:x}", i + 1);
            let family = Attr(family);
            write!(out, r#"<FontFamily Self="{id}" Name="{family}">"#).expect("String writer");
            for (name, details) in styles {
                let style = Attr(name);
                let (ps, status, kind, full) = if let Some(d) = details {
                    (if d.ps.is_empty() { "$ID/" } else { &d.ps }, "Installed", d.kind, d.full.as_str())
                } else {
                    ("$ID/", "NotAvailable", "OpenTypeTT", "")
                };
                write!(out,r#"<Font Self="{id}Fontn{family} {style}" FontFamily="{family}" Name="{family} {style}" PostScriptName="{}" Status="{status}" FontStyleName="{style}" FontType="{kind}" WritingScript="0" FullName="{}" FullNameNative="" FontStyleNameNative="" PlatformName="$ID/" Version=""/>"#,Attr(ps),Attr(full)).expect("String writer");
            }
            out.push_str("</FontFamily>");
        }
        out.push_str("</idPkg:Fonts>");
        out
    }
}
