//! A cache belongs to one source. Layout changes can request another
//! correction level without invalidating the symbols on older pages.
use crate::media::qr::{Correction, Symbol};
use std::sync::{Arc, OnceLock};

#[derive(Debug)]
struct Entry {
    address: Arc<str>,
    symbol: Option<Arc<Symbol>>,
}

#[derive(Default, Debug)]
pub(super) struct Codes([OnceLock<Entry>; 4]);

impl super::Resource {
    pub(crate) fn print_code(&self, address: &Arc<str>, level: Correction) -> Option<Arc<Symbol>> {
        let encode = || Symbol::encode(address, level).map(Arc::new);
        let Some(codes) = &self.codes else { return encode() };
        let entry = codes.0[level as usize].get_or_init(|| Entry { address: address.clone(), symbol: encode() });
        // A projected resource may supply its own URL for the same key.
        if &entry.address == address { entry.symbol.clone() } else { encode() }
    }
}
