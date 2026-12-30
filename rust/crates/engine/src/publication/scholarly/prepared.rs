//! A logical publication can retain its parse while a host reads pictures.
use super::Record;
use crate::{
    CancellationToken, Document, Error, ExportOptions, Format, Limits, Manuscript, ParsedChapter, Result,
    layout::Outline, runtime::Job,
};
use std::{collections::BTreeMap, sync::Arc};

pub(super) struct Picture {
    pub data: Arc<[u8]>,
    pub format: String,
    pub pixels: Option<(u32, u32)>,
}
pub(super) type Pictures = BTreeMap<String, Picture>;

/// A single-use scholarly export that waits for the caller's figure files.
/// The document and its resolved references are frozen at preparation.
/// Missing pictures produce the same findings as inaccessible project files.
pub struct Prepared {
    document: Document,
    chapters: Vec<Arc<ParsedChapter>>,
    outline: Outline,
    ids: Vec<String>,
    pictures: Pictures,
    size: usize,
}

impl Manuscript<'_> {
    /// Retain the logical edition while the caller resolves only those
    /// pictures that the manuscript mentions. No print layout is needed.
    pub fn prepare_scholarly(self) -> Prepared {
        Prepared {
            ids: self.scholarly_figures(),
            document: self.document.clone(),
            chapters: self.chapters,
            outline: self.outline,
            pictures: Pictures::new(),
            size: 0,
        }
    }
}

impl Prepared {
    /// Resource identifiers in order of first mention, each at most once.
    pub fn figures(&self) -> &[String] {
        &self.ids
    }

    /// Supply an original image (extension or MIME type) or a host's
    /// straight-alpha RGBA plane (its width and height in pixels).
    /// The index addresses `figures()`. No string is treated as a path.
    pub fn supply(&mut self, index: usize, format: &str, pixels: Option<(u32, u32)>, data: &[u8]) -> Result<()> {
        let id = self.ids.get(index).ok_or_else(|| Error::Configuration("unknown figure index".into()))?;
        let limits = Limits::default();
        let held = self.size - self.pictures.get(id).map_or(0, |p| p.data.len());
        if data.len() > limits.file_bytes || data.len() > limits.total_bytes.saturating_sub(held) {
            return Err(Error::Limit("figure bytes"));
        }
        if let Some((w, h)) = pixels
            && (data.is_empty() || (u64::from(w) * u64::from(h)).checked_mul(4) != Some(data.len() as u64))
        {
            return Err(Error::Export("wrong RGBA length".into()));
        }
        if format.len() > 128 {
            return Err(Error::Configuration("invalid figure format".into()));
        }
        self.size = held + data.len();
        self.pictures.insert(id.clone(), Picture { data: data.into(), format: format.into(), pixels });
        Ok(())
    }

    /// Finish the publication using the supplied pictures, preserving their
    /// first-mention order independently of where the XML places them.
    pub fn write(self, format: Format, options: &ExportOptions, cancel: &CancellationToken) -> Result<Record> {
        let book = Manuscript {
            document: &self.document,
            chapters: self.chapters,
            outline: self.outline,
            exercises: None,
            fonts: None,
            sketch: false,
        };
        let mut job = Job { cancel, report: &mut |_| {}, pass: 1 };
        let mut result = book.write_scholarly_with_pictures(format, options, &mut job, Some(&self.pictures))?;
        let rank: BTreeMap<_, _> = self.ids.into_iter().enumerate().map(|(i, id)| (id, i)).collect();
        let mut pairs: Vec<_> = result.asset_ids.into_iter().zip(result.assets).collect();
        pairs.sort_by_key(|(id, _)| rank.get(id).copied().unwrap_or(usize::MAX));
        (result.asset_ids, result.assets) = pairs.into_iter().unzip();
        Ok(result)
    }
}
