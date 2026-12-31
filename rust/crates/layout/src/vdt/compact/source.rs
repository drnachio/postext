//! Borrowing input for the PVDT encoder. A producer with its own ordered
//! records can present one node at a time without making a second tree.
use super::Value;

/// An ordered tree that can be inspected without allocating storage for
/// its child nodes. A node must expose the same value throughout encoding.
pub trait ValueSource: Sized {
    /// The field names used in an object.
    type Key: AsRef<str>;

    /// Borrow this node and its immediate children.
    fn view(&self) -> ValueRef<'_, Self>;
}

/// A borrowed node in the PVDT v1 value model. The encoder chooses the
/// same specializations and property order as for [Value].
#[non_exhaustive]
pub enum ValueRef<'a, V: ValueSource> {
    /// Explicit null.
    Null,
    /// An own property or array slot whose value is undefined.
    Undefined,
    /// A boolean.
    Bool(bool),
    /// A number, including nonfinite values and negative zero.
    Number(f64),
    /// A UTF-8 string.
    String(&'a str),
    /// Bytes of a Uint8Array.
    Bytes(&'a [u8]),
    /// Ordered array.
    Array(&'a [V]),
    /// Dense signed integer array.
    Integers(&'a [i32]),
    /// Enumerable properties, in insertion order, with unique names.
    Object(&'a [(V::Key, V)]),
    /// Exact ordered object containing x, y, width and height.
    Bounds([f64; 4]),
}

impl<'s> ValueSource for Value<'s> {
    type Key = &'s str;

    fn view(&self) -> ValueRef<'_, Self> {
        match self {
            Self::Null => ValueRef::Null,
            Self::Undefined => ValueRef::Undefined,
            Self::Bool(b) => ValueRef::Bool(*b),
            Self::Number(n) => ValueRef::Number(*n),
            Self::String(s) => ValueRef::String(s),
            Self::Bytes(b) => ValueRef::Bytes(b),
            Self::Array(list) => ValueRef::Array(list),
            Self::Integers(list) => ValueRef::Integers(list),
            Self::Object(fields) => ValueRef::Object(fields),
            Self::Bounds(b) => ValueRef::Bounds(*b),
        }
    }
}
