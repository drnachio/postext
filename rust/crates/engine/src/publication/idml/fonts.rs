//! Describe the font files supplied with an InDesign package. This is
//! metadata for matching and diagnostics. Validate the selected bytes
//! with [crate::FontLibrary] before use. A result never confers rights.
#[cfg(doc)]
use crate::font::FontCollection;
use crate::font::collection::Directory;
use serde::Serialize;

/// A format eligible for selection. Actual decoding can still fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// TrueType outlines.
    Ttf,
    /// OpenType with PostScript outlines.
    Otf,
    /// Compressed web font. Name and style are deferred until decoding.
    Woff2,
}

/// A candidate that cannot be used directly as a single face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unusable {
    /// Split with [`FontCollection`] first.
    Collection,
    /// Legacy Type 1 outline or metrics file.
    Type1,
    /// Classic Mac resource or extensionless file.
    Suitcase,
    /// WOFF version 1.
    Woff,
    /// Invalid directory or unsupported file.
    Unknown,
}

/// Descriptive fields from the package, before actual font registration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Face {
    /// Format identified from the bytes, independent of the suffix.
    pub format: Format,
    /// OpenType typographic family, falling back to the legacy name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    /// Typographic subfamily or legacy subfamily.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Legacy family for applications grouping fonts in sets of four.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legacy_family: Option<String>,
    /// PostScript name to match a Fonts.xml record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_script_name: Option<String>,
    /// Full face name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_name: Option<String>,
    /// OS/2 weight, defaulting to 400 on absent or invalid data.
    pub weight: u16,
    /// Italic or oblique according to OS/2 or head.
    pub italic: bool,
    /// 1.x warning flag for restricted or bitmap-only embedding. False
    /// does not establish that the font may be shared or embedded.
    pub restricted: bool,
}

/// Result of inspecting a package candidate without installing it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Candidate {
    /// File identified as a supported face format.
    Face(Face),
    /// Detected an unsupported file or collection.
    Other {
        /// Reason for a warning or a separate extraction step.
        unusable: Unusable,
    },
}
fn short(s: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([s[at], s[at + 1]])
}
fn names(table: &[u8]) -> [Option<String>; 6] {
    let mut out = [const { None }; 6];
    if table.len() < 6 {
        return out;
    }
    let n = usize::from(short(table, 2));
    let strings = usize::from(short(table, 4));
    let mut rank = [None; 6];
    // Prevent repeated, overlapping blank records from doing quadratic
    // work. Decode at most four full name-table windows per name and rank.
    let mut left = 4 * 6 * 4 * 65536usize;
    for r in table[6..].as_chunks::<12>().0.iter().take(n) {
        let Some(i) = [1, 2, 4, 6, 16, 17].iter().position(|&id| id == short(r, 6)) else { continue };
        let score = match (short(r, 0), short(r, 2), short(r, 4)) {
            (3, 0 | 1 | 10, 0x409) => 3,
            (3, 0 | 1 | 10, _) => 2,
            (1, 0, 0) => 1,
            (1, 0, _) => 0,
            _ => continue,
        };
        if rank[i].is_some_and(|s| s >= score) {
            continue;
        }
        let start = strings + usize::from(short(r, 10));
        let Some(data) = table.get(start..start + usize::from(short(r, 8))) else { continue };
        let Some(rest) = left.checked_sub(data.len()) else { break };
        left = rest;
        let s: String = if score >= 2 {
            char::decode_utf16(data.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes(*b)))
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect()
        } else {
            data.iter().map(|&c| char::from(c)).collect()
        };
        if !s.trim().is_empty() {
            rank[i] = Some(score);
            out[i] = Some(s.trim().to_owned());
        }
    }
    out
}
fn describe(format: Format, tables: Option<Directory<'_>>) -> Face {
    let (mut name, mut os, mut head) = (&[][..], &[][..], &[][..]);
    if let Some(tables) = tables {
        for (tag, bytes) in tables.entries() {
            let Some(data) = bytes else { continue };
            match &tag {
                b"name" => name = data,
                b"OS/2" => os = data,
                b"head" => head = data,
                _ => (),
            }
        }
    }
    let [legacy_family, subfamily, full_name, post_script_name, family, style] = names(name);
    let (weight, rights, selection) =
        if os.len() >= 64 { (short(os, 4), short(os, 8), short(os, 62)) } else { (400, 0, 0) };
    Face {
        format,
        family: family.or_else(|| legacy_family.clone()),
        style: style.or(subfamily),
        legacy_family,
        post_script_name,
        full_name,
        weight: if (1..=1000).contains(&weight) { weight } else { 400 },
        italic: selection & 0x201 != 0 || (head.len() >= 46 && short(head, 44) & 2 != 0),
        restricted: rights & 15 == 2 || rights & 0x200 != 0,
    }
}
/// Identify a packaged face by signature and read just the names, OS/2
/// and head records. WOFF2 keeps the 1.x unexpanded placeholder here.
pub fn inspect(name: &str, bytes: &[u8]) -> Candidate {
    let unsupported = |unusable| Candidate::Other { unusable };
    match bytes.get(..4) {
        Some(b"ttcf") => return unsupported(Unusable::Collection),
        Some(b"wOF2") => return Candidate::Face(describe(Format::Woff2, None)),
        Some(b"wOFF") => return unsupported(Unusable::Woff),
        Some(header @ (b"OTTO" | b"true" | b"\0\x01\0\0")) => {
            let Some(tables) = Directory::read(bytes, 0) else { return unsupported(Unusable::Unknown) };
            let format = if header == b"OTTO" { Format::Otf } else { Format::Ttf };
            return Candidate::Face(describe(format, Some(tables)));
        }
        _ => (),
    }
    let ext =
        name.rsplit_once('.').map(|(_, s)| s).filter(|s| s.bytes().all(|c| c.is_ascii_alphanumeric())).unwrap_or("");
    unsupported(match ext.to_ascii_lowercase().as_str() {
        "pfb" | "pfm" | "pfa" | "afm" | "lwfn" => Unusable::Type1,
        "dfont" | "suit" | "" => Unusable::Suitcase,
        "ttc" | "otc" => Unusable::Collection,
        _ if bytes.starts_with(&[128, 1]) => Unusable::Type1,
        _ => Unusable::Unknown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outlines_override_suffix_and_keep_rights() {
        let font = include_bytes!("../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
        let mut bytes = font.to_vec();
        let data = Directory::read(&bytes, 0).unwrap().entries().find(|(tag, _)| tag == b"OS/2").unwrap().1.unwrap();
        let offset = data.as_ptr() as usize - bytes.as_ptr() as usize;
        for (bits, restricted) in [(0u16, false), (2, true), (4, false), (6, false), (0x200, true)] {
            bytes[offset + 8..offset + 10].copy_from_slice(&bits.to_be_bytes());
            bytes[offset + 62..offset + 64].copy_from_slice(&0x0200u16.to_be_bytes());
            let Candidate::Face(face) = inspect("Book.pfb", &bytes) else { panic!("unrecognized face") };
            assert_eq!(face.format, Format::Ttf);
            assert_eq!(face.family.as_deref(), Some("EB Garamond"));
            assert!(face.italic);
            assert_eq!(face.restricted, restricted);
        }
    }
    #[test]
    fn detect_without_installing() {
        for (path, b, unusable) in [
            ("face.OTF", &b"OTTO"[..], Unusable::Unknown),
            ("face", b"ttcf", Unusable::Collection),
            ("face.ttf", b"wOFF", Unusable::Woff),
            ("face.dfont", b"", Unusable::Suitcase),
            ("face.afm", b"", Unusable::Type1),
            ("face.ttf", b"\x80\x01", Unusable::Type1),
        ] {
            assert_eq!(inspect(path, b), Candidate::Other { unusable });
        }
    }
}
