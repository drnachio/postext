//! Resolve the optional printer's delivery ZIP without extracting a folder.
use super::{CancellationToken, Code, Error, Limits, Package, Result, checkpoint};
use indexmap::IndexMap;
use std::{borrow::Cow, cmp::Reverse, sync::OnceLock};
use unicode_normalization::UnicodeNormalization;

fn decoded(s: &str) -> String {
    let utf8 = crate::project::decode_url(s, true);
    utf8.as_deref().unwrap_or(s).nfc().collect::<String>().to_lowercase()
}
/// Basename key for a placed file. URI escapes, composed Unicode and
/// platform path separators are accepted. Never use a key as a file path.
pub fn link_key(path: &str) -> String {
    decoded(path.rsplit(['/', '\\']).next().unwrap_or_default())
}
fn folders(s: &str) -> impl Iterator<Item = &str> {
    s.rsplit(['/', '\\']).filter(|p| !p.is_empty()).skip(1)
}
fn depth(s: &str) -> usize {
    s.bytes().filter(|&b| b == b'/').count()
}
fn junk(path: &str) -> bool {
    path.starts_with("__MACOSX/")
        || path.split('/').any(|p| p.starts_with("._"))
        || path.rsplit('/').next() == Some(".DS_Store")
}
fn font(path: &str) -> bool {
    let basename = path.rsplit('/').next().unwrap_or_default();
    if let Some((_, ext)) = basename.rsplit_once('.') {
        if matches!(
            ext,
            "otf"
                | "ttf"
                | "woff"
                | "woff2"
                | "ttc"
                | "otc"
                | "dfont"
                | "pfb"
                | "pfm"
                | "pfa"
                | "afm"
                | "lwfn"
                | "suit"
                | "fon"
                | "fnt"
        ) {
            return true;
        }
        if (1..=5).contains(&ext.len()) && ext.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return false;
        }
    }
    folders(path).any(|p| matches!(p, "document fonts" | "fonts"))
}

/// A borrowed, in-memory Adobe delivery, either an IDML itself or a
/// folder ZIP with one or more IDMLs, INDD files, fonts and linked art.
/// The index never opens an external URI. Extracted members below 64 MiB
/// stay in this archive until drop. Use [Limits] to cap the total size.
pub struct Archive<'a> {
    package: Package<'a>,
    documents: Vec<String>,
    indd: Vec<String>,
    fonts: Vec<String>,
    links: IndexMap<String, Vec<usize>>,
    cache: Vec<OnceLock<Vec<u8>>>,
}
impl<'a> Archive<'a> {
    /// Index with the same default expansion budgets as [Package].
    pub fn open(input: &'a [u8]) -> Result<Self> {
        Self::open_with(input, Limits::default(), &CancellationToken::new())
    }
    /// Index a delivery. A valid ZIP without documents is a useful resource
    /// catalog too. A native INDD by itself cannot be read as XML.
    pub fn open_with(input: &'a [u8], limits: Limits, cancel: &CancellationToken) -> Result<Self> {
        checkpoint(cancel)?;
        if input.starts_with(&[6, 6, 0xed, 0xf5]) {
            return Err(Error::new(Code::Indd, "export the InDesign document as IDML before opening it"));
        }
        let mut package = Package::directory(input, limits, cancel)?;
        package.entries.retain(|p, _| !junk(p));
        let (mut documents, mut indd, mut fonts) = (Vec::new(), Vec::new(), Vec::new());
        let mut links = IndexMap::<String, Vec<usize>>::new();
        for (i, p) in package.names().enumerate() {
            checkpoint(cancel)?;
            let folded = p.to_ascii_lowercase();
            if folded.ends_with(".idml") {
                documents.push(p.to_owned());
            } else if folded.ends_with(".indd") {
                indd.push(p.to_owned());
            } else {
                if font(&folded) {
                    fonts.push(p.to_owned());
                }
                links.entry(link_key(p)).or_default().push(i);
            }
        }
        if package.contains("designmap.xml") {
            documents = vec![String::new()];
        }
        for list in [&mut documents, &mut indd, &mut fonts] {
            list.sort_by_cached_key(|s| (depth(s), s.to_lowercase(), s.clone()));
        }
        let cache = std::iter::repeat_with(OnceLock::new).take(package.entries.len()).collect();
        Ok(Self { package, documents, indd, fonts, links, cache })
    }
    /// Normalized member names in central-directory order, excluding junk.
    pub fn files(&self) -> impl ExactSizeIterator<Item = &str> {
        self.package.names()
    }
    /// Selectable IDMLs in order of increasing depth. The empty string
    /// addresses the original input when it is itself a document.
    pub fn documents(&self) -> &[String] {
        &self.documents
    }
    /// Discovered native InDesign documents, requiring separate conversion.
    pub fn indd(&self) -> &[String] {
        &self.indd
    }
    /// Candidate files by extension or font directory, including old formats.
    pub fn fonts(&self) -> &[String] {
        &self.fonts
    }
    /// Uncompressed size from the directory, without reading member data.
    pub fn size(&self, path: &str) -> Option<usize> {
        if path.is_empty() { Some(self.package.bytes.len()) } else { self.package.entries.get(path).map(|m| m.size()) }
    }
    /// Read and verify a member by its exact indexed name.
    pub fn bytes(&self, path: &str) -> Result<Option<Cow<'_, [u8]>>> {
        self.bytes_with(path, &CancellationToken::new())
    }
    /// Read in chunks with cancellation. Cancelled or corrupt reads do
    /// not install partial results. A warm read borrows the same bytes.
    pub fn bytes_with(&self, path: &str, cancel: &CancellationToken) -> Result<Option<Cow<'_, [u8]>>> {
        checkpoint(cancel)?;
        if path.is_empty() {
            return Ok(Some(Cow::Borrowed(self.package.bytes)));
        }
        let Some(i) = self.package.entries.get_index_of(path) else { return Ok(None) };
        let slot = &self.cache[i];
        if let Some(data) = slot.get() {
            return Ok(Some(Cow::Borrowed(data)));
        }
        let Some(data) = self.package.bytes_with(path, cancel)? else { return Ok(None) };
        if data.len() >= 64 << 20 {
            return Ok(Some(Cow::Owned(data)));
        }
        Ok(Some(Cow::Borrowed(slot.get_or_init(|| data))))
    }
    /// Read a selected IDML. Use [super::Document::read] for the XML model.
    pub fn document(&self, path: &str) -> Result<Cow<'_, [u8]>> {
        self.document_with(path, &CancellationToken::new())
    }
    /// Read a listed IDML with cancellation.
    pub fn document_with(&self, path: &str, cancel: &CancellationToken) -> Result<Cow<'_, [u8]>> {
        checkpoint(cancel)?;
        if self.documents.iter().any(|d| d == path)
            && let Some(data) = self.bytes_with(path, cancel)?
        {
            return Ok(data);
        }
        Err(Error::new(Code::MissingPart, "no such IDML document in this archive").at(path))
    }
    /// Match by basename, then by the longest common trailing sequence
    /// of folders, the selected document's directory, depth and stable
    /// folded path. A URI is a hint only and never triggers external I/O.
    pub fn resolve_link(&self, name: &str, uri: Option<&str>, document: Option<&str>) -> Option<&str> {
        let indices = self.links.get(&link_key(name)).or_else(|| self.links.get(&link_key(uri?)))?;
        let path = |i: usize| self.package.entries.get_index(i).map(|(p, _)| p.as_str());
        if indices.len() == 1 {
            return path(indices[0]);
        }
        let uri = uri.unwrap_or_default();
        let wanted =
            decoded(if uri.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:")) { &uri[5..] } else { uri });
        let home = document.and_then(|s| s.rfind('/').map(|i| &s[..=i])).unwrap_or("");
        indices.iter().filter_map(|&i| path(i)).min_by_key(|&p| {
            let decoded = decoded(p);
            let common = folders(&decoded).zip(folders(&wanted)).take_while(|(a, b)| a == b).count();
            (Reverse(common), !p.starts_with(home), depth(p), p.to_lowercase(), p)
        })
    }
    /// Resolve a placed file and read its verified contents if supplied.
    pub fn link_bytes(&self, name: &str, uri: Option<&str>, document: Option<&str>) -> Result<Option<Cow<'_, [u8]>>> {
        match self.resolve_link(name, uri, document) {
            Some(p) => self.bytes(p),
            None => Ok(None),
        }
    }
}
