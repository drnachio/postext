//! Build a static, complete editable face. All source tables are borrowed
//! from the registered instance. Bound the total before allocating a copy.
use super::{Slot, names};
use crate::{Error, FontFace, Result};
use std::collections::BTreeMap;
use std::fmt::Write;

type Tables<'a> = BTreeMap<[u8; 4], &'a [u8]>;

fn invalid() -> Error {
    Error::InvalidFont("malformed TrueType tables".into())
}
fn short(s: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([s[at], s[at + 1]])
}
fn long(s: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(s[at..at + 4].try_into().unwrap())
}
fn family_class(os: &[u8], fixed: bool) -> &'static str {
    if fixed {
        return "modern";
    }
    match os[30] {
        1..=5 | 7 => "roman",
        8 => "swiss",
        10 => "script",
        9 | 12 => "decorative",
        _ => match (os[32], os[33]) {
            (3, _) => "script",
            (4 | 5, _) => "decorative",
            (2, 11..=15) => "swiss",
            (2, 2..) => "roman",
            _ => "auto",
        },
    }
}

/// Windows metrics used by Word for a single line. This is independent
/// of support for line multiples in a flowing document.
pub(super) fn extents(face: &FontFace) -> Option<(f64, f64)> {
    use postext_shaping::ttf_parser::Tag;
    let font = face.open().ok()?;
    let raw = font.raw_face();
    let em = f64::from(font.units_per_em());
    if let Some(os) = raw.table(Tag::from_bytes(b"OS/2")).filter(|t| t.len() >= 78) {
        let (a, d) = (short(os, 74), short(os, 76));
        if a != 0 || d != 0 {
            return Some((f64::from(a) / em, f64::from(d) / em));
        }
    }
    let h = raw.table(Tag::from_bytes(b"hhea")).filter(|t| t.len() >= 8)?;
    Some((f64::from(short(h, 4) as i16) / em, f64::from(short(h, 6) as i16).abs() / em))
}

/// Use a line multiple only when a reader following hhea and a reader
/// following the OS/2 metrics agree to within one font unit.
pub(super) fn line_em(face: &FontFace) -> Option<f64> {
    use postext_shaping::ttf_parser::Tag;
    let font = face.open().ok()?;
    let raw = font.raw_face();
    let os = raw.table(Tag::from_bytes(b"OS/2"))?;
    let hh = raw.table(Tag::from_bytes(b"hhea"))?;
    if hh.len() < 10 || os.len() < 78 {
        return None;
    }
    let signed = |s: &[u8], at| i32::from(short(s, at) as i16);
    let own = signed(hh, 4) - signed(hh, 6) + signed(hh, 8);
    let typo = signed(os, 68) - signed(os, 70) + signed(os, 72);
    let win = i32::from(short(os, 74)) + i32::from(short(os, 76));
    if own <= 0 || own.abs_diff(typo) > 1 || (short(os, 62) & 0x80 == 0 && own.abs_diff(win) > 1) {
        return None;
    }
    Some(f64::from(own) / f64::from(font.units_per_em()))
}

fn symbol(cmap: &[u8]) -> bool {
    if cmap.len() < 4 {
        return false;
    }
    let mut symbol = false;
    for entry in cmap[4..].as_chunks::<8>().0.iter().take(short(cmap, 2) as usize) {
        match (short(entry, 0), short(entry, 2)) {
            (3, 0) => symbol = true,
            (3, 1 | 10) | (0, _) => return false,
            _ => (),
        }
    }
    symbol
}
fn properties(tables: &Tables<'_>) -> Result<String> {
    let os = tables[b"OS/2"];
    let fixed = tables.get(b"post").is_some_and(|s| s.len() >= 16 && long(s, 12) != 0);
    let pitch = if fixed { "fixed" } else { "variable" };
    let charset = if symbol(tables[b"cmap"]) { "02" } else { "00" };
    let family = family_class(os, fixed);
    let mut s = String::from(r#"<w:panose1 w:val=""#);
    for byte in &os[32..42] {
        write!(s, "{byte:02X}")?;
    }
    write!(s, r#""/><w:charset w:val="{charset}"/><w:family w:val="{family}"/><w:pitch w:val="{pitch}"/><w:sig"#)?;
    for (i, at) in [42, 46, 50, 54].into_iter().enumerate() {
        write!(s, r#" w:usb{i}="{:08X}""#, long(os, at))?;
    }
    let (a, b) = if short(os, 0) >= 1 && os.len() >= 86 { (long(os, 78), long(os, 82)) } else { (1, 0) };
    write!(s, r#" w:csb0="{a:08X}" w:csb1="{b:08X}"/>"#)?;
    Ok(s)
}

/// OpenType checksums use wrapping big-endian words, including padding.
fn checksum(src: &[u8]) -> u32 {
    src.as_chunks::<4>().0.iter().fold(0u32, |v, word| v.wrapping_add(long(word, 0)))
}

fn write(tables: &Tables<'_>, slot: Slot, limit: usize) -> Result<Vec<u8>> {
    let count = tables.len();
    if !(1..=4095).contains(&count) {
        return Err(invalid());
    }
    let mut offset = 12 + count * 16;
    let size = tables
        .values()
        .try_fold(offset, |n, bytes| n.checked_add(bytes.len().next_multiple_of(4)))
        .ok_or_else(invalid)?;
    if size > crate::font::MAX_FACE_BYTES || size > limit {
        return Err(Error::Limit("Word font bytes"));
    }
    let mut out = vec![0; size];
    out[..4].copy_from_slice(&0x10000u32.to_be_bytes());
    let selector = count.ilog2() as u16;
    let search = 16u16 << selector;
    for (pair, num) in
        out[4..12].as_chunks_mut::<2>().0.iter_mut().zip([count as u16, search, selector, count as u16 * 16 - search])
    {
        pair.copy_from_slice(&num.to_be_bytes());
    }
    let mut adjustment = None;
    for (i, (&name, &original)) in tables.iter().enumerate() {
        let next = offset + original.len().next_multiple_of(4);
        let data = &mut out[offset..next];
        data[..original.len()].copy_from_slice(original);
        match &name {
            b"head" => {
                let flags = (short(data, 44) & !3) | u16::from(slot.bold()) | (u16::from(slot.italic()) << 1);
                data[44..46].copy_from_slice(&flags.to_be_bytes());
                data[8..12].fill(0);
                adjustment = Some(offset + 8);
            }
            b"OS/2" => {
                // Only fsSelection changes. Preserve fsType, usWeightClass
                // and all rights and grouping bits.
                let flags = (short(data, 62) & !0x61)
                    | u16::from(slot.italic())
                    | (u16::from(slot.bold()) << 5)
                    | (u16::from(slot == Slot::Regular) << 6);
                data[62..64].copy_from_slice(&flags.to_be_bytes());
            }
            _ => (),
        }
        let sum = checksum(data);
        let r = 12 + i * 16;
        out[r..r + 4].copy_from_slice(&name);
        out[r + 4..r + 8].copy_from_slice(&sum.to_be_bytes());
        out[r + 8..r + 12].copy_from_slice(&(offset as u32).to_be_bytes());
        out[r + 12..r + 16].copy_from_slice(&(original.len() as u32).to_be_bytes());
        offset = next;
    }
    let at = adjustment.ok_or_else(invalid)?;
    let delta = 0xb1b0afbau32.wrapping_sub(checksum(&out));
    out[at..at + 4].copy_from_slice(&delta.to_be_bytes());
    Ok(out)
}

pub(super) fn prepare(face: &FontFace, family: &str, slot: Slot, limit: usize) -> Result<(Vec<u8>, String)> {
    if !face.descriptor().redistributable || !face.embedding().outlines {
        return Err(Error::Unsupported("restricted".into()));
    }
    if !face.embedding().editable {
        return Err(Error::Unsupported("preview-print".into()));
    }
    let ttf = face.open()?;
    let raw = ttf.raw_face();
    let mut tables = Tables::new();
    if raw.table_records.len() > 4095 {
        return Err(invalid());
    }
    for record in raw.table_records {
        let name = record.tag.0.to_be_bytes();
        match &name {
            b"DSIG" => continue, // The source signature cannot describe a renamed copy.
            b"CFF " | b"CFF2" => return Err(Error::Unsupported("cff".into())),
            b"fvar" => return Err(Error::Unsupported("variable".into())),
            _ => (),
        }
        let data = raw.table(record.tag).ok_or_else(invalid)?;
        if tables.insert(name, data).is_some() {
            return Err(invalid());
        }
    }
    for (tag, n) in [(b"OS/2", 64), (b"head", 54), (b"cmap", 4), (b"loca", 2), (b"glyf", 1), (b"name", 6)] {
        if tables.get(tag).is_none_or(|s| s.len() < n) {
            return Err(invalid());
        }
    }
    let fs_type = short(tables[b"OS/2"], 8);
    if fs_type & 0x0202 != 0 {
        return Err(Error::Unsupported("restricted".into()));
    }
    if fs_type & 4 != 0 {
        return Err(Error::Unsupported("preview-print".into()));
    }
    let names = names::table(tables[b"name"], family, slot).ok_or_else(invalid)?;
    tables.insert(*b"name", &names);
    let metadata = properties(&tables)?;
    let bytes = write(&tables, slot, limit)?;
    Ok((bytes, metadata))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontDescriptor, FontLibrary};
    use postext_shaping::ttf_parser::{Face, Tag};

    const SOURCE: &[u8] = include_bytes!("../../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

    fn face(bits: u16, allowed: bool) -> FontFace {
        let mut data = SOURCE.to_vec();
        let os = Face::parse(&data, 0)
            .unwrap()
            .raw_face()
            .table_records
            .into_iter()
            .find(|r| r.tag == Tag::from_bytes(b"OS/2"))
            .unwrap()
            .offset as usize;
        data[os + 8..os + 10].copy_from_slice(&bits.to_be_bytes());
        let mut desc = FontDescriptor::new("Approved");
        desc.redistributable = allowed;
        let mut fonts = FontLibrary::new();
        let id = fonts.register(desc, data).unwrap();
        fonts.get(id).unwrap().clone()
    }

    #[test]
    fn both_licenses_must_allow_editable_outline_embedding() {
        for (bits, approved) in [(0, false), (2, true), (4, true), (0x200, true), (0x208, true), (0x102, true)] {
            assert!(
                matches!(
                    prepare(&face(bits, approved), "Approved PTX", Slot::Regular, usize::MAX),
                    Err(Error::Unsupported(_))
                ),
                "bits = {bits:#x}"
            );
        }
        let allowed = face(8, true);
        assert!(matches!(prepare(&allowed, "Approved PTX", Slot::Regular, 1024), Err(Error::Limit(_))));
    }

    #[test]
    fn complete_face_preserves_rights_credits_outlines_and_checksums() {
        let src = face(0x108, true);
        let original = src.open().unwrap();
        let names = |font: &Face<'_>, id| {
            font.names().into_iter().find(|r| r.name_id == id && r.language_id == 0x409).map(|r| r.name.to_owned())
        };
        for slot in [Slot::Regular, Slot::Bold, Slot::Italic, Slot::BoldItalic] {
            let (new, meta) = prepare(&src, "Approved PTX", slot, usize::MAX).unwrap();
            assert!(meta.contains("w:panose1") && meta.contains("w:usb3"));
            assert_eq!(checksum(&new), 0xb1b0afba);
            let rewritten = Face::parse(&new, 0).unwrap();
            assert_eq!(rewritten.number_of_glyphs(), original.number_of_glyphs());
            assert_eq!(rewritten.is_italic(), slot.italic());
            assert_eq!(rewritten.is_bold(), slot.bold());
            let raw = rewritten.raw_face();
            for tag in [b"glyf", b"loca", b"cmap", b"GSUB", b"GPOS", b"hmtx"] {
                let tag = Tag::from_bytes(tag);
                assert_eq!(raw.table(tag), original.raw_face().table(tag));
            }
            assert_eq!(short(raw.table(Tag::from_bytes(b"OS/2")).unwrap(), 8), 0x108);
            for r in raw.table_records {
                let start = r.offset as usize;
                assert_eq!(start % 4, 0);
                let mut bytes = new[start..start + (r.length as usize).next_multiple_of(4)].to_vec();
                if r.tag == Tag::from_bytes(b"head") {
                    bytes[8..12].fill(0);
                }
                assert_eq!(checksum(&bytes), r.check_sum);
            }
            for id in [0, 5, 7, 8, 9, 13, 14] {
                assert_eq!(names(&original, id), names(&rewritten, id));
            }
            assert!(names(&rewritten, 0).is_some());
            for (id, name) in [(1, "Approved PTX"), (2, slot.style()), (16, "Approved PTX"), (17, slot.style())] {
                assert_eq!(
                    names(&rewritten, id).unwrap(),
                    name.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<_>>()
                );
            }
        }
    }
}
