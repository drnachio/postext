//! An opt-in sequence on one project. The caller can engrave each
//! version between compose and advance. No page trees cross the ABI.
use crate::commands::{bad, flag, view};
use postext_engine::{
    CancellationToken, Document, Engine, ExportOptions, Format, Publication, Result, Session, Snapshot,
    publication::HtmlVersion,
};
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) struct Series {
    engine: Engine,
    names: Vec<String>,
    previous: Vec<Snapshot>,
}

impl Series {
    pub(crate) fn start(engine: &Engine, book: &Document, list: &Value) -> Result<(Document, Self)> {
        let list = list.as_array().filter(|v| v.len() >= 2).ok_or_else(|| bad("htmlVersions"))?;
        let mut seen = BTreeSet::new();
        let declared = &book.config()["conditions"]["variants"];
        let mut names = Vec::new();
        for entry in list {
            let name = entry.as_str().ok_or_else(|| bad("htmlVersions"))?;
            if !seen.insert(name) || !declared[name].is_object() {
                return Err(bad("htmlVersions"));
            }
            names.push(name.to_owned());
        }
        let first = book.with_variant(&names[0])?;
        Ok((first, Self { engine: engine.clone(), names, previous: vec![] }))
    }

    pub(crate) fn advance(&mut self, current: &mut Session) -> Result<&str> {
        let name = self.names.get(self.previous.len() + 1).ok_or_else(|| bad("no more HTML versions"))?;
        let snapshot = view(current)?;
        // Drawings are indexed by score occurrence. A conditional block
        // can change the numbering as well as the actual notation.
        let book = current.document().with_variant(name)?.with_engravings(Vec::new());
        let next = self.engine.session(book)?;
        self.previous.push(snapshot.clone());
        *current = next;
        Ok(name)
    }

    pub(super) fn write(
        &self,
        session: &Session,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<Publication> {
        if self.previous.len() + 1 != self.names.len() {
            return Err(bad("compose every HTML version before export"));
        }
        let labels: Vec<_> = self.names.iter().map(|name| session.document().variant_label(name)).collect();
        let views = self.previous.iter().chain(std::iter::once(view(session)?));
        let versions: Vec<_> = self
            .names
            .iter()
            .zip(&labels)
            .zip(views)
            .map(|((name, label), view)| HtmlVersion { name, label, view })
            .collect();
        HtmlVersion::publish(&versions, None, format, options, cancel, |_| {})
    }
}

pub(super) fn decode(settings: &Value, options: &mut ExportOptions) -> Result<()> {
    for key in settings.as_object().ok_or_else(|| bad("html"))?.keys() {
        match key.as_str() {
            "sideBySide" => options.side_by_side = flag(settings, key, false)?,
            _ => return Err(bad(key)),
        }
    }
    Ok(())
}
