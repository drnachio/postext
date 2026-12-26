//! Compose and edit books directly in Rust with [Postext](https://postext.dev/).
//! The [engine] owns its fonts, documents, sessions and snapshots. No external
//! executable, font service, JavaScript runtime or temporary files are used
//! by these calls.
//!
//! ```
//! # #[cfg(all(feature = "bundled-fonts", feature = "publication"))]
//! # {
//! use postext::{Engine, Edit, Format};
//! let engine = Engine::with_bundled_fonts()?;
//! let document = engine.open("A short story.".as_bytes())?;
//! let mut session = engine.session(document)?;
//! let first = session.compose()?;
//! let update = session.edit(Edit::new(&first, 0, 2..7, "longer"))?;
//! let view = &update.snapshot;
//! assert_eq!(view.page_count(), 1);
//! assert!(view.page(0).unwrap().bounds.width > 0.0);
//! let epub = view.export(Format::Epub)?;
//! assert!(epub.bytes.starts_with(b"PK"));
//! # }
//! # Ok::<_, postext::engine::Error>(())
//! ```
//!
//! Use [Engine::new] and [Engine::register_font] for application-owned faces.
//! [engine::Error] describes in-process errors. An unsupported operation never
//! starts the command line implicitly.
//!
//! # Command compatibility
//!
//! Existing builders still provide the original command-line interface, including
//! formats and options whose native coverage is in progress.
//!
//! ```no_run
//! let report = postext::pdf("book.postext").out("book.pdf").set("page.dpi", 300).run()?;
//! println!("{} pages", report.output().and_then(|o| o.pages).unwrap_or(0));
//! for warning in &report.warnings {
//!     eprintln!("{warning}"); // warning missingFont (chapters/02.md:14): …
//! }
//!
//! let pdf: Vec<u8> = postext::pdf(std::fs::read("book.postext")?).bytes()?; // bytes in, bytes out
//! # Ok::<_, Box<dyn std::error::Error>>(())
//! ```
//!
//! The compatibility API drives the self-contained `postext` command line, the same
//! executable as `brew install drnachio/postext/postext`, `npx postext-cli`
//! or `pip install postext`: the layout is the Sandbox's, and the same book
//! breaks into the same pages. The executable of your system (185 to 230 MB,
//! too large for a crate) is downloaded on first use from the GitHub Release
//! of the crate's version, checked against the release's `SHA256SUMS` and
//! kept in the cache (see [`find_binary`]). Nothing is downloaded at build
//! time.
//!
//! | Environment variable | Effect |
//! | --- | --- |
//! | `POSTEXT_BIN` | Run this executable instead (Homebrew, Scoop, a local build); nothing is downloaded |
//! | `POSTEXT_CACHE_DIR` | Cache folder (default `~/.cache/postext`, `%LOCALAPPDATA%\postext\cache` on Windows) |
//! | `POSTEXT_RELEASE_URL` | Download from a mirror: a URL with `{version}` where the release's files are |
//!
//! # Commands
//!
//! Every command of the command line is a builder, made by a function of
//! the same name ([`pdf`], [`html`], [`epub`], [`image()`], [`images`],
//! [`docx`], [`idml`], [`pack`], [`unpack`], [`design`], [`info`],
//! [`check`], [`build`], [`import_docx`], [`import_idml`], [`join`]). Its options are
//! methods; [`Command::run`] runs it with `--json` and returns its report,
//! [`Command::bytes`] returns the file instead.
//!
//! A book is a path (a `.postext` file, a book folder, a Markdown file), a
//! list of Markdown files (the chapters, in order), or the bytes of a
//! `.postext` bundle. The commands that read a book take the book options:
//!
//! ```no_run
//! use serde_json::json;
//!
//! postext::pdf(["01.md", "02.md"])
//!     .out("notes.pdf")
//!     .name("Notes")                                   // --name
//!     .config_json(&json!({"page": {"sizePreset": "A5"}})) // --config (or .config("config.json"))
//!     .set("bodyText.fontSize.value", 11)              // --set, one per key
//!     .locale("es")                                    // --locale
//!     .chapters(1..=2)                                 // --chapters 1-2 (also 3, "1,3-5", [1, 3])
//!     .resources("img/")                               // --resources
//!     .fonts("fonts/")                                 // --fonts
//!     .font_dir("/Library/Fonts")                      // --font-dir
//!     .offline(true)                                   // --offline: never download fonts
//!     .design("novel.postext")                         // --design: a design file (a path or bytes), or another book
//!     .design_parts(["page", "text"])                  // --design-parts page,text
//!     .composition("auto")                             // --composition
//!     .run()?;
//! # Ok::<_, postext::Error>(())
//! ```
//!
//! # Errors
//!
//! A failed run is an [`Error`]: [`Error::Failed`] (exit code 1),
//! [`Error::Usage`] (a wrong option or value, exit code 2),
//! [`Error::ProblemsFound`] (`check` found an error, or `import_docx` could
//! not apply an edit, exit code 3; `allow_problems()` returns the report
//! instead), [`Error::BinaryNotFound`] (no executable for this system, a
//! failed download or checksum, a `POSTEXT_BIN` that is not a file). The
//! report and stderr of a failed run are in [`Error::report`] and
//! [`Failure::stderr`].
//!
//! # One executable, many runs
//!
//! A [`Postext`] client has the same methods with its own executable,
//! folder, environment and timeout. [`Postext::run_inherit`] runs any
//! command as typed, `build … --watch` included. Each call starts the
//! executable again.
//!
//! # Features
//!
//! - `bundled-fonts` enables nine offline faces from EB Garamond and Open Sans.
//! - `publication` enables HTML, EPUB and SVG. Add `raster` for image files,
//!   `course` for SCORM and `press-profiles` for the supplied CMYK profiles.
//! - `download` allows the compatibility client to fetch its executable.
//!
//! The first two features and `download` are enabled by default.

#![warn(missing_docs)]

pub use engine::{
    CancellationToken, Chapter, Document, Edit, Engine, EngineOptions, Error as EngineError, FontDescriptor, FontId,
    FontLibrary, OpenOptions, Position, Progress, ResourceProvider, Session, Snapshot, Stage, VisualDocument,
};
#[cfg(feature = "publication")]
pub use engine::{ExportOptions, Format, Manuscript, Metadata, Publication};
/// In-process document, layout, editing, drawing and publication APIs.
pub use postext_engine as engine;

mod args;
mod binary;
mod client;
mod command;
mod commands;
mod error;
mod font_cache;
#[cfg(feature = "music")]
pub mod music;
mod report;

use std::ffi::OsStr;
use std::fmt::Display;
use std::sync::OnceLock;

pub use args::{Book, Books, Chapters, STDOUT};
#[cfg(feature = "download")]
pub use binary::Download;
pub use binary::{
    ENV_BIN, ENV_CACHE, ENV_RELEASE_URL, FILES, RELEASE_URL, VERSION, cache_dir, cached_binary, find_binary,
    find_binary_version, is_musl, parse_sums, platform_file, platform_file_for,
};
pub use client::Postext;
pub use command::{Command, Kind, ReadsBook, TakesFonts, WritesFile};
pub use commands::kind;
pub use error::{Error, Failure, Result};
pub use font_cache::{CachedFamily, Cut, FontCache};
pub use report::{
    BookSummary, ChapterInfo, CheckReport, DesignReport, Diagnostic, FontInfo, FromReport, ImageReport,
    ImportDocxReport, ImportIdmlReport, InfoReport, JoinReport, Output, PageRef, Report, UnpackReport,
};

/// The client the functions at the crate's root use.
pub fn client() -> &'static Postext {
    static CLIENT: OnceLock<Postext> = OnceLock::new();
    CLIENT.get_or_init(Postext::new)
}

macro_rules! root {
    ($($(#[$m:meta])* $name:ident($arg:ident: $ty:ty) -> $kind:ident;)*) => {$(
        $(#[$m])*
        pub fn $name($arg: $ty) -> Command<'static, kind::$kind> {
            client().$name($arg)
        }
    )*};
}

root! {
    /// [`Postext::pdf`] with the default client.
    pdf(book: impl Into<Books>) -> Pdf;
    /// [`Postext::html`] with the default client.
    html(book: impl Into<Books>) -> Html;
    /// [`Postext::epub`] with the default client.
    epub(book: impl Into<Books>) -> Epub;
    /// [`Postext::cover`] with the default client.
    cover(book: impl Into<Books>) -> Cover;
    /// [`Postext::images`] with the default client.
    images(book: impl Into<Books>) -> Images;
    /// [`Postext::docx`] with the default client.
    docx(book: impl Into<Books>) -> Docx;
    /// [`Postext::pack`] with the default client.
    pack(book: impl Into<Books>) -> Pack;
    /// [`Postext::design`] with the default client.
    design(book: impl Into<Books>) -> Design;
    /// [`Postext::idml`] with the default client.
    idml(book: impl Into<Books>) -> Idml;
    /// [`Postext::info`] with the default client.
    info(book: impl Into<Books>) -> Info;
    /// [`Postext::check`] with the default client.
    check(book: impl Into<Books>) -> Check;
    /// [`Postext::build`] with the default client.
    build(book: impl Into<Books>) -> Build;
    /// [`Postext::import_docx`] with the default client.
    import_docx(docx: impl Into<Book>) -> ImportDocx;
    /// [`Postext::unpack`] with the default client.
    unpack(bundle: impl Into<Book>) -> Unpack;
    /// [`Postext::import_idml`] with the default client.
    import_idml(idml: impl Into<Book>) -> ImportIdml;
}

/// [`Postext::join`] with the default client.
pub fn join(book: impl AsRef<std::path::Path>, part: impl Into<Book>) -> Command<'static, kind::Join> {
    client().join(book, part)
}

/// [`Postext::image`] with the default client.
pub fn image(book: impl Into<Books>, page: impl Display) -> Command<'static, kind::Image> {
    client().image(book, page)
}

/// Run the executable with `args` as given, its output on the terminal
/// ([`Postext::run_inherit`] with the default client).
pub fn run_inherit<I, S>(args: I) -> Result<std::process::ExitStatus>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    client().run_inherit(args)
}
