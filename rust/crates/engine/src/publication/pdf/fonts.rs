//! Map the shaped glyph ids to compact CIDs in first-paint order. Preserve
//! the original Unicode cluster separately from the font's nominal cmap.
mod clusters;
use super::file::{File, Ref, name};
use crate::{CancellationToken, Diagnostic, Error, FontFace, FontId, Result};
pub(super) use clusters::{shared, show};
use postext_shaping::ttf_parser::{Face, GlyphId};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::fmt::Write;
use subsetter::GlyphRemapper;

#[derive(Default)]
pub(super) struct Fonts<'a> {
    text: BTreeMap<FontId, Font<'a>>,
    aliases: BTreeMap<FontId, FontId>,
    fields: BTreeMap<FontId, Font<'a>>,
    tasks: BTreeSet<u16>,
}

fn equivalent(a: &FontFace, b: &FontFace) -> bool {
    a.descriptor().index == b.descriptor().index
        && a.descriptor().axes == b.descriptor().axes
        && (std::sync::Arc::ptr_eq(a.bytes(), b.bytes()) || a.bytes() == b.bytes())
}
impl<'a> Fonts<'a> {
    pub fn select(&mut self, file: &mut File, id: FontId, face: &'a FontFace) -> Result<&mut Font<'a>> {
        let first = *self
            .aliases
            .entry(id)
            .or_insert_with(|| self.text.iter().find(|(_, f)| equivalent(f.face, face)).map_or(id, |(&k, _)| k));
        Ok(match self.text.entry(first) {
            Entry::Occupied(o) => o.into_mut(),
            Entry::Vacant(v) => {
                if !face.embedding().outlines {
                    return Err(Error::Export(format!("embedding forbidden by {}", face.descriptor().family)));
                }
                v.insert(Font {
                    id: file.reserve(),
                    vertical: None,
                    vertical_x: BTreeMap::new(),
                    face,
                    sfnt: face.open()?,
                    subset: face.embedding().subset,
                    mapper: GlyphRemapper::new(),
                    text: BTreeMap::new(),
                    decoration: BTreeMap::new(),
                    silent: BTreeSet::new(),
                    missing: None,
                    space: OnceCell::new(),
                    readings: Readings::default(),
                })
            }
        })
    }
    /// Default appearance fonts stay separate from the page subsets. A
    /// form filler must be able to type letters absent from the source.
    pub fn field(
        &mut self,
        file: &mut File,
        id: FontId,
        face: &'a FontFace,
        cancel: &CancellationToken,
    ) -> Result<Option<FontId>> {
        if let Some((&first, _)) = self.fields.iter().find(|(_, f)| equivalent(f.face, face)) {
            return Ok(Some(first));
        }
        let rights = face.embedding();
        if !rights.outlines
            || !rights.editable
            || face.bytes().starts_with(b"ttcf")
            || !face.descriptor().axes.is_empty()
        {
            return Ok(None);
        }
        let sfnt = face.open()?;
        if sfnt.tables().glyf.is_none() {
            return Ok(None);
        }
        let mut font = Font {
            id: file.reserve(),
            vertical: None,
            vertical_x: BTreeMap::new(),
            face,
            sfnt: sfnt.clone(),
            subset: false,
            mapper: GlyphRemapper::new(),
            text: BTreeMap::new(),
            decoration: BTreeMap::new(),
            silent: BTreeSet::new(),
            missing: None,
            space: OnceCell::new(),
            readings: Readings::default(),
        };
        // The entire cmap stays in the embedded SFNT. Give fill software
        // a reverse Unicode map for BMP text as well. Use bounded point
        // lookups, not iteration over ranges controlled by a font file.
        for u in 32u16..=0xfffd {
            if u.is_multiple_of(1024) {
                cancel.check()?
            }
            if let Some(c) = char::from_u32(u32::from(u))
                && !c.is_control()
                && !(0xfdd0..=0xfdef).contains(&u)
                && let Some(g) = sfnt.glyph_index(c)
                && g.0 != 0
            {
                font.text.entry(g.0).or_insert_with(|| vec![u]);
            }
        }
        self.fields.insert(id, font);
        Ok(Some(id))
    }
    pub fn editable(&mut self, id: FontId) -> Result<&mut Font<'a>> {
        self.fields.get_mut(&id).ok_or_else(|| Error::Export("unregistered form font".into()))
    }
    pub fn task(&mut self, data: &mut String, task: crate::TaskMark, scale: f64) -> Result<()> {
        self.tasks.insert(task.weight);
        let code = if task.checked { "02" } else { "01" };
        let side = super::file::Num(100. * scale);
        writeln!(data, "BT /Task{} {side} Tf 1 0 0 -1 0 {side} Tm <{code}> Tj ET", task.weight)?;
        Ok(())
    }
    /// What each face lacks among the characters that the pages show, in words.
    pub fn missing(&self) -> impl Iterator<Item = Diagnostic> + '_ {
        const LISTED: usize = 12;
        self.text.values().chain(self.fields.values()).filter_map(|font| {
            let (face, missing) = (font.face.descriptor(), font.missing.as_ref()?);
            let report = |message| {
                Diagnostic::warning("missingGlyph", message)
                    .with("family", face.family.as_ref())
                    .with("weight", face.weight)
                    .with("style", if face.italic { "italic" } else { "normal" })
                    .with("characters", serde_json::json!(missing))
            };
            let mut text = format!("\"{}\" {}", face.family, face.weight);
            text.push_str(if face.italic { " italic" } else { "" });
            // Some part of a cluster, whose text the other parts have.
            if missing.is_empty() {
                return Some(report(text + " has no glyph for part of a sign"));
            }
            let count = missing.len();
            let _ = write!(text, " has no glyph for {count} character{} (", if count == 1 { "" } else { "s" });
            for (n, &c) in missing.iter().take(LISTED).enumerate() {
                text.push_str(if n == 0 { "" } else { " " });
                let _ = if c.is_whitespace() || c.is_control() || matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..) {
                    write!(text, "U+{:04X}", u32::from(c))
                } else {
                    write!(text, "{c}")
                };
            }
            text.push_str(if count > LISTED { " …)" } else { ")" });
            Some(report(text))
        })
    }
    pub fn write(self, file: &mut File, old: bool, cancel: &CancellationToken) -> Result<Ref> {
        let mut resources = String::from("<<");
        for (alias, primary) in self.aliases {
            let font = &self.text[&primary];
            write!(resources, " /F{} {}", alias.index(), font.id)?;
            if let Some(vertical) = font.vertical {
                write!(resources, " /V{} {vertical}", alias.index())?;
            }
            for (slot, (reference, _)) in font.readings.maps.iter().enumerate() {
                write!(resources, " /I{}_{slot} {reference}", alias.index())?;
            }
        }
        for (id, font) in self.text {
            cancel.check()?;
            font.write(file, id.index(), old)?;
        }
        for (id, font) in self.fields {
            cancel.check()?;
            write!(resources, " /E{} {}", id.index(), font.id)?;
            font.write(file, id.index(), old)?;
        }
        if !self.tasks.is_empty() {
            let unicode = file.stream("", TASK_MAP, false)?;
            for weight in self.tasks {
                cancel.check()?;
                let id = task_font(file, weight, unicode)?;
                write!(resources, " /Task{weight} {id}")?;
            }
        }
        resources.push_str(" >>");
        file.add(&resources)
    }
}
/// One page font can use the same embedded CIDFont with several logical
/// readings of a CID. No extra font program, widths or outlines are embedded.
/// The nth conflicting reading of each CID goes into the nth sparse CMap.
#[derive(Default)]
struct Readings {
    slots: BTreeMap<u16, BTreeMap<Vec<u16>, usize>>,
    maps: Vec<(Ref, BTreeMap<u16, Vec<u16>>)>,
}

impl Readings {
    fn register(&mut self, file: &mut File, cid: u16, text: &[u16]) -> usize {
        let options = self.slots.entry(cid).or_default();
        if let Some(&slot) = options.get(text) {
            return slot;
        }
        let slot = options.len();
        if slot == self.maps.len() {
            self.maps.push((file.reserve(), BTreeMap::new()));
        }
        options.insert(text.to_vec(), slot);
        self.maps[slot].1.insert(cid, text.to_vec());
        slot
    }
}

pub(super) struct Font<'a> {
    pub id: Ref,
    pub vertical: Option<Ref>,
    vertical_x: BTreeMap<u16, u32>,
    face: &'a FontFace,
    sfnt: Face<'a>,
    subset: bool,
    mapper: GlyphRemapper,
    text: BTreeMap<u16, Vec<u16>>,
    decoration: BTreeMap<u16, Vec<u16>>,
    /// Glyphs shown without a character of their own.
    silent: BTreeSet<u16>,
    /// The characters shown as the glyph that stands for a missing one, once
    /// that glyph is shown.
    missing: Option<BTreeSet<char>>,
    space: OnceCell<Option<u16>>,
    readings: Readings,
}
/// What a glyph without a character reads as: COMBINING GRAPHEME JOINER,
/// which changes neither the text nor how its letters join. A span or another
/// glyph has the text. PDF/A and PDF/UA ask a value for every glyph shown.
const NO_CHARACTER: u16 = 0x34f;
fn tag(mut ordinal: usize) -> String {
    let mut tag = String::with_capacity(7);
    for _ in 0..6 {
        tag.push((b'A' + (ordinal % 26) as u8) as char);
        ordinal /= 26
    }
    tag.push('+');
    tag
}
impl Font<'_> {
    // The width array and TJ must use exactly the same rounding.
    pub fn width(&self, gid: u16) -> f64 {
        let v = self.sfnt.glyph_hor_advance(GlyphId(gid)).unwrap_or_default();
        (f64::from(v) * 1000. / f64::from(self.sfnt.units_per_em())).round()
    }
    // Some PDF readers truncate the implicit half width to an integer.
    // Declare that integral origin for odd widths and use it in the
    // text matrix too. No extra vertical metric is needed otherwise.
    pub fn vertical_x(&mut self, gid: u16) -> f64 {
        let width = self.width(gid) as u32;
        let x = width / 2;
        if !width.is_multiple_of(2) {
            let cid = self.remap(gid);
            self.vertical_x.entry(cid).or_insert(x);
        }
        f64::from(x)
    }

    fn remap(&mut self, gid: u16) -> u16 {
        let compact = self.mapper.remap(gid);
        if self.subset { compact } else { gid }
    }
    /// The glyph of the word space always reads as one. A joiner or a fixed
    /// space can have the same glyph and be shown first.
    fn is_space(&self, gid: u16) -> bool {
        *self.space.get_or_init(|| self.sfnt.glyph_index(' ').map(|g| g.0).filter(|&g| g != 0)) == Some(gid)
    }
    pub fn matches_mapping(&self, gid: u16, text: &[u16]) -> bool {
        if text.is_empty() || text.len() > 256 {
            return false;
        }
        let cid = if self.subset { self.mapper.get(gid) } else { Some(gid) };
        cid.and_then(|k| self.text.get(&k)).map_or_else(|| !self.is_space(gid) || text == [32], |prior| prior == text)
    }
    /// TrueType fonts forbidding subsetting retain the original GIDs.
    pub fn cid(&mut self, gid: u16, text: &[u16]) -> u16 {
        let cid = self.remap(gid);
        if gid == 0 {
            let read = char::decode_utf16(text.iter().copied()).flatten();
            self.missing.get_or_insert_default().extend(read);
        }
        if !text.is_empty() && text.len() <= 256 {
            if !self.text.contains_key(&cid) {
                let text = if self.is_space(gid) { &[32] } else { text };
                self.text.insert(cid, text.to_vec());
            }
        } else {
            self.silent.insert(cid);
        }
        cid
    }
    /// A later semantic use of this CID must still be able to supply its
    /// own reading. Merge decorative fallbacks only when closing the font.
    pub fn leader(&mut self, cid: u16, text: &[u16]) {
        if !self.text.contains_key(&cid) && !text.is_empty() && text.len() <= 256 {
            self.decoration.entry(cid).or_insert_with(|| text.to_vec());
        }
    }
    /// Give a single cluster another logical reading on this occurrence.
    pub fn reading(&mut self, file: &mut File, gid: u16, normal: &[u16], logical: &[u16]) -> usize {
        let cid = self.cid(gid, normal);
        self.readings.register(file, cid, logical)
    }
    fn unicode(mapping: &BTreeMap<u16, Vec<u16>>) -> Result<String> {
        let mut s = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        for (i, (cid, units)) in mapping.iter().enumerate() {
            if i % 100 == 0 {
                writeln!(s, "{} beginbfchar", (mapping.len() - i).min(100))?
            }
            write!(s, "<{cid:04X}> <")?;
            for u in units {
                write!(s, "{u:04X}")?
            }
            s.push_str(">\n");
            if i % 100 == 99 || i + 1 == mapping.len() {
                s.push_str("endbfchar\n")
            }
        }
        s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        Ok(s)
    }
    fn write(mut self, file: &mut File, ordinal: usize, old: bool) -> Result<()> {
        let face = self.face;
        let f = &self.sfnt;
        let subset = self.subset;
        let cff = f.tables().cff.is_some();
        let data;
        let bytes = if subset {
            data = subset_face(face, &self.mapper)?;
            data.as_slice()
        } else {
            if cff || face.bytes().starts_with(b"ttcf") || !face.descriptor().axes.is_empty() {
                return Err(Error::Unsupported("full embedding for this font format".into()));
            }
            face.bytes().as_ref()
        };
        let base = face.postscript_name().unwrap_or(&face.descriptor().family);
        let base = name(&format!("{}{base}", if subset { tag(ordinal) } else { String::new() }));
        let scale = 1000. / f64::from(f.units_per_em());
        let metric = |v: i16| (v as f64 * scale).round() as i32;
        let bbox = f.global_bounding_box();
        let mut flags = 4;
        if f.is_monospaced() {
            flags |= 1
        }
        if f.is_italic() {
            flags |= 64
        }
        let mut widths = String::new();
        let mut previous = None;
        let glyphs: Box<dyn Iterator<Item = u16> + '_> =
            if subset { Box::new(self.mapper.remapped_gids()) } else { Box::new(0..f.number_of_glyphs()) };
        for gid in glyphs {
            let cid = if subset { self.mapper.get(gid).unwrap() } else { gid };
            if previous != Some(cid) {
                if previous.is_some() {
                    widths.push(']')
                }
                write!(widths, " {cid} [")?;
            }
            write!(widths, " {}", self.width(gid) as i32)?;
            previous = cid.checked_add(1)
        }
        if previous.is_some() {
            widths.push(']')
        }
        let (kind, embed, map) = if cff {
            let raw = Face::parse(bytes, 0).map_err(|_| Error::InvalidFont("CFF subset".into()))?;
            let cff = raw
                .raw_face()
                .table(postext_shaping::ttf_parser::Tag::from_bytes(b"CFF "))
                .ok_or_else(|| Error::InvalidFont("missing CFF".into()))?;
            let font = file.stream("/Subtype /CIDFontType0C", cff, true)?;
            ("CIDFontType0", format!("/FontFile3 {font}"), "")
        } else {
            let font = file.stream(&format!("/Length1 {}", bytes.len()), bytes, true)?;
            ("CIDFontType2", format!("/FontFile2 {font}"), " /CIDToGIDMap /Identity")
        };
        let mut descriptor = format!(
            "<< /Type /FontDescriptor /FontName {base} /Flags {flags} /FontBBox [{} {} {} {}] /Ascent {} /Descent {} /CapHeight {} /ItalicAngle {} /StemV 80 {embed}",
            metric(bbox.x_min),
            metric(bbox.y_min),
            metric(bbox.x_max),
            metric(bbox.y_max),
            metric(f.ascender()),
            metric(f.descender()),
            metric(f.capital_height().unwrap_or_else(|| f.ascender())),
            f.italic_angle()
        );
        if old && subset {
            let size = Face::parse(bytes, 0)
                .map_err(|_| Error::InvalidFont("invalid subset".into()))?
                .number_of_glyphs() as usize;
            let mut used = vec![0xff; size.div_ceil(8)];
            if !size.is_multiple_of(8)
                && let Some(byte) = used.last_mut()
            {
                *byte <<= 8 - size % 8
            }
            write!(descriptor, " /CIDSet {}", file.stream("", &used, true)?)?;
        }
        descriptor.push_str(" >>");
        let desc = file.add(&descriptor)?;
        for (cid, units) in self.decoration {
            self.text.entry(cid).or_insert(units);
        }
        for cid in std::mem::take(&mut self.silent) {
            self.text.entry(cid).or_insert_with(|| vec![NO_CHARACTER]);
        }
        let unicode = file.stream("", Self::unicode(&self.text)?.as_bytes(), true)?;
        // PDF vertical position and displacement in thousandths of
        // an em. Both resources share this font program and its widths.
        let mut vertical = String::new();
        if self.vertical.is_some() {
            vertical.push_str(" /DW2 [880 -1000]");
            if !self.vertical_x.is_empty() {
                vertical.push_str(" /W2 [");
                for (cid, x) in self.vertical_x {
                    write!(vertical, " {cid} [-1000 {x} 880]")?;
                }
                vertical.push_str(" ]");
            }
        }
        let cid=file.add(&format!("<< /Type /Font /Subtype /{kind} /BaseFont {base} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {desc} /DW 1000 /W [{widths} ]{vertical}{map} >>"))?;
        let suffix = if cff { "-Identity-H" } else { "" };
        let write_font = |file: &mut File, id: Ref, map: Ref| {
            file.write(id,&format!("<< /Type /Font /Subtype /Type0 /BaseFont {base}{suffix} /Encoding /Identity-H /DescendantFonts [{cid}] /ToUnicode {map} >>"))
        };
        write_font(file, self.id, unicode)?;
        if let Some(vertical) = self.vertical {
            let suffix = if cff { "-Identity-V" } else { "" };
            file.write(vertical, &format!("<< /Type /Font /Subtype /Type0 /BaseFont {base}{suffix} /Encoding /Identity-V /DescendantFonts [{cid}] /ToUnicode {unicode} >>"))?;
        }
        for (reference, map) in &self.readings.maps {
            let reading = file.stream("", Self::unicode(map)?.as_bytes(), true)?;
            write_font(file, *reference, reading)?;
        }
        Ok(())
    }
}
pub(in crate::publication) fn subset_face(face: &FontFace, mapper: &GlyphRemapper) -> Result<Vec<u8>> {
    let descriptor = face.descriptor();
    let result = if !descriptor.axes.is_empty() || face.open()?.tables().cff2.is_some() {
        #[cfg(not(feature = "pdf-variations"))]
        return Err(Error::Unsupported("enable pdf-variations to instantiate this face".into()));
        #[cfg(feature = "pdf-variations")]
        {
            let axes = descriptor.axes.iter().map(|(tag, v)| (subsetter::Tag::new(tag), *v)).collect::<Vec<_>>();
            subsetter::subset_with_variations(face.bytes(), descriptor.index, &axes, mapper)
        }
    } else {
        subsetter::subset(face.bytes(), descriptor.index, mapper)
    };
    result.map_err(|e| Error::InvalidFont(format!("subsetting {}: {e}", descriptor.family)))
}

// The same one-byte Unicode mapping works for every stroke weight.
const TASK_MAP: &[u8] = b"/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Postext-Task-UCS def
/CMapType 2 def
1 begincodespacerange
<00> <FF>
endcodespacerange
2 beginbfchar
<01> <2610>
<02> <2611>
endbfchar
endcmap
CMapName currentdict /CMap defineresource pop
end
end
";

fn task_font(file: &mut File, weight: u16, unicode: Ref) -> Result<Ref> {
    let mut glyph = |checked| -> Result<Ref> {
        let task = crate::TaskMark { weight, checked };
        let (outline, tick) = task.paths();
        // Uncoloured stencil, with a design-space origin on the baseline.
        let mut data = String::from("100 0 0 0 100 100 d1\n1 0 0 -1 0 100 cm\n");
        writeln!(data, "{} w", super::file::Num(task.stroke(100.)))?;
        super::path::path(&mut data, outline, 1.)?;
        data.push_str("S\n");
        if let Some(tick) = tick {
            data.push_str("1 J 1 j\n");
            super::path::path(&mut data, tick, 1.)?;
            data.push_str("S\n");
        }
        file.stream("", data.as_bytes(), false)
    };
    let empty = glyph(false)?;
    let checked = glyph(true)?;
    file.add(&format!(
        "<< /Type /Font /Subtype /Type3 /Name /Task{weight} \
        /FontBBox [0 0 100 100] /FontMatrix [0.01 0 0 0.01 0 0] \
        /CharProcs << /uni2610 {empty} /uni2611 {checked} >> \
        /Encoding << /Type /Encoding /Differences [1 /uni2610 /uni2611] >> \
        /FirstChar 1 /LastChar 2 /Widths [100 100] /Resources << >> /ToUnicode {unicode} >>"
    ))
}

#[test]
fn the_vertical_origin_and_text_matrix_use_the_same_integral_metric() {
    const JP: &[u8] =
        include_bytes!("../../../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
    let mut library = crate::FontLibrary::new();
    let id = library.register("Noto Serif JP", JP).unwrap();
    let face = library.get(id).unwrap();
    for subset in [true, false] {
        let mut file = File::new("1.7", 1_000_000, Vec::new()).unwrap();
        let mut fonts = Fonts::default();
        let font = fonts.select(&mut file, id, face).unwrap();
        font.subset = subset;
        font.vertical = Some(file.reserve());
        let even = font.sfnt.glyph_index('本').unwrap().0;
        let odd = font.sfnt.glyph_index('1').unwrap().0;
        assert_eq!(font.vertical_x(even), 500.);
        font.cid(even, &[0x672c]);
        assert_eq!(font.vertical_x(odd), 235.);
        let cid = font.cid(odd, &[0x31]);
        assert_eq!(font.vertical_x(odd), 235.);
        assert_eq!(cid == odd, !subset);
        let resources = fonts.write(&mut file, false, &CancellationToken::new()).unwrap();
        let raw = file.finish(resources, None).unwrap();
        let bytes = String::from_utf8_lossy(&raw);
        assert!(bytes.contains(&format!("/DW2 [880 -1000] /W2 [ {cid} [-1000 235 880] ]")));
    }
}
