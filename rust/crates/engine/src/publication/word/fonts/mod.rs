//! Resolve authorized, static TrueType faces without touching system fonts.
//! The plan owns the copies sent to Word, never mutable source data.
mod names;
mod sfnt;

use super::{Writer, Xml, map};
use crate::project::cuts::{Cut, matching};
use crate::{CancellationToken, Diagnostic, Document, Error, FontFace, FontLibrary, Result};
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
    fn from_style(bold: bool, italic: bool) -> Self {
        match (bold, italic) {
            (false, false) => Self::Regular,
            (true, false) => Self::Bold,
            (false, true) => Self::Italic,
            (true, true) => Self::BoldItalic,
        }
    }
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
    bindings: Vec<super::FontBinding>,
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

/// The faces that a book sets text in, as 1.x embeds them: every file that
/// the book carries, those that come with the application, and of any other
/// family the ones that answer for the weights that the book asks for.
fn chosen<'a>(doc: &Document, library: &'a FontLibrary, name: &str, cuts: &[Cut]) -> Vec<&'a FontFace> {
    let own = |f: &&FontFace| f.descriptor().family.eq_ignore_ascii_case(name);
    let faces: Vec<_> = library.iter().map(|(_, f)| f).filter(own).collect();
    if doc.fonts().iter().any(|f| f.family.eq_ignore_ascii_case(name)) {
        return faces;
    }
    let shipped: Vec<_> = faces.iter().map(|f| (f.descriptor().weight, f.descriptor().italic)).collect();
    let mut wanted: Vec<Cut> = Vec::new();
    #[cfg(feature = "bundled-fonts")]
    if let Ok(bundled) = FontLibrary::bundled() {
        wanted
            .extend(bundled.iter().map(|(_, f)| f).filter(own).map(|f| (f.descriptor().weight, f.descriptor().italic)));
    }
    wanted.extend(cuts.iter().filter_map(|cut| matching(*cut, &shipped)));
    let mut seen = BTreeSet::new();
    wanted.retain(|cut| seen.insert(*cut));
    let face = |cut: Cut| faces.iter().copied().find(|f| (f.descriptor().weight, f.descriptor().italic) == cut);
    wanted.into_iter().filter_map(face).collect()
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
    /// A host plan contains the final named bytes. Validate the embedding
    /// permissions and tables again, without renaming or subsetting twice.
    pub(super) fn prepared(
        editor: &super::Editor,
        options: &super::ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        let mut plan = Plan { bindings: editor.bindings.clone(), ..Default::default() };
        if !options.embed_fonts {
            return Ok(plan);
        }
        for face in &editor.faces {
            cancel.check()?;
            let d = face.descriptor();
            let slot = Slot::from_style(d.weight >= 600, d.italic);
            let name = &*d.family;
            let index = plan.families.iter().position(|f| f.name.eq_ignore_ascii_case(name)).unwrap_or_else(|| {
                let original = editor.bindings.iter().find(|b| b.word_family == name).map_or(name, |b| &b.family);
                plan.families.push(Family { original: original.into(), name: name.into(), slots: BTreeMap::new() });
                plan.families.len() - 1
            });
            let slots = &mut plan.families[index].slots;
            if slots.contains_key(&slot) {
                return Err(Error::Configuration(format!("duplicate Word face {name} {}", slot.style())));
            }
            plan.size = plan
                .size
                .checked_add(face.bytes().len())
                .filter(|n| *n <= options.max_bytes)
                .ok_or(Error::Limit("Word font parts"))?;
            let metadata = sfnt::prepared_metadata(face)?;
            slots.insert(
                slot,
                Embedded {
                    source: face.clone(),
                    line_em: sfnt::line_em(face),
                    extents: sfnt::extents(face),
                    bytes: face.bytes().to_vec(),
                    metadata,
                },
            );
        }
        Ok(plan)
    }

    pub fn empty(&self) -> bool {
        self.families.is_empty()
    }

    pub fn select<'a>(&'a self, family: &'a str, weight: u16, italic: bool) -> Selection<'a> {
        let name = request(family);
        if let Some(binding) = self
            .bindings
            .iter()
            .filter(|b| b.family.eq_ignore_ascii_case(name))
            .min_by_key(|b| (b.italic != italic, b.weight.abs_diff(weight), b.weight < weight))
        {
            let slot = Slot::from_style(binding.word_bold, binding.word_italic);
            let face = self.families.iter().find(|f| f.name == binding.word_family).and_then(|f| f.slots.get(&slot));
            return Selection {
                name: &binding.word_family,
                source: face.map(|f| &f.source),
                extents: face.and_then(|f| f.extents),
                bold: slot.bold(),
                italic: slot.italic() || italic && !binding.italic,
            };
        }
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

    /// The family that holds the bold or the italic of a face, when the one
    /// that a style names has no file of it. Word would draw one of its own.
    pub fn emphasis<'a>(&'a self, family: &'a str, own: (u16, bool), asked: (u16, bool)) -> Option<&'a str> {
        let base = self.select(family, own.0, own.1);
        if !self.bindings.is_empty() {
            let choice = self.select(family, asked.0, asked.1);
            return (choice.name != base.name).then_some(choice.name);
        }
        let slot = match (asked.0 > own.0 || base.bold, asked.1) {
            (false, false) => return None,
            (true, false) => Slot::Bold,
            (false, true) => Slot::Italic,
            (true, true) => Slot::BoldItalic,
        };
        let has = |f: &&Family| f.slots.contains_key(&slot);
        let all = || self.families.iter().filter(|f| f.original.eq_ignore_ascii_case(request(family)));
        if base.source.is_none() || all().filter(has).any(|f| f.name == base.name) {
            return None;
        }
        let near = |f: &&Family| f.slots[&slot].source.descriptor().weight.abs_diff(asked.0);
        let found = all().filter(has).min_by_key(near).map(|f| f.name.as_str());
        let found = found.unwrap_or_else(|| self.select(family, asked.0, asked.1).name);
        (found != base.name).then_some(found)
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
        if !face.embedding().editable {
            let message =
                format!("{original} {}: preview and print only, Word does not let it be edited", slot.style());
            log.push(Diagnostic::info("docx.font.preview-print", message));
        }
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
    pub(super) fn plan_fonts(
        &mut self,
        doc: &Document,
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
        let names = library.iter().map(|(_, f)| f.descriptor().family.to_lowercase()).collect::<BTreeSet<_>>();
        let mut private = BTreeMap::new();
        for f in doc.config()["customFonts"].as_array().into_iter().flatten() {
            if f["redistributable"] == false
                && let Some(name) = f["name"].as_str()
            {
                private.insert(name.to_lowercase(), f["fallback"].as_str());
            }
        }
        // The families of the book's own files come first, used or not.
        let mut asked: Vec<(String, Vec<Cut>)> = Vec::new();
        let cuts = doc.font_cuts()?;
        let own = doc.fonts().iter().map(|f| (f.family.to_string(), Vec::new()));
        for (name, cuts) in own.chain(cuts) {
            match asked.iter_mut().find(|(known, _)| known.eq_ignore_ascii_case(&name)) {
                Some((_, known)) => known.extend(cuts),
                None => asked.push((name, cuts)),
            }
        }
        for (name, cuts) in &asked {
            cancel.check()?;
            let limit = self.options.max_bytes;
            let Some(&fallback) = private.get(&name.to_lowercase()) else {
                let mut withheld = false;
                for face in chosen(doc, library, name, cuts) {
                    let d = face.descriptor();
                    if d.redistributable {
                        self.fonts.register(&d.family, face, &names, limit, &mut self.warnings)?;
                    } else if !std::mem::replace(&mut withheld, true) {
                        let message = format!("{} omitted from publication", d.family);
                        self.warnings.push(Diagnostic::warning("font-withheld", message));
                    }
                }
                continue;
            };
            let n = self.fonts.size;
            let fallback = fallback.filter(|other| !private.contains_key(&other.to_lowercase()));
            for face in fallback.map_or(vec![], |other| chosen(doc, library, other, cuts)) {
                if face.descriptor().redistributable {
                    self.fonts.register(name, face, &names, limit, &mut self.warnings)?;
                }
            }
            self.warnings.push(match fallback.filter(|_| self.fonts.size > n) {
                Some(other) => {
                    Diagnostic::warning("fontStoodIn", format!("{name} uses the permitted export fallback {other}"))
                }
                None => Diagnostic::warning("fontWithheld", format!("{name} cannot be redistributed")),
            });
        }
        Ok(())
    }
}
