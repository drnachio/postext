//! Coverage of the visible running heads and folios in a revision.
use crate::{Diagnostic, FontId, FontLibrary, Line, Page, Snapshot, TextStyle, vdt::DecorationSource};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

/// What happened when shaping a running text element.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[non_exhaustive]
pub enum RunningFontProblem {
    /// A named family was unavailable.
    Family,
    /// The closest registered weight or slant in the requested family.
    Face,
    /// The primary face lacked characters supplied by another font.
    Fallback,
    /// The shaped line actually contains one or more glyphs with ID zero.
    Missing,
}

/// One requested and selected face pair in an occupied running element.
/// Positions refer to the physical page. A placeholder need not have an
/// address in the source of the body paragraph beneath it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunningFontIssue {
    /// Header or footer, including its design element id when supplied.
    pub source: DecorationSource,
    /// Origin of the change in type.
    pub problem: RunningFontProblem,
    /// Requested family after resolving the factory design.
    pub family: Arc<str>,
    /// Requested weight.
    pub weight: u16,
    /// Requested slant.
    pub italic: bool,
    /// Face actually used, including the face containing a missing glyph.
    pub resolved: FontId,
    /// Distinct affected characters in first-use order within this element.
    /// A change of weight or family alone does not imply missing characters.
    pub characters: Arc<[char]>,
    /// Number of glyphs painted as .notdef, including repetitions.
    pub missing_glyphs: usize,
}

// Keep the same nominal-coverage exclusions as the engine face scan.
// A zero glyph from actual shaping is reported independently.
pub(crate) fn printable(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_graphic();
    }
    !matches!(c.general_category_group(), GeneralCategoryGroup::Separator | GeneralCategoryGroup::Mark)
        && !matches!(c.general_category(), GeneralCategory::Format | GeneralCategory::Control)
}

#[derive(Default)]
struct Affected {
    seen: BTreeSet<char>,
    chars: Vec<char>,
    missing: usize,
}
impl Affected {
    fn push(&mut self, c: char) {
        if self.seen.insert(c) {
            self.chars.push(c);
        }
    }
}

pub(crate) fn inspect(
    line: &Line,
    text: &TextStyle,
    source: &DecorationSource,
    fonts: &FontLibrary,
    authored: bool,
) -> Arc<[RunningFontIssue]> {
    use RunningFontProblem::*;
    let mut affected = BTreeMap::<_, Affected>::new();
    for run in line.runs.iter() {
        // Inline emphasis can change both weight and slant. Comparing a
        // marked run with the base face reports a spurious fallback.
        let requested = fonts.select(&text.family, run.weight, run.italic);
        let key = |problem| (problem, run.font, run.weight, run.italic);
        let glyphs = &line.glyphs[run.glyphs.clone()];
        let missing = glyphs.iter().filter(|g| g.id == 0).count();
        let same = Some(run.font) == requested;
        if missing == 0 && same && !authored {
            continue;
        }
        let Some(face) = fonts.get(run.font) else { continue };
        if missing == 0 && same {
            let d = face.descriptor();
            if d.italic != run.italic || (d.weight != run.weight && d.axes.get(b"wght") != Some(&f32::from(run.weight)))
            {
                affected.entry(key(Face)).or_default();
            }
            continue;
        }
        if missing == 0 && requested.is_none() {
            if authored {
                affected.entry(key(Family)).or_default();
            }
            continue;
        }
        let raw = &line.text[run.text.clone()];
        if missing == 0 {
            for c in raw.chars().filter(|&c| printable(c)) {
                affected.entry(key(Fallback)).or_default().push(c);
            }
            continue;
        }
        let loss = affected.entry(key(Missing)).or_default();
        loss.missing += missing;
        // A cluster may contain a surrogate pair, a combining sequence or
        // several glyphs. Offsets in the shaped line are UTF-16, even in RTL.
        let mut spans: Vec<_> = glyphs.iter().filter(|g| g.id == 0).map(|g| (g.cluster, g.cluster_end)).collect();
        spans.sort_unstable();
        let mut spans = spans.into_iter().peekable();
        let mut offset = line.text[..run.text.start].encode_utf16().count() as u32;
        for c in raw.chars() {
            while spans.peek().is_some_and(|&(_, end)| end <= offset) {
                spans.next();
            }
            if spans.peek().is_some_and(|&(start, _)| start <= offset) {
                loss.push(c);
            }
            offset += c.len_utf16() as u32;
        }
    }
    if affected.is_empty() {
        return Arc::default();
    }
    affected
        .into_iter()
        .map(|((problem, resolved, weight, italic), hit)| RunningFontIssue {
            source: source.clone(),
            problem,
            family: text.family.clone(),
            weight,
            italic,
            resolved,
            characters: hit.chars.into(),
            missing_glyphs: hit.missing,
        })
        .collect()
}

// The same running title can occur on thousands of leaves. Keep the
// per-page facts, and report each change of coverage once in physical order.
fn key(f: &RunningFontIssue) -> impl Ord + '_ {
    (
        matches!(f.source, DecorationSource::Header(_)),
        f.family.as_ref(),
        f.weight,
        f.italic,
        f.resolved,
        f.problem,
        f.characters.as_ref(),
    )
}

fn distinct<'a>(
    pages: impl Iterator<Item = &'a Page>,
    known: &'a [RunningFontIssue],
) -> impl Iterator<Item = (usize, &'a RunningFontIssue)> {
    let mut seen: BTreeSet<_> = known.iter().map(key).collect();
    pages
        .flat_map(|p| p.running_font_issues.iter().map(move |f| (p.index, f)))
        .filter(move |(_, f)| seen.insert(key(f)))
}

impl Snapshot {
    /// Running text changes, each paired with its first physical page (zero
    /// based). Use [Page::running_font_issues] for every occurrence.
    pub fn running_font_issues(&self) -> impl Iterator<Item = (usize, &RunningFontIssue)> {
        distinct(self.pages(), &[])
    }
}

/// Save the first occurrence of each reported problem. A new physical
/// side can introduce another one without revisiting any prior sheets.
pub(crate) fn findings<'a>(
    pages: impl Iterator<Item = &'a Page>,
    known: &'a [RunningFontIssue],
    out: &mut Vec<Diagnostic>,
) -> Vec<RunningFontIssue> {
    use RunningFontProblem::*;
    let mut added = vec![];
    for (page, f) in distinct(pages, known) {
        let slot = if matches!(f.source, DecorationSource::Header(_)) { "header" } else { "footer" };
        let family = &f.family;
        let weight = f.weight;
        let mut d = match f.problem {
            Face => continue,
            Family => {
                Diagnostic::warning("running-font", format!("using a registered fallback for {family} in the {slot}"))
            }
            Fallback => Diagnostic::warning(
                "glyphFallback",
                format!(
                    "another font supplies {} in the {slot} for {family} {weight}",
                    f.characters.iter().collect::<String>()
                ),
            ),
            Missing => Diagnostic::warning(
                "missing-glyphs",
                format!(
                    "{} missing {} in the {slot} for {family} {weight} ({})",
                    f.missing_glyphs,
                    if f.missing_glyphs == 1 { "glyph" } else { "glyphs" },
                    f.characters.iter().collect::<String>()
                ),
            ),
        };
        d.page = Some(page);
        out.push(d);
        added.push(f.clone());
    }
    added
}
