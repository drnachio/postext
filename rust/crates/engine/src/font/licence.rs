//! What a font file says of its own licence.
use super::{FontDescriptor, sfnt};
use postext_shaping::ttf_parser::{Face, name_id};
use std::sync::Arc;

/// Words of the name table that stand for a licence that lets a publication
/// carry the file: the SIL Open Font License, Apache 2.0 and the Ubuntu one.
const OPEN: [&str; 7] = [
    "scripts.sil.org/ofl",
    "openfontlicense.org",
    "sil open font license",
    "apache.org/licenses/license-2.0",
    "apache license, version 2.0",
    "ubuntu font licence",
    "ubuntu font license",
];

impl FontDescriptor {
    /// Permit redistribution when the file itself names a known open licence
    /// in its name table. Otherwise the descriptor stays as it is, so that a
    /// font whose licence is not known is not handed on.
    pub fn with_stated_licence(mut self, input: impl Into<Arc<[u8]>>) -> Self {
        self.redistributable |= sfnt(input.into()).is_ok_and(|bytes| stated(&bytes, self.index));
        self
    }
}

fn stated(bytes: &[u8], index: u32) -> bool {
    let Ok(font) = Face::parse(bytes, index) else { return false };
    let names = font.names().into_iter().filter(|n| matches!(n.name_id, name_id::LICENSE | name_id::LICENSE_URL));
    names.filter_map(|n| n.to_string()).any(|text| {
        let text = text.to_ascii_lowercase();
        OPEN.iter().any(|words| text.contains(words))
    })
}
