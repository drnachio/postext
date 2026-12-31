//! PVDT v1 object interchange. Strings and byte fields borrow the input.
//!
//! Use [Frame::open] to validate once and read just a page or a block.
//! Use [decode] to materialize the complete value tree. [encode] writes
//! the canonical checksummed v1 form, including unknown extension keys.
//! The wire model represents JavaScript's enumerable value types. It is
//! independent of the Rust engine's typed, immutable composition tree.
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod read;
mod source;
mod write;
pub use read::{Frame, OwnedFrame, decode, decode_into, decode_with_limits};
pub use source::{ValueRef, ValueSource};
pub use write::{Encoder, encode, encode_into, encode_pages, encode_source};

use super::{PVDT_HEADER_LEN, PVDT_VERSION};
use std::fmt;

const DATA: usize = PVDT_HEADER_LEN + 20;
const NULL: u8 = 0;
const UNDEFINED: u8 = 1;
const FALSE: u8 = 2;
const TRUE: u8 = 3;
const SMALL: u8 = 4;
const FLOAT: u8 = 5;
const STRING: u8 = 6;
const ARRAY: u8 = 7;
const INTEGERS: u8 = 8;
const OBJECT: u8 = 9;
const BOUNDS: u8 = 10;
const BYTES: u8 = 11;
const MAX_DEPTH: usize = 96;

/// A decoded value. Object fields are in wire order, including properties
/// whose value is [Value::Undefined]. Number equality follows IEEE-754.
/// Compare encoded bytes to distinguish signed zeros or compare NaN payloads.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value<'a> {
    /// Explicit null.
    Null,
    /// An own property or array slot whose value is undefined.
    Undefined,
    /// A boolean.
    Bool(bool),
    /// A JavaScript number, including nonfinite values and negative zero.
    Number(f64),
    /// A UTF-8 entry in the string table.
    String(&'a str),
    /// Bytes of a Uint8Array. Distinct from a numeric array.
    Bytes(&'a [u8]),
    /// Ordered JavaScript array.
    Array(Vec<Value<'a>>),
    /// The compact representation of a dense signed integer array.
    Integers(Vec<i32>),
    /// Own enumerable string keys and their values, with unique names.
    Object(Vec<(&'a str, Value<'a>)>),
    /// The exact ordered numeric object containing x, y, width and height.
    Bounds([f64; 4]),
}
impl<'a> Value<'a> {
    /// Find a field of an ordinary object. Bounds have their own variant.
    pub fn get(&self, name: &str) -> Option<&Self> {
        let Self::Object(fields) = self else { return None };
        fields.iter().find(|(k, _)| *k == name).map(|(_, v)| v)
    }
    /// Mutate a field without changing property order.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Self> {
        let Self::Object(fields) = self else { return None };
        fields.iter_mut().find(|(k, _)| *k == name).map(|(_, v)| v)
    }
    /// Borrow text, including any leading U+FEFF character.
    pub fn as_str(&self) -> Option<&'a str> {
        if let Self::String(s) = self { Some(s) } else { None }
    }
    /// Access a numeric property without converting through a decimal string.
    pub fn as_number(&self) -> Option<f64> {
        if let Self::Number(n) = self { Some(*n) } else { None }
    }
    /// Ordinary array contents. Match [Value::Integers] for a packed integer array.
    pub fn as_array(&self) -> Option<&[Self]> {
        if let Self::Array(items) = self { Some(items) } else { None }
    }
}

/// Caller-selectable decoding budgets. Counts include nested collections.
/// A smaller input cap can be appropriate for a small embedded viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Maximum number of bytes, including the frame header.
    pub bytes: usize,
    /// Maximum number of different interned strings.
    pub strings: usize,
    /// Maximum number of logical values, including packed array entries.
    pub values: usize,
    /// Maximum nesting below the root. The implementation ceiling is 96.
    pub depth: usize,
    /// Maximum allocated bytes for value arrays and object fields per read.
    /// The shared string table and top-level index have separate count bounds.
    pub materialized_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { bytes: 256 << 20, strings: 1 << 20, values: 16 << 20, depth: MAX_DEPTH, materialized_bytes: 512 << 20 }
    }
}

/// Section statistics of a validated v1 frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    /// Binary version, currently 1.
    pub version: u16,
    /// Length including the header.
    pub bytes: usize,
    /// Whether the frame carries a checksum.
    pub checksum: bool,
    /// Interned UTF-8 entries.
    pub strings: usize,
    /// Little-endian floating-point values.
    pub floats: usize,
    /// Signed values across all dense integer arrays.
    pub delta_integers: usize,
}

/// Failure to construct or read a compact frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Wrong magic, version, length or checksum.
    Frame,
    /// Inconsistent section sizes or unused data.
    Sections,
    /// Invalid UTF-8, duplicate interned string or out-of-range string id.
    StringTable,
    /// A malformed tag, length, integer, or truncated field.
    Malformed,
    /// An object contains the same property more than once.
    DuplicateKey,
    /// A size exceeds a budget or an allocation could not be made.
    Limit(&'static str),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("compact VDT: ")?;
        f.write_str(match self {
            Self::Frame => "invalid frame or checksum",
            Self::Sections => "inconsistent sections",
            Self::StringTable => "invalid string table or index",
            Self::Malformed => "malformed value",
            Self::DuplicateKey => "duplicate object key",
            Self::Limit(what) => return write!(f, "limit exceeded for {what}"),
        })
    }
}
impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

// Remember the outer owner of each key while descending into an object.
// One reusable trail avoids an allocated hash table per short record.
#[derive(Default)]
struct Keys {
    owner: Vec<u32>,
    trail: Vec<(u32, u32)>,
}
impl Keys {
    fn insert(&mut self, i: usize, token: u32) -> Result<()> {
        let seen = &mut self.owner[i];
        if *seen == token {
            return Err(Error::DuplicateKey);
        }
        self.trail.push((i as u32, *seen));
        *seen = token;
        Ok(())
    }
    fn restore(&mut self, at: usize) {
        for (key, old) in self.trail.drain(at..) {
            self.owner[key as usize] = old;
        }
    }
}
