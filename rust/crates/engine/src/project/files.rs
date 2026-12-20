use super::Limits;
use crate::{Error, Result};
use postext_compress::{CompressError, ZipEntryInput, ZipMember, zip, zip_index};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// Read immutable files under a virtual project root. Implementations must
/// confine any filesystem access (including symlinks) to their chosen root.
/// Only validated relative paths are passed to this trait. No network request
/// or process is made by the engine. Supply a new provider to reload changes.
pub trait ResourceProvider: Send + Sync {
    /// Resolve a path such as `fonts/Book.ttf` into shared, immutable bytes.
    fn read(&self, path: &str) -> Result<Arc<[u8]>>;

    /// All regular files, including unselected locales and unknown attachments.
    /// Required only to serialize the whole project without data loss.
    fn paths(&self) -> Result<Vec<String>> {
        Err(Error::Unsupported("saving a project requires a provider with a complete file list".into()))
    }
}

impl ResourceProvider for BTreeMap<String, Arc<[u8]>> {
    fn read(&self, path: &str) -> Result<Arc<[u8]>> {
        self.get(path).cloned().ok_or_else(|| Error::Resource(path.to_owned()))
    }

    fn paths(&self) -> Result<Vec<String>> {
        Ok(self.keys().cloned().collect())
    }
}

/// Normalize harmless leading current-directory components. Reject aliases
/// with an ambiguous meaning on another host, including Windows drive names.
pub(super) fn path(name: &str) -> Result<&str> {
    let mut relative = name;
    while let Some(next) = relative.strip_prefix("./") {
        relative = next;
    }
    if relative.is_empty()
        || relative.len() > u16::MAX as usize
        || relative.contains(['\\', ':', '\0'])
        || relative.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err(Error::InvalidPath(name.to_string()));
    }
    Ok(relative)
}

fn archive_error(e: CompressError) -> Error {
    match e {
        CompressError::OutputLimitExceeded => Error::Limit("uncompressed archive"),
        _ => Error::Archive(format!("{e:?}")),
    }
}

pub(crate) struct Archive {
    bytes: Arc<[u8]>,
    entries: BTreeMap<String, ZipMember>,
}

impl Archive {
    /// Index an ordinary ZIP without requiring a Postext manifest or stripping a wrapper.
    pub(crate) fn container(bytes: Arc<[u8]>, limits: Limits) -> Result<Self> {
        if bytes.len() > limits.archive_bytes || limits.total_bytes == 0 {
            return Err(Error::Limit("archive size"));
        }
        let index = zip_index(&bytes, limits.total_bytes).map_err(archive_error)?;
        if index.len() > limits.files {
            return Err(Error::Limit("file count"));
        }
        let mut entries = BTreeMap::new();
        for entry in index {
            let name = std::str::from_utf8(entry.name()).map_err(|_| Error::Archive("non-UTF-8 filename".into()))?;
            if let Some(directory) = name.strip_suffix('/') {
                if directory != "." {
                    path(directory)?;
                }
                continue;
            }
            let name = path(name)?.to_owned();
            if entry.size() > limits.file_bytes {
                return Err(Error::Limit("file size"));
            }
            if entries.insert(name.clone(), entry).is_some() {
                return Err(Error::Archive(format!("duplicate path {name}")));
            }
        }
        Ok(Self { bytes, entries })
    }

    /// Hand a sequential consumer the original bytes and the verified
    /// location, without inflating the member or borrowing the archive
    /// while the consumer resolves other parts of the same package.
    #[cfg(feature = "publication")]
    pub(crate) fn member(&self, path: &str) -> Result<(Arc<[u8]>, ZipMember)> {
        let member = self.entries.get(path).ok_or_else(|| Error::Resource(path.to_owned()))?;
        Ok((self.bytes.clone(), member.clone()))
    }
    pub fn open(bytes: Arc<[u8]>, limits: Limits) -> Result<Self> {
        let Self { bytes, mut entries } = Self::container(bytes, limits)?;
        if !entries.contains_key("preset.json") {
            let mut candidates = entries.keys().filter(|name| {
                name.ends_with("/preset.json") && !name.split('/').any(|p| p.starts_with('.') || p == "__MACOSX")
            });
            let wrapper = candidates.next().ok_or_else(|| Error::Manifest("missing preset.json".into()))?;
            if candidates.next().is_some() {
                return Err(Error::Archive("multiple enclosed projects".into()));
            }
            let prefix = wrapper[..wrapper.len() - "preset.json".len()].to_owned();
            entries = entries
                .into_iter()
                .filter_map(|(name, entry)| Some((name.strip_prefix(&prefix)?.to_owned(), entry)))
                .collect();
        }
        Ok(Self { bytes, entries })
    }
}

impl ResourceProvider for Archive {
    fn read(&self, path: &str) -> Result<Arc<[u8]>> {
        let member = self.entries.get(path).ok_or_else(|| Error::Resource(path.to_owned()))?;
        Ok(member.read(&self.bytes).map_err(archive_error)?.into())
    }

    fn paths(&self) -> Result<Vec<String>> {
        Ok(self.entries.keys().cloned().collect())
    }
}

#[derive(Default)]
struct Cache {
    files: BTreeMap<String, Arc<[u8]>>,
    bytes: usize,
}

pub(super) struct Files {
    provider: Arc<dyn ResourceProvider>,
    limits: Limits,
    cache: RwLock<Cache>,
}

impl Files {
    pub fn new(provider: Arc<dyn ResourceProvider>, limits: Limits) -> Self {
        Self { provider, limits, cache: RwLock::default() }
    }

    pub fn read(&self, name: &str) -> Result<Arc<[u8]>> {
        let key = path(name)?;
        if let Some(bytes) = self.cache.read().unwrap_or_else(|e| e.into_inner()).files.get(key) {
            return Ok(bytes.clone());
        }
        // Never hold the cache lock while calling a host.
        let bytes = self.provider.read(key)?;
        if bytes.len() > self.limits.file_bytes {
            return Err(Error::Limit("file size"));
        }
        let mut cache = self.cache.write().unwrap_or_else(|e| e.into_inner());
        if let Some(previous) = cache.files.get(key) {
            return Ok(previous.clone());
        }
        if cache.files.len() >= self.limits.files {
            return Err(Error::Limit("file count"));
        }
        if bytes.len() > self.limits.total_bytes - cache.bytes {
            return Err(Error::Limit("total resource bytes"));
        }
        cache.bytes += bytes.len();
        cache.files.insert(key.to_owned(), bytes.clone());
        Ok(bytes)
    }

    pub fn paths(&self) -> Result<std::collections::BTreeSet<String>> {
        let names = self.provider.paths()?;
        if names.len() > self.limits.files {
            return Err(Error::Limit("file count"));
        }
        let mut keys = std::collections::BTreeSet::new();
        for name in names {
            let key = path(&name)?;
            if !keys.insert(key.to_owned()) {
                return Err(Error::Archive(format!("duplicate path {key}")));
            }
        }
        Ok(keys)
    }

    pub fn collect(&self) -> Result<BTreeMap<String, Arc<[u8]>>> {
        self.paths()?.into_iter().map(|name| Ok((name.clone(), self.read(&name)?))).collect()
    }
}

pub(super) fn pack(files: &BTreeMap<String, Arc<[u8]>>, limits: Limits) -> Result<Vec<u8>> {
    if files.len() > limits.files.min(u16::MAX as usize) {
        return Err(Error::Limit("file count"));
    }
    let mut total = 0usize;
    let mut archive_bound = 22usize;
    let mut entries = Vec::with_capacity(files.len());
    for (name, data) in files {
        path(name)?;
        if data.len() > limits.file_bytes || data.len() > limits.total_bytes - total {
            return Err(Error::Limit("project size"));
        }
        total += data.len();
        // STORE is deterministic, including for previously compressed assets.
        // Check every classic ZIP field before the writer narrows to u32.
        archive_bound = archive_bound
            .checked_add(76 + 2 * name.len())
            .and_then(|n| n.checked_add(data.len()))
            .filter(|&n| n <= limits.archive_bytes.min(u32::MAX as usize))
            .ok_or(Error::Limit("archive size"))?;
        entries.push(ZipEntryInput { name: name.as_bytes(), data, dos_date: 33, dos_time: 0, level: 0 });
    }
    Ok(zip(&entries))
}
