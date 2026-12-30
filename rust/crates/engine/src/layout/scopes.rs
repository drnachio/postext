//! The styles in effect along a book. A chapter can be set in a style of
//! the book, and a styled heading can change the sheets and the text of
//! its section. A change of sheet starts a run of pages of its own, so
//! that the placement of a run reads one geometry.
use crate::{BlockKind, Document, ParsedChapter, Result, Styles, project::merge_config};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

// Settings with one value for the whole book. A chapter style cannot
// change them.
const BOOK: &[&str] = &[
    "locale",
    "direction",
    "numerals",
    "customFonts",
    "symbolFont",
    "resourceTypes",
    "numbering",
    "print",
    "pdfGeneration",
    "epubGeneration",
    "braille",
    "htmlViewer",
    "canvasViewer",
    "folio",
    "production",
    "cover",
    "dieCuts",
    "debug",
    "checks",
    "contrast",
    "chapterStyles",
    "composedViewerLeaf",
    "markdown",
    "conditions",
    "variables",
    "glossary",
];
const SHEET: &[&str] = &["sizePreset", "width", "height", "dpi", "cutLines", "binding"];

/// Colours that replace entries of the palette, by the name of the entry.
pub(super) type Palette = BTreeMap<Arc<str>, Arc<str>>;

/// The styles of a section.
#[derive(Clone, Debug)]
pub(super) struct Local {
    /// Whether it has colours of its own.
    pub recoloured: bool,
    /// Its sheets.
    pub sheet: Arc<Styles>,
    /// The designs of its pages: the sheets in the colours of the section.
    pub design: Arc<Styles>,
    /// Its text.
    pub text: Arc<Styles>,
}

impl Local {
    /// The same text on other sheets.
    pub fn on(&self, sheet: &Arc<Styles>) -> Self {
        let on = |styles: &Arc<Styles>| Arc::new(styles.on(sheet));
        Self { recoloured: self.recoloured, sheet: sheet.clone(), design: on(&self.design), text: on(&self.text) }
    }
}

#[derive(Debug)]
struct Known {
    chapter: Arc<Styles>,
    section: Option<usize>,
    palette: Palette,
    local: Local,
}

/// More sets of colours than a book uses, since each one written while a
/// palette is being edited would stay.
const LIMIT: usize = 256;

#[derive(Debug, Default)]
struct Resolved {
    chapters: BTreeMap<Arc<str>, (Arc<Styles>, Arc<Value>)>,
    locals: Vec<Known>,
    /// The settings of a chapter style, or of the book, in some colours.
    coloured: Vec<(Option<Arc<Value>>, Palette, Styles)>,
}

/// The styles that a session has resolved. Its configuration never changes,
/// and a paragraph is recognised sooner when its style is the same object.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cache(Arc<Mutex<Resolved>>);

impl Cache {
    fn open(&self) -> MutexGuard<'_, Resolved> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same for another document with these settings, which starts there.
    pub fn starting(&self, start: &Arc<crate::BookStart>) -> Self {
        let old = self.open();
        let on = |styles: &Styles| Arc::new(styles.clone().starting(start.clone()));
        let chapters = old.chapters.iter().map(|(id, (styles, config))| (id.clone(), (on(styles), config.clone())));
        let new = Resolved { chapters: chapters.collect(), locals: vec![], coloured: old.coloured.clone() };
        Self(Arc::new(Mutex::new(new)))
    }
}

/// Styles by chapter.
pub(super) struct Scopes {
    chapters: Vec<Arc<Styles>>,
    // The settings of the chapters set in a style. The others have the
    // settings of the book.
    configs: BTreeMap<usize, Arc<Value>>,
    known: Cache,
}

/// The style a chapter names: in its front matter, on the part it opens
/// with, or on the part it belongs to.
fn chosen<'a>(chapter: &'a ParsedChapter, part: &mut Option<&'a str>) -> Option<&'a str> {
    fn name(s: Option<&str>) -> Option<&str> {
        s.map(str::trim).filter(|s| !s.is_empty())
    }
    let style = |b: &'a crate::Block| name(b.attrs.get("style").map(String::as_str));
    let is_part = |b: &crate::Block| matches!(&b.kind, BlockKind::Begin(n) if n.as_ref() == "part");
    let own = name(chapter.front.metadata["chapterStyle"].as_str());
    let opening = chapter.block(0).filter(|b| is_part(b));
    let result = own.or_else(|| opening.map_or(*part, style));
    if let Some(last) = chapter.blocks().filter(|b| is_part(b)).last() {
        *part = style(last);
    }
    result
}

/// The settings of the book with those of a chapter style over them.
fn styled(config: &Value, style: &Value) -> Value {
    let mut own = style["config"].clone();
    if let Some(fields) = own.as_object_mut() {
        BOOK.iter().for_each(|k| drop(fields.shift_remove(*k)));
        if let Some(page) = fields.get_mut("page").and_then(Value::as_object_mut) {
            SHEET.iter().for_each(|k| drop(page.shift_remove(*k)));
        }
    }
    merge_config(config, &own)
}

/// The settings of a chapter read outside its book, after a part in the
/// chapter style `part`.
pub(crate) fn chapter_settings(config: &Value, chapter: &ParsedChapter, part: Option<&str>) -> Value {
    let list = config["chapterStyles"].as_array();
    let mut part = part;
    let style = chosen(chapter, &mut part).and_then(|id| list?.iter().find(|s| s["id"] == id));
    style.map_or_else(|| config.clone(), |style| styled(config, style))
}

/// A chapter style of the book, resolved.
#[cfg(feature = "publication")]
pub(crate) struct ChapterStyle {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub config: Arc<Value>,
    pub styles: Arc<Styles>,
}

/// The chapter styles that these chapters are set in, and which of them
/// each chapter has.
#[cfg(feature = "publication")]
pub(crate) fn chapter_styles(
    doc: &Document,
    chapters: &[Arc<ParsedChapter>],
    book: &Styles,
) -> Result<(Vec<ChapterStyle>, Vec<Option<usize>>)> {
    let list = crate::style::array(&doc.config()["chapterStyles"]);
    let mut part = book.start.part.as_ref().and_then(|p| p.style.as_deref());
    let mut known: Vec<ChapterStyle> = vec![];
    let mut own = Vec::with_capacity(chapters.len());
    for chapter in chapters {
        let Some(style) = chosen(chapter, &mut part).and_then(|id| list.iter().find(|s| s["id"] == id)) else {
            own.push(None);
            continue;
        };
        let id = style["id"].as_str().unwrap_or_default();
        let at = known.iter().position(|k| *k.id == *id);
        own.push(Some(at.unwrap_or(known.len())));
        if at.is_none() {
            let config = styled(doc.config(), style);
            let styles = Styles::resolve(&config, doc.default_text_language())?.starting(book.start.clone());
            let name = style["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(id);
            known.push(ChapterStyle { id: id.into(), name: name.into(), config: config.into(), styles: styles.into() });
        }
    }
    Ok((known, own))
}

/// Add the colours that a styled section gives to its pages.
fn section_palette(styles: &Styles, index: Option<usize>, palette: &mut Palette) {
    let fields = index.and_then(|i| styles.settings["headingStyles"][i]["palette"].as_object());
    for (id, hex) in fields.into_iter().flatten().filter_map(|(k, v)| Some((k, v.as_str()?))) {
        let hex = if hex.starts_with('#') { hex.into() } else { format!("#{hex}").into() };
        palette.insert(id.as_str().into(), hex);
    }
}

/// The colours of a page: those of its part, its section, its template and
/// its own fence, each one over the ones before.
pub(crate) fn page_palette(styles: &Styles, page: &crate::Page) -> Palette {
    let mut palette = page.part.as_ref().map(|p| p.palette.clone()).unwrap_or_default();
    section_palette(styles, page.section.as_ref().map(|s| s.index), &mut palette);
    if let Some(sheet) = &page.composed {
        let template = page.template(styles).and_then(|t| t.settings()["palette"].as_str());
        for text in template.into_iter().chain(sheet.attrs.get("palette").map(String::as_str)) {
            palette.extend(super::parts::palette(text));
        }
    }
    palette
}

/// The styles that the text of each page is set in, for a tree that names them.
pub(crate) struct PageStyles(Scopes);

/// They follow from the settings and the text, which are compared by themselves.
impl PartialEq for PageStyles {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl PageStyles {
    pub fn of(book: &crate::Snapshot) -> Option<Self> {
        let chapters: Vec<_> = book.chapters.iter().map(|c| c.parsed.clone()).collect();
        Scopes::new(book.document(), &chapters, &book.styles, &book.scopes).ok().map(Self)
    }

    /// Those that the chapter is set in.
    pub fn chapter(&self, index: usize) -> &Styles {
        self.0.chapter(index)
    }

    /// Those of each chapter on a page, when they are not the ones of the book.
    pub fn on(&self, book: &crate::Snapshot, page: &crate::Page) -> Vec<(usize, Arc<Styles>)> {
        let mut out: Vec<(usize, Arc<Styles>)> = vec![];
        for chapter in page.fragments.iter().map(|f| f.block.chapter) {
            if out.iter().any(|(c, _)| *c == chapter) {
                continue;
            }
            let palette = page_palette(self.0.chapter(chapter), page);
            let section = page.section.as_ref().map(|s| s.index);
            if let Ok(local) = self.0.coloured(book.document(), chapter, section, palette)
                && !Arc::ptr_eq(&local.text, &book.styles)
            {
                out.push((chapter, local.text));
            }
        }
        out
    }
}

impl Scopes {
    pub fn new(doc: &Document, chapters: &[Arc<ParsedChapter>], book: &Arc<Styles>, cache: &Cache) -> Result<Self> {
        let list = doc.config()["chapterStyles"].as_array().filter(|l| !l.is_empty());
        let mut configs = BTreeMap::new();
        let Some(list) = list else {
            return Ok(Self { chapters: vec![book.clone(); chapters.len()], configs, known: cache.clone() });
        };
        let mut open = cache.open();
        let known = &mut open.chapters;
        // The part that is open where the book starts.
        let mut part = book.start.part.as_ref().and_then(|p| p.style.as_deref());
        let mut result = Vec::with_capacity(chapters.len());
        for (number, chapter) in chapters.iter().enumerate() {
            let Some(style) = chosen(chapter, &mut part).and_then(|id| list.iter().find(|s| s["id"] == id)) else {
                result.push(book.clone());
                continue;
            };
            let id = style["id"].as_str().unwrap_or_default();
            if let Some((styles, config)) = known.get(id) {
                result.push(styles.clone());
                configs.insert(number, config.clone());
                continue;
            }
            let config = styled(doc.config(), style);
            let styles = Styles::resolve(&config, doc.default_text_language())?;
            let styles = Arc::new(styles.starting(book.start.clone()));
            let config = Arc::new(config);
            configs.insert(number, config.clone());
            known.insert(id.into(), (styles.clone(), config));
            result.push(styles);
        }
        drop(open);
        Ok(Self { chapters: result, configs, known: cache.clone() })
    }

    pub fn chapter(&self, index: usize) -> &Arc<Styles> {
        &self.chapters[index]
    }

    /// Whether every chapter has the same settings.
    pub fn uniform(&self) -> bool {
        self.chapters.windows(2).all(|w| Arc::ptr_eq(&w[0], &w[1]))
    }

    /// The styles in effect in a section of a chapter, in the colours of
    /// its part and its own.
    pub fn local(
        &self,
        doc: &Document,
        chapter: usize,
        section: Option<&crate::HeadingSection>,
        part: Option<&Palette>,
    ) -> Result<Local> {
        let mut palette = part.cloned().unwrap_or_default();
        let index = section.map(|s| s.index);
        section_palette(self.chapter(chapter), index, &mut palette);
        self.coloured(doc, chapter, index, palette)
    }

    /// The section of a composed page and the colours that it takes from its
    /// part and from that section.
    pub fn place(
        &self,
        chapter: usize,
        (part, section): (Option<&Palette>, Option<&crate::HeadingSection>),
    ) -> (Option<usize>, Palette) {
        let mut palette = part.cloned().unwrap_or_default();
        let index = section.map(|s| s.index);
        section_palette(self.chapter(chapter), index, &mut palette);
        (index, palette)
    }

    /// The styles of a composed page in the colours of its place, with those
    /// of its template and its own fence over them.
    pub fn sheet(
        &self,
        doc: &Document,
        chapter: usize,
        (index, palette): &(Option<usize>, Palette),
        own: [Option<&str>; 2],
    ) -> Result<Local> {
        let mut palette = palette.clone();
        own.into_iter().flatten().for_each(|text| palette.extend(super::parts::palette(text)));
        self.coloured(doc, chapter, *index, palette)
    }

    /// The styles of a section in some colours.
    pub fn coloured(&self, doc: &Document, chapter: usize, index: Option<usize>, palette: Palette) -> Result<Local> {
        let own = self.chapter(chapter);
        if index.is_none() && palette.is_empty() {
            return Ok(Local { recoloured: false, sheet: own.clone(), design: own.clone(), text: own.clone() });
        }
        let known = &mut *self.known.open();
        if let Some(k) =
            known.locals.iter().find(|k| k.section == index && Arc::ptr_eq(&k.chapter, own) && k.palette == palette)
        {
            return Ok(k.local.clone());
        }
        let sheet = |styles: &Arc<Styles>| -> Result<_> {
            let found = index.map(|i| styles.section(i)).transpose()?.unwrap_or_default();
            let sheet = found.sheet.map_or_else(|| styles.clone(), Arc::new);
            let text = found.text.map_or_else(|| sheet.clone(), Arc::new);
            Ok((sheet, text))
        };
        let (geometry, mut text) = sheet(own)?;
        let mut design = geometry.clone();
        let recoloured = !palette.is_empty();
        if recoloured {
            let own_config = self.configs.get(&chapter);
            let same = |c: &Option<Arc<Value>>| c.as_ref().map(Arc::as_ptr) == own_config.map(Arc::as_ptr);
            let found = known.coloured.iter().find(|(c, p, _)| same(c) && *p == palette).map(|(.., s)| s.clone());
            let coloured = match found {
                Some(styles) => styles,
                None => {
                    let config = own_config.map_or_else(|| doc.config(), |c| &**c);
                    let styles = Styles::coloured(config, doc.default_text_language(), &palette)?;
                    if known.coloured.len() >= LIMIT {
                        known.coloured.clear();
                    }
                    known.coloured.push((own_config.cloned(), palette.clone(), styles.clone()));
                    styles
                }
            };
            (design, text) = sheet(&Arc::new(coloured.starting(own.start.clone())))?;
        }
        let local = Local { recoloured, sheet: geometry, design, text };
        if known.locals.len() >= LIMIT {
            known.locals.clear();
        }
        known.locals.push(Known { chapter: own.clone(), section: index, palette, local: local.clone() });
        Ok(local)
    }
}
