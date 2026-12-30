//! Characters that the font of a text does not have.
use super::running::printable;
use crate::{
    FontId, FontLibrary, Snapshot, SourceRange,
    paragraph::{GlyphRun, Line},
    vdt::{Comic, ComposedFrame, Decoration, Fragment, Object, Page},
};
use std::{collections::BTreeMap, sync::Arc};

/// How many characters a finding lists.
const LISTED: usize = 24;
/// Places that a chapter reports.
const PLACES: usize = 200;

/// Characters that a face has no glyph for, in one block of a page or in the
/// whole book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingCharacters {
    /// The family asked for.
    pub family: Arc<str>,
    /// Its weight.
    pub weight: u16,
    /// Its slant.
    pub italic: bool,
    /// Each one once, in the order of the text. No more than 24.
    pub characters: Vec<char>,
    /// All of them.
    pub count: usize,
    /// The family that draws them. Without one an empty box prints.
    pub supplier: Option<Arc<str>>,
    /// The block that sets them. The first one, for a whole book.
    pub source: Option<SourceRange>,
    /// Zero-based page, also the first one.
    pub page: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Asked {
    font: FontId,
    weight: u16,
    italic: bool,
}

/// The characters that one face lacks, with what draws each one.
type Lost = Vec<(Asked, Vec<(char, Option<FontId>)>)>;

struct Scan<'a> {
    fonts: &'a FontLibrary,
    known: BTreeMap<(FontId, char), bool>,
    /// Whether the chips in the lines of the text are read too.
    chips: bool,
}

impl Scan<'_> {
    fn has(&mut self, font: FontId, c: char) -> bool {
        let fonts = self.fonts;
        *self.known.entry((font, c)).or_insert_with(|| fonts.get(font).is_none_or(|f| f.covers(c)))
    }

    fn run(&mut self, line: &Line, run: &GlyphRun, out: &mut Lost) {
        let whole =
            self.fonts.one_cut(run.font, run.asked) && line.glyphs[run.glyphs.clone()].iter().all(|g| g.id != 0);
        if run.space || whole {
            return;
        }
        self.words(run, &line.text[run.text.clone()], out);
    }

    fn words(&mut self, run: &GlyphRun, text: &str, out: &mut Lost) {
        let key = Asked { font: run.asked, weight: run.weight, italic: run.italic };
        for c in text.chars().filter(|&c| printable(c)) {
            // The files of one cut answer for each other.
            if self.has(run.asked, c) || self.fonts.one_cut(run.font, run.asked) && self.has(run.font, c) {
                continue;
            }
            let by = (run.font != run.asked && self.has(run.font, c)).then_some(run.font);
            let at = out.iter().position(|(k, _)| *k == key).unwrap_or_else(|| {
                out.push((key, vec![]));
                out.len() - 1
            });
            if out[at].1.iter().all(|(known, _)| *known != c) {
                out[at].1.push((c, by));
            }
        }
    }

    fn line(&mut self, line: &Line, out: &mut Lost) {
        for run in line.runs.iter() {
            if let Some(chip) = &run.chip {
                if !self.chips {
                    continue;
                }
                if let Some(label) = &chip.label {
                    self.line(&label.line, out);
                }
                for reading in chip.readings() {
                    self.line(&reading.line, out);
                }
            } else if run.equation.is_none() {
                self.run(line, run, out);
            }
        }
        for reading in line.annotations() {
            for piece in reading.runs.iter() {
                self.line(&piece.line, out);
            }
        }
    }

    fn fragment(&mut self, f: &Fragment, designed: bool) -> Lost {
        let mut out = vec![];
        let chips = self.chips;
        self.chips |= designed;
        for l in f.painted_lines() {
            self.line(&l.line, &mut out);
        }
        self.chips = chips;
        if let Some(Object::Image(image)) = f.object.as_deref() {
            let words = image.labels.iter().flat_map(|all| all.items.iter()).flat_map(|label| label.lines.iter());
            words.for_each(|l| self.line(&l.line, &mut out));
        }
        self.chips = true;
        if let Some(c) = &f.callout {
            let tab = c.label.as_ref().map(|t| &t.line);
            let art = c.art.iter().flat_map(|a| a.lines.iter());
            for l in c.header.iter().chain(c.onward.iter()).chain(tab).chain(art) {
                self.line(&l.line, &mut out);
            }
        }
        self.chips = chips;
        out
    }

    fn frame(&mut self, frame: &ComposedFrame) -> Lost {
        let mut out = vec![];
        let panel = frame.panel.iter().flat_map(|p| p.label.iter().chain(p.title.iter()));
        for l in panel.chain(frame.marks.iter()) {
            self.line(&l.line, &mut out);
        }
        out
    }

    /// The lettering of a comic.
    fn comic(&mut self, comic: &Comic, out: &mut Lost) {
        for draw in comic.balloons().flat_map(|(_, ink)| ink.commands()) {
            self.words(&draw.run, draw.text(), out);
        }
    }

    fn margins(&mut self, page: &Page) -> Lost {
        let mut out = vec![];
        for d in page.decorations.iter() {
            if let Decoration::Text(l) = d {
                self.line(&l.line, &mut out);
            }
        }
        out
    }
}

impl Snapshot {
    /// The part of a paragraph that a page has.
    pub(super) fn piece_source(&self, f: &Fragment) -> Option<SourceRange> {
        let own = || f.lines.iter().filter(|l| l.role.is_text());
        let ends = own().next().zip(own().next_back()).filter(|_| f.generated.is_none() && f.object.is_none());
        let ends = ends.and_then(|(a, b)| self.exchange_line_source(f, a).zip(self.exchange_line_source(f, b)));
        let (start, end) = match ends {
            Some((a, b)) if a.start.utf16 <= b.end.utf16 => (a.start, b.end),
            _ => return self.fragment_source(f).or_else(|| self.source(f.block)),
        };
        // An item starts at its mark.
        let whole = self.source(f.block).filter(|_| f.is_listed() && f.first_line == 0);
        Some(SourceRange { chapter: f.block.chapter, start: whole.map_or(start, |s| s.start), end })
    }

    /// The paragraphs that set characters their face lacks, apart for each
    /// face and each family that draws them. A chapter reports 200 at most.
    pub fn missing_characters(&self) -> Vec<MissingCharacters> {
        self.characters(true).0.into_iter().map(|(_, n)| n).collect()
    }

    /// The faces that lack some of the characters of the book. Those that the
    /// symbol font of the settings draws are as they were asked for.
    pub fn incomplete_faces(&self) -> Vec<MissingCharacters> {
        self.characters(true).1
    }

    /// Both lists. The findings of 1.x leave out the `chips` in the text.
    pub(crate) fn characters(&self, chips: bool) -> (Vec<(usize, MissingCharacters)>, Vec<MissingCharacters>) {
        let fonts = self.fonts();
        let mut scan = Scan { fonts, known: BTreeMap::new(), chips };
        let family = |id: FontId| fonts.get(id).map(|f| f.descriptor().family.clone()).unwrap_or_default();
        let (mut places, mut faces) = (vec![], Faces::default());
        let mut counts = BTreeMap::<usize, usize>::new();
        for page in self.pages() {
            let mut blocks: Vec<_> = page.fragments.iter().enumerate().filter(|(_, f)| !f.hidden).collect();
            blocks.sort_by_key(|(_, f)| f.floating);
            let designed = |i| page.heading_band(i).is_some_and(|b| b.advanced);
            let mut found: Vec<_> = blocks.into_iter().map(|(i, f)| (i, f, scan.fragment(f, designed(i)))).collect();
            // The title of a frame and its marks are with its first text.
            for frame in page.composed.iter().flat_map(|c| c.frames.iter()).filter(|frame| frame.facing.is_none()) {
                let Some(f) = page.fragments.get(frame.fragments.clone()).and_then(<[Fragment]>::first) else {
                    continue;
                };
                scan.chips = true;
                found.push((frame.fragments.start, f, scan.frame(frame)));
                scan.chips = chips;
            }
            for (index, f, lost) in found {
                if lost.is_empty() {
                    continue;
                }
                let source = self.piece_source(f);
                let place = |asked: Asked, characters: Vec<char>, supplier| MissingCharacters {
                    family: family(asked.font),
                    weight: asked.weight,
                    italic: asked.italic,
                    count: characters.len(),
                    characters: characters.into_iter().take(LISTED).collect(),
                    supplier,
                    source,
                    page: page.index,
                };
                for (asked, list) in &lost {
                    let mut by = Vec::<(Option<FontId>, Vec<char>)>::new();
                    for &(c, font) in list {
                        match by.iter_mut().find(|(known, _)| *known == font) {
                            Some((_, list)) => list.push(c),
                            None => by.push((font, vec![c])),
                        }
                    }
                    for (font, list) in by {
                        let count = counts.entry(f.block.chapter).or_default();
                        *count += 1;
                        if *count <= PLACES {
                            places.push((index, place(*asked, list, font.map(family))));
                        }
                    }
                }
                faces.add(lost, source, page.index);
            }
            let mut lettering = vec![];
            for comic in page.comic().into_iter().chain(page.strips().map(|(_, comic)| comic)) {
                scan.comic(comic, &mut lettering);
            }
            faces.add(lettering, None, page.index);
            scan.chips = true;
            faces.add(scan.margins(page), None, page.index);
            scan.chips = chips;
        }
        (places, faces.finish(fonts, family))
    }
}

/// What each face lacks in the whole book, and the first place of it.
#[derive(Default)]
struct Faces(Vec<(Asked, Supplied, Option<SourceRange>, usize)>);
/// Characters and the face that draws each one.
type Supplied = Vec<(char, Option<FontId>)>;

impl Faces {
    fn add(&mut self, lost: Lost, source: Option<SourceRange>, page: usize) {
        for (asked, list) in lost {
            let at = self.0.iter().position(|(k, ..)| *k == asked).unwrap_or_else(|| {
                self.0.push((asked, vec![], source, page));
                self.0.len() - 1
            });
            let own = &mut self.0[at].1;
            for (c, by) in list {
                if own.iter().all(|(known, _)| *known != c) {
                    own.push((c, by));
                }
            }
        }
    }

    fn finish(self, fonts: &FontLibrary, family: impl Fn(FontId) -> Arc<str>) -> Vec<MissingCharacters> {
        let symbols = fonts.symbol_family();
        let symbol =
            |id: Option<FontId>| symbols.is_some_and(|s| id.is_some_and(|id| family(id).eq_ignore_ascii_case(s)));
        let rows = self.0.into_iter().filter_map(|(asked, mut list, source, page)| {
            list.retain(|(_, by)| !symbol(*by));
            let first = list.first()?.1;
            Some(MissingCharacters {
                family: family(asked.font),
                weight: asked.weight,
                italic: asked.italic,
                count: list.len(),
                supplier: first.filter(|_| list.iter().all(|(_, by)| *by == first)).map(&family),
                characters: list.iter().map(|(c, _)| *c).take(LISTED).collect(),
                source,
                page,
            })
        });
        rows.collect()
    }
}
