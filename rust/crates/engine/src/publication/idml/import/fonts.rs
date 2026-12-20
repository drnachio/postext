//! Match installed-style names to supplied faces. No system font lookup.
use super::super::{
    Code, Error, Limits,
    fonts::{self, Candidate, Format, Unusable},
};
use super::{
    looks::{italic, weight},
    *,
};
use crate::font::FontCollection;
use Severity::*;
use indexmap::{IndexMap, IndexSet};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    sync::Arc,
};
use unicode_normalization::UnicodeNormalization;

struct File {
    name: String,
    data: Arc<[u8]>,
    face: fonts::Face,
}
fn norm(s: &str) -> String {
    s.nfc().flat_map(char::to_lowercase).filter(|c| !c.is_whitespace() && !matches!(c, '_' | '-')).collect()
}
fn base(s: &str) -> &str {
    s.rsplit('/').next().unwrap_or(s)
}
fn stem(s: &str) -> &str {
    let name = base(s);
    name.rsplit_once('.')
        .filter(|(_, end)| !end.is_empty() && end.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map_or(name, |s| s.0)
}
fn safe(s: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
            out.push(c);
            skip = false;
        } else if !skip {
            out.push('-');
            skip = true;
        }
    }
    out
}
fn collection_name(name: &str, face: &fonts::Face, index: usize) -> String {
    let file = face
        .post_script_name
        .as_deref()
        .map(safe)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}-{}", stem(name), index + 1));
    let ext = match face.format {
        Format::Ttf => "ttf",
        Format::Otf => "otf",
        Format::Woff2 => "woff2",
    };
    format!("{name}/{file}.{ext}")
}
fn candidates(input: &[FontFile], rep: &mut Reporter, cancel: &CancellationToken) -> Result<Vec<File>> {
    let mut faces = Vec::new();
    let mut broken = 0usize;
    let mut examples = Vec::new();
    let limits = Limits::default();
    let mut budget = limits.max_total_bytes;
    let mut slots = limits.max_parts;
    for f in input {
        checkpoint(cancel)?;
        if let Ok(collection) = FontCollection::parse(&f.bytes) {
            slots = slots
                .checked_sub(collection.len())
                .ok_or_else(|| Error::new(Code::TooManyParts, "Too many font collection slots"))?;
            for i in 0..collection.len() {
                checkpoint(cancel)?;
                if let Ok(bytes) = collection.face_with_limit(i, budget) {
                    budget -= bytes.len();
                    if let Candidate::Face(face) = fonts::inspect("", &bytes) {
                        faces.push(File { name: collection_name(&f.name, &face, i), data: Arc::from(bytes), face });
                        continue;
                    }
                }
                broken += 1;
                if examples.len() < 5 {
                    examples.push(format!("{} (face {})", base(&f.name), i + 1))
                }
            }
        } else {
            match fonts::inspect(&f.name, &f.bytes) {
                Candidate::Face(face) => faces.push(File { name: f.name.clone(), data: f.bytes.clone(), face }),
                Candidate::Other { unusable } => {
                    let (kind, what) = match unusable {
                        Unusable::Collection => {
                            ("collection", "a font collection (.ttc) whose list of faces cannot be read")
                        }
                        Unusable::Type1 => ("type1", "a PostScript Type 1 font"),
                        Unusable::Suitcase => ("suitcase", "a Mac font suitcase"),
                        Unusable::Woff => ("woff", "a WOFF 1 file"),
                        Unusable::Unknown => ("unknown", "no font format Postext reads"),
                    };
                    rep.add(
                        &format!("fontFile.{kind}"),
                        Warning,
                        &format!("A font file of the package is {what}, which a Postext book cannot carry"),
                        Some(base(&f.name)),
                    );
                }
            }
        }
    }
    if broken > 0 {
        rep.count(
            "fontFile.collection",
            Warning,
            "A face of a font collection (.ttc) could not be taken out of it, so the book cannot carry it",
            Some(&examples.join(", ")),
            broken,
        )
    }
    Ok(faces)
}
fn family_of(f: &File, family: &str) -> bool {
    [f.face.family.as_deref(), f.face.legacy_family.as_deref()]
        .iter()
        .any(|name| norm(name.unwrap_or_default()) == family)
}
fn matching(files: &[File], ps: Option<&str>, family: &str, style: &Face) -> Option<usize> {
    let find = |test: &dyn Fn(&File) -> bool| files.iter().position(test);
    if let Some(ps) = ps.filter(|s| !s.is_empty()) {
        let key = norm(ps);
        if let Some(i) = find(&|f| norm(f.face.post_script_name.as_deref().unwrap_or_default()) == key)
            .or_else(|| find(&|f| f.face.format == Format::Woff2 && norm(stem(&f.name)) == key))
        {
            return Some(i);
        }
    }
    let full = norm(&format!("{family} {}", style.name));
    let name = norm(&style.name);
    let fam = norm(family);
    find(&|f| {
        norm(f.face.family.as_deref().unwrap_or_default()) == fam
            && norm(f.face.style.as_deref().unwrap_or_default()) == name
    })
    .or_else(|| {
        find(&|f| {
            let v = norm(f.face.full_name.as_deref().unwrap_or_default());
            v == full || (name == "regular" && v == fam)
        })
    })
    .or_else(|| find(&|f| family_of(f, &fam) && f.face.weight == style.weight && f.face.italic == style.italic))
}

fn store(files: &mut IndexMap<String, Arc<[u8]>>, f: &File) -> String {
    let name = safe(base(&f.name));
    let name = if matches!(name.as_str(), "" | "." | "..") { "font" } else { &name };
    let root = stem(name);
    let ext = &name[root.len()..];
    let mut key = format!("fonts/{name}");
    let mut n = 2;
    while files.contains_key(&key) {
        key = format!("fonts/{root}-{n}{ext}");
        n += 1;
    }
    files.insert(key.clone(), f.data.clone());
    key
}
impl Context<'_> {
    pub fn fonts(&mut self) -> Result<Vec<Font>> {
        let recorded: HashMap<_, _> =
            self.doc.resources.fonts.iter().map(|f| ((f.family.as_str(), f.style.as_str()), f)).collect();
        let mut families = IndexMap::<String, Font>::new();
        let mut usage: Vec<_> = std::mem::take(&mut self.faces).into_iter().collect();
        usage.sort_by_key(|(_, n)| Reverse(*n));
        for ((family, name), characters) in usage {
            let font =
                families.entry(family.clone()).or_insert_with(|| Font { family: family.clone(), styles: Vec::new() });
            if let Some(status) = recorded
                .get(&(family.as_str(), name.as_str()))
                .and_then(|f| f.status.as_deref())
                .filter(|v| !matches!(*v, "" | "Installed"))
            {
                self.rep.add(
                    "fontStatus",
                    Info,
                    "A font the document names was not installed where it was saved (InDesign had substituted it)",
                    Some(&format!("{family} {name}: {status}")),
                );
            }
            font.styles.push(Face { weight: weight(&name), italic: italic(&name), characters, file: None, name });
        }
        let mut families: Vec<_> = families.into_values().collect();
        if self.assets.fonts.is_empty() {
            return Ok(families);
        }
        let inputs = candidates(self.assets.fonts, &mut self.rep, self.cancel)?;
        let mut carried = HashMap::<usize, String>::new();
        let mut missing = Vec::new();
        let mut restricted = IndexSet::new();
        let mut custom = Vec::new();
        let mut names = Vec::new();
        for font in &mut families {
            checkpoint(self.cancel)?;
            let mut used = HashSet::new();
            let mut variants = Vec::new();
            let mut chosen = Vec::new();
            for style in &mut font.styles {
                let ps = recorded
                    .get(&(font.family.as_str(), style.name.as_str()))
                    .and_then(|f| f.post_script_name.as_deref());
                if let Some(i) = matching(&inputs, ps, &font.family, style) {
                    style.file = Some(inputs[i].name.clone());
                    chosen.push((i, style.weight, style.italic, false));
                } else {
                    missing.push(format!("{} {}", font.family, style.name))
                }
            }
            if chosen.is_empty() {
                continue;
            }
            let family = norm(&font.family);
            for (i, f) in inputs.iter().enumerate().filter(|(_, f)| family_of(f, &family)) {
                chosen.push((i, f.face.weight, f.face.italic, true));
            }
            for (i, w, slant, sibling) in chosen {
                if sibling && carried.contains_key(&i) || !used.insert((w, slant)) {
                    continue;
                }
                let f = &inputs[i];
                let key = carried.entry(i).or_insert_with(|| store(&mut self.files, f));
                variants.push(json!({"weight":w,"style":if slant{"italic"}else{"normal"},"fileId":key,"format":f.face.format,"fileName":base(&f.name)}));
                if f.face.restricted {
                    restricted.insert(base(&f.name));
                }
            }
            names.push(font.family.clone());
            custom.push(json!({"name":font.family,"variants":variants}));
        }
        if !custom.is_empty() {
            self.config.insert("customFonts".into(), Value::Array(custom));
            self.rep.count(
                "fontsCarried",
                Info,
                "Font files of the package go into the book with it, so its text is set in the document's faces",
                Some(&names.join(", ")),
                carried.len(),
            );
        }
        if !missing.is_empty() {
            self.rep.count("fontNotInPackage",Warning,"A face the text is set in has no font file in the package: the book sets it in another face until the font is added",Some(&missing[..missing.len().min(5)].join(", ")),missing.len());
        }
        if !restricted.is_empty() {
            self.rep.count("fontRestricted",Warning,"The licence a font file states does not allow embedding it: the book carries it to set its pages; check the licence before passing the book on",Some(&restricted.iter().take(5).copied().collect::<Vec<_>>().join(", ")),restricted.len());
        }
        Ok(families)
    }
}

/// Limit a host font inventory to families declared by the document.
/// A collection is passed on intact if any single member matches.
pub(super) fn matching_catalogue(
    doc: &Document,
    input: &[FontFile],
    limits: Limits,
    cancel: &CancellationToken,
) -> Result<Vec<FontFile>> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    let names: HashSet<_> = doc.resources.fonts.iter().map(|f| norm(&f.family)).filter(|n| !n.is_empty()).collect();
    let matches = |face: &fonts::Face| {
        [face.family.as_deref(), face.legacy_family.as_deref()]
            .into_iter()
            .flatten()
            .any(|name| names.contains(&norm(name)))
    };
    let mut budget = limits.max_total_bytes;
    let mut parts = limits.max_parts;
    let mut selected = Vec::new();
    for file in input {
        checkpoint(cancel)?;
        let collection = FontCollection::parse(&file.bytes).ok();
        parts = parts
            .checked_sub(collection.as_ref().map_or(1, FontCollection::len))
            .ok_or_else(|| Error::new(Code::TooManyParts, "too many supplied font faces"))?;
        if file.bytes.len() > limits.max_part_bytes {
            return Err(Error::new(Code::TooLarge, "a supplied font exceeds the file budget"));
        }
        budget = budget
            .checked_sub(file.bytes.len())
            .ok_or_else(|| Error::new(Code::TooLarge, "font catalogue exceeds budget"))?;
        let keep = if let Some(collection) = collection {
            let mut found = false;
            for i in 0..collection.len() {
                checkpoint(cancel)?;
                if let Ok(bytes) = collection.face_with_limit(i, budget.min(limits.max_part_bytes)) {
                    budget -= bytes.len();
                    if let Candidate::Face(face) = fonts::inspect("", &bytes)
                        && matches(&face)
                    {
                        found = true;
                        break;
                    }
                }
            }
            found
        } else {
            match fonts::inspect(&file.name, &file.bytes) {
                Candidate::Face(face) if face.format == Format::Woff2 => {
                    let key = norm(stem(&file.name));
                    names.iter().any(|family| key.starts_with(family))
                }
                Candidate::Face(face) => matches(&face),
                _ => false,
            }
        };
        if keep {
            selected.push(file.clone())
        }
    }
    Ok(selected)
}
