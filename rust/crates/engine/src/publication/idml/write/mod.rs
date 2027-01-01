//! Editable IDML production from a physical layout. Use
//! [crate::Snapshot::export] with [Format::Idml] for ordinary documents.
//! The [Layout] adapter also accepts versioned migration traces for
//! comparing the writer independently of pagination.
mod audience;
mod colors;
mod conditions;
mod defaults;
mod dies;
mod fields;
mod fonts;
mod frame;
mod geometry;
mod inline;
mod input;
mod markup;
mod masters;
mod native;
mod page;
mod parts;
mod pictures;
mod runs;
mod sections;
mod shapes;
mod story;
mod style;
mod table;
mod thread;
use crate::{
    CancellationToken, Diagnostic, Error, FontLibrary, Progress, Result, Stage, Styles,
    publication::{ExportOptions, Format, Publication},
    runtime::Job,
};
pub use conditions::every_version;
use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

/// How an editable InDesign story obtains its line endings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineBreaks {
    /// Keep the measured lines with explicit breaks, leading and indents.
    #[default]
    Keep,
    /// Delegate subsequent line breaking to the receiving application.
    Reflow,
}
/// Group ordinary running text by thread or by independent block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextMode {
    /// A frame per text column with a shared logical story.
    #[default]
    Thread,
    /// One story per block, leaving explicit frame chains intact.
    Frames,
}
/// Arrangement of pages around the spine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spreads {
    /// Follow the mirrored-margin setting.
    #[default]
    Auto,
    /// A single page per spread.
    Single,
    /// Pair each verso with its following recto.
    Facing,
}

/// Options for editable InDesign packages. Resources are returned only
/// in memory. The application decides where to store the main file and
/// its companions.
#[derive(Clone, Debug)]
pub struct Options {
    /// Keep the original breaks or request reflow.
    pub line_breaks: LineBreaks,
    /// How to group running text.
    pub text: TextMode,
    /// Spread structure and page pairing.
    pub spreads: Spreads,
    /// Return pictures under Links instead of embedding in the IDML.
    pub link_images: bool,
    /// Prefer available print originals to screen previews.
    pub originals: bool,
    /// Write form chips as InDesign fields.
    pub forms: bool,
    /// Retain inline pictures, formulae and score fragments.
    pub inline_objects: bool,
    /// Override display-role names in the paragraph style sheet.
    pub style_names: BTreeMap<String, String>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            line_breaks: LineBreaks::Keep,
            text: TextMode::Thread,
            spreads: Spreads::Auto,
            link_images: false,
            originals: false,
            forms: true,
            inline_objects: true,
            style_names: BTreeMap::new(),
        }
    }
}
impl Options {
    fn keep(&self) -> bool {
        self.line_breaks == LineBreaks::Keep
    }
    fn frames(&self) -> bool {
        self.text == TextMode::Frames
    }
}

/// An IDML writer input retained independently of the output policy.
/// Build it with [Layout::from_snapshot] to try several export settings.
/// Deserialization is intended for pinned differential traces. Its
/// representation is internal to the migration and is not a storage format.
#[derive(Deserialize)]
pub struct Layout {
    config: Arc<Value>,
    binding: Option<String>,
    pages: Vec<input::Sheet>,
    #[serde(skip)]
    design: Option<Arc<Styles>>,
    #[serde(skip)]
    fonts: Option<FontLibrary>,
    #[serde(skip)]
    resources: HashMap<String, Arc<[u8]>>,
    #[serde(skip)]
    title: String,
    #[serde(skip)]
    plan: Option<conditions::Plan>,
}
impl Layout {
    /// Number of physical pages.
    pub fn len(&self) -> usize {
        self.pages.len()
    }
    /// Whether a composition supplied no pages.
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }
    /// Register image data by file ID. IDs never trigger filesystem access.
    pub fn resource(&mut self, id: impl Into<String>, data: impl Into<Arc<[u8]>>) {
        self.resources.insert(id.into(), data.into());
    }
    /// Export with a progress callback and cooperative cancellation.
    pub fn export(
        &self,
        options: &ExportOptions,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<Publication> {
        let mut job = Job { cancel, report: &mut report, pass: 1 };
        job.send(Stage::Export, 0, None)?;
        let result = self.publish(options, &mut job)?;
        job.send(Stage::Complete, 1, Some(1))?;
        Ok(result)
    }
    pub(in super::super) fn publish(&self, options: &ExportOptions, job: &mut Job<'_>) -> Result<Publication> {
        job.cancel.check()?;
        let first =
            self.pages.first().ok_or_else(|| Error::Export("IDML requires at least one composed page".into()))?;
        for p in &self.pages {
            let r = p.trim();
            if !p.dpi.is_finite()
                || p.dpi <= 0.
                || r.width <= 0.
                || r.height <= 0.
                || ![r.x, r.y, r.width, r.height].into_iter().all(f64::is_finite)
            {
                return Err(Error::Layout("invalid IDML page dimensions".into()));
            }
            if p.index == usize::MAX {
                return Err(Error::Limit("IDML page index"));
            }
        }
        let resolved;
        let design = match &self.design {
            Some(d) => d.as_ref(),
            None => {
                resolved = Styles::resolve(&self.config, "en")?;
                &resolved
            }
        };
        let policy = &options.idml;
        let facing = match policy.spreads {
            Spreads::Auto => self.config["page"]["margins"]["mirror"] == true,
            Spreads::Single => false,
            Spreads::Facing => true,
        };
        let space = geometry::Space::new(first, false);
        let mut styles = style::Styles::default();
        for pass in 1..=2 {
            job.pass = pass;
            let mut fonts = fonts::Fonts::default();
            fonts.library = self.fonts.as_ref();
            fonts.collect = options.embed_fonts && pass == 2;
            let mut writer = Writer {
                config: &self.config,
                design,
                options: policy,
                cancel: job.cancel,
                limit: options.max_bytes,
                resources: &self.resources,
                book: parts::Book {
                    facing,
                    right_bound: self.binding.as_deref() == Some("right"),
                    ..Default::default()
                },
                ids: Ids(0x100),
                space,
                k: space.k,
                styles: &mut styles,
                colors: colors::Colors::new(&self.config, first.dpi),
                fonts,
                media: Default::default(),
                inline_count: 0,
                links: vec![],
                joins: None,
                halo: None,
                die: None,
                threaded: false,
                master: false,
                titles: Default::default(),
                title_styles: Default::default(),
                diagnostics: vec![],
                plan: self.plan.as_ref(),
                paired: Default::default(),
                switching: false,
                variables: Default::default(),
            };
            if self.pages.iter().any(|p| p.die.is_some()) {
                let line = crate::publication::holes::DieLine::read(design);
                writer.die = Some(dies::Ink {
                    swatch: writer.colors.die(&line),
                    width: if line.width > 0. { line.width } else { 0.25 },
                });
                writer.book.layers.push_str(&dies::layer(&line));
            }
            writer.pages(&self.pages, job)?;
            if pass == 1 {
                writer.styles.settle();
                continue;
            }
            let title = if !options.metadata.title.is_empty() {
                &options.metadata.title
            } else if self.title.is_empty() {
                "Postext"
            } else {
                &self.title
            };
            return writer.finish(title);
        }
        unreachable!("the second pass returns a package")
    }
}

struct Ids(usize);
impl Ids {
    fn next(&mut self) -> String {
        let s = format!("u{:x}", self.0);
        self.0 += 1;
        s
    }
}

struct Writer<'a> {
    config: &'a Value,
    design: &'a Styles,
    options: &'a Options,
    cancel: &'a CancellationToken,
    limit: usize,
    resources: &'a HashMap<String, Arc<[u8]>>,
    book: parts::Book,
    ids: Ids,
    space: geometry::Space,
    k: f64,
    styles: &'a mut style::Styles,
    colors: colors::Colors,
    fonts: fonts::Fonts<'a>,
    media: IndexMap<String, pictures::Media>,
    inline_count: usize,
    links: Vec<(sections::Source, sections::Target)>,
    joins: Option<String>,
    halo: Option<(Arc<str>, f64, bool)>,
    die: Option<dies::Ink>,
    threaded: bool,
    master: bool,
    titles: HashSet<String>,
    title_styles: IndexMap<String, usize>,
    diagnostics: Vec<Diagnostic>,
    plan: Option<&'a conditions::Plan>,
    paired: std::collections::BTreeSet<usize>,
    switching: bool,
    /// The text variables that the stories print, with their values.
    variables: IndexMap<String, String>,
}
impl Writer<'_> {
    fn keep(&self) -> bool {
        !self.master && self.options.keep()
    }
    fn warn(&mut self, code: &'static str, message: impl Into<String>) {
        self.note(Diagnostic::warning(code, message));
    }
    fn note(&mut self, warning: Diagnostic) {
        if self.styles.ready && !self.diagnostics.iter().any(|d| d.code == warning.code && d.message == warning.message)
        {
            self.diagnostics.push(warning)
        }
    }
    fn finish(mut self, title: &str) -> Result<Publication> {
        self.cancel.check()?;
        self.conditions();
        let mut files = vec![];
        if self.options.link_images {
            files.extend(self.media.values().map(pictures::Media::file))
        }
        files.extend(self.fonts.companions());
        self.diagnostics.append(&mut self.fonts.diagnostics);
        let limit = files
            .iter()
            .try_fold(self.limit, |left, f| left.checked_sub(f.bytes.len()))
            .ok_or(Error::Limit("publication bytes"))?;
        let resources = parts::Resources {
            graphic: self.colors.xml(),
            fonts: self.fonts.xml(),
            styles: self.styles.xml(self.options.keep()),
            limit,
        };
        let bytes = self.book.package(title, &mut self.ids, &self.links, resources, self.cancel)?;
        let output = Publication {
            format: Format::Idml,
            bytes,
            files,
            diagnostics: self.diagnostics,
            weight: None,
            names: Default::default(),
        };
        output.check_size(self.limit)?;
        Ok(output)
    }
}
