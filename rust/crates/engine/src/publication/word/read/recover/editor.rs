//! Accept the editor's rebuilt export map. The original host may keep
//! the result of an asynchronous map rebuild while the user continues
//! editing. Reading it does not call the writer or require layout.
use super::super::{invalid, review};
use super::{Alignment, CancellationToken, Furniture, Index, ReadOptions, Record, Result, Value, WordDocument, look};
use crate::{Error, utf16::Utf16 as _};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Rebuilt {
    map: Value,
    /// Exclusive UTF-16 end and the editor's style codes for each run.
    looks: Index<Vec<(usize, String)>>,
    furniture: Furniture,
    unplaced: BTreeSet<String>,
    foreign: BTreeSet<String>,
    lost: BTreeSet<String>,
    other_writer: bool,
    #[serde(default)]
    notes: Vec<Value>,
}

fn flags(codes: &str) -> Result<u8> {
    let mut flags = 0;
    for c in codes.bytes() {
        flags |= match c {
            b'b' => look::BOLD,
            b'i' => look::ITALIC,
            b'c' => look::SMALL_CAPS,
            b'p' => look::RAISED,
            b's' => look::LOWERED,
            b'k' => look::CODE,
            b'u' => look::CAPITALS,
            b'h' => look::HIDDEN,
            _ => return Err(invalid("invalid style in rebuilt review")),
        };
    }
    Ok(flags)
}

/// Compact look runs for the public editor API. Gaps are unstyled
/// characters, such as a paragraph separator or a note reference.
fn runs(rec: &Record) -> Vec<(usize, String)> {
    let mut at = 0;
    let mut out = vec![];
    for &(from, to, bits) in &rec.looks {
        if at < from {
            out.push((from, String::new()));
        }
        let mut code = String::new();
        for (bit, c) in [
            (look::BOLD, 'b'),
            (look::ITALIC, 'i'),
            (look::SMALL_CAPS, 'c'),
            (look::RAISED, 'p'),
            (look::LOWERED, 's'),
            (look::CODE, 'k'),
            (look::CAPITALS, 'u'),
            (look::HIDDEN, 'h'),
        ] {
            if bits & bit != 0 {
                code.push(c);
            }
        }
        out.push((to, code));
        at = to;
    }
    if at < rec.units {
        out.push((rec.units, String::new()));
    }
    out
}

impl WordDocument {
    /// Recover the editor's review map and its loss report without
    /// altering the file or the book. Opaque identifiers are independent
    /// of project paths. The returned bytes contain the author's private
    /// source and can be passed directly to [Self::restore_review].
    pub fn rebuild_review(
        &self,
        book: &crate::Document,
        editor: &crate::publication::word::Editor,
        options: &crate::ExportOptions,
        supplied_citations: bool,
        cancel: &CancellationToken,
    ) -> Result<Option<Vec<u8>>> {
        if editor.chapters.is_empty() {
            return Ok(None);
        }
        let ids: BTreeSet<_> = editor.chapters.iter().map(|c| c.id.as_str()).collect();
        if editor.chapters.len() != book.chapter_count() || ids.len() != editor.chapters.len() || ids.contains("") {
            return Err(invalid("expected distinct Word chapter ids"));
        }
        let origin = super::Origin { book, editor: Some(editor), options: Some(options), supplied: supplied_citations };
        let Some(super::Recovery { mut source, written, furniture, names, other_writer, notes }) =
            self.reconstruct(origin, cancel)?
        else {
            return Ok(None);
        };
        let mut looks = Index::new();
        let mut unplaced = BTreeSet::new();
        let fragments = source["fragments"].as_array_mut().ok_or_else(|| invalid("missing Word proof fragments"))?;
        let aligned = !names.ids.is_empty();
        for f in fragments {
            cancel.check()?;
            let old = super::id(f);
            let name = names
                .ids
                .get(old)
                .or_else(|| names.lost.get(old))
                .cloned()
                .unwrap_or_else(|| if aligned { format!("~{old}") } else { old.to_owned() });
            if names.unplaced.contains(old) && !names.lost.contains_key(old) {
                unplaced.insert(name.clone());
            }
            if let Some(record) = written.get(old).filter(|r| r.text == super::text(f)) {
                looks.insert(name.clone(), runs(record));
            }
            f["id"] = Value::String(name);
        }
        let rebuilt = Rebuilt {
            map: source,
            looks,
            furniture,
            unplaced,
            foreign: names.foreign,
            lost: names.lost.into_values().collect(),
            other_writer,
            notes: notes.iter().map(super::RecoveryNote::to_value).collect(),
        };
        let bytes = serde_json::to_vec(&rebuilt).map_err(|e| invalid(e.to_string()))?;
        if bytes.len() > ReadOptions::default().map_bytes {
            return Err(Error::Limit("Word review map"));
        }
        Ok(Some(bytes))
    }

    /// Attach the editor's in-memory rebuilt map before applying a review.
    /// The file's embedded map always wins. Returns true only when the
    /// supplied map was used. The input is the JSON representation of a
    /// Postext editor review with run-length encoded per-character looks.
    /// Use [Self::recover] to rebuild directly from a Rust document.
    pub fn restore_review(&mut self, data: &[u8], cancel: &CancellationToken) -> Result<bool> {
        if self.review.source.is_some() {
            return Ok(false);
        }
        cancel.check()?;
        if data.len() > ReadOptions::default().map_bytes {
            return Err(Error::Limit("Word review map"));
        }
        let rebuilt: Rebuilt = serde_json::from_slice(data).map_err(|e| invalid(format!("rebuilt review map: {e}")))?;
        let source = rebuilt.map;
        let id = review::string(&source["exportId"])?.trim();
        if source["version"] != 1 || source["variant"] != "semantic" || id.is_empty() {
            return Err(invalid("invalid rebuilt review map"));
        }
        if !self.map_lost() || self.review.trace.as_ref().is_some_and(|t| t.fixed || t.id != id) {
            return Err(invalid("rebuilt map does not belong to this Word export"));
        }
        let mut written = Index::new();
        for f in review::array(&source["fragments"])? {
            cancel.check()?;
            let id = review::string(&f["id"])?;
            if rebuilt.unplaced.contains(id) {
                continue;
            }
            if id.is_empty() || id.len() > 40 || written.contains_key(id) {
                return Err(invalid("invalid or duplicate rebuilt fragment id"));
            }
            let text = review::string(&f["text"])?;
            let units = text.utf16_len();
            let mut record = Record { text: text.to_owned(), units, complete: true, ..Record::default() };
            if let Some(runs) = rebuilt.looks.get(id) {
                let mut start = 0;
                for (end, style) in runs {
                    if *end <= start || *end > units {
                        return Err(invalid("invalid rebuilt style range"));
                    }
                    record.looks.push((start, *end, flags(style)?));
                    start = *end;
                }
                if start != units {
                    return Err(invalid("incomplete rebuilt styles"));
                }
            }
            written.insert(id.to_owned(), record);
        }
        let names = Alignment {
            foreign: rebuilt.foreign,
            unplaced: rebuilt.unplaced,
            lost: rebuilt.lost.into_iter().map(|name| (name.clone(), name)).collect(),
            ..Alignment::default()
        };
        self.adopt(source, written, rebuilt.furniture, names, rebuilt.other_writer, cancel)?;
        Ok(true)
    }
}
