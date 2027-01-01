//! The export map of a file that came back without it. Google Docs drops
//! every custom XML part, and the map with them, but keeps the properties
//! of the file and the names of its bookmarks. The writer always gives the
//! same names to the same book, so the map is written again from the book.
//! The properties say how the file was written and what the book was like.
//! When the book has changed since, its passages are matched by their text.
mod editor;
use super::{
    CancellationToken, Document, Index, ReadOptions, Record, Result, Value, WordDocument,
    align::{self, Alignment, Named, loose},
    look,
    lost::{Furniture, Written, drop_furniture, key},
    map, settle,
    trace::{Trace, counter},
};
use crate::utf16::Utf16 as _;
use crate::{ExportOptions, Format, publication::word::Editor};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// What the reader of a review should know when the export map was
/// written again from the book.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecoveryNote {
    /// The file came back without its map.
    MapRebuilt,
    /// The file does not say what the book was like. Changes made in the
    /// book since the export can show as edits that undo them.
    BookUnverified,
    /// Another version of the writer exported the file. Its text was matched
    /// passage by passage when `left` is present.
    WriterChanged {
        /// The passages without partner.
        left: Option<LeftAlone>,
    },
    /// The book has changed since the export. Its passages were matched by
    /// their text, against the book as it is now.
    BookChanged {
        /// Chapters with another text. None of them when only the settings
        /// or the resources changed.
        chapters: Vec<String>,
        /// The file does not say what changed.
        unverified: bool,
        /// The passages without partner.
        left: LeftAlone,
    },
    /// The book no longer has this many chapters of the file.
    ChaptersMissing {
        /// Number of chapters.
        count: usize,
    },
}
/// Passages that a review left out of the comparison.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeftAlone {
    /// Passages of the book that the file does not hold.
    pub unplaced: usize,
    /// Passages of the file that the book no longer holds.
    pub foreign: usize,
}
impl RecoveryNote {
    /// Stable identifier.
    pub fn code(&self) -> &'static str {
        match self {
            Self::MapRebuilt => "map-rebuilt",
            Self::BookUnverified => "book-unverified",
            Self::WriterChanged { .. } => "writer-changed",
            Self::BookChanged { .. } => "book-changed",
            Self::ChaptersMissing { .. } => "chapters-missing",
        }
    }
    /// The note as a JSON object with its `code`.
    pub fn to_value(&self) -> Value {
        let mut out = json!({"code": self.code()});
        let mut leave = |left: &LeftAlone| {
            out["unplaced"] = left.unplaced.into();
            out["foreign"] = left.foreign.into();
        };
        match self {
            Self::WriterChanged { left: Some(left) } => leave(left),
            Self::BookChanged { chapters, unverified, left } => {
                leave(left);
                if *unverified {
                    out["unverified"] = true.into();
                } else {
                    out["chapters"] = json!(chapters);
                }
            }
            Self::ChaptersMissing { count } => out["count"] = (*count).into(),
            _ => {}
        }
        out
    }
}

/// Editor chapter identifiers need not be paths or follow project order.
#[derive(Clone, Copy)]
struct Origin<'a> {
    book: &'a Document,
    editor: Option<&'a Editor>,
    options: Option<&'a ExportOptions>,
    supplied: bool,
}
impl Origin<'_> {
    fn name(&self, i: usize) -> Option<String> {
        match self.editor {
            Some(e) => Some(e.chapters.get(i)?.id.clone()),
            None => Some(self.book.chapter(i)?.file.to_string()),
        }
    }
}

struct Recovery {
    source: Value,
    written: Index<Record>,
    furniture: Furniture,
    names: Alignment,
    other_writer: bool,
    notes: Vec<RecoveryNote>,
}

/// The book written again.
struct Built {
    word: WordDocument,
    trace: Trace,
    alternate_settings: String,
    chapters: Vec<usize>,
    score: usize,
    /// With blank pictures for the diagrams.
    sketch: bool,
}
fn fragments(source: &Value) -> &[Value] {
    source["fragments"].as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(f: &Value) -> &str {
    f["text"].as_str().unwrap_or_default()
}
fn id(f: &Value) -> &str {
    f["id"].as_str().unwrap_or_default()
}
fn numbered<'a>(list: impl Iterator<Item = Named<'a>>) -> Vec<Named<'a>> {
    let mut list: Vec<_> = list.collect();
    list.sort_by_key(|x| counter(x.id));
    list
}
/// Every character that the writer set is hidden.
fn hidden(own: &Record) -> bool {
    !own.looks.is_empty() && own.looks.iter().all(|l| l.2 & look::HIDDEN != 0)
}

impl Built {
    fn new(
        file: &Texts,
        origin: Origin<'_>,
        chapters: Vec<usize>,
        (plain, sketch): (bool, bool),
        export: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        let book = origin.book;
        let selected;
        let mut subset;
        let mut editor = origin.editor;
        let book = if chapters.len() == book.chapter_count() {
            book
        } else {
            selected = book.select_chapters(&chapters)?;
            if let Some(full) = editor {
                subset =
                    Editor { files: full.files.clone(), created_at: full.created_at.clone(), ..Default::default() };
                for &i in &chapters {
                    subset.chapters.push(full.chapters[i].clone());
                }
                editor = Some(&subset);
            }
            &selected
        };
        let mut options = ExportOptions { embed_fonts: false, ..ExportOptions::default() };
        if let Some(settings) = origin.options {
            options.metadata.clone_from(&settings.metadata);
            options.max_bytes = settings.max_bytes;
        }
        options.word.export_id = export.map(str::to_owned);
        options.word.include_source = true;
        let format = if plain { Format::DocxSemantic } else { Format::Docx };
        let mut manuscript = book.manuscript_with(cancel, |_| {})?;
        manuscript.sketch = sketch;
        if origin.supplied && chapters.len() == origin.book.chapter_count() {
            manuscript = manuscript.with_supplied_citations()?;
        }
        let word = super::opc::written(&manuscript, format, &options, editor, cancel)?;
        // Project exports fingerprint the resolved settings. Editor
        // exports use the authored ones. Check the other representation
        // of this very book without relaxing any other part of the trace.
        let alternate_settings = map::settings(book, editor.is_none());
        let trace = word.review.trace.clone().unwrap_or_default();
        let score = fragments(word.source())
            .iter()
            .filter(|f| file.get(id(f)).is_some_and(|got| loose(got) == loose(text(f))))
            .count();
        Ok(Self { word, trace, alternate_settings, chapters, score, sketch })
    }
    /// Bookmarks that hold their fragment letter for letter as an editor
    /// without capitals or hidden text leaves it. This tells apart two
    /// designs with the same words.
    fn exact(&self, file: &Texts) -> usize {
        let tight = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        let shown = |own: &Record| {
            let units: Vec<u16> = own.text.encode_utf16().collect();
            let mut out = String::new();
            for &(a, b, l) in &own.looks {
                if l & look::HIDDEN == 0 {
                    let part = String::from_utf16_lossy(&units[a..b]);
                    out.push_str(&if l & look::CAPITALS != 0 { part.to_uppercase() } else { part });
                }
            }
            out
        };
        let records = &self.word.review.records;
        file.iter().filter(|(id, got)| records.get(*id).is_some_and(|own| tight(&shown(own)) == tight(got))).count()
    }
    fn furniture(&self) -> Furniture {
        let mut out = Furniture::new();
        for l in &self.word.review.loose {
            let full = key(&l.record.text);
            // The number of a page can be gone from the file.
            let bare = full.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
            if bare != full && !bare.is_empty() {
                *out.entry(bare.to_owned()).or_default() += 1;
            }
            *out.entry(full).or_default() += 1;
        }
        out
    }

    /// Match the fragments with the bookmarks of the file, chapter by
    /// chapter when the file says where each one starts.
    /// `writer` tells that the file names its passages as this writer does.
    fn align(
        &self,
        trace: Option<&Trace>,
        file: &Texts,
        writer: bool,
        settled: bool,
        cancel: &CancellationToken,
    ) -> Result<Alignment> {
        let written = fragments(self.word.source());
        // What this writer keeps as Markdown another one can set.
        let set = written.iter().filter(|f| writer || f["role"] != "source");
        let r = numbered(set.map(|f| Named { id: id(f), text: text(f).into() }));
        let f = numbered(file.iter().map(|(id, text)| Named { id, text: text.as_str().into() }));
        let names: HashSet<&str> = file.keys().map(String::as_str).collect();
        let total = trace.and_then(|t| t.fragments);
        let (Some(was), Some(now)) = (trace.and_then(|t| t.chapters.as_ref()), &self.trace.chapters) else {
            let mut out = align::fragments(&r, &f, cancel)?;
            if writer {
                align::missing(&r, &names, 0, total, &mut out);
            }
            return Ok(out);
        };
        let within = |x: &Named<'_>, from: u64, to: Option<u64>| {
            counter(x.id).is_some_and(|n| n >= from && to.is_none_or(|to| n < to))
        };
        let end = |list: &[super::trace::Entry], k: usize, total| list.get(k + 1).map(|e| e.first).or(total);
        let mut out = Alignment::default();
        let mut claimed = BTreeSet::new();
        for (k, c) in now.iter().enumerate() {
            cancel.check()?;
            let last = end(now, k, None);
            let mine: Vec<_> = r.iter().filter(|x| within(x, c.first, last)).cloned().collect();
            let Some(j) = (0..was.len()).find(|j| was[*j].id == c.id && !claimed.contains(j)) else {
                out.unplaced.extend(mine.iter().map(|x| x.id.to_owned()));
                continue;
            };
            claimed.insert(j);
            let (from, to) = (was[j].first, end(was, j, total));
            let theirs: Vec<_> = f.iter().filter(|x| within(x, from, to)).cloned().collect();
            let same = was[j].text == c.text
                && to.map(|to| to.wrapping_sub(from))
                    == end(now, k, Some(written.len() as u64)).map(|to| to.wrapping_sub(c.first));
            let mut found = align::fragments(&mine, &theirs, cancel)?;
            let moved = |a: &str| counter(a).map(|n| n - c.first + from);
            // A chapter that stands as it did keeps its names, moved along
            // with what the chapters before it gained or lost. So it does
            // when a setting changed and every text stands where it stood.
            if writer
                && same
                && (settled || (found.foreign.is_empty() && found.ids.iter().all(|(a, b)| moved(a) == counter(b))))
            {
                let mut left: BTreeSet<_> = theirs.iter().map(|x| x.id.to_owned()).collect();
                found = Alignment::default();
                for x in &mine {
                    let name = map::base36(moved(x.id).unwrap_or_default() as usize);
                    left.remove(&name);
                    found.ids.insert(x.id.to_owned(), name);
                }
                found.foreign = left;
            } else if writer {
                align::missing(&mine, &names, from, to, &mut found);
            }
            out.ids.extend(found.ids);
            out.unplaced.extend(found.unplaced);
            out.foreign.extend(found.foreign);
            out.lost.extend(found.lost);
        }
        let gone = (0..was.len()).filter(|j| !claimed.contains(j));
        for j in gone {
            let (from, to) = (was[j].first, end(was, j, total));
            out.foreign.extend(f.iter().filter(|x| within(x, from, to)).map(|x| x.id.to_owned()));
        }
        Ok(out)
    }
}
type Texts = Index<String>;

/// The chapter that most of the longer texts of the file stand in.
fn likely(book: &Document, file: &Texts) -> Option<usize> {
    let texts: Vec<_> = file.values().map(|t| t.trim()).filter(|t| t.chars().count() >= 24).take(400).collect();
    let score = |markdown: &str| texts.iter().filter(|t| markdown.contains(**t)).count();
    let scores = book.chapters().map(|c| score(&c.source.text())).enumerate();
    scores.filter(|s| s.1 > 0).max_by_key(|s| (s.1, std::cmp::Reverse(s.0))).map(|s| s.0)
}

impl WordDocument {
    fn source(&self) -> &Value {
        self.review.source.as_ref().unwrap_or(&Value::Null)
    }
    /// Whether the file was exported from a book and came back without its
    /// map, by its properties and its bookmarks. See [Self::recover].
    pub fn map_lost(&self) -> bool {
        self.review.source.is_none() && (self.review.trace.is_some() || !self.review.records.is_empty())
    }
    /// Write the lost map again from the book, so that [Self::apply] can read
    /// the edits. The notes say what the file was compared with. They are
    /// also in the revision. None when the file has its map or never had
    /// one, when it is a page facsimile, and when the book holds none of its
    /// text. The document then stays as it was.
    pub fn recover(&mut self, book: &Document) -> Result<Option<Vec<RecoveryNote>>> {
        self.recover_with(book, &CancellationToken::new())
    }
    /// As [Self::recover], with cooperative cancellation.
    pub fn recover_with(&mut self, book: &Document, cancel: &CancellationToken) -> Result<Option<Vec<RecoveryNote>>> {
        let origin = Origin { book, editor: None, options: None, supplied: false };
        let Some(Recovery { source, written, furniture, names, other_writer, notes }) =
            self.reconstruct(origin, cancel)?
        else {
            return Ok(None);
        };
        self.adopt(source, written, furniture, names, other_writer, cancel)?;
        self.review.recovery.clone_from(&notes);
        Ok(Some(notes))
    }
    fn reconstruct(&self, origin: Origin<'_>, cancel: &CancellationToken) -> Result<Option<Recovery>> {
        cancel.check()?;
        let book = origin.book;
        let trace = self.review.trace.clone();
        if !self.map_lost()
            || self.review.damaged
            || trace.as_ref().is_some_and(|t| t.fixed)
            || book.chapter_count() == 0
        {
            return Ok(None);
        }
        let file: Texts =
            self.review.records.iter().map(|(id, r)| (id.clone(), r.text.replace('\u{2029}', " "))).collect();
        let mut notes = vec![RecoveryNote::MapRebuilt];

        // The chapters that the file lists, by the digest of their names. A
        // host can name them otherwise, so by their text too.
        let all: Vec<usize> = (0..book.chapter_count()).collect();
        let mut chapters = all.clone();
        let mut listed = false;
        if let Some(was) = trace.as_ref().and_then(|t| t.chapters.as_ref()) {
            let ids: BTreeSet<_> = was.iter().map(|c| c.id.as_str()).collect();
            let found: Vec<_> = book
                .chapters()
                .enumerate()
                .filter(|(i, _)| origin.name(*i).is_some_and(|id| ids.contains(&map::hash(&id)[..8])))
                .map(|(i, _)| i)
                .collect();
            if !found.is_empty() {
                if found.len() < ids.len() {
                    notes.push(RecoveryNote::ChaptersMissing { count: ids.len() - found.len() });
                }
                chapters = found;
                listed = true;
            }
        }
        let export = trace.as_ref().map(|t| t.id.as_str());
        let designs = match trace.as_ref().and_then(|t| t.plain) {
            Some(plain) => vec![plain],
            None => vec![false, true],
        };
        // Nothing says whether the diagrams of the file were drawn.
        let drawn = book.manuscript_with(cancel, |_| {})?.diagrams().next().is_some();
        let sketches = if drawn { &[true, false][..] } else { &[false] };
        let mut best: Option<Built> = None;
        for design in designs.iter().flat_map(|&plain| sketches.iter().map(move |&sketch| (plain, sketch))) {
            let built = Built::new(&file, origin, chapters.clone(), design, export, cancel)?;
            let better = best
                .as_ref()
                .is_none_or(|b| built.score > b.score || built.score == b.score && built.exact(&file) > b.exact(&file));
            if better {
                best = Some(built);
            }
        }
        let Some(mut best) = best else {
            return Ok(None);
        };
        // A file that names no chapters and fits the book badly may be one
        // chapter of it.
        if !listed
            && all.len() > 1
            && best.score * 2 < file.len()
            && let Some(one) = likely(book, &file)
        {
            let plain = best.trace.plain == Some(true);
            let design = (plain, best.sketch);
            let built = Built::new(&file, origin, vec![one], design, export, cancel)?;
            if built.score > best.score {
                best = built;
            }
        }

        let now = &best.trace;
        let digest = trace.as_ref().and_then(|t| t.digest.as_ref());
        let (said, current) = (digest.is_some(), now.digest.as_ref());
        let writer = trace.as_ref().is_some_and(|t| t.engine == now.engine);
        let matches_config = digest.zip(current).is_some_and(|(a, b)| a[2] == b[2] || a[2] == best.alternate_settings);
        let settled = writer && matches_config && digest.zip(current).is_some_and(|(a, b)| a[1] == b[1]);
        let same_text = digest.zip(current).is_some_and(|(a, b)| a[0] == b[0]);
        // Without any marked passages there is nothing to align. A chapter
        // name alone can occur in many books. The text digest still identifies
        // the original manuscript across a rename or a change of settings.
        if file.is_empty() && !same_text {
            return Ok(None);
        }
        // Another writer counts its pictures and passages in its own way.
        let changed = !matches_config || !same_text;
        let same = settled && same_text && trace.as_ref().is_some_and(|t| t.fragments == now.fragments);
        let named = fragments(best.word.source()).iter().filter(|f| file.contains_key(id(f))).count();
        let fits = named > 0 && best.score * 10 >= named * 9;
        // A file that says that the book stands as it did, or says nothing,
        // is read name by name while the names fit the texts.
        let trusted = same || !said;
        let mut alignment = None;
        if !(fits && trusted) {
            let found = best.align(trace.as_ref(), &file, writer || !said, settled, cancel)?;
            // Every name can find its own text after all, in a short file
            // that was edited much.
            if !(trusted && found.foreign.is_empty() && found.ids.iter().all(|(a, b)| a == b)) {
                alignment = Some(found);
            }
        }
        match &alignment {
            None if !said => notes.push(RecoveryNote::BookUnverified),
            None => {}
            Some(found) => {
                let left = LeftAlone { unplaced: found.unplaced.len(), foreign: found.foreign.len() };
                if said && !writer && !changed {
                    notes.push(RecoveryNote::WriterChanged { left: Some(left) });
                } else if said && !same {
                    if !writer {
                        notes.push(RecoveryNote::WriterChanged { left: None });
                    }
                    let entries = |t: &Trace| t.chapters.clone().unwrap_or_default();
                    let was: BTreeMap<_, _> =
                        trace.as_ref().map(entries).unwrap_or_default().into_iter().map(|c| (c.id, c.text)).collect();
                    let changed = entries(now)
                        .iter()
                        .zip(&best.chapters)
                        .filter(|(c, _)| was.get(&c.id).is_some_and(|text| *text != c.text))
                        .filter_map(|(_, &i)| origin.name(i))
                        .collect();
                    notes.push(RecoveryNote::BookChanged { chapters: changed, unverified: false, left });
                } else if said {
                    notes.push(RecoveryNote::WriterChanged { left: Some(left) });
                } else {
                    notes.push(RecoveryNote::BookChanged { chapters: vec![], unverified: true, left });
                }
            }
        }
        let placed = alignment.as_ref().map_or(named, |a| a.ids.len());
        if !file.is_empty() && placed == 0 {
            return Ok(None);
        }
        let furniture = best.furniture();
        let source = best.word.review.source.take().unwrap_or_default();
        let written = std::mem::take(&mut best.word.review.records);
        Ok(Some(Recovery {
            source,
            written,
            furniture,
            names: alignment.unwrap_or_default(),
            other_writer: said && !writer,
            notes,
        }))
    }

    /// Take the map under the names of the file, with every text set back to
    /// what a review compares.
    fn adopt(
        &mut self,
        mut source: Value,
        written: Index<Record>,
        furniture: Furniture,
        names: Alignment,
        other_writer: bool,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let list = match source["fragments"].take() {
            Value::Array(list) => list,
            _ => vec![],
        };
        let mut own = BTreeMap::new();
        let mut kept = Vec::with_capacity(list.len());
        let aligned = !names.ids.is_empty();
        for mut f in list {
            let old = id(&f).to_owned();
            if names.unplaced.contains(&old) {
                if f["target"]["kind"] == "markdown" {
                    self.review.unplaced.push(text(&f).to_owned());
                }
                continue;
            }
            let name = names.ids.get(&old).or_else(|| names.lost.get(&old));
            // The passages that the file has no text for are left alone.
            let name = match name {
                Some(name) => name.clone(),
                None if aligned => continue,
                None => old.clone(),
            };
            let Some(record) = written.get(&old) else {
                continue;
            };
            // An editor that keeps no hidden text drops it, its bookmark
            // too. This deletes nothing.
            if hidden(record) && self.review.records.get(&name).is_none_or(|r| r.text.trim().is_empty()) {
                self.review.records.remove(&name);
                continue;
            }
            own.insert(name.clone(), record.clone());
            f["id"] = name.into();
            kept.push(f);
        }
        self.review.repair(&kept, Some(&Written { furniture: &furniture, records: &own }));
        for name in &names.foreign {
            self.review.records.remove(name);
        }
        let by_place: BTreeSet<_> = names.lost.values().collect();
        kept.retain(|f| !by_place.contains(&id(f).to_owned()) || self.review.records.contains_key(id(f)));
        // An editor can drop a box with all it holds.
        let boxed = |r: &Record| r.place.container != 0 && r.place.note.is_none();
        let present: BTreeSet<_> = own
            .iter()
            .filter(|(id, _)| self.review.records.contains_key(*id))
            .map(|(_, r)| r.place.container)
            .collect();
        let dropped = own.iter().filter(|(_, r)| boxed(r) && !present.contains(&r.place.container));
        self.review.apart = dropped.map(|(id, _)| id.clone()).collect();
        drop_furniture(&mut self.review, &furniture);
        self.review.unmapped = self.review.loose.iter().filter(|l| l.top).count();

        let code = |marks: Vec<u8>| marks.iter().filter(|m| **m & look::CODE != 0).count();
        let present = || kept.iter().filter_map(|f| Some((f, self.review.records.get(id(f))?)));
        let listing = |f: &Value| f["role"].as_str().is_some_and(|r| r == "code" || r.starts_with("code:"));
        let prose = || present().filter(|(f, _)| !listing(f));
        let policy = settle::Policy {
            typed_capitals: !self.capitals,
            other_writer,
            code_lost: prose().map(|(f, _)| code(settle::formats(f, text(f).utf16_len()))).sum::<usize>() >= 12
                && prose().all(|(_, r)| r.looks.iter().all(|l| l.2 & look::CODE == 0)),
        };
        for f in &kept {
            cancel.check()?;
            if let (Some(record), Some(own)) = (self.review.records.get_mut(id(f)), own.get(id(f))) {
                settle::record(f, own, record, &policy, cancel)?;
            }
        }
        source["fragments"] = Value::Array(kept);
        self.review.source = Some(source);
        Ok(())
    }
}
