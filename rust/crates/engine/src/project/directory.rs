//! Optional local adapter for a trusted, read-only project tree.
use super::{Document, OpenOptions, ResourceProvider};
use crate::{Error, Result};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Directory {
    root: PathBuf,
    file_limit: usize,
    count_limit: usize,
}

impl OpenOptions {
    /// Open a local project containing preset.json. Use this adapter on a
    /// trusted, stable directory. It rejects symlinks and special files.
    /// For an untrusted, concurrently mutable filesystem supply a provider
    /// with OS-enforced confinement instead.
    pub fn from_directory(&self, root: impl AsRef<Path>) -> Result<Document> {
        let path = root.as_ref();
        let root = path.canonicalize().map_err(|_| Error::Resource(path.display().to_string()))?;
        self.from_provider(Arc::new(Directory {
            root,
            file_limit: self.limits.file_bytes,
            count_limit: self.limits.files,
        }))
    }
}

impl Directory {
    fn regular_file(&self, path: &str) -> Result<(PathBuf, usize)> {
        let mut file = self.root.clone();
        let unavailable = |_| Error::Resource(path.to_owned());
        for segment in super::files::path(path)?.split('/') {
            file.push(segment);
            if file.symlink_metadata().map_err(unavailable)?.is_symlink() {
                return Err(Error::InvalidPath(path.to_owned()));
            }
        }
        let info = file.metadata().map_err(unavailable)?;
        if !info.is_file() {
            return Err(Error::InvalidPath(path.to_owned()));
        }
        if info.len() > self.file_limit as u64 {
            return Err(Error::Limit("file size"));
        }
        Ok((file, info.len() as usize))
    }
}

impl ResourceProvider for Directory {
    fn file_size(&self, path: &str) -> Result<Option<usize>> {
        self.regular_file(path).map(|(_, size)| Some(size))
    }

    fn read(&self, path: &str) -> Result<Arc<[u8]>> {
        let (file, _) = self.regular_file(path)?;
        let unavailable = |_| Error::Resource(path.to_owned());
        let mut bytes = Vec::new();
        fs::File::open(file)
            .map_err(unavailable)?
            .take((self.file_limit as u64).saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(unavailable)?;
        if bytes.len() > self.file_limit {
            return Err(Error::Limit("file size"));
        }
        Ok(bytes.into())
    }

    fn paths(&self) -> Result<Vec<String>> {
        let mut files = vec![];
        let mut pending = vec![self.root.clone()];
        while let Some(path) = pending.pop() {
            let unavailable = |_| Error::Resource(path.display().to_string());
            for item in fs::read_dir(&path).map_err(unavailable)? {
                let item = item.map_err(unavailable)?;
                let kind = item.file_type().map_err(unavailable)?;
                if kind.is_dir() {
                    pending.push(item.path());
                } else if kind.is_file() {
                    let relative = item.path().strip_prefix(&self.root).unwrap().to_owned();
                    let name = relative.to_str().ok_or_else(|| Error::InvalidPath(relative.display().to_string()))?;
                    files.push(name.replace(std::path::MAIN_SEPARATOR, "/"));
                } else {
                    return Err(Error::InvalidPath(item.path().display().to_string()));
                }
                if files.len() + pending.len() > self.count_limit {
                    return Err(Error::Limit("file count"));
                }
            }
        }
        Ok(files)
    }
}
