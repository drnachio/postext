//! The structure that the pages of 1.x have in HTML, for the styles and the
//! scripts written for them: a `.pt-doc` for each chapter, a `.pt-page`, a
//! `.pt-block` for each part of a block, a `.pt-line`, and an element for
//! each word at the place of its ink.
mod blocks;
#[cfg(feature = "pdf")]
pub(super) mod faces;
use super::super::{ExportOptions, book::Book, files::FileNames, svg::plates};
use super::{N, Reader, Xml};
use crate::{
    GlyphRun, Inline, Page, Point, Rect, Result, Snapshot,
    markup::Span,
    paragraph::Line,
    utf16::Utf16 as _,
    vdt::{Fragment, Image, LineRole, Location, ReferenceKind, Role},
};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
#[cfg(feature = "pdf")]
use std::sync::Arc;

/// The names of the parts of a page.
#[derive(Default)]
pub(super) struct Web {
    /// The name of each part of a block, by its place.
    blocks: BTreeMap<Location, String>,
    /// The number of each page in its chapter.
    numbers: Vec<usize>,
    /// The id of each destination, by its key in the book.
    ids: BTreeMap<String, String>,
    /// The destinations that stand inside a block, by its fragment.
    inside: BTreeMap<(usize, usize), Vec<String>>,
    #[cfg(feature = "pdf")]
    pub faces: Arc<faces::Faces>,
}

/// Whether the author gave this name to a place of the block.
fn authored(view: &Snapshot, key: &str, at: Location, target: &crate::vdt::ReferenceTarget) -> Option<bool> {
    let row = |f: &Fragment| f.generated.is_some() && f.anchor.as_deref() == Some(key);
    if view.fragment(at).is_some_and(row) {
        return Some(true);
    }
    let block = view.block(target.block)?;
    if block.attrs.get("id").is_some_and(|id| id == key) {
        return Some(true);
    }
    let named = |m: &crate::markup::Annotation| {
        &*m.name == "anchor" && m.attrs.get("id").map_or(&*m.label, String::as_str) == key
    };
    block.annotations.iter().any(named).then_some(false)
}

impl Web {
    /// Gives the items the ids of 1.x. An id that two places ask for goes to
    /// the first one, and the others keep their own.
    pub fn new(book: &mut Book<'_>) -> Self {
        let view = book.view;
        let mut web = Self { blocks: blocks::names(book), numbers: numbers(view), ..Self::default() };
        let mut taken = BTreeSet::new();
        for item in &mut book.items {
            if let Role::Note(key) = &item.read.first.role {
                let id = format!("pt-fn-{key}");
                if taken.insert(id.clone()) {
                    item.key = id;
                }
            }
        }
        let mut renamed = BTreeSet::new();
        for (key, target) in view.reference_targets() {
            let Some(at) = view.reference_location(key) else { continue };
            let Some(i) = view.fragment(at).and_then(|f| book.locate(f, at)) else { continue };
            let resource = matches!(target.kind, ReferenceKind::Resource(_));
            let whole = if resource { Some(true) } else { authored(view, key, at, target) };
            let Some(whole) = whole else { continue };
            let id = format!("{}{key}", if resource { "pt-res-" } else { "pt-a-" });
            if !taken.insert(id.clone()) {
                continue;
            }
            if whole && book.items[i].read.location == at && renamed.insert(i) {
                book.items[i].key.clone_from(&id);
            } else {
                web.inside.entry((at.page, at.fragment)).or_default().push(id.clone());
            }
            web.ids.insert(key.to_owned(), id);
        }
        // The first list of contents has a name without asking for it.
        let list = |i: &usize| book.items[*i].read.first.list() == 1 && !renamed.contains(i);
        if view.reference_target("toc").is_none()
            && let Some(i) = (0..book.items.len()).find(list)
        {
            book.items[i].key = "pt-a-toc".into();
        }
        web
    }
}

/// The numbers of the pages, which start again in each chapter. An empty
/// page goes with the opening after it.
fn numbers(view: &Snapshot) -> Vec<usize> {
    let mut chapters: Vec<_> = view.pages().map(|p| p.fragments.first().map(|f| f.block.chapter)).collect();
    for n in (1..chapters.len()).rev() {
        chapters[n - 1] = chapters[n - 1].or(chapters[n]);
    }
    let mut last = 0;
    let mut out = Vec::with_capacity(chapters.len());
    for n in 0..chapters.len() {
        chapters[n] = chapters[n].or(n.checked_sub(1).and_then(|p| chapters[p]));
        last = if n > 0 && chapters[n] == chapters[n - 1] { last + 1 } else { 0 };
        out.push(last);
    }
    out
}

/// Percent-encodes a fragment as `encodeURIComponent` does.
pub(super) fn encoded(id: &str) -> Cow<'_, str> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b);
    if id.bytes().all(plain) {
        return id.into();
    }
    let mut out = String::with_capacity(id.len() * 2);
    for b in id.bytes() {
        if plain(b) {
            out.push(b.into());
        } else {
            _ = write!(out, "%{b:02X}");
        }
    }
    out.into()
}

/// Whether the words of a run stand in elements of their own. The others are
/// one thing: a formula, a picture, a word with its reading.
pub(super) fn divided(span: Option<&Span>) -> bool {
    !span.is_some_and(|s| matches!(s.role, Inline::Math(_) | Inline::Object(..) | Inline::Ruby(..)))
}

/// Where the words of a line fall in it.
pub(super) type Flow = BTreeMap<usize, f64>;

/// The ends of the ink of some units of a line, from its start.
fn extent(line: &Line, runs: &[Cow<'_, GlyphRun>], units: &std::ops::Range<usize>) -> Option<(f64, f64)> {
    let glyphs = runs.iter().flat_map(|r| &line.glyphs[r.glyphs.clone()]);
    let own = glyphs.filter(|g| (g.cluster as usize) < units.end && g.cluster_end as usize > units.start);
    let (from, to) = own.fold((f64::MAX, f64::MIN), |(a, b), g| (a.min(g.pen), b.max(g.pen + g.advance.max(0.))));
    (from <= to).then_some((from, to))
}

/// The text of one passage of a line, and where to write it.
pub(super) struct Stretch<'a> {
    /// The item of the book.
    pub item: usize,
    pub line: &'a Line,
    pub runs: &'a [Cow<'a, GlyphRun>],
    /// Bytes of the line.
    pub text: std::ops::Range<usize>,
    /// Where the line starts, and its box.
    pub origin: Point,
    pub area: Rect,
    pub flow: Option<&'a Flow>,
}

/// Gives the readers of the versions of a book the same faces.
pub(super) fn dress(readers: &mut [Reader<'_>], options: &ExportOptions, files: &mut FileNames) {
    #[cfg(feature = "pdf")]
    if options.embed_fonts && readers.iter().all(|r| r.web.is_some()) {
        let faces = Arc::new(faces::Faces::new(readers.iter().map(|r| r.book.view), files));
        for r in readers {
            r.assets.css.push_str(faces.css());
            if let Some(web) = &mut r.web {
                web.faces = faces.clone();
            }
        }
    }
    #[cfg(not(feature = "pdf"))]
    let _ = (readers, options, files);
}

fn short(v: f64) -> N {
    N((v * 100.).round() / 100.)
}

impl Reader<'_> {
    /// The id of a destination of the text.
    pub(super) fn web_place(&self, key: &str) -> Option<String> {
        let ids = &self.web.as_ref()?.ids;
        Some(format!("#{}", encoded(ids.get(self.book.view.reference_key(key)?)?)))
    }

    /// The start of the chapter that has a page.
    pub(super) fn web_chapter(&self, out: &mut String) -> Result<()> {
        let mode = if self.options.side_by_side { "multi" } else { "single" };
        let turned = if self.direction() == "rtl" { " dir=\"rtl\"" } else { "" };
        let lang = Xml(&self.book.meta.language);
        write!(out, "<div class=\"pt-doc\" lang=\"{lang}\"{turned} data-mode=\"{mode}\">")?;
        Ok(())
    }

    /// The attributes of a page that is the number `n` of the book.
    pub(super) fn web_page(&self, out: &mut String, n: usize) -> Result<()> {
        let number = self.web.as_ref().and_then(|w| w.numbers.get(n)).copied().unwrap_or(n);
        let turned = if self.direction() == "rtl" { " dir=\"rtl\"" } else { "" };
        let lang = Xml(&self.book.meta.language);
        write!(out, r#"<div class="pt-page sheet" id="pt-p-{n}" data-page="{number}"{turned} lang="{lang}""#)?;
        Ok(())
    }

    /// The name of a part of a block, as attributes of its element.
    pub(super) fn web_block(&self, out: &mut String, at: Location) -> Result<()> {
        if self.web.is_some() && self.book.view.fragment(at).is_some_and(|f| f.comic().is_some()) {
            out.push_str(" class=\"pt-comic\"");
        } else if let Some(name) = self.web_name(at) {
            write!(out, " class=\"pt-block\" data-block-id=\"{}\"", Xml(name))?;
        }
        Ok(())
    }
    pub(super) fn web_name(&self, at: Location) -> Option<&str> {
        self.web.as_ref()?.blocks.get(&at).map(String::as_str)
    }

    /// The places inside a block that other pages can lead to.
    pub(super) fn web_places(&self, out: &mut String, page: usize, fragment: usize) -> Result<()> {
        let inside = self.web.as_ref().and_then(|w| w.inside.get(&(page, fragment)));
        for id in inside.into_iter().flatten() {
            write!(out, "<span id=\"{}\"></span>", Xml(id))?;
        }
        Ok(())
    }

    /// What a line is, and the face of its first letters. Attributes of an
    /// element with the class `line`.
    pub(super) fn web_line(&self, out: &mut String, block: &str, role: LineRole, line: &Line) -> Result<()> {
        if self.web.is_none() {
            out.push_str("class=\"line\"");
            return Ok(());
        }
        out.push_str(match role {
            LineRole::Marker => "class=\"line pt-bullet",
            LineRole::Initial => "class=\"line pt-dropcap",
            LineRole::Hanging => "class=\"line pt-dropcap-hang",
            _ => "class=\"line pt-line",
        });
        #[cfg(feature = "pdf")]
        if let (Some(web), Some(run)) = (&self.web, line.runs.first())
            && let Some(face) = web.faces.of(self.book.view, run.font)
        {
            write!(out, " pt-f{face}")?;
        }
        #[cfg(not(feature = "pdf"))]
        let _ = line;
        out.push('"');
        // The lines of a table, a caption or a title have no block.
        if matches!(role, LineRole::Body | LineRole::Generated) {
            write!(out, " data-block=\"{}\"", Xml(block))?;
        }
        Ok(())
    }

    /// The height of the line that sets its letters over their ink, as in 1.x:
    /// a browser halves over the text what the face leaves of it. `down` goes
    /// from the top of the box to the baseline. The letters of a vertical line
    /// stand in the middle of its box, which is `wide`.
    pub(super) fn web_leading(&self, out: &mut String, line: &Line, down: f64, wide: f64) -> Result<()> {
        if self.web.is_none() {
            return Ok(());
        }
        let Some(run) = line.runs.first() else { return Ok(()) };
        if line.writing.vertical() {
            let tall = wide / run.size;
            if tall > 0. && tall.is_finite() {
                write!(out, "line-height:{}em;", short(tall))?;
            }
            return Ok(());
        }
        let Some(face) = self.book.view.fonts().get(run.font) else { return Ok(()) };
        let own = face.metrics();
        let middle = (f64::from(own.ascender) + f64::from(own.descender)) / f64::from(own.units_per_em);
        #[cfg(feature = "pdf")]
        let middle = self.web.as_ref().and_then(|w| w.faces.middle(self.book.view, run.font)).unwrap_or(middle);
        let tall = 2. * down / run.size - middle;
        if tall > 0. && tall.is_finite() {
            write!(out, "line-height:{}em;", short(tall))?;
        }
        Ok(())
    }

    /// Writes the words of a passage, each at its place on the line. Without
    /// a place they are plain text.
    pub(super) fn web_words(&self, out: &mut String, s: &Stretch<'_>, span: Option<&Span>) -> Result<()> {
        let text = &s.line.text[s.text.clone()];
        if !divided(span) {
            let mut inner = String::new();
            super::inline::passage(
                &mut inner,
                span.unwrap(),
                super::inline::Words::Plain(text),
                false,
                self.place(s.item),
                false,
            )?;
            let units = s.line.text[..s.text.start].utf16_len();
            return self.web_word(out, s, s.text.start, units..units + text.utf16_len(), &inner, None);
        }
        let tongue = span.and_then(Span::passage_language);
        let mut unit = s.line.text[..s.text.start].utf16_len();
        let mut rest = text;
        while !rest.is_empty() {
            let blank = rest.starts_with(char::is_whitespace);
            let end = rest.find(|c: char| c.is_whitespace() != blank).unwrap_or(rest.len());
            let (word, after) = rest.split_at(end);
            let at = s.text.end - rest.len();
            let units = unit..unit + word.utf16_len();
            unit = units.end;
            rest = after;
            if blank {
                write!(out, "{}", Xml(word))?;
            } else {
                self.web_word(out, s, at, units, &Xml(word).to_string(), tongue)?;
            }
        }
        Ok(())
    }

    fn web_word(
        &self,
        out: &mut String,
        s: &Stretch<'_>,
        at: usize,
        units: std::ops::Range<usize>,
        inner: &str,
        tongue: Option<&str>,
    ) -> Result<()> {
        let Some((from, to)) = extent(s.line, s.runs, &units) else {
            out.push_str(inner);
            return Ok(());
        };
        let down = s.line.writing.vertical();
        let (start, extent, side) = if down {
            (s.origin.y - s.area.y, s.area.height, "top")
        } else {
            (s.origin.x - s.area.x, s.area.width, "left")
        };
        if extent <= 0. {
            out.push_str(inner);
            return Ok(());
        }
        out.push_str("<span");
        if let Some(tag) = tongue {
            write!(out, " lang=\"{}\"", Xml(tag))?;
        }
        let run = s.runs.iter().find(|r| r.text.end > at).or(s.runs.last());
        let first = s.line.runs.first();
        #[cfg(feature = "pdf")]
        let mut spacing = None;
        #[cfg(feature = "pdf")]
        if let (Some(run), Some(web)) = (run, &self.web) {
            let face = web.faces.of(self.book.view, run.font);
            if face != first.and_then(|r| web.faces.of(self.book.view, r.font))
                && let Some(face) = face
            {
                write!(out, " class=\"pt-f{face}\"")?;
            }
            spacing = face.and_then(|face| {
                let text = s.line.text.get(at..)?;
                let end = crate::source::byte_of(text, units.len()).unwrap_or(text.len());
                web.faces.spacing(face, &text[..end], (to - from) / run.size, down)
            });
        }
        // In the flow of the line, the distance from where the word falls.
        let own = s.flow.and_then(|flow| flow.get(&at)).copied().unwrap_or(0.);
        // A word that starts at the right keeps that end: the letters of
        // another face are not as wide.
        if s.line.rtl && !down {
            write!(out, " style=\"right:{}%", short(100. * (extent - start - to) / extent))?;
        } else {
            write!(out, " style=\"{side}:{}%", short(100. * (start + from - own) / extent))?;
        }
        if let (Some(run), Some(first)) = (run, first)
            && first.size > 0.
            && (run.size - first.size).abs() > first.size / 100.
        {
            write!(out, ";font-size:{}em", N(run.size / first.size))?;
        }
        #[cfg(feature = "pdf")]
        if let Some(spacing) = spacing {
            write!(out, ";letter-spacing:{}em", N(spacing))?;
        }
        write!(out, "\">{inner}</span>")?;
        Ok(())
    }

    /// Where each word falls if a browser sets the line with the faces of
    /// the page: by the start of the word in bytes, in the units of the page.
    /// A search finds words in the flow of a line one after the other, and
    /// not those with places of their own. None if a width is not known.
    pub(super) fn web_flow(
        &self,
        line: &Line,
        text: &std::ops::Range<usize>,
        runs: &[Cow<'_, GlyphRun>],
        spans: &[Span],
    ) -> Option<Flow> {
        #[cfg(not(feature = "pdf"))]
        {
            let _ = (line, text, runs, spans);
            None
        }
        #[cfg(feature = "pdf")]
        {
            let faces = &self.web.as_ref()?.faces;
            let view = self.book.view;
            let first = line.runs.first()?;
            let ground = (faces.of(view, first.font)?, first.size);
            let whole = |r: &GlyphRun| r.chip.is_none() && divided(r.span.and_then(|k| spans.get(k as usize)));
            if line.rtl || line.writing.vertical() || !runs.iter().all(|r| whole(r)) {
                return None;
            }
            let (mut flow, mut pen, mut at) = (Flow::new(), 0., text.start);
            let mut unit = line.text[..at].utf16_len();
            while at < text.end {
                let c = line.text[at..].chars().next()?;
                if c.is_whitespace() {
                    pen += faces.wide(ground.0, c)? * ground.1;
                    (at, unit) = (at + c.len_utf8(), unit + c.len_utf16());
                    continue;
                }
                let k = runs.partition_point(|r| r.text.end <= at);
                let run = runs.get(k).filter(|r| r.text.start <= at)?;
                // The next runs of the same passage go on in the element.
                let mut end = k + 1;
                while runs.get(end).is_some_and(|r| r.span == run.span && r.text.start == runs[end - 1].text.end) {
                    end += 1;
                }
                let rest = &line.text[at..runs[end - 1].text.end.min(text.end)];
                let word = &rest[..rest.find(char::is_whitespace).unwrap_or(rest.len())];
                let units = unit..unit + word.utf16_len();
                let (from, to) = extent(line, &runs[k..end], &units)?;
                let face = faces.of(view, run.font)?;
                let mut wide = word.chars().map(|c| faces.wide(face, c)).sum::<Option<f64>>()?;
                if let Some(spacing) = faces.spacing(face, word, (to - from) / run.size, false) {
                    wide += spacing * word.chars().count() as f64;
                }
                flow.insert(at, pen);
                pen += wide * run.size;
                (at, unit) = (at + word.len(), units.end);
            }
            Some(flow)
        }
    }

    /// A picture of the page as an element, if nothing on the page lies over
    /// it or cuts it. Its drawing does not have it then.
    pub(super) fn web_picture(
        &self,
        out: &mut String,
        page: &Page,
        img: &Image,
        paths: &mut super::svg::Definitions,
    ) -> Result<bool> {
        let Some(area) = paths.plates.get(&plates::address(img)).copied() else { return Ok(false) };
        let view = self.book.view;
        let asset = super::super::media::Asset::read(view.document(), img, view.styles().figure_ink())?;
        let asset = asset.lettered(view);
        paths.files.add(&asset, img.artwork_file(view.document()).ok());
        self.book.validate_size(out.len() + asset.bytes.len() / 3 * 4, self.options)?;
        out.push_str("<img src=\"");
        asset.append_url(out);
        let share = |v: f64, all: f64| N(100. * v / all);
        write!(
            out,
            r#"" alt="{}" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%"/>"#,
            Xml(self.book.alternative(img)),
            share(area.x, page.bounds.width),
            share(area.y, page.bounds.height),
            share(area.width, page.bounds.width),
            share(area.height, page.bounds.height)
        )?;
        Ok(true)
    }
}
