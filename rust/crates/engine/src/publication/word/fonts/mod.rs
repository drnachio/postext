//! Resolve authorized, static TrueType faces without touching system fonts.
//! The plan owns the copies sent to Word, never mutable source data.
mod names;
mod sfnt;

use super::{Writer, Xml, map};
use crate::{CancellationToken, Diagnostic, Document, Error, FontFace, FontLibrary, Result, Styles};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Regular,
    Bold,
    Italic,
    BoldItalic,
}
impl Slot {
    fn style(self) -> &'static str {
        match self {
            Self::Regular => "Regular",
            Self::Bold => "Bold",
            Self::Italic => "Italic",
            Self::BoldItalic => "Bold Italic",
        }
    }
    fn code(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::BoldItalic => "boldItalic",
        }
    }
    fn bold(self) -> bool {
        matches!(self, Self::Bold | Self::BoldItalic)
    }
    fn italic(self) -> bool {
        matches!(self, Self::Italic | Self::BoldItalic)
    }
}

struct Embedded {
    source: FontFace,
    line_em: Option<f64>,
    extents: Option<(f64, f64)>,
    bytes: Vec<u8>,
    metadata: String,
}
struct Family {
    original: String,
    name: String,
    slots: BTreeMap<Slot, Embedded>,
}
#[derive(Default)]
pub(super) struct Plan {
    families: Vec<Family>,
    size: usize,
}
pub(super) struct Selection<'a> {
    pub name: &'a str,
    pub source: Option<&'a FontFace>,
    pub extents: Option<(f64, f64)>,
    pub bold: bool,
    pub italic: bool,
}

fn request(s: &str) -> &str {
    s.split('@').next().unwrap_or(s).trim().trim_matches(['\'', '"'])
}

fn used(settings: &Value, names: &mut BTreeSet<String>) {
    match settings {
        Value::Object(object) => {
            for (key, v) in object {
                if (key == "fontFamily" || key.ends_with("FontFamily"))
                    && let Some(s) = v.as_str()
                {
                    names.insert(request(s).to_lowercase());
                } else if v.is_object() || v.is_array() {
                    used(v, names);
                }
            }
        }
        Value::Array(values) => {
            for v in values {
                used(v, names);
            }
        }
        _ => (),
    }
}

fn placement(name: &str, face: &FontFace, registered: &BTreeSet<String>) -> (String, Slot) {
    let d = face.descriptor();
    let w = ((d.weight + 50) / 100).clamp(1, 9);
    let slot = match (w == 7, d.italic) {
        (false, false) => Slot::Regular,
        (true, false) => Slot::Bold,
        (false, true) => Slot::Italic,
        (true, true) => Slot::BoldItalic,
    };
    let suffix = match w {
        1 => "Thin",
        2 => "ExtraLight",
        3 => "Light",
        5 => "Medium",
        6 => "SemiBold",
        8 => "ExtraBold",
        9 => "Black",
        _ => return (names::family(name), slot),
    };
    let mut expanded = format!("{name} {suffix}");
    if registered.contains(&expanded.to_lowercase()) {
        expanded = format!("{name} {}", w * 100);
    }
    (names::family(&expanded), slot)
}

impl Plan {
    pub fn empty(&self) -> bool {
        self.families.is_empty()
    }

    pub fn select<'a>(&'a self, family: &'a str, weight: u16, italic: bool) -> Selection<'a> {
        let name = request(family);
        // Word has no name for an instance of a variable font.
        let fallback = Selection { name, source: None, extents: None, bold: weight >= 600, italic };
        let nearest = self
            .families
            .iter()
            .filter(|f| f.original.eq_ignore_ascii_case(name))
            .flat_map(|f| f.slots.iter().map(move |(&slot, v)| (f, slot, v.source.descriptor())))
            .min_by_key(|(_, _, d)| (d.italic != italic, d.weight.abs_diff(weight), d.weight < weight));
        let Some((family, slot, _)) = nearest else { return fallback };
        Selection {
            name: &family.name,
            source: Some(&family.slots[&slot].source),
            extents: family.slots[&slot].extents,
            bold: slot.bold(),
            italic: slot.italic() || italic,
        }
    }

    pub fn multiple(&self, name: &str, size: i64, twips: i64) -> Option<i64> {
        let family = self.families.iter().find(|f| f.name == name)?;
        let own = family.slots.first_key_value()?.1.line_em? * size as f64 * 10.;
        if own <= 0. || (twips as f64) < own {
            return None;
        }
        Some((240. * twips as f64 / own).round() as i64)
    }

    fn register(
        &mut self,
        original: &str,
        face: &FontFace,
        names: &BTreeSet<String>,
        limit: usize,
        log: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        let (family, slot) = placement(original, face, names);
        let found = self.families.iter().position(|f| f.name.eq_ignore_ascii_case(&family));
        if let Some(i) = found {
            let item = &self.families[i];
            if !item.original.eq_ignore_ascii_case(original) {
                return Err(Error::Configuration(format!("ambiguous embedded Word family {family}")));
            }
            if let Some(present) = item.slots.get(&slot) {
                if present.source.descriptor().index != face.descriptor().index
                    || present.source.bytes() != face.bytes()
                {
                    return Err(Error::Configuration(format!("conflicting Word faces for {family} {}", slot.style())));
                }
                return Ok(());
            }
        }
        let (bytes, metadata) = match sfnt::prepare(face, &family, slot, limit.saturating_sub(self.size)) {
            Ok(face) => face,
            Err(e @ Error::Limit(_)) => return Err(e),
            Err(e) => {
                let (code, message) = match &e {
                    Error::Unsupported(why) if why == "restricted" => {
                        ("docx.font.restricted", "outline embedding is restricted")
                    }
                    Error::Unsupported(why) if why == "preview-print" => {
                        ("docx.font.preview-print", "preview and print only, omitted from editable review")
                    }
                    Error::Unsupported(why) if why == "variable" => {
                        ("docx.font.variable", "no static instance of variable font")
                    }
                    Error::Unsupported(why) if why == "cff" => ("docx.font.cff", "Word requires TrueType outlines"),
                    _ => ("docx.font.merge-failed", "invalid or incomplete TrueType tables"),
                };
                log.push(Diagnostic::warning(code, format!("{original} {}: {message}", slot.style())));
                return Ok(());
            }
        };
        self.size += bytes.len();
        let i = found.unwrap_or_else(|| {
            let i = self.families.len();
            self.families.push(Family { original: original.to_owned(), name: family, slots: BTreeMap::new() });
            i
        });
        self.families[i].slots.insert(
            slot,
            Embedded {
                source: face.clone(),
                line_em: sfnt::line_em(face),
                extents: sfnt::extents(face),
                bytes,
                metadata,
            },
        );
        Ok(())
    }

    /// Build the font table and transfer each face to its package part.
    /// Use the ECMA-376 font key only on this authorized export copy.
    pub fn take_parts(
        &mut self,
        cancel: &CancellationToken,
        mut add: impl FnMut(usize, Vec<u8>) -> Result<()>,
    ) -> Result<String> {
        let mut xml = String::new();
        let mut index = 0;
        for family in &mut self.families {
            let meta = &family.slots.first_key_value().unwrap().1.metadata;
            write!(xml, r#"<w:font w:name="{}">{meta}"#, Xml(&family.name))?;
            for (&slot, entry) in &mut family.slots {
                cancel.check()?;
                index += 1;
                let mut bytes = std::mem::take(&mut entry.bytes);
                let key = map::guid(&format!("{}\0{}\0{}", family.name, slot.code(), map::hash_bytes(&bytes)));
                let id =
                    uuid::Uuid::parse_str(&key).map_err(|_| Error::Export("invalid Word font identifier".into()))?;
                for (n, b) in bytes.iter_mut().take(32).enumerate() {
                    *b ^= id.as_bytes()[15 - (n % 16)];
                }
                add(index, bytes)?;
                let tag = match slot {
                    Slot::Regular => "Regular",
                    Slot::Bold => "Bold",
                    Slot::Italic => "Italic",
                    Slot::BoldItalic => "BoldItalic",
                };
                write!(xml, r#"<w:embed{tag} r:id="rId{index}" w:fontKey="{key}"/>"#)?;
            }
            xml.push_str("</w:font>");
        }
        Ok(xml)
    }
}

impl Writer<'_> {
    pub(super) fn plan_fonts<'s>(
        &mut self,
        doc: &Document,
        styles: impl IntoIterator<Item = &'s Styles>,
        fonts: Option<&FontLibrary>,
        cancel: &CancellationToken,
    ) -> Result<()> {
        if self.plain || !self.options.embed_fonts {
            return Ok(());
        }
        cancel.check()?;
        let project;
        let library = if let Some(active) = fonts {
            active
        } else {
            if doc.fonts().is_empty() {
                return Ok(());
            }
            project = doc.resolve_fonts(false, &mut self.warnings, |_| cancel.check())?;
            &project
        };
        let mut wanted = BTreeSet::new();
        for styles in styles {
            used(&styles.settings, &mut wanted);
        }
        let names = library.iter().map(|(_, f)| f.descriptor().family.to_lowercase()).collect::<BTreeSet<_>>();
        let mut private = BTreeMap::new();
        for f in doc.config()["customFonts"].as_array().into_iter().flatten() {
            if f["redistributable"] == false
                && let Some(name) = f["name"].as_str()
            {
                private.insert(name.to_lowercase(), (name, f["fallback"].as_str()));
            }
        }
        let mut withheld = BTreeSet::new();
        for (_, face) in library.iter() {
            cancel.check()?;
            let d = face.descriptor();
            let key = d.family.to_lowercase();
            if !wanted.contains(&key) || private.contains_key(&key) {
                continue;
            }
            if !d.redistributable {
                if withheld.insert(key) {
                    let message = format!("{} omitted from publication", d.family);
                    self.warnings.push(Diagnostic::warning("font-withheld", message));
                }
                continue;
            }
            self.fonts.register(&d.family, face, &names, self.options.max_bytes, &mut self.warnings)?;
        }
        for (key, &(family, fallback)) in &private {
            if !wanted.contains(key) {
                continue;
            }
            let n = self.fonts.size;
            if let Some(other) = fallback
                && !private.contains_key(&other.to_lowercase())
            {
                for (_, face) in library.iter() {
                    cancel.check()?;
                    let d = face.descriptor();
                    if d.redistributable && d.family.eq_ignore_ascii_case(other) {
                        self.fonts.register(family, face, &names, self.options.max_bytes, &mut self.warnings)?;
                    }
                }
            }
            if self.fonts.size > n {
                self.warnings.push(Diagnostic::warning(
                    "fontStoodIn",
                    format!("{family} uses the permitted export fallback {}", fallback.unwrap()),
                ));
            } else {
                self.warnings.push(Diagnostic::warning("fontWithheld", format!("{family} cannot be redistributed")));
            }
        }
        Ok(())
    }
}
