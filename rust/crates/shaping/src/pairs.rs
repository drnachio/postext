//! The kerning of a variable font at one place of its axes.
//!
//! `ttf-parser` 0.25 reads the variation of a glyph pair (`PairPos` format 1)
//! from the start of its records, and the offset counts from the start of
//! their set. It finds none, so the pair keeps the kerning of the default
//! instance. The values of an instance are written here into its own copy of
//! the table. The parser goes on without the variations.
use rustybuzz::ttf_parser::{Face, RawFaceTables, Tag};

const VARIATION: u16 = 0x8000;
/// Pairs to read in one font. A sound one has fewer.
const PAIRS: usize = 1 << 20;

struct Table<'a>(&'a [u8]);

impl Table<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        self.0.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }
    fn offset(&self, at: usize) -> Option<usize> {
        self.u16(at).map(usize::from)
    }
    /// Entries of a list of offsets from `base`, whose count is at `at`.
    fn list(&self, base: usize, at: usize) -> impl Iterator<Item = usize> {
        let count = self.offset(at).unwrap_or(0);
        (0..count).filter_map(move |i| self.offset(at + 2 + i * 2).filter(|&o| o != 0).map(|o| base + o))
    }
    /// The subtables that adjust pairs, those of an extension included.
    fn pairs(&self) -> impl Iterator<Item = usize> {
        let lookups = self.offset(8).filter(|&o| o != 0);
        lookups.into_iter().flat_map(|at| self.list(at, at)).flat_map(move |lookup| {
            let kind = self.u16(lookup);
            self.list(lookup, lookup + 4).filter_map(move |sub| match kind? {
                2 => Some(sub),
                9 if self.u16(sub + 2)? == 2 => {
                    let far = usize::from(self.u16(sub + 4)?) << 16 | self.offset(sub + 6)?;
                    sub.checked_add(far)
                }
                _ => None,
            })
        })
    }
}

/// The adjustments of `face` for its present coordinates. None where no pair
/// of glyphs has a variation of its own.
fn settled(gpos: &[u8], face: &Face<'_>) -> Option<Vec<u8>> {
    let gdef = face.tables().gdef?;
    let table = Table(gpos);
    let mut own: Option<Vec<u8>> = None;
    let mut left = PAIRS;
    for sub in table.pairs().filter(|&s| table.u16(s) == Some(1)) {
        let (Some(first), Some(second)) = (table.u16(sub + 4), table.u16(sub + 6)) else { continue };
        if (first | second) & 0xf0 == 0 {
            continue;
        }
        let fields = |format: u16| (format & 0xff).count_ones() as usize;
        let size = 2 + 2 * (fields(first) + fields(second));
        for set in table.list(sub, sub + 8) {
            let count = table.offset(set).unwrap_or(0).min(left);
            left -= count;
            for i in 0..count {
                let mut record = set + 2 + i * size + 2;
                for format in [first, second] {
                    for axis in (0..4).filter(|axis| format >> axis & 0x11 == 0x11) {
                        let place = |bit: u16| record + 2 * fields(format & ((1 << bit) - 1));
                        let Some(device) = table.offset(place(axis + 4)).filter(|&o| o != 0) else { continue };
                        let device = set + device;
                        if table.u16(device + 4) != Some(VARIATION) {
                            continue;
                        }
                        let value = table.u16(place(axis)).zip(table.u16(device)).zip(table.u16(device + 2));
                        let Some(((value, outer), inner)) = value else { continue };
                        let delta = gdef.glyph_variation_delta(outer, inner, face.variation_coordinates());
                        let delta = delta.map_or(0, |d| d.round() as i16);
                        if delta != 0 {
                            let next = (value as i16).saturating_add(delta).to_be_bytes();
                            own.get_or_insert_with(|| gpos.to_vec())[place(axis)..][..2].copy_from_slice(&next);
                        }
                    }
                    record += 2 * fields(format);
                }
            }
        }
    }
    own
}

/// The table of glyph positions of an instance, where it needs its own.
pub(crate) fn positions(face: &Face<'_>) -> Option<Vec<u8>> {
    settled(face.raw_face().table(Tag::from_bytes(b"GPOS"))?, face)
}

/// `face` with another table of glyph positions, at its default coordinates.
pub(crate) fn with_positions<'a>(face: &Face<'a>, gpos: &'a [u8]) -> Option<Face<'a>> {
    let raw = face.raw_face();
    let table = |tag: &[u8; 4]| raw.table(Tag::from_bytes(tag));
    Face::from_raw_tables(RawFaceTables {
        head: table(b"head")?,
        hhea: table(b"hhea")?,
        maxp: table(b"maxp")?,
        bdat: table(b"bdat"),
        bloc: table(b"bloc"),
        cbdt: table(b"CBDT"),
        cblc: table(b"CBLC"),
        cff: table(b"CFF "),
        cmap: table(b"cmap"),
        colr: table(b"COLR"),
        cpal: table(b"CPAL"),
        ebdt: table(b"EBDT"),
        eblc: table(b"EBLC"),
        glyf: table(b"glyf"),
        hmtx: table(b"hmtx"),
        kern: table(b"kern"),
        loca: table(b"loca"),
        name: table(b"name"),
        os2: table(b"OS/2"),
        post: table(b"post"),
        sbix: table(b"sbix"),
        stat: table(b"STAT"),
        svg: table(b"SVG "),
        vhea: table(b"vhea"),
        vmtx: table(b"vmtx"),
        vorg: table(b"VORG"),
        gdef: table(b"GDEF"),
        gpos: Some(gpos),
        gsub: table(b"GSUB"),
        math: table(b"MATH"),
        ankr: table(b"ankr"),
        feat: table(b"feat"),
        kerx: table(b"kerx"),
        morx: table(b"morx"),
        trak: table(b"trak"),
        avar: table(b"avar"),
        cff2: table(b"CFF2"),
        fvar: table(b"fvar"),
        gvar: table(b"gvar"),
        hvar: table(b"HVAR"),
        mvar: table(b"MVAR"),
        vvar: table(b"VVAR"),
    })
    .ok()
}
