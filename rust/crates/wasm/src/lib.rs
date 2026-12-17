//! The WebAssembly face of the Rust engine: a C ABI over linear memory,
//! with no binding generator. JavaScript writes a paragraph straight into
//! buffers the module owns (one `Float64Array` view, no copies, no
//! serialisation), calls `lb_break`, and reads the breaks back the same
//! way. Every buffer lives in a context and is reused, so breaking a book
//! allocates only while the buffers grow to the longest paragraph.
//!
//! See `js/linebreak.mjs` for the JavaScript side.

mod bidi;
mod colorlut;
mod compress;
mod hyphen;
mod kashida;
mod layout;
mod linebreak;
mod measure;
mod parse;
mod shaping;
mod woff2;
mod wordseg;

pub use bidi::*;
pub use colorlut::*;
pub use compress::*;
pub use hyphen::*;
pub use kashida::*;
pub use layout::*;
pub use linebreak::*;
pub use measure::*;
pub use parse::*;
pub use shaping::*;
pub use woff2::*;
pub use wordseg::*;
