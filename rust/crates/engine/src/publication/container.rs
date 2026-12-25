//! Checked, deterministic in-memory ZIP32 container shared by writers.
use crate::{CancellationToken, Error, Result, parallel};
use postext_compress::{ZipEntryInput, ZipScratch, ZipWriter};
use std::collections::BTreeSet;

/// Bytes that wait at most to be compressed together.
const WINDOW: usize = 16 << 20;
/// Bytes under which threads cost more than they give.
const ENOUGH: usize = 256 << 10;

#[derive(Clone)]
struct Member {
    path: String,
    data: Vec<u8>,
    level: u8,
}
impl Member {
    fn entry(&self, dos_date: u16) -> ZipEntryInput<'_> {
        ZipEntryInput { name: self.path.as_bytes(), data: &self.data, level: self.level, dos_date, dos_time: 0 }
    }
}

pub(super) struct Container {
    writer: ZipWriter,
    /// Members in their order, which several workers will compress.
    waiting: Vec<Member>,
    weight: usize,
    names: BTreeSet<String>,
    dos_date: u16,
}
impl Container {
    pub fn new(max_bytes: usize) -> Result<Self> {
        let writer = ZipWriter::new(max_bytes).map_err(|_| Error::Limit("publication bytes"))?;
        Ok(Self { writer, waiting: Vec::new(), weight: 0, names: BTreeSet::new(), dos_date: 33 })
    }
    pub fn with_date(mut self, date: u16) -> Self {
        self.dos_date = date;
        self
    }
    #[cfg(feature = "course")]
    pub fn fork(&self, max_bytes: usize) -> Result<Self> {
        let writer = self.writer.fork(max_bytes).map_err(|_| Error::Limit("publication bytes"))?;
        let (waiting, weight) = (self.waiting.clone(), self.weight);
        Ok(Self { writer, waiting, weight, names: self.names.clone(), dos_date: self.dos_date })
    }
    pub fn add(&mut self, path: &str, data: impl AsRef<[u8]>, level: u8) -> Result<()> {
        if path.len() > 65535
            || path.contains(['\0', '\\', ':'])
            || path.split('/').any(|p| matches!(p, "" | "." | ".."))
            || self.names.contains(path)
        {
            return Err(Error::InvalidPath(path.to_owned()));
        }
        let data = data.as_ref();
        self.names.insert(path.to_owned());
        self.weight += data.len();
        self.waiting.push(Member { path: path.to_owned(), data: data.to_vec(), level });
        if self.weight >= WINDOW { self.settle() } else { Ok(()) }
    }
    /// Compress what waits and append it in its order.
    fn settle(&mut self) -> Result<()> {
        let waiting = std::mem::take(&mut self.waiting);
        let workers = if std::mem::take(&mut self.weight) < ENOUGH { 1 } else { parallel::workers() };
        let date = self.dos_date;
        let packed = parallel::map(&waiting, workers, ZipScratch::default, |scratch, m| m.entry(date).pack(scratch));
        waiting
            .iter()
            .zip(&packed)
            .try_for_each(|(m, packed)| self.writer.push_packed(&m.entry(date), packed))
            .map_err(|_| Error::Limit("publication ZIP32 or byte budget"))
    }
    pub fn finish(mut self, cancel: &CancellationToken) -> Result<Vec<u8>> {
        cancel.check()?;
        self.settle()?;
        cancel.check()?;
        let bytes = self.writer.finish();
        cancel.check()?;
        Ok(bytes)
    }
}
