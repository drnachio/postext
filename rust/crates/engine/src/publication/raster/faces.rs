//! The faces that the words of a drawing can use: those of the book under
//! the names that the book gives them, and those that the drawing carries.
use crate::{FontLibrary, font};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use resvg::usvg::fontdb::{Database, FaceInfo, ID, Language, Source, Style, Weight};
use std::sync::Arc;

/// The name table of a file seldom has the family that the book uses.
fn rename(fonts: &mut Database, id: ID, family: &str, cut: Option<(u16, bool)>) {
    let Some(info) = fonts.face(id).cloned() else { return };
    let mut families = info.families;
    if !families.iter().any(|(name, _)| name == family) {
        families.insert(0, (family.to_owned(), Language::English_UnitedStates));
    }
    let (weight, style) = cut.map_or((info.weight, info.style), |(weight, italic)| {
        (Weight(weight), if italic { Style::Italic } else { Style::Normal })
    });
    fonts.remove_face(id);
    fonts.push_face_info(FaceInfo { families, weight, style, ..info });
}

pub(super) fn register(fonts: &mut Database, library: &FontLibrary) {
    for (_, face) in library.iter() {
        let about = face.descriptor();
        // A family of fontVariations has the file of its base.
        if font::instances::base_family(&about.family) != &*about.family {
            continue;
        }
        let ids = fonts.load_font_source(Source::Binary(Arc::new(face.bytes().clone())));
        for id in ids {
            if fonts.face(id).is_some_and(|f| f.index == about.index) {
                let cut = about.axes.is_empty().then_some((about.weight, about.italic));
                rename(fonts, id, &about.family, cut);
            }
        }
    }
}

/// The faces in the style sheets of a drawing, for families that the book
/// does not have. One that cannot be read leaves its words to the others.
pub(super) fn carried(fonts: &mut Database, library: &FontLibrary, svg: &str) {
    for rule in svg.split("@font-face").skip(1) {
        let Some(rule) = rule.split_once('{').and_then(|(_, r)| r.split_once('}')).map(|(r, _)| r) else { continue };
        let value = |name: &str| {
            let at = rule.match_indices(name).find(|&(at, _)| {
                let head = rule[..at].trim_end();
                (head.is_empty() || head.ends_with(';')) && rule[at + name.len()..].trim_start().starts_with(':')
            })?;
            let tail = rule[at.0 + name.len()..].trim_start().strip_prefix(':')?;
            Some(tail.split(';').next()?.trim().trim_matches(['\'', '"']))
        };
        let Some(family) = value("font-family") else { continue };
        if library.iter().any(|(_, face)| face.descriptor().family.eq_ignore_ascii_case(family)) {
            continue;
        }
        let data = rule.split_once(";base64,").and_then(|(_, d)| d.split([')', '\'', '"']).next());
        let Some(bytes) = data.and_then(|d| STANDARD.decode(d.trim()).ok()) else { continue };
        let Ok(bytes) = font::sfnt(bytes.into()) else { continue };
        let weight = match value("font-weight") {
            Some("bold") => 700,
            Some(n) => n.parse().unwrap_or(400),
            None => 400,
        };
        let italic = value("font-style").is_some_and(|s| s.starts_with("italic") || s.starts_with("oblique"));
        for id in fonts.load_font_source(Source::Binary(Arc::new(bytes))) {
            rename(fonts, id, family, Some((weight, italic)));
        }
    }
}
