//! Persistent application resources, document sessions and job control.
use crate::{
    Composer, Diagnostic, Document, Error, FontDescriptor, FontId, FontLibrary, Languages, OpenOptions, Parser,
    ResourceProvider, Result, Snapshot, Styles, layout, vdt::Page,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// A cooperative cancellation request that can be shared across threads.
/// A cancelled token stays cancelled. Use a fresh token for a new job.
#[derive(Clone, Debug, Default)]
pub struct CancellationToken(Arc<AtomicBool>);
impl CancellationToken {
    /// A pending request.
    pub fn new() -> Self {
        Self::default()
    }
    /// Request termination at the next checkpoint.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release)
    }
    /// Test the request without changing its state.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    pub(crate) fn check(&self) -> Result<()> {
        if self.is_cancelled() { Err(Error::Cancelled) } else { Ok(()) }
    }
}

/// A stage of an in-process job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stage {
    /// Resolving project resources.
    Resources,
    /// Parsing the selected chapters.
    Parse,
    /// Computing line decisions.
    Measure,
    /// Constructing pages.
    Paginate,
    /// A page of the current pass is available. Independent template
    /// sheets can be delivered during measurement, before [Stage::Paginate].
    Page,
    /// Resolving page-dependent text.
    References,
    /// Checking a physical page for production problems.
    Preflight,
    /// Exporting a retained result.
    Export,
    /// Ready to commit. Cancellation here still preserves the old revision.
    Complete,
}

/// An observation during a synchronous call. The page, when present, is
/// borrowed for the callback and can be cloned for a provisional preview.
/// A later pass may replace it before the operation commits.
#[derive(Clone, Copy, Debug)]
pub struct Progress<'a> {
    /// Current unit of work.
    pub stage: Stage,
    /// Pass number, starting at one for page composition.
    pub pass: usize,
    /// Units finished in this stage.
    pub completed: usize,
    /// Total units in this stage. Early [Stage::Page] events have no
    /// total until pagination determines the number of physical pages.
    pub total: Option<usize>,
    /// Provisional page for a page event.
    pub page: Option<&'a Page>,
}

pub(crate) struct Job<'a> {
    pub cancel: &'a CancellationToken,
    pub report: &'a mut dyn FnMut(Progress<'_>),
    pub pass: usize,
}
impl Job<'_> {
    pub fn send(&mut self, stage: Stage, completed: usize, total: Option<usize>) -> Result<()> {
        self.cancel.check()?;
        (self.report)(Progress { stage, completed, total, pass: self.pass, page: None });
        self.cancel.check()
    }
    pub fn page(&mut self, page: &Page, total: Option<usize>) -> Result<()> {
        self.cancel.check()?;
        (self.report)(Progress {
            stage: Stage::Page,
            completed: page.index + 1,
            total,
            pass: self.pass,
            page: Some(page),
        });
        self.cancel.check()
    }
}

/// Work limits and resource policy for a session.
#[derive(Clone, Debug)]
pub struct EngineOptions {
    /// Maximum number of physical pages per job.
    pub max_pages: usize,
    /// Maximum number of page-dependent layout passes.
    pub max_passes: usize,
    /// Fail when a required family or glyph is absent.
    pub strict_fonts: bool,
    /// Accept fonts declared inside the project.
    pub project_fonts: bool,
    /// How many threads set the paragraphs of a long book. The pages are
    /// always the same. Zero, the default, follows [`crate::set_worker_limit`],
    /// which the exports follow too.
    pub threads: usize,
}
impl EngineOptions {
    pub(crate) fn workers(&self) -> usize {
        match self.threads {
            0 => crate::parallel::workers(),
            n => n,
        }
    }
}
impl Default for EngineOptions {
    fn default() -> Self {
        Self { max_pages: 100_000, max_passes: 8, strict_fonts: false, project_fonts: true, threads: 0 }
    }
}

/// How a fixed-layout story may create additional receiving sheets.
///
/// A generation may contain several receivers or a two-page spread.
/// [EngineOptions::max_pages] always bounds the total physical output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContinuationPolicy {
    /// Apply the publication rule shared with the 1.x coordinator.
    /// After 16 transfers a receiver fits the unread tail locally
    /// and reports any remaining overflow.
    #[default]
    Publication,
    /// Continue until every story fits or the physical budget is reached.
    /// Intended for long-chain measurements. This changes pagination.
    UntilPageLimit,
}
impl ContinuationPolicy {
    pub(crate) fn limit(self) -> usize {
        match self {
            Self::Publication => 16,
            Self::UntilPageLimit => usize::MAX,
        }
    }
}

/// Shared application state. Clones reuse immutable data. No runtime, OS
/// font service, window or temporary directory is opened by this object.
#[derive(Clone, Default)]
pub struct Engine {
    fonts: FontLibrary,
    languages: Languages,
    options: EngineOptions,
    continuations: ContinuationPolicy,
}
impl Engine {
    /// An engine without implicit host resources.
    pub fn new() -> Self {
        Self::default()
    }
    /// Create an engine bound to an existing set of faces.
    pub fn with_fonts(fonts: FontLibrary) -> Self {
        Self { fonts, ..Self::new() }
    }
    /// Policies used for future sessions.
    pub fn options(&self) -> &EngineOptions {
        &self.options
    }
    /// Change the defaults for future sessions only.
    pub fn options_mut(&mut self) -> &mut EngineOptions {
        &mut self.options
    }
    /// Continuation policy for future sessions.
    pub fn continuation_policy(&self) -> ContinuationPolicy {
        self.continuations
    }
    /// Choose a policy for new sessions. Existing sessions keep their own policy.
    pub fn set_continuation_policy(&mut self, policy: ContinuationPolicy) {
        self.continuations = policy;
    }
    /// Application-level faces available to new sessions.
    pub fn fonts(&self) -> &FontLibrary {
        &self.fonts
    }
    /// Choose the static face matching policy for future sessions.
    /// Existing sessions retain their policy and cached shaping results.
    pub fn set_font_matching(&mut self, policy: crate::FontMatching) {
        self.fonts.set_matching(policy);
    }
    /// Choose the set of eligible families for future sessions.
    pub fn set_font_fallback(&mut self, policy: crate::FontFallback) {
        self.fonts.set_fallback(policy);
    }
    /// Add families missing from the host's collection for future
    /// sessions. A host-provided family stays together even if one of
    /// the fallback faces has a closer weight.
    pub fn add_font_fallbacks(&mut self, fonts: &FontLibrary) {
        self.fonts.add_fallbacks(fonts);
    }
    /// Add a reusable face.
    pub fn register_font(
        &mut self,
        descriptor: impl Into<FontDescriptor>,
        input: impl Into<Arc<[u8]>>,
    ) -> Result<FontId> {
        self.fonts.register(descriptor, input)
    }
    /// Attach dictionaries or load them ahead of time.
    pub fn languages(&mut self) -> &mut Languages {
        &mut self.languages
    }
    /// Open UTF-8 Markdown or a .postext archive directly from memory.
    pub fn open(&self, bytes: impl Into<Arc<[u8]>>) -> Result<Document> {
        let bytes = bytes.into();
        if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
            OpenOptions::default().open(bytes)
        } else {
            Ok(Document::markdown(
                std::str::from_utf8(&bytes).map_err(|_| Error::Manifest("Markdown must be UTF-8".into()))?,
            ))
        }
    }
    /// Read a project via the caller's virtual file provider.
    pub fn open_project(&self, provider: Arc<dyn ResourceProvider>, options: &OpenOptions) -> Result<Document> {
        options.from_provider(provider)
    }
    /// Start a session. Project fonts are scoped to this publication.
    pub fn session(&self, document: Document) -> Result<Session> {
        self.session_with(document, &CancellationToken::new(), |_| {})
    }
    /// The same after another document of this engine: the words that it
    /// measured and its resolved styles serve again where the faces and the
    /// settings are the same. The result does not depend on them.
    pub fn session_after(&self, document: Document, last: Option<Workbench>) -> Result<Session> {
        let Some(Workbench { document: old, composer, scopes }) = last else { return self.session(document) };
        let same = document.settle_as(&old);
        let mut session = self.session(document)?;
        if same {
            session.scopes = scopes.starting(&session.styles.start);
        }
        session.composer.take_over(composer);
        Ok(session)
    }
    /// Resolve an edition and its private fonts with cooperative
    /// cancellation. The callback never runs under a resource cache lock.
    pub fn session_with(
        &self,
        document: Document,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<Session> {
        let mut job = Job { cancel, report: &mut report, pass: 0 };
        let count = if self.options.project_fonts { document.fonts().len() } else { 0 };
        job.send(Stage::Resources, 0, Some(count))?;
        let styles = document.resolved_styles()?;
        if self.options.max_pages == 0
            || self.options.max_pages > u32::MAX as usize
            || !(1..=128).contains(&self.options.max_passes)
        {
            return Err(Error::Configuration("invalid composition budgets".into()));
        }
        let mut diagnostics = Vec::new();
        diagnostics.extend(
            document
                .unknown_config_keys()
                .iter()
                .map(|issue| Diagnostic::warning("unknownConfigKey", issue.to_string())),
        );
        if let Some(issue) = styles.footnote_placement_issue() {
            diagnostics.push(Diagnostic::warning(
                issue.kind,
                format!("{} cannot use '{}' in horizontal writing. Using '{}'.", issue.path, issue.value, issue.used),
            ));
        }
        for issue in styles.callout_issues() {
            let path = &issue.path;
            let name = &issue.value;
            let message = if issue.kind == "calloutStyleExtendsCycle" {
                format!("{path} forms a cycle through {name}")
            } else if let Some(suggestion) = &issue.suggestion {
                format!("{path} names an unknown parent '{name}'. Did you mean '{suggestion}'?")
            } else {
                format!("{path} names an unknown parent '{name}'")
            };
            diagnostics.push(Diagnostic::warning(issue.kind, message));
        }
        if let Some(asked) = styles.hyphenation_fallback() {
            let text = format!("no hyphenation rules for {asked}: words are divided as in English");
            diagnostics
                .push(Diagnostic::warning("hyphenationFallback", text).with("locale", asked).with("used", "en-us"));
        }
        let mut fonts = if count == 0 {
            self.fonts.clone()
        } else {
            // Keep each private family together, even across missing weights.
            let mut project = document.resolve_fonts(self.options.strict_fonts, &mut diagnostics, |n| {
                job.send(Stage::Resources, n, Some(count))
            })?;
            project.add_fallbacks(&self.fonts);
            project
        };
        fonts.declare(document.config(), &mut diagnostics);
        fonts.add_variations(&styles.settings);
        fonts.set_dpi(styles.page.dpi);
        fonts.set_fallback(self.fonts.fallback());
        fonts.set_matching(self.fonts.matching());
        fonts.symbols = styles.settings["symbolFont"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(Into::into);
        Ok(Session {
            document,
            styles,
            options: self.options.clone(),
            continuations: self.continuations,
            initial: diagnostics.into(),
            parser: Parser::new(),
            composer: Composer::with_languages(fonts, self.languages.clone()),
            scopes: Default::default(),
            current: None,
        })
    }
    /// Compose one publication directly. Keep a session for interactive work.
    pub fn compose(&self, document: &Document) -> Result<Snapshot> {
        self.session(document.clone())?.compose()
    }
    /// Compose with cancellation and progress notifications.
    pub fn compose_with(
        &self,
        document: &Document,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<Snapshot> {
        let mut session = self.session_with(document.clone(), cancel, &mut report)?;
        session.compose_ready(&mut Job { cancel, report: &mut report, pass: 0 })
    }
}

/// Recompose another declared version on demand, with the original
/// budgets and user dictionaries. Only an all-conditions manuscript
/// needs to retain these inputs. The snapshot already owns the faces.
#[cfg(feature = "publication")]
pub(crate) struct VersionSettings {
    languages: Languages,
    options: EngineOptions,
    continuations: ContinuationPolicy,
}

#[cfg(feature = "publication")]
impl std::fmt::Debug for VersionSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VersionSettings").field("options", &self.options).finish_non_exhaustive()
    }
}

#[cfg(feature = "publication")]
impl VersionSettings {
    pub(crate) fn retain(session: &Session, doc: &Document) -> Option<Arc<Self>> {
        crate::markup::versions::plain(doc.config()).then(|| {
            Arc::new(Self {
                languages: session.composer.dictionaries().clone(),
                options: session.options.clone(),
                continuations: session.continuations,
            })
        })
    }

    pub(crate) fn compose(&self, source: &Snapshot, name: &str, cancel: &CancellationToken) -> Result<Snapshot> {
        cancel.check()?;
        let document = source.document().with_variant(name)?;
        let engine = Engine {
            fonts: source.fonts().clone(),
            languages: self.languages.clone(),
            // Project faces have already been resolved into this font library.
            options: EngineOptions { project_fonts: false, ..self.options.clone() },
            continuations: self.continuations,
        };
        engine.compose_with(&document, cancel, |_| {})
    }
}

/// What a closed session leaves for the next document of its engine. See
/// [Engine::session_after].
pub struct Workbench {
    document: Document,
    composer: Composer,
    scopes: layout::ScopeCache,
}

/// The mutable, exclusive work context of one editor or background job.
/// Published snapshots never borrow buffers from a session.
pub struct Session {
    pub(crate) document: Document,
    pub(crate) styles: Arc<Styles>,
    pub(crate) options: EngineOptions,
    pub(crate) continuations: ContinuationPolicy,
    pub(crate) initial: Arc<[Diagnostic]>,
    pub(crate) parser: Parser,
    pub(crate) composer: Composer,
    pub(crate) scopes: layout::ScopeCache,
    pub(crate) current: Option<Snapshot>,
}
impl Session {
    /// Close the document and keep the measures of its words.
    pub fn into_workbench(self) -> Workbench {
        Workbench { document: self.document, composer: self.composer, scopes: self.scopes }
    }
    /// Source of the last committed revision.
    pub fn document(&self) -> &Document {
        &self.document
    }
    /// Effective faces in this session, including successfully decoded
    /// project fonts, in the order used by its snapshots.
    pub fn fonts(&self) -> &FontLibrary {
        self.composer.fonts()
    }
    /// Frozen styles of this document.
    pub fn styles(&self) -> &Styles {
        &self.styles
    }
    /// Use these drawings for the music scores from the next composition
    /// on. The result composed without them is dropped.
    pub fn engrave(&mut self, engravings: impl Into<Arc<[crate::Engraving]>>) {
        self.document = self.document.with_engravings(engravings);
        self.current = None;
    }
    /// Most recent committed result.
    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.current.as_ref()
    }
    /// Compose all chapters synchronously.
    pub fn compose(&mut self) -> Result<Snapshot> {
        self.compose_with(&CancellationToken::new(), |_| {})
    }
    /// Recompute all chapters. The commit is atomic even when the caller
    /// cancels inside the progress callback.
    pub fn compose_with(
        &mut self,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<Snapshot> {
        let mut job = Job { cancel, report: &mut report, pass: 0 };
        let count = if self.options.project_fonts { self.document.fonts().len() } else { 0 };
        job.send(Stage::Resources, count, Some(count))?;
        self.compose_ready(&mut job)
    }
    fn compose_ready(&mut self, job: &mut Job<'_>) -> Result<Snapshot> {
        let document = self.document.clone();
        let result = self.or_as_before(|session| {
            let result = layout::compose(session, &document, job)?;
            job.send(Stage::Complete, result.page_count(), Some(result.page_count()))?;
            Ok(result)
        })?;
        self.current = Some(result.clone());
        Ok(result)
    }
    /// Work for a revision that can fail or be cancelled. The names that are
    /// not divided are then those of the revision that stays, as the lines
    /// kept from it were set with them.
    pub(crate) fn or_as_before<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        #[cfg(feature = "csl")]
        let names = self.composer.name_words();
        let done = work(self);
        #[cfg(feature = "csl")]
        if done.is_err() {
            self.composer.keep_name_words(names);
        }
        done
    }
}

impl Document {
    /// Share the edition-scoped cache with logical publishers. Never
    /// retain a partially loaded library after cancellation or failure.
    pub(crate) fn resolve_fonts(
        &self,
        strict: bool,
        diagnostics: &mut Vec<Diagnostic>,
        mut progress: impl FnMut(usize) -> Result<()>,
    ) -> Result<FontLibrary> {
        let cache = self.cached_fonts();
        if let Some(known) = cache.get() {
            progress(self.fonts().len())?;
            return Ok(known.clone());
        }
        let mut fonts = FontLibrary::new();
        let start = diagnostics.len();
        for (index, entry) in self.fonts().iter().enumerate() {
            let mut descriptor = FontDescriptor::new(entry.family.clone()).style(entry.weight, entry.italic);
            descriptor.redistributable = entry.redistributable;
            if let Err(e) = self.file(&entry.file).and_then(|bytes| fonts.register(descriptor, bytes)) {
                if strict {
                    return Err(e);
                }
                diagnostics.push(Diagnostic::warning("font-resource", format!("{}: {e}", entry.file)));
            }
            progress(index + 1)?;
        }
        Ok(if diagnostics.len() == start { cache.get_or_init(|| fonts).clone() } else { fonts })
    }
}
