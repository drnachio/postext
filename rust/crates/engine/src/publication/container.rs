//! Small, deterministic, in-memory ZIP32 container shared by writers.
use crate::{CancellationToken, Error, Result};
use postext_compress::{ZipEntryInput, zip};
use std::collections::BTreeSet;
use std::sync::Arc;
pub(super) struct Container {
    data: Vec<(String, Arc<[u8]>, u8)>,
    names: BTreeSet<String>,
    raw: usize,
}
impl Container {
    pub fn new() -> Self {
        Self { data: vec![], names: BTreeSet::new(), raw: 0 }
    }
    pub fn add(&mut self, path: &str, data: impl Into<Arc<[u8]>>, level: u8) -> Result<()> {
        if path.len() > 65535
            || path.contains(['\0', '\\', ':'])
            || path.split('/').any(|p| matches!(p, "" | "." | ".."))
            || !self.names.insert(path.to_owned())
        {
            return Err(Error::InvalidPath(path.to_owned()));
        }
        let bytes = data.into();
        self.raw = self.raw.saturating_add(bytes.len()).saturating_add(100 + 2 * path.len());
        // Ensure ZIP32 fields remain valid with incompressible DEFLATE data.
        if self.data.len() >= 65534 || self.raw > 0xe000_0000 {
            return Err(Error::Limit("publication ZIP32"));
        }
        self.data.push((path.into(), bytes, level));
        Ok(())
    }
    pub fn finish(self, cancel: &CancellationToken) -> Result<Vec<u8>> {
        cancel.check()?;
        let entries: Vec<_> = self
            .data
            .iter()
            .map(|(name, data, level)| ZipEntryInput {
                name: name.as_bytes(),
                data,
                level: *level,
                dos_date: 33,
                dos_time: 0,
            })
            .collect();
        let bytes = zip(&entries);
        cancel.check()?;
        Ok(bytes)
    }
}
