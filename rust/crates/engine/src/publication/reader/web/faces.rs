//! The faces of the words over a page. Its letters are outlines, and these
//! words give them their boxes: to select them, to find them, and for the
//! styles that show them. A face has only the characters of the book, one
//! glyph for each, with no kerning.
use super::super::{super::files::FileNames, assets::family, live::face};
use crate::{FontId, Snapshot, publication::media::Asset};
use postext_shaping::ttf_parser::Face as Font;
use std::collections::BTreeMap;
use std::fmt::Write;
use unicode_script::{Script, UnicodeScript};

/// The family, the weight and the slant.
type Look = (String, u16, bool);

#[derive(Default)]
pub(in super::super) struct Faces {
    looks: Vec<Look>,
    /// Advance of each character, in ems.
    wide: Vec<BTreeMap<char, f64>>,
    css: String,
}

fn look(view: &Snapshot, font: FontId) -> Option<Look> {
    let own = view.fonts().get(font)?.descriptor();
    Some((crate::font::instances::base_family(&own.family).to_owned(), own.weight, own.italic))
}

/// Whether one glyph can stand for a letter. The letters of the other
/// scripts join or change their places, and a font of the system does that.
fn simple(c: char) -> bool {
    use Script::{
        Armenian, Bopomofo, Common, Cyrillic, Georgian, Greek, Han, Hangul, Hebrew, Hiragana, Inherited, Katakana,
        Latin,
    };
    !c.is_control()
        && !('\u{e000}'..='\u{f8ff}').contains(&c)
        && matches!(
            c.script(),
            Armenian
                | Bopomofo
                | Common
                | Cyrillic
                | Georgian
                | Greek
                | Han
                | Hangul
                | Hebrew
                | Hiragana
                | Inherited
                | Katakana
                | Latin
        )
}

impl Faces {
    /// One set of faces for all the versions of a book.
    pub fn new<'a>(views: impl Iterator<Item = &'a Snapshot>, names: &mut FileNames) -> Self {
        let mut found: BTreeMap<Look, (&Snapshot, FontId, BTreeMap<char, u16>)> = BTreeMap::new();
        for view in views {
            let mut used = BTreeMap::<FontId, BTreeMap<char, u16>>::new();
            for f in view.pages().flat_map(|p| p.fragments.iter()) {
                for l in f.positioned_lines() {
                    for run in l.line.runs.iter().filter(|r| !r.is_leader()) {
                        let own = used.entry(run.font).or_default();
                        for c in l.line.text[run.text.clone()].chars().filter(|&c| simple(c)) {
                            own.entry(c).or_insert(0);
                        }
                    }
                }
            }
            for (font, letters) in used {
                let Some(key) = look(view, font) else { continue };
                let all = found.entry(key).or_insert_with(|| (view, font, BTreeMap::new()));
                all.2.extend(letters);
            }
        }
        let mut out = Self::default();
        for (look, (view, font, mut letters)) in found {
            let Some(source) = view.fonts().get(font) else { continue };
            let Ok(open) = source.open() else { continue };
            let known = |font: &Font<'_>, c| font.glyph_index(c).map_or(0, |g| g.0);
            letters.insert(' ', 0);
            letters.retain(|&c, glyph| {
                *glyph = known(&open, c);
                *glyph != 0
            });
            let index = out.looks.len();
            let Some(cut) = face::write(source, &letters, false, &format!("Pages {index}"), index) else {
                // The reader can have it.
                out.wide.push(BTreeMap::new());
                out.looks.push(look);
                continue;
            };
            let (family_name, weight, italic) = &look;
            let style = if *italic { "italic" } else { "normal" };
            let name = family(family_name);
            let ending = if cut.file.ends_with("otf") { "otf" } else { "ttf" };
            let asset = Asset::new(if ending == "otf" { "font/otf" } else { "font/ttf" }, cut.bytes.into());
            let slant = if *italic { "i" } else { "" };
            names.face(&asset, &format!("{family_name}-{weight}{slant}.{ending}"));
            let _ = write!(
                out.css,
                "@font-face{{font-family:\"{name}\";font-weight:{weight};font-style:{style};font-display:block;src:url(\""
            );
            asset.append_url(&mut out.css);
            let _ = writeln!(out.css, "\")}}");
            out.wide.push(cut.glyphs.into_iter().map(|(c, cast)| (c, cast.wide)).collect());
            out.looks.push(look);
        }
        for (i, (family_name, weight, italic)) in out.looks.iter().enumerate() {
            let style = if *italic { "italic" } else { "normal" };
            let name = family(family_name);
            let _ =
                writeln!(out.css, ".copy .pt-f{i}{{font-family:\"{name}\";font-weight:{weight};font-style:{style}}}");
        }
        out
    }
    pub fn css(&self) -> &str {
        &self.css
    }
    /// The number of the face that has the letters of this one.
    pub fn of(&self, view: &Snapshot, font: FontId) -> Option<usize> {
        let own = look(view, font)?;
        self.looks.binary_search(&own).ok()
    }
    /// Twice the middle of the letters of a face over the baseline, in ems.
    /// None for one that the page does not carry.
    pub fn middle(&self, view: &Snapshot, font: FontId) -> Option<f64> {
        let face = self.of(view, font)?;
        (!self.wide[face].is_empty()).then_some(2. * super::super::live::RISE - 1.)
    }
    /// The advance of a character, in ems.
    pub fn wide(&self, face: usize, c: char) -> Option<f64> {
        self.wide[face].get(&c).copied()
    }
    /// What to add after each letter for a word as long as its ink, in ems.
    /// None if the difference is that of kerning.
    pub fn spacing(&self, face: usize, word: &str, ems: f64, down: bool) -> Option<f64> {
        let mut own = 0.;
        let mut count = 0.;
        for c in word.chars() {
            own += if down { 1. } else { self.wide(face, c)? };
            count += 1.;
        }
        let spacing = ((ems - own) / count * 1e3).round() / 1e3;
        (count > 0. && spacing.abs() > 0.02).then_some(spacing)
    }
}
