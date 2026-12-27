//! A face with the glyphs of the pages and nothing left to choose.
use super::{Cast, Face, RISE};
use crate::{
    FontFace,
    font::collection::{Directory, Tables, assemble},
    publication::pdf::fonts::subset_face,
};
use postext_shaping::ttf_parser::{Face as Font, GlyphId, name_id};
use std::collections::BTreeMap;

pub(super) fn put(out: &mut Vec<u8>, values: &[i32]) {
    for v in values {
        out.extend((*v as u16).to_be_bytes());
    }
}
pub(super) fn put32(out: &mut Vec<u8>, values: &[u32]) {
    for v in values {
        out.extend(v.to_be_bytes());
    }
}

/// Characters in order, as runs of consecutive glyphs.
fn cmap(map: &[(u32, u16)]) -> Vec<u8> {
    let mut groups: Vec<[u32; 3]> = vec![];
    for &(c, g) in map {
        match groups.last_mut() {
            Some([a, z, first]) if *z + 1 == c && *first + (c - *a) == u32::from(g) => *z = c,
            _ => groups.push([c, c, g.into()]),
        }
    }
    let mut out = vec![];
    put(&mut out, &[0, 2]);
    for platform in [[0, 4], [3, 10]] {
        put(&mut out, &platform);
        put32(&mut out, &[20]);
    }
    put(&mut out, &[12, 0]);
    put32(&mut out, &[16 + 12 * groups.len() as u32, 0, groups.len() as u32]);
    put32(&mut out, groups.as_flattened());
    out
}

fn names(all: &[(u16, String)]) -> Vec<u8> {
    let (mut out, mut text) = (vec![], vec![]);
    put(&mut out, &[0, all.len() as i32, 6 + 12 * all.len() as i32]);
    for (id, value) in all {
        let start = text.len();
        text.extend(value.encode_utf16().flat_map(u16::to_be_bytes));
        put(&mut out, &[3, 1, 0x409, i32::from(*id), (text.len() - start) as i32, start as i32]);
    }
    out.extend(text);
    out
}

/// Whether the glyphs of a face can be given to other people.
pub(super) fn free(face: &FontFace) -> bool {
    face.descriptor().redistributable && face.embedding().subset
}

/// None if the face cannot be embedded or cut.
pub(in crate::publication::reader) fn write(
    face: &FontFace,
    used: &BTreeMap<char, u16>,
    down: bool,
    name: &str,
    index: usize,
) -> Option<Face> {
    if !free(face) {
        return None;
    }
    let font = face.open().ok()?;
    let mut mapper = subsetter::GlyphRemapper::new();
    let mut old: Vec<u16> = used.values().copied().collect();
    old.sort_unstable();
    old.dedup();
    let new: BTreeMap<u16, u16> = old.iter().map(|&g| (g, mapper.remap(g))).collect();
    let cut = subset_face(face, &mapper).ok()?;
    let parts = Directory::read(&cut, 0)?;
    let mut tables: Tables<'_> = parts.entries().map(|(tag, data)| Some((tag, data?))).collect::<Option<_>>()?;
    let upem = f64::from(font.units_per_em());
    let em = |v: f64| (v * upem).round() as i32;
    let rise = em(RISE);
    let map: Vec<(u32, u16)> = used.iter().map(|(c, g)| (u32::from(*c), new[g])).collect();
    // Down the page every glyph has one em, and hangs from the same height.
    let (mut vhea, mut vmtx) = (vec![], vec![]);
    if down {
        let top = |g: u16| font.glyph_bounding_box(GlyphId(g)).map_or(0, |b| i32::from(b.y_max));
        put32(&mut vhea, &[0x10000]);
        put(&mut vhea, &[em(0.5), em(-0.5), 0, em(1.), 0, 0, em(1.), 0, 1, 0, 0, 0, 0, 0, 0, 1]);
        put(&mut vmtx, &[em(1.), rise - top(0)]);
        put(&mut vmtx, &old.iter().filter(|g| **g != 0).map(|&g| rise - top(g)).collect::<Vec<_>>());
        tables.insert(*b"vhea", &vhea);
        tables.insert(*b"vmtx", &vmtx);
    }
    let kind: [u8; 4] = cut[..4].try_into().ok()?;
    let bytes = finish(&font, kind, &tables, &map, name)?;
    let wide = |g: u16| f64::from(font.glyph_hor_advance(GlyphId(g)).unwrap_or(0)) / upem;
    Some(Face {
        glyphs: used.iter().map(|(c, &glyph)| (*c, Cast { glyph, wide: wide(glyph) })).collect(),
        file: format!("fonts/pages-{}.{}", index + 1, if &kind == b"OTTO" { "otf" } else { "ttf" }),
        bytes,
    })
}

/// Adds the tables that tell a program what the glyphs are for. The
/// characters come in order.
pub(super) fn finish(
    font: &Font<'_>,
    kind: [u8; 4],
    tables: &Tables<'_>,
    map: &[(u32, u16)],
    name: &str,
) -> Option<Vec<u8>> {
    let upem = f64::from(font.units_per_em());
    let em = |v: f64| (v * upem).round() as i32;
    let (rise, drop) = (em(RISE), em(RISE) - upem as i32);
    let mut tables: Tables<'_> = tables.clone();
    let characters = cmap(map);
    let (first, last) = (map.first()?.0, map.last()?.0);
    // Version 4 of OS/2. The rights are those of the original.
    let rights = font.raw_face().table(postext_shaping::ttf_parser::Tag::from_bytes(b"OS/2"));
    let rights = rights.and_then(|t| t.get(8..10)).map_or(0, |b| i32::from(u16::from_be_bytes([b[0], b[1]])));
    let mut os = vec![];
    put(&mut os, &[4, em(1.), 400, 5, rights]);
    put(&mut os, &[em(0.65), em(0.6), 0, em(0.075), em(0.65), em(0.6), 0, em(0.35), em(0.05), em(0.3), 0]);
    os.extend([0; 10 + 16 + 4]);
    put(&mut os, &[0x40 | 0x80, first.min(0xffff) as i32, last.min(0xffff) as i32, rise, drop, 0, rise, -drop]);
    put32(&mut os, &[1, 0]);
    put(&mut os, &[em(0.5), em(0.7), 0, 32, 1]);
    let mut post = vec![];
    put32(&mut post, &[0x30000, 0]);
    put(&mut post, &[em(-0.1), em(0.05)]);
    put32(&mut post, &[0; 5]);
    // The licence goes with the glyphs, under a name of its own.
    let kept = [name_id::COPYRIGHT_NOTICE, name_id::LICENSE, name_id::LICENSE_URL];
    let mut all: Vec<(u16, String)> = font
        .names()
        .into_iter()
        .filter(|n| kept.contains(&n.name_id) && n.is_unicode())
        .filter_map(|n| Some((n.name_id, n.to_string()?)))
        .collect();
    let own = [name.to_owned(), "Regular".into(), name.into(), name.into(), "1".into(), name.replace(' ', "")];
    all.extend((1..).zip(own));
    all.sort();
    all.dedup_by_key(|n| n.0);
    let words = names(&all);

    let mut hhea = tables.get(b"hhea").filter(|t| t.len() >= 36)?.to_vec();
    for (at, v) in [(4, rise), (6, drop), (8, 0)] {
        hhea[at..at + 2].copy_from_slice(&(v as i16).to_be_bytes());
    }
    for (tag, data) in [(b"cmap", &characters), (b"OS/2", &os), (b"post", &post), (b"name", &words), (b"hhea", &hhea)] {
        tables.insert(*tag, data);
    }
    assemble(kind, &tables, usize::MAX, "font of the pages", |_, _| ()).ok()
}
