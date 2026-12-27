//! Copy a page and what it needs into the new file, as a form. The changes
//! that a target asks for are made on the way.
use super::{
    super::file::{File, Ref},
    content::{self, Marks},
    filters,
    inspect::{Facts, controls, foreign, hidden, place, stays},
    object::{Dict, Object, Stream},
    source::{Fault, Leaf, Source},
};
use crate::{CancellationToken, Color, Result};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt::Write,
    sync::Arc,
};

/// What the target does not take as it is.
#[derive(Default)]
pub(super) struct Rules {
    pub marks: Marks,
    /// A colour space to read device RGB with.
    pub rgb: Option<String>,
    /// Without the settings of a device, and without LZW.
    pub archive: bool,
    /// Without the lists of the characters of a font. They may be left out
    /// after PDF/A-1, but not be wrong.
    pub unlisted: bool,
    /// Without transparency, over this paper.
    pub paper: Option<Color>,
}
pub(super) struct Copied {
    pub form: Ref,
    pub size: (f64, f64),
    /// Its layers, and whether the author has switched each off.
    pub layers: Vec<(Ref, bool)>,
    /// Transparent things that are now opaque.
    pub flattened: usize,
}

struct Copy<'c, 'a> {
    source: &'c Source<'a>,
    /// The resources of the page.
    page: &'c Object,
    file: &'c mut File,
    facts: &'c Facts,
    rules: Rules,
    ids: BTreeMap<u32, Ref>,
    queue: VecDeque<(u32, Ref)>,
    hidden: BTreeSet<u32>,
    layers: Vec<(Ref, bool)>,
    flattened: usize,
}

pub(super) fn copy(
    source: &Source<'_>,
    leaf: &Leaf,
    facts: &Facts,
    rules: Rules,
    file: &mut File,
    cancel: &CancellationToken,
) -> Result<std::result::Result<Copied, Fault>> {
    // Before anything is written.
    const LARGE: Fault = Fault::Unreadable("it is too large to read");
    let Some(data) = super::inspect::contents(source, leaf) else {
        return Ok(Err(if source.left() == 0 { LARGE } else { Fault::Unreadable("its page is empty or damaged") }));
    };
    let data = content::settle(&data, rules.marks).unwrap_or(data);
    let mut copy = Copy {
        source,
        page: &leaf.resources,
        file,
        facts,
        rules,
        ids: BTreeMap::new(),
        queue: VecDeque::new(),
        hidden: hidden(source),
        layers: vec![],
        flattened: 0,
    };
    let [x, y, x1, y1] = leaf.area;
    let (w, h) = (x1 - x, y1 - y);
    let (matrix, size) = match leaf.turns {
        1 => ([0., -1., 1., 0., -y, x1], (h, w)),
        2 => ([-1., 0., 0., -1., x1, y1], (w, h)),
        3 => ([0., 1., -1., 0., y1, -x], (h, w)),
        _ => ([1., 0., 0., 1., -x, -y], (w, h)),
    };
    let mut fields = format!("/Type /XObject /Subtype /Form /BBox [{x} {y} {x1} {y1}] /Matrix [");
    for n in matrix {
        write!(fields, " {}", n + 0.)?;
    }
    fields.push_str(" ] /Resources ");
    copy.shared(&mut fields)?;
    let form = copy.file.stream(&fields, &data, true)?;
    while let Some((id, target)) = copy.queue.pop_front() {
        cancel.check()?;
        copy.object(id, target)?;
        // What comes after would be missing without a word.
        if source.left() == 0 {
            return Ok(Err(LARGE));
        }
    }
    Ok(Ok(Copied { form, size, layers: copy.layers, flattened: copy.flattened }))
}

/// Bytes as a name that no reader can take for something else.
fn name(out: &mut String, bytes: &[u8]) -> Result<()> {
    out.push('/');
    for &b in bytes {
        if b.is_ascii_graphic() && !b"#%()/<>[]{}".contains(&b) {
            out.push(b as char)
        } else {
            write!(out, "#{b:02X}")?
        }
    }
    Ok(())
}

impl Copy<'_, '_> {
    fn object(&mut self, id: u32, target: Ref) -> Result<()> {
        let object = self.source.get(id);
        if let Object::Stream(s) = &object {
            return self.stream(s, target);
        }
        if let Some(d) = object.dict()
            && d.get(&b"Type"[..]).is_some_and(|t| t.is("OCG"))
        {
            self.layers.push((target, self.hidden.contains(&id)));
        }
        let mut out = String::new();
        self.value(&mut out, &object)?;
        self.file.write(target, &out)
    }
    fn value(&mut self, out: &mut String, o: &Object) -> Result<()> {
        match o {
            Object::Null => out.push_str("null"),
            Object::Bool(b) => write!(out, "{b}")?,
            Object::Int(n) => write!(out, "{n}")?,
            Object::Real(n) => write!(out, "{n}")?,
            Object::Name(n) => name(out, n)?,
            Object::String(s) => {
                out.push('<');
                for b in s.iter() {
                    write!(out, "{b:02X}")?;
                }
                out.push('>');
            }
            Object::Array(items) => {
                out.push('[');
                for item in items.iter() {
                    out.push(' ');
                    self.value(out, item)?;
                }
                out.push_str(" ]");
            }
            Object::Dict(d) => {
                out.push_str("<<");
                self.entries(out, d, false)?;
                out.push_str(" >>");
            }
            // Only an object of its own can be one.
            Object::Stream(_) => out.push_str("null"),
            Object::Ref(id) => {
                let target = self.source.get(*id);
                if matches!(target, Object::Null) || target.dict().is_some_and(|d| foreign(d)) {
                    out.push_str("null");
                    return Ok(());
                }
                let next = match self.ids.get(id) {
                    Some(&known) => known,
                    None => {
                        let new = self.file.reserve();
                        self.ids.insert(*id, new);
                        self.queue.push_back((*id, new));
                        new
                    }
                };
                write!(out, "{next}")?;
            }
        }
        Ok(())
    }
    /// The resources of the page, for it and for what has none of its own.
    fn shared(&mut self, out: &mut String) -> Result<()> {
        if self.source.resolve(self.page).dict().is_some() {
            return self.value(out, self.page);
        }
        out.push_str("<<");
        self.spaces(out, &Dict::new())?;
        out.push_str(" >>");
        Ok(())
    }
    /// The entries of a dictionary, with the changes that its kind needs.
    fn entries(&mut self, out: &mut String, d: &Arc<Dict>, stream: bool) -> Result<()> {
        let at = place(d);
        if self.facts.names.contains(&at) {
            return self.keep(out, d, |_| true);
        }
        let marks = self.rules.marks;
        if self.facts.resources.contains(&at) {
            self.keep(out, d, |k| !stays(k) && k != b"ColorSpace" && !(marks.layers && k == b"Properties"))?;
            return self.spaces(out, d);
        }
        if self.facts.states.contains(&at) {
            return self.state(out, d);
        }
        let kind = self.source.entry(d, "Subtype");
        let (image, form) = (kind.is("Image"), kind.is("Form"));
        let group = self.source.entry(d, "Group");
        let group = group.dict().filter(|_| form);
        let archive = self.rules.archive && (image || form);
        let opaque = self.rules.paper.is_some();
        let unlisted = self.rules.unlisted;
        // Readers find the names of the page there, but not its meaning of
        // device RGB.
        let lacks = self.rules.rgb.is_some()
            && (form || kind.is("Type3"))
            && self.source.entry(d, "Resources").dict().is_none();
        self.keep(out, d, |k| match k {
            _ if stays(k) => false,
            b"Length" | b"Filter" | b"DecodeParms" | b"F" | b"FFilter" | b"FDecodeParms" if stream => false,
            b"CIDSet" | b"CharSet" => !unlisted,
            b"Resources" => !lacks,
            b"OC" => !marks.layers,
            b"OPI" | b"Alternates" | b"Interpolate" => !archive,
            b"PS" | b"Subtype2" => !(archive && form),
            b"Group" => group.is_none(),
            b"SMask" => !(image && opaque),
            _ => true,
        })?;
        if lacks {
            out.push_str(" /Resources ");
            self.shared(out)?;
        }
        // What a reader takes for granted, and a checker wants to read.
        if kind.is("CIDFontType2") && !d.contains_key(&b"CIDToGIDMap"[..]) {
            out.push_str(" /CIDToGIDMap /Identity");
        }
        if let Some(group) = group.filter(|_| !opaque) {
            out.push_str(" /Group <<");
            let rgb = self.rules.rgb.clone().filter(|_| self.source.entry(group, "CS").is("DeviceRGB"));
            self.keep(out, group, |k| !stays(k) && (rgb.is_none() || k != b"CS"))?;
            if let Some(space) = rgb {
                write!(out, " /CS {space}")?;
            }
            out.push_str(" >>");
        }
        Ok(())
    }
    fn keep(&mut self, out: &mut String, d: &Dict, keep: impl Fn(&[u8]) -> bool) -> Result<()> {
        for (key, value) in d.iter().filter(|(k, _)| keep(k)) {
            out.push(' ');
            name(out, key)?;
            out.push(' ');
            self.value(out, value)?;
        }
        Ok(())
    }
    /// The colour spaces of some resources. Device RGB gets a meaning.
    fn spaces(&mut self, out: &mut String, d: &Dict) -> Result<()> {
        let given = d.get(&b"ColorSpace"[..]);
        let Some(rgb) = self.rules.rgb.clone() else {
            if let Some(given) = given {
                out.push_str(" /ColorSpace ");
                self.value(out, given)?;
            }
            return Ok(());
        };
        let own = self.source.entry(d, "ColorSpace");
        out.push_str(" /ColorSpace <<");
        let mut named = false;
        if let Some(own) = own.dict() {
            named = own.contains_key(&b"DefaultRGB"[..]);
            self.keep(out, own, |_| true)?;
        }
        if !named {
            write!(out, " /DefaultRGB {rgb}")?;
        }
        out.push_str(" >>");
        Ok(())
    }
    fn state(&mut self, out: &mut String, d: &Dict) -> Result<()> {
        let [tr, tr2, screen] = if self.rules.archive { controls(self.source, d) } else { [false; 3] };
        let opaque = self.rules.paper.is_some();
        let faint = |k: &str| opaque && self.source.entry(d, k).number().is_some_and(|n| n < 1.);
        let blend = self.source.entry(d, "BM");
        let mask = self.source.entry(d, "SMask").dict().is_some();
        let changes = [
            ("TR", tr, ""),
            ("TR2", tr2, "/Default"),
            ("HT", screen, ""),
            ("ca", faint("ca"), "1"),
            ("CA", faint("CA"), "1"),
            ("BM", opaque && !matches!(blend, Object::Null) && !blend.is("Normal"), "/Normal"),
            ("SMask", opaque && mask, "/None"),
        ];
        self.flattened += changes[3..].iter().filter(|c| c.1).count();
        self.keep(out, d, |k| !stays(k) && !changes.iter().any(|c| c.1 && c.0.as_bytes() == k))?;
        for (key, _, value) in changes.iter().filter(|c| c.1 && !c.2.is_empty()) {
            write!(out, " /{key} {value}")?;
        }
        Ok(())
    }

    fn stream(&mut self, s: &Stream, target: Ref) -> Result<()> {
        // How the data is packed depends on what happens to it.
        let mut fields = String::new();
        self.entries(&mut fields, &s.dict, true)?;
        if let Some(paper) = self.rules.paper.filter(|_| self.source.entry(&s.dict, "Subtype").is("Image"))
            && let Object::Stream(mask) = self.source.entry(&s.dict, "SMask")
        {
            self.flattened += 1;
            if let Some(pixels) = over(self.source, s, &mask, paper) {
                return self.file.fill(target, &fields, &pixels, true);
            }
        }
        if self.facts.painted.contains(&place(&s.dict))
            && let Some(data) = filters::bytes(self.source, s)
            && let Some(data) = content::settle(&data, self.rules.marks)
        {
            return self.file.fill(target, &fields, &data, true);
        }
        if self.rules.archive
            && filters::list(self.source, s).iter().any(|f| f.0 == b"LZWDecode")
            && let Some(plain) = filters::decode(self.source, s)
        {
            if plain.rest.is_empty() {
                return self.file.fill(target, &fields, &plain.data, true);
            }
            let mut left = format!("{fields} /Filter [");
            for (filter, _) in &plain.rest {
                left.push(' ');
                name(&mut left, filter)?;
            }
            left.push_str(" ] /DecodeParms [");
            for (_, settings) in &plain.rest {
                left.push(' ');
                self.value(&mut left, settings)?;
            }
            left.push_str(" ]");
            return self.file.fill(target, &left, &plain.data, false);
        }
        self.keep(&mut fields, &s.dict, |k| matches!(k, b"Filter" | b"DecodeParms"))?;
        self.file.fill(target, &fields, self.source.raw(s), false)
    }
}

/// The samples of a picture over the paper. `None` for a picture whose
/// samples are not bytes of plain colours.
fn over(source: &Source<'_>, picture: &Stream, mask: &Stream, paper: Color) -> Option<Vec<u8>> {
    let size = |s: &Stream| {
        let side =
            |key: &str| usize::try_from(source.entry(&s.dict, key).int()?).ok().filter(|n| (1..1 << 16).contains(n));
        Some((side("Width")?, side("Height")?))
    };
    let samples = |s: &Stream, channels: usize| {
        let plain = match source.entry(&s.dict, "Decode") {
            Object::Null => true,
            given => {
                let mut values = given.array()?.iter().enumerate();
                values.all(|(i, v)| source.resolve(v).number() == Some((i % 2) as f64))
            }
        };
        let (w, h) = size(s)?;
        let bytes = source.entry(&s.dict, "BitsPerComponent").int() == Some(8);
        let data = filters::bytes(source, s).filter(|_| plain && bytes)?;
        (data.len() >= w * h * channels).then_some(data)
    };
    let [r, g, b] = [paper.r, paper.g, paper.b];
    let gray = (0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b)).round() as u8;
    let space = source.entry(&picture.dict, "ColorSpace");
    let part = |i: usize| space.array().and_then(|a| a.get(i)).map_or(Object::Null, |o| source.resolve(o));
    let kind = if space.array().is_some() { part(0) } else { space.clone() };
    // Where there is no ink, a subtractive space shows the paper.
    let ground = match kind.name()? {
        b"DeviceRGB" | b"CalRGB" => vec![r, g, b],
        b"DeviceGray" | b"CalGray" => vec![gray],
        b"DeviceCMYK" => vec![0; 4],
        b"ICCBased" => match source.entry(part(1).dict()?, "N").int()? {
            1 => vec![gray],
            3 => vec![r, g, b],
            4 => vec![0; 4],
            _ => return None,
        },
        b"Separation" => vec![0],
        b"DeviceN" => vec![0; part(1).array()?.len()],
        _ => return None,
    };
    if ground.is_empty() || mask.dict.contains_key(&b"Matte"[..]) {
        return None;
    }
    let ((w, h), (mw, mh), n) = (size(picture)?, size(mask)?, ground.len());
    let (mut data, alpha) = (samples(picture, n)?, samples(mask, 1)?);
    data.truncate(w * h * n);
    for (i, pixel) in data.chunks_exact_mut(n).enumerate() {
        let a = u32::from(alpha[(i / w) * mh / h * mw + (i % w) * mw / w]);
        for (v, back) in pixel.iter_mut().zip(&ground) {
            *v = ((u32::from(*v) * a + u32::from(*back) * (255 - a) + 127) / 255) as u8;
        }
    }
    Some(data)
}
