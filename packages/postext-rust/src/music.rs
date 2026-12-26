//! Music engraved in the process. The engine leaves a room for each score
//! of a document ([`ScoreRequest`]) and this module draws its notes with
//! [Verovio](https://www.verovio.org), compiled to WebAssembly and run by an
//! interpreter: no browser, no JavaScript and no other process.
//!
//! ```no_run
//! # fn main() -> postext::engine::Result<()> {
//! # let document = postext::Document::markdown("```abc\nX:1\nK:C\nCDEF|\n```\n");
//! let mut session = postext::Engine::new().session(document)?;
//! let composed = postext::music::compose(&mut session, &postext::CancellationToken::new(), |_| {})?;
//! assert!(composed.failures.is_empty());
//! # Ok(()) }
//! ```
//!
//! Verovio is free software under the LGPL 3.0, in the crate
//! `postext-verovio`. [`Engraver::with_module`] runs another build of it.
mod flatten;
mod host;
mod path;
mod text;
mod times;

use host::{Toolkit, Verovio};
use postext_engine::{
    CancellationToken, EngravedSystem, Engraving, FontLibrary, Progress, Result, ScoreRequest, Session, Snapshot,
};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use text::Faces;

/// Height of a staff that Verovio draws at its own scale.
const STAFF: f64 = 72.;
/// Each thread has a memory of its own, of 128 MB.
const THREADS: usize = 4;

/// A score that stays a blank room.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    /// What was asked.
    pub request: ScoreRequest,
    /// Why there are no notes.
    pub reason: String,
}

/// A document composed with its music.
#[derive(Clone, Debug)]
pub struct Composition {
    /// The pages.
    pub snapshot: Snapshot,
    /// The scores without notes.
    pub failures: Vec<Failure>,
}

/// Draws scores. Starting one unpacks the whole module, so keep it.
pub struct Engraver {
    verovio: std::result::Result<Verovio, String>,
}

impl Default for Engraver {
    fn default() -> Self {
        Self::with_module(postext_verovio::MODULE)
    }
}

impl Engraver {
    /// The one that all the documents of the process share.
    pub fn shared() -> &'static Self {
        static SHARED: OnceLock<Engraver> = OnceLock::new();
        SHARED.get_or_init(Self::default)
    }

    /// An engraver with another build of Verovio, compressed with Brotli.
    /// It takes the place of the one included, so it needs the same imports
    /// and exports. The README of `postext-verovio` says how to make it.
    pub fn with_module(compressed: &[u8]) -> Self {
        Self { verovio: Verovio::new(compressed) }
    }

    /// Draws the scores, several at the same time, with their words in the
    /// faces of `fonts`. The results are in the order of the requests.
    pub fn engrave(
        &self,
        requests: &[ScoreRequest],
        fonts: &FontLibrary,
        cancel: &CancellationToken,
    ) -> Vec<std::result::Result<Engraving, String>> {
        let next = AtomicUsize::new(0);
        let done = Mutex::new(vec![None; requests.len()]);
        let work = || {
            let mut toolkit = None;
            while let Some((i, request)) =
                Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, requests.get(i)?)))
            {
                let result = if cancel.is_cancelled() {
                    Err("cancelled".into())
                } else {
                    self.draw(&mut toolkit, request, fonts)
                };
                done.lock().unwrap_or_else(PoisonError::into_inner)[i] = Some(result);
            }
        };
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let threads = cores.min(THREADS).min(requests.len());
        std::thread::scope(|scope| {
            for _ in 1..threads {
                scope.spawn(work);
            }
            work();
        });
        let done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
        done.into_iter().map(|result| result.unwrap_or_else(|| Err("not drawn".into()))).collect()
    }

    fn draw(
        &self,
        toolkit: &mut Option<Toolkit>,
        request: &ScoreRequest,
        fonts: &FontLibrary,
    ) -> std::result::Result<Engraving, String> {
        let mut verovio = match toolkit.take() {
            Some(toolkit) => toolkit,
            None => self.verovio.as_ref().map_err(Clone::clone)?.toolkit()?,
        };
        // A toolkit that stopped halfway is dropped with its memory.
        let systems = systems(&mut verovio, request, fonts).map_err(|e| e.to_string())?;
        let log = if systems.is_some() { String::new() } else { verovio.log().unwrap_or_default() };
        *toolkit = Some(verovio);
        let Some(systems) = systems else {
            let log = log.trim();
            return Err(if log.is_empty() {
                format!("the {} source did not load", request.format)
            } else {
                log.into()
            });
        };
        let (title, composer) = names(&request.format, &request.source);
        Ok(Engraving {
            format: request.format.clone(),
            source: request.source.clone(),
            width: request.width,
            staff_size: request.staff_size,
            systems,
            title,
            composer,
        })
    }
}

/// Composes a document and draws its scores until none is left. When a
/// score takes more or less room than was kept for it, others can come to
/// need another width.
pub fn compose(
    session: &mut Session,
    cancel: &CancellationToken,
    mut report: impl FnMut(Progress<'_>),
) -> Result<Composition> {
    let snapshot = session.compose_with(cancel, &mut report)?;
    engrave(session, snapshot, cancel, report)
}

/// Draws the scores that a composition of this session still waits for,
/// for instance after an edit, and composes it again if there are any.
pub fn engrave(
    session: &mut Session,
    mut snapshot: Snapshot,
    cancel: &CancellationToken,
    mut report: impl FnMut(Progress<'_>),
) -> Result<Composition> {
    let mut failures: Vec<Failure> = Vec::new();
    // Widths settle at once unless a score moves another one to a frame of
    // a different width, and that one moves it back.
    for _ in 0..8 {
        let mut requests = snapshot.score_requests();
        requests.retain(|r| !failures.iter().any(|f| f.request == *r));
        if requests.is_empty() {
            break;
        }
        let mut drawn = session.document().engravings().to_vec();
        let before = drawn.len();
        for (request, result) in requests.iter().zip(Engraver::shared().engrave(&requests, session.fonts(), cancel)) {
            match result {
                Ok(engraving) if !engraving.systems.is_empty() => drawn.push(engraving),
                Ok(_) => failures.push(Failure { request: request.clone(), reason: "the score has no notes".into() }),
                Err(reason) => failures.push(Failure { request: request.clone(), reason }),
            }
        }
        if drawn.len() == before {
            break;
        }
        session.engrave(drawn);
        snapshot = session.compose_with(cancel, &mut report)?;
    }
    Ok(Composition { snapshot, failures })
}

/// Settings for a page of one system as wide as the measure.
fn options(request: &ScoreRequest, margin: f64) -> String {
    let scale = STAFF / request.staff_size;
    let every = &*request.bar_numbers == "every";
    json!({
        "scale": 100,
        "pageWidth": (request.width * scale).round().max(100.) as i64,
        "pageMarginLeft": (margin * scale).round() as i64,
        "pageHeight": 100,
        "adjustPageHeight": true,
        "breaks": "auto",
        "header": "none",
        "footer": "none",
        "pageMarginTop": 0,
        "pageMarginBottom": 0,
        "pageMarginRight": 0,
        "spacingSystem": 0,
        "spacingLinear": 0.25 * request.spacing,
        "spacingNonLinear": 0.6,
        "mnumInterval": i32::from(every),
        // At the usual distance the words of a narrow measure touch.
        "lyricWordSpace": 2.5,
        "font": &*request.music_font,
        "svgViewBox": true,
        "svgRemoveXlink": true,
        "smuflTextFont": "none",
    })
    .to_string()
}

type Trapped<T> = std::result::Result<T, wasmi::Error>;

/// None when Verovio does not read the notation.
fn systems(verovio: &mut Toolkit, request: &ScoreRequest, fonts: &FontLibrary) -> Trapped<Option<Vec<EngravedSystem>>> {
    let family = &*request.text_font;
    let mut faces = Faces::new(fonts);
    verovio.set_options(&options(request, 0.))?;
    if !verovio.load(&request.source)? {
        return Ok(None);
    }
    let numbers = if &*request.bar_numbers == "none" { None } else { numbered_bars(&verovio.mei()?) };
    if let Some(mei) = &numbers
        && !verovio.load(mei)?
    {
        return Ok(None);
    }
    let mut drawn = pages(verovio, request, &mut faces)?;
    // A brace, a bracket or a bar number stands left of the staves. The
    // score is drawn again with room for it.
    let over: f64 = drawn.iter().map(|system| system.left(&mut faces, family)).fold(0., f64::min);
    if over < -0.5 {
        verovio.set_options(&options(request, (1. - over).ceil()))?;
        if !verovio.load(numbers.as_deref().unwrap_or(&request.source))? {
            return Ok(None);
        }
        drawn = pages(verovio, request, &mut faces)?;
    }
    let system = |s: flatten::System| EngravedSystem {
        width: request.width,
        height: s.height,
        svg: s.svg(request.width, family).into(),
    };
    Ok(Some(drawn.into_iter().map(system).collect()))
}

/// The score loaded, a system on each page.
fn pages(verovio: &mut Toolkit, request: &ScoreRequest, faces: &mut Faces<'_>) -> Trapped<Vec<flatten::System>> {
    let numbered = &*request.bar_numbers != "none";
    let mut out = Vec::new();
    for page in 1..=verovio.pages()? {
        if let Some(mut system) = flatten::read(&verovio.svg(page)?, request.width, numbered) {
            system.set(faces, &request.text_font);
            out.push(system);
        }
    }
    Ok(out)
}

/// ABC and Humdrum give bars without a number. This counts them in order,
/// or gives nothing if every bar has one.
fn numbered_bars(mei: &str) -> Option<String> {
    const OPEN: &str = "<measure";
    let mut out = String::with_capacity(mei.len() + 1024);
    let (mut rest, mut count) = (mei, 0);
    while let Some(at) = rest.find(OPEN) {
        let (before, tag) = rest.split_at(at + OPEN.len());
        out.push_str(before);
        rest = tag;
        let end = tag.find('>').unwrap_or(tag.len());
        let named = tag.starts_with(|c: char| c.is_alphanumeric() || c == '_');
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let has = tag[..end].match_indices("n=").any(|(i, _)| !tag[..i].ends_with(word));
        if !named && !has {
            count += 1;
            out.push_str(&format!(" n=\"{count}\""));
        }
    }
    out.push_str(rest);
    (count > 0).then_some(out)
}

/// Title and composer that the notation gives.
fn names(format: &str, source: &str) -> (Option<Arc<str>>, Option<Arc<str>>) {
    if format == "abc" {
        let field = |name: &str| {
            let mut lines = source.split('\n').filter_map(|line| line.strip_prefix(name)).map(str::trim);
            lines.find(|value| !value.is_empty()).map(Arc::from)
        };
        return (field("T:"), field("C:"));
    }
    let lower = source.to_ascii_lowercase();
    let element = |openings: &[&str]| {
        openings.iter().find_map(|opening| {
            let after = lower.find(opening)? + opening.len();
            if !source[after..].starts_with(['>', ' ', '\t', '\n']) {
                return None;
            }
            let (_, text) = source[after..].split_once('>')?;
            let text = text.split_once('<')?.0.trim();
            (!text.is_empty()).then(|| Arc::from(text))
        })
    };
    (
        element(&["<work-title", "<movement-title", "<title"]),
        element(&["<creator type=\"composer\"", "<persname role=\"composer\"", "<composer"]),
    )
}
