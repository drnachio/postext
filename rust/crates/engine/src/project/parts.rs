//! Adopt a prepared edition and its original shared sources directly.
use super::{Arc, BTreeMap, Chapter, Document, Error, Files, Limits, OpenOptions, Result, Source, Value, path};
use crate::CancellationToken;

pub(super) struct Originals {
    manifest: Arc<Value>,
    chapters: Vec<(Arc<str>, Source)>,
}
impl Originals {
    pub(super) fn new(chapters: &[Chapter], manifest: &Arc<Value>, cancel: &CancellationToken) -> Result<Self> {
        let mut sources = Vec::with_capacity(chapters.len());
        for ch in chapters {
            cancel.check()?;
            sources.push((ch.file.clone(), ch.source.clone()));
        }
        // Already ordered chapter paths are common. Sorting this separate
        // index never changes reading order or moves the source buffers.
        sources.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        if let Some(pair) = sources.windows(2).find(|p| p[0].0 == p[1].0) {
            return Err(Error::InvalidPath(pair[0].0.to_string()));
        }
        Ok(Self { manifest: manifest.clone(), chapters: sources })
    }
    pub(super) fn get(&self, key: &str, limits: Limits) -> Result<Option<Arc<[u8]>>> {
        if key == "preset.json" {
            let bytes = serde_json::to_vec(&*self.manifest).map_err(|e| Error::Manifest(e.to_string()))?;
            if bytes.len() > limits.manifest_bytes.min(limits.file_bytes) {
                return Err(Error::Limit("manifest size"));
            }
            return Ok(Some(bytes.into()));
        }
        Ok(self
            .chapters
            .binary_search_by(|(name, _)| name.as_ref().cmp(key))
            .ok()
            .map(|i| Arc::from(self.chapters[i].1.text().as_bytes())))
    }
}
impl OpenOptions {
    /// Adopt a structured manifest, the selected edition's chapter sources
    /// and its remaining virtual files. The sources keep their shared buffers.
    /// No ZIP or intermediate JSON text is created. The caller supplies
    /// other editions and attachments in `files`, never `preset.json` or
    /// a second copy of a selected chapter.
    ///
    /// The chapter paths, titles and ordering must match the selected edition.
    /// [Document::file] can materialize original bytes on demand, even after
    /// edits. [Document::files] and [Document::to_bundle] save the current
    /// revision. The encoded preset limit is enforced on emission.
    pub fn from_parts(
        &self,
        manifest: Value,
        chapters: Vec<Chapter>,
        files: BTreeMap<String, Arc<[u8]>>,
    ) -> Result<Document> {
        self.from_parts_with(manifest, chapters, files, &CancellationToken::new())
    }

    /// Like [Self::from_parts] with cooperative cancellation during adoption.
    pub fn from_parts_with(
        &self,
        manifest: Value,
        chapters: Vec<Chapter>,
        files: BTreeMap<String, Arc<[u8]>>,
        cancel: &CancellationToken,
    ) -> Result<Document> {
        cancel.check()?;
        if chapters.len().saturating_add(files.len()).saturating_add(1) > self.limits.files {
            return Err(Error::Limit("file count"));
        }
        let mut remaining = self.limits.total_bytes;
        let mut charge = |name: &str, n: usize| -> Result<()> {
            cancel.check()?;
            if path(name)? != name || name == "preset.json" {
                return Err(Error::InvalidPath(name.into()));
            }
            if n > self.limits.file_bytes {
                return Err(Error::Limit("file size"));
            }
            remaining = remaining.checked_sub(n).ok_or(Error::Limit("total resource bytes"))?;
            Ok(())
        };
        for (key, data) in &files {
            charge(key, data.len())?;
        }
        for ch in &chapters {
            charge(&ch.file, ch.source.len().utf8)?;
            if files.contains_key(ch.file.as_ref()) {
                return Err(Error::InvalidPath(ch.file.to_string()));
            }
        }
        let provider = Arc::new(Files::new(Arc::new(files), self.limits));
        self.resolve(Arc::new(manifest), provider, Some(chapters), cancel)
    }
}

// Importers have untrusted file inputs. Reject a preset too large for
// the existing reader before returning a converted publication. For
// ordinary books a conservative size bound avoids encoding the preset.
#[cfg(feature = "publication")]
impl OpenOptions {
    pub(crate) fn import_parts(
        &self,
        manifest: Value,
        chapters: Vec<Chapter>,
        files: BTreeMap<String, Arc<[u8]>>,
        cancel: &CancellationToken,
    ) -> Result<Document> {
        cancel.check()?;
        let limit = self.limits.manifest_bytes.min(self.limits.file_bytes);
        if encoded_bound(&manifest, 0, cancel)? > limit {
            // The bound can overestimate non-ASCII strings and escaped
            // punctuation. Count exact bytes without retaining any output.
            struct Counter(usize);
            impl std::io::Write for Counter {
                fn write(&mut self, src: &[u8]) -> std::io::Result<usize> {
                    self.0 = self.0.checked_sub(src.len()).ok_or_else(|| std::io::Error::other("preset too large"))?;
                    Ok(src.len())
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    Ok(())
                }
            }
            serde_json::to_writer(Counter(limit), &manifest).map_err(|_| Error::Limit("manifest size"))?;
        }
        self.from_parts_with(manifest, chapters, files, cancel)
    }
}
#[cfg(feature = "publication")]
fn encoded_bound(input: &Value, depth: usize, cancel: &CancellationToken) -> Result<usize> {
    let string = |s: &str| s.len().saturating_mul(6).saturating_add(2);
    if depth >= 127 && (input.is_object() || input.is_array()) {
        return Err(Error::Manifest("preset nesting limit".into()));
    }
    Ok(match input {
        Value::Null | Value::Bool(_) => 5,
        Value::Number(_) => 32,
        Value::String(s) => string(s),
        Value::Array(values) => {
            cancel.check()?;
            let mut size = 2usize;
            for v in values {
                size = size.saturating_add(1).saturating_add(encoded_bound(v, depth + 1, cancel)?);
            }
            size
        }
        Value::Object(values) => {
            cancel.check()?;
            let mut size = 2usize;
            for (key, v) in values {
                size = size.saturating_add(string(key)).saturating_add(2).saturating_add(encoded_bound(
                    v,
                    depth + 1,
                    cancel,
                )?);
            }
            size
        }
    })
}
#[cfg(all(test, feature = "publication"))]
mod tests {
    use super::*;
    #[test]
    fn exact_boundary_for_large_imported_preset() {
        let value =
            serde_json::json!({"version":1,"id":"x","name":"口琴 🍃","markdown":"a.md","unknown":"\n\"".repeat(8192)});
        let n = serde_json::to_vec(&value).unwrap().len();
        let adopt = |limit| {
            let policy =
                OpenOptions { limits: Limits { manifest_bytes: limit, ..Default::default() }, ..Default::default() };
            policy.import_parts(
                value.clone(),
                vec![Chapter::new("a.md", "", "a")],
                BTreeMap::new(),
                &CancellationToken::new(),
            )
        };
        assert!(adopt(n).is_ok());
        assert!(matches!(adopt(n - 1), Err(Error::Limit("manifest size"))));
        let deep = (0..128).fold(Value::Null, |val, _| Value::Array(vec![val]));
        assert!(encoded_bound(&deep, 0, &CancellationToken::new()).is_err());
    }
}
