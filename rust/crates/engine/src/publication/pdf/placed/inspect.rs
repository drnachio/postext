//! What a page paints with, for the checks of a press and of an archive.
use super::{
    content, filters,
    object::{Dict, Object},
    source::{Leaf, Source},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::Arc,
};

/// Things that PDF/A forbids, in the order in which they are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Problem {
    Encrypted,
    Font,
    Rgb,
    Cmyk,
    Transparency,
    Jpx,
    Profile,
    Subset,
    Lzw,
    Layers,
    Controls,
    Postscript,
}

/// Dictionaries by their address. The source keeps every one of them.
pub(super) type Places = HashSet<usize>;
pub(super) fn place(d: &Arc<Dict>) -> usize {
    Arc::as_ptr(d) as usize
}

#[derive(Default)]
pub(super) struct Facts {
    /// Fonts used without their program.
    pub fonts: BTreeSet<String>,
    /// RGB of any kind, in whatever depends on it.
    pub rgb: bool,
    /// Device colours, which need an intent of their kind.
    pub device_rgb: bool,
    pub device_cmyk: bool,
    pub transparency: bool,
    /// Spot plates.
    pub inks: BTreeSet<String>,
    /// Forbidden in some part of PDF/A, and whether all of it can be mended.
    pub others: BTreeMap<Problem, bool>,
    /// A layer that its author has switched off.
    pub concealed: bool,
    /// Resource dictionaries, those with names for keys, and graphics states.
    pub resources: Places,
    pub names: Places,
    pub states: Places,
    /// Streams of operators.
    pub painted: Places,
}

/// Keys that lead out of the page, or say nothing about how it looks.
pub(super) fn stays(key: &[u8]) -> bool {
    const KEYS: [&[u8]; 9] = [
        b"Parent",
        b"StructParent",
        b"StructParents",
        b"Metadata",
        b"PieceInfo",
        b"LastModified",
        b"Thumb",
        b"ProcSet",
        b"AF",
    ];
    KEYS.contains(&key)
}
/// Parts of the document itself. A page that names one does not bring it.
pub(super) fn foreign(d: &Dict) -> bool {
    let kind = d.get(&b"Type"[..]).and_then(Object::name).unwrap_or_default();
    matches!(kind, b"Page" | b"Pages" | b"Catalog" | b"StructElem" | b"StructTreeRoot")
}

fn text(name: Option<&[u8]>) -> String {
    name.map_or_else(|| "unnamed".into(), |n| String::from_utf8_lossy(n).into_owned())
}

struct Walk<'s, 'a> {
    source: &'s Source<'a>,
    facts: Facts,
    /// Resources that wait for a visit.
    todo: Vec<Object>,
    fonts: Places,
    profiles: Places,
}

pub(super) fn inspect(source: &Source<'_>, leaf: &Leaf) -> Facts {
    let mut walk = Walk {
        source,
        facts: Facts::default(),
        todo: vec![leaf.resources.clone()],
        fonts: Places::new(),
        profiles: Places::new(),
    };
    walk.operators(&contents(source, leaf).unwrap_or_default(), &leaf.resources);
    while let Some(next) = walk.todo.pop() {
        walk.resources(&next);
    }
    walk.reach(leaf);
    walk.facts
}

/// The operators of the page, whose streams continue one another.
pub(super) fn contents(source: &Source<'_>, leaf: &Leaf) -> Option<Vec<u8>> {
    let mut out = vec![];
    let given = source.entry(&leaf.dict, "Contents");
    let parts = given.array().map_or_else(|| vec![given.clone()], <[Object]>::to_vec);
    for part in parts {
        let s = match source.resolve(&part) {
            Object::Stream(s) => s,
            Object::Null => continue,
            _ => return None,
        };
        out.extend(filters::bytes(source, &s)?);
        out.push(b'\n');
    }
    (!out.is_empty()).then_some(out)
}

impl Walk<'_, '_> {
    fn entry(&self, d: &Dict, key: &str) -> Object {
        self.source.entry(d, key)
    }
    fn values(&self, d: &Dict, key: &str) -> Vec<Object> {
        let list = self.entry(d, key);
        list.dict().into_iter().flat_map(|d| d.values()).map(|v| self.source.resolve(v)).collect()
    }
    fn space(&mut self, space: &Object, depth: usize) {
        let space = self.source.resolve(space);
        if let Some(name) = space.name() {
            match name {
                b"DeviceRGB" | b"RGB" => (self.facts.rgb, self.facts.device_rgb) = (true, true),
                b"CalRGB" => self.facts.rgb = true,
                b"DeviceCMYK" | b"CMYK" => self.facts.device_cmyk = true,
                _ => (),
            }
        }
        let Some([kind, rest @ ..]) = space.array() else { return };
        let kind = self.source.resolve(kind);
        let at = |i: usize| rest.get(i).map_or(Object::Null, |o| self.source.resolve(o));
        let below = match kind.name().unwrap_or_default() {
            b"CalRGB" => {
                self.facts.rgb = true;
                return;
            }
            b"ICCBased" => {
                let components = at(0).dict().and_then(|d| self.entry(d, "N").int());
                self.facts.rgb |= components == Some(3);
                if let Object::Stream(s) = at(0)
                    && self.profiles.insert(place(&s.dict))
                    && filters::bytes(self.source, &s).is_none_or(|p| p.get(8).is_none_or(|v| *v > 2))
                {
                    self.note(Problem::Profile, false);
                }
                return;
            }
            b"Indexed" | b"I" | b"Pattern" => at(0),
            b"Separation" => {
                self.ink(&at(0));
                at(1)
            }
            b"DeviceN" => {
                for ink in at(0).array().unwrap_or_default() {
                    self.ink(&self.source.resolve(ink));
                }
                // The names of its parts are keys.
                if let Some(d) = at(3).dict() {
                    for key in ["Colorants", "MixingHints"] {
                        if let Some(d) = self.entry(d, key).dict() {
                            self.facts.names.insert(place(d));
                        }
                    }
                }
                at(1)
            }
            _ => return,
        };
        if depth > 0 {
            self.space(&below, depth - 1);
        }
    }
    fn ink(&mut self, name: &Object) {
        if let Some(name) = name.name()
            && !matches!(name, b"Cyan" | b"Magenta" | b"Yellow" | b"Black" | b"All" | b"None")
        {
            self.facts.inks.insert(text(Some(name)));
        }
    }
    fn operators(&mut self, data: &[u8], resources: &Object) {
        content::each(data, |op| match op.name {
            b"rg" | b"RG" => (self.facts.rgb, self.facts.device_rgb) = (true, true),
            b"k" | b"K" => self.facts.device_cmyk = true,
            b"cs" | b"CS" => {
                if let Some(name @ Object::Name(_)) = op.operands.first() {
                    self.space(name, 0);
                }
            }
            b"BI" => {
                let get = |keys: [&str; 2]| {
                    let found = op.operands.as_chunks::<2>().0.iter().find(|p| keys.iter().any(|k| p[0].is(k)));
                    found.map(|p| p[1].clone())
                };
                if matches!(get(["IM", "ImageMask"]), Some(Object::Bool(true))) {
                    return;
                }
                let Some(space) = get(["CS", "ColorSpace"]) else { return };
                // Its name can be one of the resources.
                let resources = self.source.resolve(resources);
                let named = space.name().and_then(|n| {
                    let spaces = self.entry(resources.dict()?, "ColorSpace");
                    spaces.dict()?.get(n).cloned()
                });
                self.space(&named.unwrap_or(space), 8);
            }
            _ => (),
        });
    }
    /// A stream painted with resources of its own.
    fn form(&mut self, form: &Object) {
        let Object::Stream(s) = form else { return };
        if !self.facts.painted.insert(place(&s.dict)) {
            return;
        }
        let resources = s.dict.get(&b"Resources"[..]).cloned().unwrap_or(Object::Null);
        if let Some(data) = filters::bytes(self.source, s) {
            self.operators(&data, &resources);
        }
        if let Some(group) = self.entry(&s.dict, "Group").dict()
            && self.entry(group, "S").is("Transparency")
        {
            self.facts.transparency = true;
            self.space(&self.entry(group, "CS"), 8);
        }
        self.todo.push(resources);
    }
    fn state(&mut self, state: &Object) {
        let Some(d) = state.dict() else { return };
        if !self.facts.states.insert(place(d)) {
            return;
        }
        let faint = ["ca", "CA"].iter().any(|k| self.entry(d, k).number().is_some_and(|a| a < 1.));
        let blend = self.entry(d, "BM");
        let blend = blend.array().and_then(|a| a.first()).map_or_else(|| blend.clone(), |b| self.source.resolve(b));
        let blends = blend.name().is_some_and(|n| n != b"Normal" && n != b"Compatible");
        let mask = self.entry(d, "SMask");
        self.facts.transparency |= faint || blends || mask.dict().is_some();
        if let Some(mask) = mask.dict() {
            self.form(&self.entry(mask, "G"));
        }
    }
    fn resources(&mut self, resources: &Object) {
        let resources = self.source.resolve(resources);
        let Some(d) = resources.dict() else { return };
        if !self.facts.resources.insert(place(d)) {
            return;
        }
        for key in ["Font", "ColorSpace", "ExtGState", "Shading", "Pattern", "XObject", "Properties"] {
            if let Some(d) = self.entry(d, key).dict() {
                self.facts.names.insert(place(d));
            }
        }
        for font in self.values(d, "Font") {
            self.font(&font);
        }
        for space in self.values(d, "ColorSpace") {
            self.space(&space, 8);
        }
        for state in self.values(d, "ExtGState") {
            self.state(&state);
        }
        for shading in self.values(d, "Shading") {
            self.shading(&shading);
        }
        for pattern in self.values(d, "Pattern") {
            match &pattern {
                Object::Stream(_) => self.form(&pattern),
                Object::Dict(d) => {
                    self.shading(&self.entry(d, "Shading"));
                    self.state(&self.entry(d, "ExtGState"));
                }
                _ => (),
            }
        }
        for object in self.values(d, "XObject") {
            let Some(d) = object.dict() else { continue };
            match self.entry(d, "Subtype").name() {
                Some(b"Form") => self.form(&object),
                Some(b"Image") => {
                    // A stencil paints in the colour at hand.
                    if !matches!(self.entry(d, "ImageMask"), Object::Bool(true)) {
                        self.space(&self.entry(d, "ColorSpace"), 8);
                    }
                    self.facts.transparency |= self.entry(d, "SMask").dict().is_some()
                        || self.entry(d, "SMaskInData").int().is_some_and(|n| n > 0);
                }
                _ => (),
            }
        }
    }
    fn shading(&mut self, shading: &Object) {
        if let Some(d) = shading.dict() {
            self.space(&self.entry(d, "ColorSpace"), 8);
        }
    }
    fn font(&mut self, font: &Object) {
        let Some(d) = font.dict() else { return };
        if !self.fonts.insert(place(d)) {
            return;
        }
        if self.entry(d, "Subtype").is("Type3") {
            if let Some(d) = self.entry(d, "CharProcs").dict() {
                self.facts.names.insert(place(d));
            }
            let own = d.get(&b"Resources"[..]).cloned().unwrap_or(Object::Null);
            for glyph in self.values(d, "CharProcs") {
                let Object::Stream(s) = &glyph else { continue };
                if self.facts.painted.insert(place(&s.dict))
                    && let Some(data) = filters::bytes(self.source, s)
                {
                    self.operators(&data, &own);
                }
            }
            self.todo.push(own);
            return;
        }
        let kids = self.entry(d, "DescendantFonts");
        let kid = kids.array().and_then(|a| a.first()).map(|o| self.source.resolve(o));
        let whole = self.entry(d, "Subtype").is("TrueType");
        let descriptor = match (self.entry(d, "Subtype").is("Type0"), kid) {
            (true, kid) => kid.and_then(|k| k.dict().map(|d| self.entry(d, "FontDescriptor"))),
            _ => Some(self.entry(d, "FontDescriptor")),
        };
        let program = descriptor.and_then(|o| {
            let d = o.dict()?;
            // A part of a font says which part. TrueType has no need to.
            let part = self.entry(d, "FontName").name().is_some_and(|n| n.get(6) == Some(&b'+'));
            if part && !whole && !d.contains_key(&b"CharSet"[..]) && !d.contains_key(&b"CIDSet"[..]) {
                self.note(Problem::Subset, false);
            }
            ["FontFile", "FontFile2", "FontFile3"].iter().find_map(|k| self.entry(d, k).dict().map(|_| ()))
        });
        if program.is_none() {
            self.facts.fonts.insert(text(self.entry(d, "BaseFont").name()));
        }
    }

    fn note(&mut self, problem: Problem, mended: bool) {
        *self.facts.others.entry(problem).or_insert(true) &= mended;
    }
    /// Look at every object that goes with the page.
    fn reach(&mut self, leaf: &Leaf) {
        let hidden = hidden(self.source);
        let mut seen = BTreeSet::new();
        let mut stack = vec![(leaf.resources.clone(), 0)];
        while let Some((next, mut id)) = stack.pop() {
            if let Object::Ref(n) = next {
                if !seen.insert(n) {
                    continue;
                }
                id = n;
            }
            let object = self.source.resolve(&next);
            if let Some(items) = object.array() {
                stack.extend(items.iter().map(|o| (o.clone(), 0)));
            }
            let Some(d) = object.dict().filter(|d| !foreign(d)) else { continue };
            let names = self.facts.names.contains(&place(d));
            let kept = d.iter().filter(|(k, _)| names || !stays(k));
            stack.extend(kept.map(|(_, v)| (v.clone(), 0)));
            if names {
                continue;
            }
            self.facts.concealed |= self.entry(d, "Type").is("OCG") && hidden.contains(&id);
            // A form that nothing paints directly has resources as well.
            if let Some(d) = self.entry(d, "Resources").dict() {
                self.facts.resources.insert(place(d));
            }
            self.device(&object, d);
        }
    }
    fn device(&mut self, object: &Object, d: &Arc<Dict>) {
        let has = |key: &str| d.contains_key(key.as_bytes());
        let kind = self.entry(d, "Subtype");
        let (image, form) = (kind.is("Image"), kind.is("Form"));
        if let Object::Stream(s) = object {
            let filters = filters::list(self.source, s);
            let uses = |name: &[u8]| filters.iter().any(|f| f.0 == name);
            if uses(b"LZWDecode") {
                let packed = filters::decode(self.source, s);
                self.note(Problem::Lzw, packed.is_some_and(|d| d.rest.iter().all(|f| f.0 != b"LZWDecode")));
            }
            if image && uses(b"JPXDecode") {
                self.note(Problem::Jpx, false);
            }
            // A PostScript object is drawn by its name and cannot go.
            if kind.is("PS") || form && (has("PS") || self.entry(d, "Subtype2").is("PS")) {
                self.note(Problem::Postscript, !kind.is("PS"));
            }
        }
        if image || form {
            if has("OPI") || has("Alternates") || matches!(self.entry(d, "Interpolate"), Object::Bool(true)) {
                self.note(Problem::Controls, true);
            }
            if has("OC") {
                self.note(Problem::Layers, true);
            }
        }
        if self.facts.states.contains(&place(d)) && controls(self.source, d).iter().any(|c| *c) {
            self.note(Problem::Controls, true);
        }
    }
}

/// Which of TR, TR2 and HT a graphics state has in a way that PDF/A forbids.
pub(super) fn controls(source: &Source<'_>, d: &Dict) -> [bool; 3] {
    let set = |key: &str| Some(source.entry(d, key)).filter(|o| !matches!(o, Object::Null) && !o.is("Default"));
    let screen = set("HT").is_some_and(|ht| {
        let field = |key: &str| ht.dict().map_or(Object::Null, |d| source.entry(d, key));
        !matches!(field("HalftoneType").int(), Some(1 | 5)) || !matches!(field("HalftoneName"), Object::Null)
    });
    [d.contains_key(&b"TR"[..]), set("TR2").is_some(), screen]
}

/// The layers that the file shows only if someone asks for them.
pub(super) fn hidden(source: &Source<'_>) -> BTreeSet<u32> {
    let catalog = source.catalog();
    let Some(layers) = catalog.dict().map(|c| source.entry(c, "OCProperties")) else { return BTreeSet::new() };
    let Some(layers) = layers.dict() else { return BTreeSet::new() };
    let ids = |list: Object| {
        let id = |o: &Object| if let Object::Ref(id) = o { Some(*id) } else { None };
        list.array().unwrap_or_default().iter().filter_map(id).collect::<BTreeSet<_>>()
    };
    let shown = source.entry(layers, "D");
    let Some(shown) = shown.dict() else { return BTreeSet::new() };
    let mut out = BTreeSet::new();
    if source.entry(shown, "BaseState").is("OFF") {
        out = ids(source.entry(layers, "OCGs"));
        let on = ids(source.entry(shown, "ON"));
        out.retain(|id| !on.contains(id));
    }
    out.extend(ids(source.entry(shown, "OFF")));
    out
}

/// Whether the file runs something. A placed page does not.
pub(super) fn acts(source: &Source<'_>, leaf: &Leaf) -> bool {
    let has = |d: &Dict, key: &str| d.contains_key(key.as_bytes());
    let scripted = |note: &Object| {
        let note = source.resolve(note);
        let Some(d) = note.dict() else { return false };
        let action = source.entry(d, "A");
        let kind = action.dict().map_or(Object::Null, |a| source.entry(a, "S"));
        has(d, "AA") || kind.is("JavaScript") || kind.is("Launch")
    };
    let catalog = source.catalog();
    let catalog = catalog.dict().is_some_and(|c| {
        let names = source.entry(c, "Names");
        has(c, "OpenAction") || has(c, "AA") || names.dict().is_some_and(|n| has(n, "JavaScript"))
    });
    catalog
        || has(&leaf.dict, "AA")
        || source.entry(&leaf.dict, "Annots").array().is_some_and(|notes| notes.iter().any(scripted))
}
