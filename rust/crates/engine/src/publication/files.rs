//! Names for the files that an HTML page can have beside it.
use super::media::Asset;
use std::collections::BTreeMap;

/// The name of each file, by the sum and the size of its bytes. 1.x gives
/// them these names, from the file of the project or the face.
#[derive(Clone, Debug, Default)]
pub(super) struct FileNames(BTreeMap<(u32, usize), String>);

/// What is not a letter, a digit, a dot or a dash becomes a line.
fn safe(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
            out.push(c);
        } else if !out.ends_with('\u{0}') {
            out.push('\u{0}');
        }
    }
    out.replace('\u{0}', "_")
}

fn key(bytes: &[u8]) -> (u32, usize) {
    (postext_compress::crc32(bytes), bytes.len())
}

impl FileNames {
    pub fn add(&mut self, asset: &Asset, file: Option<&str>) {
        if let Some(file) = file {
            self.0.entry(key(&asset.bytes)).or_insert_with(|| safe(file));
        }
    }
    #[cfg(feature = "pdf")]
    pub fn face(&mut self, asset: &Asset, name: &str) {
        self.0.entry(key(&asset.bytes)).or_insert_with(|| format!("fonts/{}", safe(name)));
    }
    pub fn merge(&mut self, other: Self) {
        for (key, name) in other.0 {
            self.0.entry(key).or_insert(name);
        }
    }
    pub fn get(&self, bytes: &[u8]) -> Option<&str> {
        self.0.get(&key(bytes)).map(String::as_str)
    }
}
