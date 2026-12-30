//! The values of the document tree. They read like those of `serde_json`,
//! but the names are kept in the order of writing without a hash, a short
//! text needs no allocation, and every number is a double as in 1.x.
use std::{
    borrow::Cow,
    ops::{Index, IndexMut},
};

type Key = Cow<'static, str>;

/// The bytes of a text that fits in the value.
const SHORT: usize = 22;

/// A text of the tree. Most are a word, a colour or a name.
#[derive(Clone)]
pub enum Text {
    Short(u8, [u8; SHORT]),
    Long(Box<str>),
}

impl Text {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Short(len, bytes) => std::str::from_utf8(&bytes[..usize::from(*len)]).unwrap_or_default(),
            Self::Long(text) => text,
        }
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        let mut bytes = [0; SHORT];
        match bytes.get_mut(..text.len()) {
            Some(room) => {
                room.copy_from_slice(text.as_bytes());
                Self::Short(text.len() as u8, bytes)
            }
            None => Self::Long(text.into()),
        }
    }
}

#[derive(Clone, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Number(f64),
    String(Text),
    Array(Vec<Value>),
    /// Where each letter of a paragraph comes from.
    Places(Vec<i32>),
    Object(Map),
}

static NULL: Value = Value::Null;

/// Fields in the order of writing. A record has few of them.
#[derive(Clone, Default)]
pub struct Map(Vec<(Key, Value)>);

impl Map {
    pub fn insert(&mut self, key: impl Into<Key>, value: Value) {
        let key = key.into();
        match self.get_mut(&key) {
            Some(old) => *old = value,
            None => self.push(key, value),
        }
    }
    /// Add a field that the record does not have.
    fn push(&mut self, key: Key, value: Value) {
        if self.0.capacity() == 0 {
            self.0.reserve(8);
        }
        self.0.push((key, value));
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.0.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
    /// Take a field away. The others keep their order.
    pub fn shift_remove(&mut self, key: &str) -> Option<Value> {
        let at = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.remove(at).1)
    }
    /// Give a field that the record lacks.
    pub fn missing(&mut self, key: &'static str, value: impl FnOnce() -> Value) {
        if !self.contains_key(key) {
            self.push(key.into(), value());
        }
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn extend(&mut self, other: Self) {
        other.0.into_iter().for_each(|(k, v)| self.insert(k, v));
    }
    pub fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) {
        self.0.retain(|(k, _)| keep(k));
    }
    /// The field, made if the record has none.
    fn field(&mut self, key: &'static str) -> &mut Value {
        let at = self.0.iter().position(|(k, _)| k == key).unwrap_or_else(|| {
            self.push(key.into(), Value::Null);
            self.0.len() - 1
        });
        &mut self.0[at].1
    }
    pub fn fields(&self) -> &[(Key, Value)] {
        &self.0
    }
    pub(super) fn fields_mut(&mut self) -> &mut [(Key, Value)] {
        &mut self.0
    }
}

impl Index<&str> for Map {
    type Output = Value;
    fn index(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NULL)
    }
}

impl IndexMut<&'static str> for Map {
    fn index_mut(&mut self, key: &'static str) -> &mut Value {
        self.field(key)
    }
}

impl<K: Into<Key>> FromIterator<(K, Value)> for Map {
    fn from_iter<I: IntoIterator<Item = (K, Value)>>(items: I) -> Self {
        let mut out = Self::default();
        items.into_iter().for_each(|(k, v)| out.insert(k, v));
        out
    }
}

impl Value {
    /// A long list of places in the source, or an ordinary one if some place
    /// is too far.
    pub fn places(list: Vec<usize>) -> Self {
        let short: Result<Vec<i32>, _> = list.iter().map(|&n| i32::try_from(n)).collect();
        short.map_or_else(|_| list.into(), Self::Places)
    }
    pub fn get(&self, key: &str) -> Option<&Self> {
        self.as_object()?.get(key)
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Self> {
        self.as_object_mut()?.get_mut(key)
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }
    pub fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }
    pub fn as_object(&self) -> Option<&Map> {
        if let Self::Object(fields) = self { Some(fields) } else { None }
    }
    pub fn as_object_mut(&mut self) -> Option<&mut Map> {
        if let Self::Object(fields) = self { Some(fields) } else { None }
    }
    pub fn as_array(&self) -> Option<&Vec<Self>> {
        if let Self::Array(items) = self { Some(items) } else { None }
    }
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Self>> {
        if let Self::Array(items) = self { Some(items) } else { None }
    }
    pub fn as_str(&self) -> Option<&str> {
        if let Self::String(text) = self { Some(text.as_str()) } else { None }
    }
    pub fn as_f64(&self) -> Option<f64> {
        if let Self::Number(n) = self { Some(*n) } else { None }
    }
    pub fn as_u64(&self) -> Option<u64> {
        self.as_f64().filter(|n| *n >= 0. && n.fract() == 0.).map(|n| n as u64)
    }
}

impl Index<&str> for Value {
    type Output = Self;
    fn index(&self, key: &str) -> &Self {
        self.get(key).unwrap_or(&NULL)
    }
}

impl IndexMut<&'static str> for Value {
    /// The field, made if the record has none.
    fn index_mut(&mut self, key: &'static str) -> &mut Self {
        if !matches!(self, Self::Object(_)) {
            *self = Self::Object(Map::default());
        }
        let Self::Object(fields) = self else { unreachable!() };
        fields.field(key)
    }
}

impl Index<usize> for Value {
    type Output = Self;
    fn index(&self, at: usize) -> &Self {
        self.as_array().and_then(|items| items.get(at)).unwrap_or(&NULL)
    }
}

impl PartialEq for Value {
    /// Two records are the same whatever the order of their fields.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::String(a), Self::String(b)) => a.as_str() == b.as_str(),
            (Self::Array(a), Self::Array(b)) => a == b,
            (Self::Places(a), Self::Places(b)) => a == b,
            (Self::Object(a), Self::Object(b)) => {
                a.0.len() == b.0.len() && a.0.iter().all(|(k, v)| b.get(k).is_some_and(|w| v == w))
            }
            _ => false,
        }
    }
}

impl PartialEq<str> for Value {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == Some(other)
    }
}
impl PartialEq<&str> for Value {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == Some(other)
    }
}
impl PartialEq<bool> for &Value {
    fn eq(&self, other: &bool) -> bool {
        *self == other
    }
}
impl PartialEq<bool> for Value {
    fn eq(&self, other: &bool) -> bool {
        matches!(self, Self::Bool(on) if on == other)
    }
}

macro_rules! numbers {
    ($($kind:ty)*) => {$(
        impl From<$kind> for Value {
            fn from(n: $kind) -> Self {
                Self::Number(n as f64)
            }
        }
        impl PartialEq<$kind> for Value {
            fn eq(&self, other: &$kind) -> bool {
                self.as_f64() == Some(*other as f64)
            }
        }
        impl From<&$kind> for Value {
            fn from(n: &$kind) -> Self {
                Self::Number(*n as f64)
            }
        }
    )*};
}
numbers!(f64 f32 i32 i64 u8 u16 u32 u64 usize isize);

impl From<bool> for Value {
    fn from(on: bool) -> Self {
        Self::Bool(on)
    }
}
impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::String(text.into())
    }
}
impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::String(if text.len() > SHORT { Text::Long(text.into()) } else { text.as_str().into() })
    }
}
impl From<&String> for Value {
    fn from(text: &String) -> Self {
        text.as_str().into()
    }
}
impl From<Cow<'_, str>> for Value {
    fn from(text: Cow<'_, str>) -> Self {
        text.as_ref().into()
    }
}
impl From<&std::sync::Arc<str>> for Value {
    fn from(text: &std::sync::Arc<str>) -> Self {
        text.as_ref().into()
    }
}
impl From<&Value> for Value {
    fn from(value: &Value) -> Self {
        value.clone()
    }
}
impl From<Map> for Value {
    fn from(fields: Map) -> Self {
        Self::Object(fields)
    }
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}
impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(items: Vec<T>) -> Self {
        items.into_iter().collect()
    }
}
impl<T: Clone + Into<Value>> From<&[T]> for Value {
    fn from(items: &[T]) -> Self {
        items.iter().cloned().collect()
    }
}
impl<T: Into<Value>, const N: usize> From<[T; N]> for Value {
    fn from(items: [T; N]) -> Self {
        items.into_iter().collect()
    }
}
impl<K: ToString, T: Into<Value>> From<std::collections::BTreeMap<K, T>> for Value {
    fn from(fields: std::collections::BTreeMap<K, T>) -> Self {
        Self::Object(fields.into_iter().map(|(k, v)| (k.to_string(), v.into())).collect())
    }
}
impl From<&crate::markup::Attributes> for Value {
    fn from(attrs: &crate::markup::Attributes) -> Self {
        Self::Object(attrs.iter().map(|(k, v)| (k.to_string(), v.into())).collect())
    }
}
impl<T: Into<Value>> FromIterator<T> for Value {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Self::Array(items.into_iter().map(Into::into).collect())
    }
}

/// A setting or a front matter field that goes to the tree as it is.
impl From<&serde_json::Value> for Value {
    fn from(value: &serde_json::Value) -> Self {
        use serde_json::Value as Json;
        match value {
            Json::Null => Self::Null,
            Json::Bool(on) => Self::Bool(*on),
            Json::Number(n) => Self::Number(n.as_f64().unwrap_or(f64::NAN)),
            Json::String(text) => text.into(),
            Json::Array(items) => items.iter().collect(),
            Json::Object(fields) => fields.into(),
        }
    }
}
impl From<serde_json::Value> for Value {
    fn from(value: serde_json::Value) -> Self {
        (&value).into()
    }
}
impl From<&serde_json::Map<String, serde_json::Value>> for Value {
    fn from(fields: &serde_json::Map<String, serde_json::Value>) -> Self {
        Self::Object(fields.into())
    }
}
impl From<&serde_json::Map<String, serde_json::Value>> for Map {
    fn from(fields: &serde_json::Map<String, serde_json::Value>) -> Self {
        fields.iter().map(|(k, v)| (k.clone(), v.into())).collect()
    }
}

fn integer(n: f64) -> bool {
    n.fract() == 0. && n.abs() < 9e15 && !(n == 0. && n.is_sign_negative())
}

// A session can send a short measurement straight to its output buffer.
// Borrow keys and short words instead of allocating and hashing them again
// in a second object tree. Match the numeric spelling of the conversion.
impl serde_core::Serialize for Value {
    fn serialize<S: serde_core::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Bool(value) => serializer.serialize_bool(*value),
            Self::Number(n) if integer(*n) => serializer.serialize_i64(*n as i64),
            Self::Number(n) => serializer.serialize_f64(*n),
            Self::String(s) => serializer.serialize_str(s.as_str()),
            Self::Array(list) => serializer.collect_seq(list),
            Self::Places(list) => serializer.collect_seq(list),
            Self::Object(Map(entries)) => {
                serializer.collect_map(entries.iter().map(|(key, value)| (key.as_ref(), value)))
            }
        }
    }
}

impl From<&Value> for serde_json::Value {
    fn from(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(on) => Self::Bool(*on),
            // A whole number is written without a fraction, as in 1.x.
            Value::Number(n) if integer(*n) => (*n as i64).into(),
            Value::Number(n) => (*n).into(),
            Value::String(text) => text.as_str().into(),
            Value::Array(items) => Self::Array(items.iter().map(Into::into).collect()),
            Value::Places(list) => Self::Array(list.iter().map(|&n| n.into()).collect()),
            Value::Object(Map(fields)) => Self::Object(fields.iter().map(|(k, v)| (k.to_string(), v.into())).collect()),
        }
    }
}
impl From<Value> for serde_json::Value {
    fn from(value: Value) -> Self {
        (&value).into()
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        serde_json::Value::from(self).fmt(f)
    }
}

/// `serde_json::json!` for these values.
macro_rules! json {
    ({ $($fields:tt)* }) => {{
        #[allow(unused_mut)]
        let mut map = $crate::tree::value::Map::default();
        $crate::tree::value::fields!(map; $($fields)*);
        $crate::tree::value::Value::Object(map)
    }};
    ([ $($items:tt)* ]) => {{
        #[allow(unused_mut)]
        let mut list: Vec<$crate::tree::value::Value> = vec![];
        $crate::tree::value::items!(list; $($items)*);
        $crate::tree::value::Value::Array(list)
    }};
    ($value:expr) => {
        $crate::tree::value::Value::from($value)
    };
}

/// The fields of a record, one by one: its value is a record, a list or an
/// expression.
macro_rules! fields {
    ($map:ident; $(,)?) => {};
    ($map:ident; $key:tt : { $($inner:tt)* } $(, $($rest:tt)*)?) => {
        $map.insert($key, $crate::tree::value::json!({ $($inner)* }));
        $($crate::tree::value::fields!($map; $($rest)*);)?
    };
    ($map:ident; $key:tt : [ $($inner:tt)* ] $(, $($rest:tt)*)?) => {
        $map.insert($key, $crate::tree::value::json!([ $($inner)* ]));
        $($crate::tree::value::fields!($map; $($rest)*);)?
    };
    ($map:ident; $key:tt : $value:expr $(, $($rest:tt)*)?) => {
        $map.insert($key, $crate::tree::value::Value::from($value));
        $($crate::tree::value::fields!($map; $($rest)*);)?
    };
}

macro_rules! items {
    ($list:ident; $(,)?) => {};
    ($list:ident; { $($inner:tt)* } $(, $($rest:tt)*)?) => {
        $list.push($crate::tree::value::json!({ $($inner)* }));
        $($crate::tree::value::items!($list; $($rest)*);)?
    };
    ($list:ident; $value:expr $(, $($rest:tt)*)?) => {
        $list.push($crate::tree::value::Value::from($value));
        $($crate::tree::value::items!($list; $($rest)*);)?
    };
}

pub(crate) use {fields, items, json};
