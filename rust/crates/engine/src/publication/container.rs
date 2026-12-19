//! Checked, deterministic in-memory ZIP32 container shared by writers.
use crate::{CancellationToken, Error, Result};
use postext_compress::{ZipEntryInput, ZipWriter};
use std::collections::BTreeSet;

pub(super) struct Container {
    writer: ZipWriter,
    names: BTreeSet<String>,
    dos_date: u16,
}
impl Container {
    pub fn new(max_bytes: usize) -> Result<Self> {
        let writer = ZipWriter::new(max_bytes).map_err(|_| Error::Limit("publication bytes"))?;
        Ok(Self { writer, names: BTreeSet::new(), dos_date: 33 })
    }
    pub fn with_date(mut self, date: u16) -> Self {
        self.dos_date = date;
        self
    }
    #[cfg(feature = "course")]
    pub fn fork(&self, max_bytes: usize) -> Result<Self> {
        let writer = self.writer.fork(max_bytes).map_err(|_| Error::Limit("publication bytes"))?;
        Ok(Self { writer, names: self.names.clone(), dos_date: self.dos_date })
    }
    pub fn add(&mut self, path: &str, data: impl AsRef<[u8]>, level: u8) -> Result<()> {
        if path.len() > 65535
            || path.contains(['\0', '\\', ':'])
            || path.split('/').any(|p| matches!(p, "" | "." | ".."))
            || self.names.contains(path)
        {
            return Err(Error::InvalidPath(path.to_owned()));
        }
        let entry =
            ZipEntryInput { name: path.as_bytes(), data: data.as_ref(), level, dos_date: self.dos_date, dos_time: 0 };
        self.writer.push(&entry).map_err(|_| Error::Limit("publication ZIP32 or byte budget"))?;
        self.names.insert(path.to_owned());
        Ok(())
    }
    pub fn finish(self, cancel: &CancellationToken) -> Result<Vec<u8>> {
        cancel.check()?;
        let bytes = self.writer.finish();
        cancel.check()?;
        Ok(bytes)
    }
}
