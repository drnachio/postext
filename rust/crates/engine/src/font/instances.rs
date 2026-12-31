//! Variable faces at the weight and the optical size of each text, and the
//! families that `fontVariations` names at an instance and axis values.
//!
//! An instance is made when a text first asks for it. Its identifier holds the
//! face, the weight and the size, so it does not depend on which of several
//! workers asked first.
use super::{FontFace, FontId, FontLibrary};
use postext_shaping::ttf_parser::{Face, Tag, name_id};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock, RwLock};

type Axes = BTreeMap<[u8; 4], f32>;
/// Least, ordinary and greatest coordinate of an axis.
pub(super) type Axis = (f32, f32, f32);

const FLAG: u32 = 1 << 31;
const LIMIT: usize = 4096;
/// The optical size is kept in tenths of a CSS pixel.
const STEP: f64 = 10.;

/// The instances of a library and its copies.
pub(super) struct Instances {
    slots: Vec<OnceLock<Box<FontFace>>>,
    known: RwLock<BTreeMap<u32, usize>>,
}

impl std::fmt::Debug for Instances {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Instances").field(&self.keys().len()).finish()
    }
}

impl Instances {
    pub fn new() -> Self {
        Self { slots: (0..LIMIT).map(|_| OnceLock::new()).collect(), known: RwLock::default() }
    }
    fn keys(&self) -> BTreeMap<u32, usize> {
        self.known.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    /// A table of its own for a library that takes other faces. The
    /// identifiers it had stay valid.
    pub fn fork(&self) -> Self {
        let new = Self::new();
        for (n, (key, slot)) in self.keys().into_iter().enumerate() {
            if let Some(face) = self.slots[slot].get() {
                let _ = new.slots[n].set(face.clone());
                new.known.write().unwrap_or_else(|e| e.into_inner()).insert(key, n);
            }
        }
        new
    }
    fn get(&self, key: u32) -> Option<&FontFace> {
        let slot = *self.known.read().unwrap_or_else(|e| e.into_inner()).get(&key)?;
        self.slots[slot].get().map(AsRef::as_ref)
    }
    fn add(&self, key: u32, make: impl FnOnce() -> Option<FontFace>) -> bool {
        if self.get(key).is_some() {
            return true;
        }
        let mut known = self.known.write().unwrap_or_else(|e| e.into_inner());
        let slot = known.len();
        if known.contains_key(&key) {
            return true;
        }
        let Some(face) = self.slots.get(slot).and_then(|_| make()) else { return false };
        let _ = self.slots[slot].set(Box::new(face));
        known.insert(key, slot);
        true
    }
}

impl FontId {
    /// Whether a text asked for it, and it is not a registered face.
    pub(crate) fn is_instance(self) -> bool {
        self.0 & FLAG != 0
    }
}

impl FontLibrary {
    /// The registered face that a face is made from.
    #[cfg(feature = "publication")]
    pub(crate) fn registered(&self, id: FontId) -> FontId {
        let number = ((id.0 & !FLAG) >> 21) as usize;
        if id.is_instance() { self.variable.get(number).copied().unwrap_or(id) } else { id }
    }

    /// The axes that a family of `fontVariations` sets in its files.
    #[cfg(feature = "publication")]
    pub(crate) fn family_axes(&self, name: &str) -> Option<&Axes> {
        self.get(self.matched(name, 400, false)?).map(|f| &f.descriptor.axes)
    }

    /// How many CSS pixels a pixel of the layout has, for optical sizes.
    pub(crate) fn set_dpi(&mut self, dpi: f64) {
        self.optical = if dpi > 0. { 96. / dpi } else { 1. };
    }

    /// Whether the size of a text can choose its instance.
    pub(crate) fn optical(&self) -> bool {
        self.sized
    }

    /// Families whose optical size the painter must take from the size in
    /// CSS pixels. Explicit axis coordinates already select a fixed size.
    pub(crate) fn optical_families(&self) -> impl Iterator<Item = &str> {
        self.variable.iter().filter_map(|&id| {
            let face = self.get(id)?;
            face.free[1].map(|_| face.descriptor.family.as_ref())
        })
    }

    /// The table of instances belongs to one list of faces. Each variable face
    /// has a number of its own, which stays when others are added.
    pub(super) fn renew(&mut self) {
        let varies = |f: &FontFace| f.free != [None; 2];
        self.variable = self.iter().filter(|(_, f)| varies(f)).map(|(id, _)| id).collect();
        self.sized = self.faces.iter().any(|f| f.free[1].is_some());
        if !self.variable.is_empty() {
            let old = self.instances.as_ref();
            self.instances = Some(Arc::new(old.map_or_else(Instances::new, |i| i.fork())));
        }
    }

    /// Whether the table has little room left for other instances.
    pub(super) fn crowded(&self) -> bool {
        self.instances.as_ref().is_some_and(|i| i.keys().len() > LIMIT / 4)
    }

    pub(super) fn instance(&self, id: FontId) -> Option<&FontFace> {
        self.instances.as_ref()?.get(id.0)
    }

    /// The instances that texts have asked for, in the order of their
    /// identifiers. [Self::iter] has the registered faces.
    pub fn instances(&self) -> impl Iterator<Item = (FontId, &FontFace)> {
        let keys = self.instances.as_ref().map(|i| i.keys()).unwrap_or_default();
        keys.into_keys().filter_map(|key| Some((FontId(key), self.instance(FontId(key))?)))
    }

    /// A variable face at a weight, and at a size when it has optical sizes.
    /// Axes that its descriptor sets stay as they are.
    pub(crate) fn varied(&self, id: FontId, weight: u16, px: Option<f64>) -> FontId {
        let Some(face) = self.faces.get(id.index()) else { return id };
        let [heavy, wide] = face.free;
        if heavy.is_none() && (wide.is_none() || px.is_none()) {
            return id;
        }
        let Some(number) = self.variable.binary_search(&id).ok().filter(|&n| n < 1 << 10) else { return id };
        let mut axes = face.descriptor.axes.clone();
        let mut key = 0;
        if let Some((least, usual, most)) = heavy {
            let w = f32::from(weight).clamp(least, most);
            if w != usual || face.descriptor.weight != weight {
                axes.insert(*b"wght", w);
                key |= u32::from(weight.min(1000)) << 11;
            }
        }
        if let Some(((least, usual, most), px)) = wide.zip(px) {
            let top = ((1 << 11) - 1) as f64;
            let step = (px * if self.optical > 0. { self.optical } else { 1. } * STEP).round().clamp(1., top);
            let size = ((step / STEP) as f32).clamp(least, most);
            if size != usual {
                axes.insert(*b"opsz", size);
                // Sizes past the ends of the axis share its last instance.
                key |= (f64::from(size) * STEP).round().clamp(1., top) as u32;
            }
        }
        let (Some(table), true) = (&self.instances, key != 0) else { return id };
        let key = FLAG | (number as u32) << 21 | key;
        let made = table.add(key, || {
            let mut own = face.descriptor.clone();
            own.axes = axes;
            if heavy.is_some() {
                own.weight = weight;
            }
            let made = FontFace::decode(own, face.bytes.clone()).ok()?;
            Some(FontFace { weights: face.weights, ..made })
        });
        if made { FontId(key) } else { id }
    }

    /// Add the families of `fontVariations`, with the files of their base.
    pub(crate) fn add_variations(&mut self, config: &Value) {
        let entries = config["fontVariations"].as_array().into_iter().flatten();
        for (name, base, named, asked) in entries.filter_map(variation) {
            if self.iter().any(|(_, f)| f.descriptor.family.eq_ignore_ascii_case(&name)) {
                continue;
            }
            let faces: Vec<_> = (self.iter())
                .filter(|(_, f)| f.descriptor.family.eq_ignore_ascii_case(base))
                .map(|(_, f)| f.clone())
                .collect();
            for face in faces {
                let mut own = face.descriptor.clone();
                own.family = name.as_str().into();
                let Ok(open) = Face::parse(&face.bytes, own.index) else { continue };
                let mut wanted = named.and_then(|n| instance(&open, n)).unwrap_or_default();
                wanted.retain(|tag, _| tag != b"wght" && tag != b"opsz");
                wanted.extend(&asked);
                for (tag, value) in wanted {
                    if let Some(a) = open.variation_axes().into_iter().find(|a| a.tag == Tag::from_bytes(&tag)) {
                        own.axes.insert(tag, value.clamp(a.min_value, a.max_value));
                    }
                }
                if let Ok(mut new) = FontFace::decode(own, face.bytes.clone()) {
                    // A weight that is set still answers for every weight.
                    new.weights = face.weights;
                    self.push(new);
                }
            }
        }
    }
}

/// The name of an entry of `fontVariations`, its base family, its named
/// instance and its axes.
fn variation(entry: &Value) -> Option<(String, &str, Option<&str>, Axes)> {
    let base = unquoted(entry["family"].as_str()?);
    if base.is_empty() || entry["name"].as_str().is_none_or(|n| n.trim().is_empty()) {
        return None;
    }
    let mut axes = Axes::new();
    for (tag, value) in entry["axes"].as_object().into_iter().flatten() {
        let tag = <[u8; 4]>::try_from(tag.as_bytes()).ok().filter(|t| t.iter().all(u8::is_ascii_alphanumeric));
        if let Some((tag, value)) = tag.zip(value.as_f64()) {
            axes.insert(tag, ((value * 1000.).round() / 1000.) as f32);
        }
    }
    let named = entry["instance"].as_str().map(str::trim).filter(|s| !s.is_empty());
    let mut tokens = Vec::new();
    if let Some(named) = named {
        tokens.push(format!("#{}", named.replace(['+', '@'], " ")));
    }
    tokens.extend(axes.iter().map(|(tag, value)| format!("{}={value}", String::from_utf8_lossy(tag))));
    let name = if tokens.is_empty() { base.to_owned() } else { format!("{base}@{}", tokens.join("+")) };
    Some((name, base, named, axes))
}

/// The first family of a CSS list, without its quotes. A quoted family can
/// have a comma.
pub(crate) fn first(list: &str) -> &str {
    let name = list.trim();
    if !name.contains([',', '"', '\'']) {
        return name;
    }
    let (mut quote, mut escaped, mut end) = (None, false, name.len());
    for (i, c) in name.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if quote.is_some() {
            quote = quote.filter(|&q| q != c);
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == ',' {
            end = i;
            break;
        }
    }
    name[..end].trim().trim_matches(['\'', '"']).trim()
}

/// A family as [first] can read it again: one with a comma has quotes.
pub(crate) fn whole(name: Cow<'_, str>) -> Cow<'_, str> {
    if name.contains(',') { format!("\"{name}\"").into() } else { name }
}

fn unquoted(name: &str) -> &str {
    let name = name.trim();
    let inside = |q: char| name.strip_prefix(q).and_then(|n| n.strip_suffix(q));
    inside('"').or_else(|| inside('\'')).map_or(name, str::trim)
}

/// Whether a part of a family name after `@` is an axis or an instance.
pub(crate) fn is_setting(token: &str) -> bool {
    let axis = |(tag, value): (&str, &str)| {
        tag.len() == 4
            && tag.bytes().all(|b| b.is_ascii_alphanumeric())
            && value.starts_with(|c: char| c == '-' || c.is_ascii_digit())
            && value.parse::<f64>().is_ok()
    };
    token.strip_prefix('#').map_or_else(|| token.split_once('=').is_some_and(axis), |name| !name.is_empty())
}

/// The family whose files a variation family is set from.
pub(crate) fn base_family(name: &str) -> &str {
    match name.rsplit_once('@') {
        Some((base, settings)) if !base.is_empty() && settings.split('+').all(is_setting) => base,
        _ => name,
    }
}

/// The settings with every family that `fontVariations` names written as the
/// variation family it stands for, as the document tree has it.
pub(crate) fn named(config: &Value) -> Cow<'_, Value> {
    let known: BTreeMap<String, String> = (config["fontVariations"].as_array().into_iter().flatten())
        .filter_map(|e| Some((e["name"].as_str()?.trim().to_lowercase(), variation(e)?.0)))
        .collect();
    if known.is_empty() {
        return Cow::Borrowed(config);
    }
    let mut out = config.clone();
    rename(&mut out, &known, 0);
    Cow::Owned(out)
}

fn rename(node: &mut Value, known: &BTreeMap<String, String>, depth: usize) {
    let find = |part: &str| known.get(&unquoted(part).to_lowercase());
    match node {
        _ if depth > 24 => (),
        Value::Array(list) => list.iter_mut().for_each(|v| rename(v, known, depth + 1)),
        Value::Object(fields) => {
            for (key, value) in fields {
                match value {
                    Value::String(list)
                        if key == "fontFamily" || key.ends_with("FontFamily") || key == "symbolFont" =>
                    {
                        if !list.contains(',') {
                            if let Some(name) = find(list) {
                                name.clone_into(list);
                            }
                        } else if list.split(',').any(|part| find(part).is_some()) {
                            let parts = list.split(',').map(|p| find(p).map_or(p.into(), |n| format!("\"{n}\"")));
                            *list = parts.collect::<Vec<_>>().join(",").trim().to_owned();
                        }
                    }
                    Value::Array(_) | Value::Object(_) if key != "fontVariations" && key != "customFonts" => {
                        rename(value, known, depth + 1)
                    }
                    _ => (),
                }
            }
        }
        _ => (),
    }
}

/// The names and the coordinates of the named instances of a variable font.
fn named_instances(face: &Face<'_>) -> Option<Vec<(Vec<String>, Axes)>> {
    let data = face.raw_face().table(Tag::from_bytes(b"fvar"))?;
    let word = |at: usize| Some(usize::from(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?)));
    let axes: Vec<_> = face.variation_axes().into_iter().map(|a| a.tag.to_bytes()).collect();
    let first = word(4)? + axes.len() * word(10)?;
    let size = word(14)?;
    let read = |i: usize| {
        let at = first + i * size;
        let id = word(at)?;
        let own = |n: &postext_shaping::ttf_parser::name::Name<'_>| {
            usize::from(n.name_id) == id && n.name_id != name_id::COPYRIGHT_NOTICE
        };
        let names = face.names().into_iter().filter(own).filter_map(|n| n.to_string());
        let names = names.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).collect();
        let value = |k: usize| {
            let raw = data.get(at + 4 + k * 4..at + 8 + k * 4)?;
            Some(i32::from_be_bytes(raw.try_into().ok()?) as f32 / 65536.)
        };
        let set: Option<Axes> = axes.iter().enumerate().map(|(k, tag)| Some((*tag, value(k)?))).collect();
        Some((names, set?))
    };
    Some((0..word(12)?).filter_map(read).collect())
}

/// The coordinates of the instance with a name.
fn instance(face: &Face<'_>, name: &str) -> Option<Axes> {
    let all = named_instances(face)?;
    all.into_iter().find(|(names, _)| names.iter().any(|n| n.eq_ignore_ascii_case(name))).map(|(_, set)| set)
}

/// The name and coordinates nearest to a face, for programs that
/// know the instances of a font by their names.
pub(crate) fn nearest_named(face: &FontFace) -> Option<(String, Axes)> {
    let open = face.open().ok()?;
    let set = &face.descriptor().axes;
    let axes: Vec<_> = open.variation_axes().into_iter().collect();
    let far = |at: &Axes| {
        let one = |a: &postext_shaping::ttf_parser::VariationAxis| {
            let tag = a.tag.to_bytes();
            let asked = set.get(&tag).copied().unwrap_or(a.def_value);
            let room = (a.max_value - a.min_value).max(f32::EPSILON);
            ((at.get(&tag).copied().unwrap_or(a.def_value) - asked) / room).abs()
        };
        // Files name no instances by their optical size alone.
        axes.iter().filter(|a| a.tag != Tag::from_bytes(b"opsz")).map(one).sum::<f32>()
    };
    let all = named_instances(&open)?.into_iter().filter(|(names, _)| !names.is_empty());
    all.min_by(|a, b| far(&a.1).total_cmp(&far(&b.1))).and_then(|(names, at)| Some((names.into_iter().next()?, at)))
}

/// The range of weights that a face answers for, and its free axes.
pub(super) fn ranges(face: &Face<'_>, own: &super::FontDescriptor) -> ((u16, u16), [Option<Axis>; 2]) {
    let axis = |tag: &[u8; 4]| {
        let found = face.variation_axes().into_iter().find(|a| a.tag == Tag::from_bytes(tag));
        found.filter(|_| !own.axes.contains_key(tag)).map(|a| (a.min_value, a.def_value, a.max_value))
    };
    let heavy = axis(b"wght");
    (heavy.map_or((own.weight, own.weight), |(a, _, b)| (a as u16, b as u16)), [heavy, axis(b"opsz")])
}
