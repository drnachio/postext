//! Fonts split over several files by `unicode-range`, as web fonts are. The
//! files of one weight and slant are one cut: a character takes the last one
//! given that has it, as in CSS. Each file keeps only the characters of its
//! range, so whoever asks one for a glyph follows the range too.
use super::{FontDescriptor, FontFace, FontId, FontLibrary};
use postext_shaping::ttf_parser::Face;
use std::sync::Arc;

/// The ranges of a CSS `unicode-range`, in order. A part that cannot be read
/// is left out, and none at all stands for every character.
pub(super) fn ranges(css: &str) -> Arc<[(u32, u32)]> {
    let hex = |s: &str| {
        let short = (1..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit());
        u32::from_str_radix(s, 16).ok().filter(|_| short)
    };
    let one = |part: &str| {
        let part = part.trim();
        let part = part.strip_prefix(['u', 'U'])?.strip_prefix('+')?;
        if let Some((from, to)) = part.split_once('-').filter(|(from, _)| !from.contains('?')) {
            return Some((hex(from)?, hex(to)?));
        }
        Some((hex(&part.replace('?', "0"))?, hex(&part.replace('?', "f"))?))
    };
    let mut out: Vec<_> = css.split(',').filter_map(one).collect();
    out.sort_unstable();
    out.into()
}

/// Characters that never choose a face. The shaper still looks for them.
fn unseen(c: u32) -> bool {
    matches!(c, 0x200c | 0x200d | 0xfe00..=0xfe0f | 0xe0100..=0xe01ef)
}

/// The file with no other characters than those of its range. A file that has
/// no more than them is given back as it is.
pub(super) fn restricted(face: &Face<'_>, own: &FontDescriptor, bytes: &Arc<[u8]>) -> Option<Arc<[u8]>> {
    if own.ranges.is_empty() {
        return None;
    }
    let within = |c: u32| own.ranges.iter().any(|&(from, to)| (from..=to).contains(&c)) || unseen(c);
    let mut all = std::collections::BTreeMap::new();
    let mut other = false;
    for table in face.tables().cmap?.subtables.into_iter().filter(|t| t.is_unicode()) {
        table.codepoints(|c| {
            let id = char::from_u32(c).filter(|_| !all.contains_key(&c)).and_then(|c| face.glyph_index(c));
            match id {
                Some(id) if within(c) => _ = all.insert(c, id.0),
                Some(_) => other = true,
                None => (),
            }
        });
    }
    other.then(|| with_characters(bytes, own.index, &all)).flatten()
}

fn word(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?).into())
}

fn long(bytes: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?)).ok()
}

/// A copy of the file whose `cmap` has these characters. The new table stands
/// at the end, and the directory of the face leads to it.
fn with_characters(bytes: &[u8], index: u32, characters: &std::collections::BTreeMap<u32, u16>) -> Option<Arc<[u8]>> {
    let directory = if bytes.starts_with(b"ttcf") { long(bytes, 12 + 4 * index as usize)? } else { 0 };
    let mut records = (0..word(bytes, directory + 4)?).map(|n| directory + 12 + 16 * n);
    let record = records.find(|&at| bytes.get(at..at + 4) == Some(b"cmap"))?;
    let old = bytes.get(long(bytes, record + 8)?..)?.get(..long(bytes, record + 12)?)?;
    // The forms that a variation selector asks for are kept as they are.
    let mut forms = (0..word(old, 2)?).filter_map(|n| long(old, 4 + 8 * n + 4));
    let forms = forms.find(|&at| word(old, at) == Some(14)).and_then(|at| old.get(at..at + long(old, at + 2)?));

    let mut groups: Vec<[u32; 3]> = vec![];
    for (&c, &id) in characters {
        match groups.last_mut() {
            Some([from, to, first]) if *to + 1 == c && *first + (c - *from) == u32::from(id) => *to = c,
            _ => groups.push([c, c, id.into()]),
        }
    }
    let mut table = vec![];
    let mut put = |value: u32, size: usize| table.extend_from_slice(&value.to_be_bytes()[4 - size..]);
    let count = 1 + u32::from(forms.is_some());
    let (head, size) = (4 + 8 * count, 16 + 12 * groups.len() as u32);
    put(0, 2);
    put(count, 2);
    if forms.is_some() {
        for (value, size) in [(0, 2), (5, 2), (head + size, 4)] {
            put(value, size);
        }
    }
    for (value, size) in [(3, 2), (10, 2), (head, 4), (12, 2), (0, 2), (size, 4), (0, 4), (groups.len() as u32, 4)] {
        put(value, size);
    }
    groups.into_iter().flatten().for_each(|value| put(value, 4));
    table.extend_from_slice(forms.unwrap_or_default());
    let length = table.len() as u32;
    table.resize(table.len().next_multiple_of(4), 0);

    let mut out = bytes.to_vec();
    out.resize(out.len().next_multiple_of(4), 0);
    let at = out.len() as u32;
    let sum = table.as_chunks::<4>().0.iter().fold(0u32, |sum, b| sum.wrapping_add(u32::from_be_bytes(*b)));
    for (n, value) in [sum, at, length].into_iter().enumerate() {
        out[record + 4 + 4 * n..][..4].copy_from_slice(&value.to_be_bytes());
    }
    out.extend_from_slice(&table);
    Some(out.into())
}

impl FontFace {
    /// Whether two faces are files of one cut.
    pub(super) fn joins(&self, other: &Self) -> bool {
        let (a, b) = (&self.descriptor, &other.descriptor);
        !(a.ranges.is_empty() && b.ranges.is_empty())
            && a.italic == b.italic
            && a.weight == b.weight
            && self.weights == other.weights
            && a.family.eq_ignore_ascii_case(&b.family)
    }
}

impl FontLibrary {
    /// Whether some font is split over several files.
    pub(crate) fn sliced(&self) -> bool {
        self.sliced
    }

    /// The files of the cut that a registered face belongs to, in the order
    /// that a character looks for its own.
    pub(crate) fn cut(&self, id: FontId) -> Vec<FontId> {
        let Some(face) = self.faces.get(id.index()).filter(|_| self.sliced) else { return vec![id] };
        let mut out: Vec<_> = self.family(&face.descriptor.family).to_vec();
        out.retain(|&other| other == id || self.faces[other.index()].joins(face));
        out.reverse();
        out
    }

    /// [Self::select_at] with every file of the cut.
    pub(crate) fn select_cut(&self, family: &str, weight: u16, italic: bool, px: Option<f64>) -> Vec<FontId> {
        let cut = self.matched(family, weight, italic).map(|id| self.cut(id)).unwrap_or_default();
        cut.into_iter().map(|id| self.varied(id, weight, px)).collect()
    }

    /// The files of the cut that a face was chosen from for a text.
    pub(crate) fn siblings(&self, id: FontId, weight: u16, italic: bool, px: f64) -> Vec<FontId> {
        let family = self.get(id).filter(|_| self.sliced).map(|face| &face.descriptor.family);
        let cut = family.map(|name| self.select_cut(name, weight, italic, Some(px)));
        cut.filter(|cut| cut.contains(&id)).unwrap_or_else(|| vec![id])
    }

    /// Whether a run in one face has the cut that the other was matched for.
    pub(crate) fn one_cut(&self, a: FontId, b: FontId) -> bool {
        a == b || self.get(a).zip(self.get(b)).is_some_and(|(a, b)| a.joins(b))
    }

    /// Advance of the word space of a cut, in ems.
    pub(crate) fn word_space(&self, family: &str, weight: u16, italic: bool) -> Option<f64> {
        if !self.sliced {
            return self.get(self.select(family, weight, italic)?)?.space();
        }
        self.select_cut(family, weight, italic, None).into_iter().find_map(|id| self.get(id)?.space())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_ranges_of_css_are_read() {
        let read = |css: &str| super::ranges(css).to_vec();
        assert_eq!(read("U+26, u+0-7F , U+4??"), [(0, 0x7f), (0x26, 0x26), (0x400, 0x4ff)]);
        assert_eq!(read(""), []);
        assert_eq!(read("26, U+, U+1234567, U+4?-5FF, U+30-39"), [(0x30, 0x39)]);
    }
}
