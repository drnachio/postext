//! Another place of the document in its longer book: what its other chapters
//! count, list and name. Only what this one prints of it is set again.
use crate::{
    BlockKind, BookContext, BookStart, CancellationToken, Document, Progress, Result, Session, Snapshot, Stage,
    layout::{Revision, compose_reusing},
    runtime::Job,
};
use std::{collections::BTreeSet, sync::Arc};

/// Whether the text prints the same with what the book gives in `now`.
fn reads_alike(old: &Snapshot, now: Option<&BookContext>) -> bool {
    let Some(book) = old.book.as_deref() else { return false };
    let none = BookContext::default();
    let (was, now) = (old.document().context().map_or(&none, AsRef::as_ref), now.unwrap_or(&none));
    let blocks = || old.chapters.iter().flat_map(|c| c.parsed.blocks());
    let mut asked = BTreeSet::new();
    let (mut titles, mut figures) = (false, false);
    for b in blocks() {
        let BlockKind::Directive(name) = &b.kind else { continue };
        asked.insert(name.as_ref());
        if name.as_ref() == "toc" {
            let of = b.attrs.contains_key("of");
            titles |= !of || b.attrs.contains_key("keep");
            figures |= of;
        }
    }
    let glossary = was.glossary == now.glossary
        || !old.chapters.iter().any(|c| c.parsed.glossary_uses)
            && !asked.contains("terms")
            && !asked.contains("glossary");
    #[cfg(feature = "csl")]
    let citations = match (was.cited(), now.cited()) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            let closes = b.last && !b.placed;
            let named = old.styles().settings["citations"]["hyphenateNames"] == false;
            Arc::ptr_eq(&a, &b) || book.outline.citation_pages.is_none() && !closes && !named
        }
        _ => false,
    };
    #[cfg(not(feature = "csl"))]
    let citations = {
        let _ = book;
        true
    };
    if !glossary || !citations {
        return false;
    }
    let (was, now) = match (&was.outline, &now.outline) {
        (None, None) => return true,
        (Some(a), Some(b)) => (a, b),
        _ => return false,
    };
    let marks = asked.contains("index") || asked.contains("glossary");
    if titles && was.heads != now.heads
        || figures && was.figures != now.figures
        || marks && was.marks != now.marks
        || asked.contains("solutions") && was.solved != now.solved
    {
        return false;
    }
    let moved = was.targets.iter().filter(|(key, named)| now.targets.get(*key) != Some(named)).map(|(key, _)| key);
    let moved: Vec<_> = moved.chain(now.targets.keys().filter(|key| !was.targets.contains_key(*key))).collect();
    if moved.is_empty() {
        return true;
    }
    let mut texts = old.document().chapters().map(|c| c.source.text().to_string());
    let words = || old.document().resources().iter().map(|r| r.metadata().to_string());
    let named = |text: String| moved.iter().any(|key| text.contains(&***key));
    !texts.any(named) && !words().any(named)
}

impl Session {
    /// Put the document in another place of its longer book, without opening
    /// it again: where it starts, and what the book gives to it. Tells also
    /// whether anything was composed. Without that, the new snapshot has the
    /// same pages as the last one.
    pub fn place_in_book(
        &mut self,
        start: Option<&BookStart>,
        context: Option<BookContext>,
    ) -> Result<(Snapshot, bool)> {
        self.place_in_book_with(start, context, &CancellationToken::new(), |_| {})
    }

    /// The same with cancellation and progress. After a failure the session
    /// keeps the place that it had.
    pub fn place_in_book_with(
        &mut self,
        start: Option<&BookStart>,
        context: Option<BookContext>,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<(Snapshot, bool)> {
        cancel.check()?;
        let mut job = Job { cancel, report: &mut report, pass: 0 };
        let old = self.current.clone();
        let doc = self.document.placed(start, context);
        if let Some(view) = old.as_ref().filter(|_| doc.revision() == self.document.revision()) {
            return Ok((view.clone(), false));
        }
        let moved = doc.start() != self.document.start();
        let alike = |old: &&Snapshot| !moved && reads_alike(old, doc.context().map(AsRef::as_ref));
        let (snapshot, composed) = if let Some(old) = old.as_ref().filter(alike) {
            (Snapshot { document: doc.clone(), ..old.clone() }, false)
        } else {
            let kept = (self.styles.clone(), self.scopes.clone());
            if moved {
                self.styles = Arc::new((*self.styles).clone().starting(doc.start().unwrap_or_default().into()));
                self.scopes = self.scopes.starting(&self.styles.start);
            }
            let result = self.or_as_before(|session| session.recompose(&doc, old.as_ref(), &mut job));
            if result.is_err() {
                (self.styles, self.scopes) = kept;
            }
            (result?, true)
        };
        self.document = doc;
        self.current = Some(snapshot.clone());
        Ok((snapshot, composed))
    }

    fn recompose(&mut self, doc: &Document, old: Option<&Snapshot>, job: &mut Job<'_>) -> Result<Snapshot> {
        job.send(Stage::Parse, 0, None)?;
        // No chapter has another text.
        let revision = old.map(|previous| Revision { previous, changed: usize::MAX, parsed: None, seed: None });
        let result = compose_reusing(self, doc, revision, job)?;
        job.send(Stage::Complete, result.page_count(), Some(result.page_count()))?;
        Ok(result)
    }
}
