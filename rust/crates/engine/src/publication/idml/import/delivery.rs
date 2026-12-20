//! Select a member and its resources without giving the importer
//! implicit access to the filesystem or network.
use super::super::{Archive, Limits};
use super::{Assets, Book, CancellationToken, Document, FontFile, LinkSource, Options, Result, checkpoint, fonts};
use indexmap::IndexSet;
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// Additional resources supplied by the caller when importing a delivery.
/// Callbacks receive untrusted names and URIs. Interpret them only as
/// hints for looking up authorized resources.
#[derive(Clone, Copy, Default)]
pub struct Companions<'a> {
    /// Preferred pictures and a font catalogue. Font files compete with
    /// package faces only for families declared by the document.
    pub preferred: Assets<'a>,
    /// Last resort after the preferred catalogue and the delivery itself.
    pub fallback_links: Option<&'a dyn LinkSource>,
}

/// An editable conversion with a record of the package pictures used.
#[derive(Clone, Debug, PartialEq)]
pub struct PackageImport {
    /// Result, including the complete quality report and supplied bytes.
    pub book: Book,
    /// Names supplied by the package, in order of first use. Repeated
    /// references are counted only once. Embedded images are excluded.
    pub package_links: Vec<String>,
}

impl Archive<'_> {
    /// Convert one named document and its companion assets. A bare IDML
    /// uses the empty member name. Limits apply to the selected IDML.
    pub fn import_document(
        &self,
        member: &str,
        options: &Options,
        limits: Limits,
        cancel: &CancellationToken,
    ) -> Result<Book> {
        Ok(self.import_document_with(member, options, limits, Companions::default(), cancel)?.book)
    }

    /// Convert one selected document. Embedded images take precedence
    /// over caller overrides, then assets in the package and finally the
    /// optional fallback catalogue. No missing link is fetched implicitly.
    pub fn import_document_with(
        &self,
        member: &str,
        options: &Options,
        limits: Limits,
        companions: Companions<'_>,
        cancel: &CancellationToken,
    ) -> Result<PackageImport> {
        let doc = Document::read_with(&self.document_with(member, cancel)?, limits, cancel)?;
        let mut files = fonts::matching_catalogue(&doc, companions.preferred.fonts, limits, cancel)?;
        for name in self.fonts() {
            if let Some(data) = self.bytes_with(name, cancel)? {
                files.push(FontFile { name: name.clone(), bytes: Arc::from(data.as_ref()) });
            }
        }
        let used = RefCell::new(IndexSet::<String>::new());
        // A linked payload may have many references, including distinct
        // URI spellings. Share the allocation by resolved package path.
        let cache = RefCell::new(HashMap::<&str, Arc<[u8]>>::new());
        let links = |name: &str, uri: &str| -> Result<Option<Arc<[u8]>>> {
            checkpoint(cancel)?;
            if let Some(source) = companions.preferred.links {
                let supplied = source.get(name, uri)?;
                checkpoint(cancel)?;
                if supplied.is_some() {
                    return Ok(supplied);
                }
            }
            if let Some(path) = self.resolve_link(name, Some(uri), Some(member)) {
                let mut held = cache.borrow_mut();
                let data = if let Some(b) = held.get(path) {
                    Some(b.clone())
                } else if let Some(b) = self.bytes_with(path, cancel)? {
                    let shared: Arc<[u8]> = Arc::from(b.as_ref());
                    held.insert(path, shared.clone());
                    Some(shared)
                } else {
                    None
                };
                if data.is_some() {
                    used.borrow_mut().insert(name.to_owned());
                    return Ok(data);
                }
            }
            match companions.fallback_links {
                Some(source) => source.get(name, uri),
                None => Ok(None),
            }
        };
        let book = doc.import_with(options, Assets { links: Some(&links), fonts: &files }, cancel)?;
        checkpoint(cancel)?;
        Ok(PackageImport { book, package_links: used.into_inner().into_iter().collect() })
    }
}
