use super::{CancellationToken, Code, Error, Limits, Result, checkpoint};
use indexmap::IndexMap;
use postext_compress::{CompressError, ZipMember, zip_index};
use std::io::BufRead;

/// MIME type used in the first, uncompressed IDML member.
pub const MIMETYPE: &str = "application/vnd.adobe.indesign-idml-package";

pub(super) fn path(name: &str) -> Option<String> {
    if name.is_empty() || name.starts_with(['/', '\\']) || name.contains('\0') {
        return None;
    }
    let mut resolved = String::with_capacity(name.len());
    for part in name.split(['/', '\\']) {
        if matches!(part, "" | ".") {
            continue;
        }
        if part == ".." || (resolved.is_empty() && matches!(part.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z', b':', ..])) {
            return None;
        }
        if !resolved.is_empty() {
            resolved.push('/')
        }
        resolved.push_str(part);
    }
    (!resolved.is_empty()).then_some(resolved)
}

/// The directory of a single IDML package, independent of its XML model.
/// An entry is checked against its declared length and CRC when read.
pub struct Package<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) entries: IndexMap<String, ZipMember>,
    mime: Option<String>,
}

impl<'a> Package<'a> {
    /// Read the central directory and recognize a document without opening
    /// any XML. A re-zipped package may have no mimetype member.
    pub fn open(bytes: &'a [u8]) -> Result<Self> {
        Self::open_with(bytes, Limits::default(), &CancellationToken::new())
    }
    /// Validate the package under explicit admission limits.
    pub fn open_with(bytes: &'a [u8], limits: Limits, cancel: &CancellationToken) -> Result<Self> {
        let mut pkg = Self::directory(bytes, limits, cancel)?;
        if let Some(text) = pkg.text_with("mimetype", cancel)? {
            let value = text.trim();
            if !value.starts_with("application/vnd.adobe.indesign-idm") {
                return Err(Error::new(Code::NotIdml, "unexpected package media type").at("mimetype"));
            }
            pkg.mime = Some(value.to_owned());
        }
        if !pkg.entries.contains_key("designmap.xml") {
            return Err(Error::new(Code::NotIdml, "missing designmap.xml"));
        }
        Ok(pkg)
    }
    pub(super) fn directory(bytes: &'a [u8], limits: Limits, cancel: &CancellationToken) -> Result<Self> {
        checkpoint(cancel)?;
        if bytes.len() > limits.max_archive_bytes {
            return Err(Error::new(Code::TooLarge, "package input exceeds budget"));
        }
        if bytes.len() >= 22 && bytes.starts_with(&[6, 6, 0xed, 0xf5]) {
            return Err(Error::new(Code::Indd, "export the InDesign document as IDML before opening it"));
        }
        if !bytes.starts_with(b"PK") {
            return Err(Error::new(Code::NotZip, "expected an IDML ZIP archive"));
        }
        let members = zip_index(bytes, limits.max_total_bytes.max(1)).map_err(|e| match e {
            CompressError::OutputLimitExceeded => Error::new(Code::TooLarge, "expanded package exceeds budget"),
            _ => Error::new(Code::NotZip, "unreadable ZIP directory"),
        })?;
        if members.len() > limits.max_parts {
            return Err(Error::new(Code::TooManyParts, "too many package members"));
        }
        let mut entries = IndexMap::with_capacity(members.len());
        for member in members {
            checkpoint(cancel)?;
            let name =
                std::str::from_utf8(member.name()).map_err(|_| Error::new(Code::Malformed, "non-UTF-8 member name"))?;
            if member.size() > limits.max_part_bytes.min(limits.max_total_bytes) {
                return Err(Error::new(Code::TooLarge, "expanded member exceeds budget").at(name));
            }
            if name.ends_with(['/', '\\']) {
                continue;
            }
            // Ignore unaddressable entries. XML references to such paths
            // are rejected explicitly when resolving the design map.
            if let Some(key) = path(name) {
                if entries.contains_key(&key) {
                    return Err(Error::new(Code::Malformed, "ambiguous package member").at(&key));
                }
                entries.insert(key, member);
            }
        }
        Ok(Self { bytes, entries, mime: None })
    }
    /// Package entries in original order, after normalizing relative paths.
    pub fn names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
    /// Stored media type, if present.
    pub fn mimetype(&self) -> Option<&str> {
        self.mime.as_deref()
    }
    /// Test membership without inflating the named member.
    pub fn contains(&self, name: &str) -> bool {
        path(name).is_some_and(|key| self.entries.contains_key(&key))
    }
    /// Read a member in memory. An absent member returns None.
    pub fn bytes(&self, name: &str) -> Result<Option<Vec<u8>>> {
        self.bytes_with(name, &CancellationToken::new())
    }
    /// Read and verify a single member with cancellation between chunks.
    pub fn bytes_with(&self, name: &str, cancel: &CancellationToken) -> Result<Option<Vec<u8>>> {
        let mut left = usize::MAX;
        self.bytes_limited(name, cancel, usize::MAX, &mut left)
    }
    pub(super) fn bytes_limited(
        &self,
        name: &str,
        cancel: &CancellationToken,
        max_part: usize,
        left: &mut usize,
    ) -> Result<Option<Vec<u8>>> {
        checkpoint(cancel)?;
        let key = path(name).ok_or_else(|| Error::new(Code::UnsafePath, "path leaves the package").at(name))?;
        let Some(member) = self.entries.get(&key) else { return Ok(None) };
        if member.size() > max_part || member.size() > *left {
            return Err(Error::new(Code::TooLarge, "expanded bytes exceed read budget").at(&key));
        }
        *left -= member.size();
        let malformed = || Error::new(Code::Malformed, "invalid compressed data or checksum").at(&key);
        let mut reader = member.reader(self.bytes).map_err(|_| malformed())?;
        let mut data = Vec::new();
        loop {
            checkpoint(cancel)?;
            let buf = reader.fill_buf().map_err(|_| malformed())?;
            if buf.is_empty() {
                break;
            }
            let n = buf.len();
            data.try_reserve(n).map_err(|_| Error::new(Code::TooLarge, "cannot allocate member").at(&key))?;
            data.extend_from_slice(buf);
            reader.consume(n);
        }
        reader.finish().map_err(|_| malformed())?;
        Ok(Some(data))
    }
    /// Read a UTF-8 part, removing an initial byte order mark.
    pub fn text(&self, name: &str) -> Result<Option<String>> {
        self.text_with(name, &CancellationToken::new())
    }
    pub(super) fn text_with(&self, name: &str, cancel: &CancellationToken) -> Result<Option<String>> {
        let mut left = usize::MAX;
        self.text_limited(name, cancel, usize::MAX, &mut left)
    }
    pub(super) fn text_limited(
        &self,
        name: &str,
        cancel: &CancellationToken,
        max_part: usize,
        left: &mut usize,
    ) -> Result<Option<String>> {
        self.bytes_limited(name, cancel, max_part, left)?
            .map(|b| {
                let mut s = String::from_utf8(b).map_err(|_| Error::new(Code::Malformed, "invalid UTF-8").at(name))?;
                if s.starts_with('\u{feff}') {
                    s.drain(..3);
                }
                Ok(s)
            })
            .transpose()
    }
}
