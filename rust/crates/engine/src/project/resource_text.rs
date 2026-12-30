//! Text belongs to a field in a specific edition. Base IDs address
//! resources, while field offsets are independent of chapter offsets.
use super::{BTreeMap, Document, Error, Project, Resource, Result, Value, array, json, locale};
use crate::Offset;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

/// One source inside a resource. Row and column are zero based, before
/// any pagination, repeated header or visual reordering.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ResourceField {
    /// Author's caption without a generated label or number.
    Caption,
    /// Editorial note attached to the resource.
    Note,
    /// Text alternative for non-text content.
    Alt,
    /// Text stored as the content of a table cell.
    Cell {
        /// Logical row.
        row: usize,
        /// Logical column.
        column: usize,
    },
}
impl fmt::Display for ResourceField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cell { row, column } => write!(f, "cell:{row}:{column}"),
            Self::Alt => f.write_str("alt"),
            _ => f.write_str(self.property()),
        }
    }
}

/// A stable field name within one edition. A chapter reference to this
/// resource has a different address, even when it paints the field.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ResourceTarget {
    /// Edition-local resource ID.
    pub id: Arc<str>,
    /// Field containing the source text.
    pub field: ResourceField,
}
impl ResourceTarget {
    /// Identify a field without consulting the project or loading assets.
    pub fn new(id: impl Into<Arc<str>>, field: ResourceField) -> Self {
        Self { id: id.into(), field }
    }
    /// Borrow the effective wording. An omitted caption, note or text
    /// alternative is empty. Missing cells and non-text fields return None.
    pub fn text<'a>(&self, doc: &'a Document) -> Option<&'a str> {
        doc.resource(&self.id)?.text(self.field)
    }
    /// Resolve a byte offset within this field only. Rejects split scalars.
    pub fn at_byte(&self, doc: &Document, byte: usize) -> Result<Offset> {
        let prefix = self.text(doc).and_then(|s| s.get(..byte)).ok_or(Error::InvalidPosition)?;
        Ok(Offset::len_of(prefix))
    }
    /// Resolve a UTF-16 position in the raw text, including markup.
    /// Offsets inside surrogate pairs and missing fields return an error.
    pub fn at_utf16(&self, doc: &Document, units: usize) -> Result<Offset> {
        let text = self.text(doc).ok_or(Error::InvalidPosition)?;
        let utf8 = crate::source::byte_of(text, units).ok_or(Error::InvalidPosition)?;
        Ok(Offset { utf8, utf16: units })
    }
}

impl ResourceField {
    fn property(self) -> &'static str {
        match self {
            Self::Caption => "caption",
            Self::Note => "note",
            Self::Alt => "altText",
            Self::Cell { .. } => "table",
        }
    }
    pub(crate) fn value(self, spec: &Value) -> Option<&str> {
        match self {
            Self::Cell { row, column } => {
                spec["table"]["model"]["rows"].get(row)?.get(column)?.get("content")?.as_str()
            }
            _ => match &spec[self.property()] {
                Value::Null => Some(""),
                v => v.as_str(),
            },
        }
    }
    /// Set an existing text field in a resource declaration. Captions,
    /// notes and alternatives may be absent. Cell addresses must already
    /// refer to text. Keeps other fields, formatting and extensions intact.
    pub fn set(self, spec: &mut Value, text: &str) -> Result<()> {
        if !spec.is_object() || self.value(spec).is_none() {
            return Err(Error::InvalidPosition);
        }
        match self {
            Self::Cell { row, column } => spec["table"]["model"]["rows"][row][column]["content"] = text.into(),
            _ => spec[self.property()] = text.into(),
        }
        Ok(())
    }
}
impl Resource {
    /// Source text for the selected edition, without a generated prefix.
    pub fn text(&self, field: ResourceField) -> Option<&str> {
        field.value(&self.spec)
    }
}

fn locations(list: &Value) -> BTreeMap<String, Option<usize>> {
    let mut ids = BTreeMap::new();
    for (i, spec) in array(list).iter().enumerate() {
        if let Some(id) = spec["id"].as_str() {
            ids.entry(id.to_owned()).and_modify(|v| *v = None).or_insert(Some(i));
        }
    }
    ids
}

struct Destination {
    shared: BTreeMap<String, Option<usize>>,
    local: BTreeMap<String, Option<usize>>,
    key: Option<String>,
    home: bool,
}
impl Destination {
    fn new(project: &Project) -> Self {
        let manifest = project.manifest.get();
        let edition = locale::edition(manifest, Some(&project.tag));
        // A selected translation without a declared home cannot take
        // ownership of the shared wording. Keep flat manuscripts flat.
        let home = manifest["locale"].as_str().filter(|s| !s.trim().is_empty()).map_or_else(
            || edition.wording_key.is_none() && !manifest["markdown"].is_object() && !manifest["chapters"].is_object(),
            |tag| tag.eq_ignore_ascii_case(&project.tag),
        );
        let key = edition.wording_key.map(str::to_owned).or_else(|| (!home).then(|| project.tag.clone()));
        Self { shared: locations(&manifest["resources"]), local: locations(&edition.wording["resources"]), key, home }
    }
    fn assign(&mut self, project: &mut Project, i: usize, field: ResourceField, text: &str) -> Result<()> {
        let spec = &mut Arc::make_mut(&mut project.resources)[i].spec;
        let id = spec["id"].as_str().ok_or(Error::InvalidPosition)?;
        let ambiguous = || Error::Manifest(format!("ambiguous resource declaration {id}"));
        let shared = self.shared.get(id).copied().flatten().ok_or_else(ambiguous)?;
        let manifest = project.manifest.get_mut();
        let dest = if let Some(key) = &self.key {
            let at = self.local.get(id).copied().map(|pos| pos.ok_or_else(ambiguous)).transpose()?;
            if self.home
                && at.is_none_or(|j| manifest["localized"][key]["resources"][j].get(field.property()).is_none())
            {
                &mut manifest["resources"][shared]
            } else {
                let list = &mut manifest["localized"][key]["resources"];
                let j = if let Some(at) = at {
                    at
                } else {
                    if list.is_null() {
                        *list = json!([]);
                    }
                    let values = list.as_array_mut().ok_or_else(ambiguous)?;
                    let j = values.len();
                    values.push(json!({"id":id}));
                    self.local.insert(id.to_owned(), Some(j));
                    j
                };
                if matches!(field, ResourceField::Cell { .. }) && list[j]["table"]["model"]["rows"].is_null() {
                    // Copy only on first edit of an inherited table. The
                    // effective table includes the translation's styling.
                    list[j]["table"] = spec["table"].clone();
                }
                &mut list[j]
            }
        } else {
            &mut manifest["resources"][shared]
        };
        field.set(dest, text)?;
        field.set(spec, text)
    }
}

impl Document {
    /// Change one UTF-8 byte range in an edition's resource text. Offsets
    /// must be Unicode scalar boundaries in the original field.
    pub fn replace_resource(&self, target: &ResourceTarget, bytes: Range<usize>, text: &str) -> Result<Self> {
        let current = target.text(self).ok_or(Error::InvalidPosition)?;
        if current.get(bytes.clone()).is_none() {
            return Err(Error::InvalidPosition);
        }
        let mut next = current.to_owned();
        next.replace_range(bytes, text);
        self.with_resource_texts([(target, next.as_str())])
    }

    /// Adopt complete field texts in a single immutable revision. Each
    /// address may occur once. No chapter source or asset is reloaded.
    /// A translation inherits untouched fields and keeps its corrections
    /// under its own language. Saving includes these changes.
    pub fn with_resource_texts<'a>(
        &self,
        updates: impl IntoIterator<Item = (&'a ResourceTarget, &'a str)>,
    ) -> Result<Self> {
        let mut batch: BTreeMap<usize, BTreeMap<ResourceField, &str>> = BTreeMap::new();
        for (target, text) in updates {
            let &index = self.project.resource_map.get(target.id.as_ref()).ok_or(Error::InvalidPosition)?;
            self.project.resources[index].text(target.field).ok_or(Error::InvalidPosition)?;
            if text.len() > self.project.limits.manifest_bytes {
                return Err(Error::Limit("resource text"));
            }
            if batch.entry(index).or_default().insert(target.field, text).is_some() {
                return Err(Error::Manifest("duplicate resource text update".into()));
            }
        }
        batch.retain(|i, fields| {
            fields.retain(|&field, value| self.project.resources[*i].text(field) != Some(*value));
            !fields.is_empty()
        });
        if batch.is_empty() {
            return Ok(self.clone());
        }
        let mut dest = Destination::new(&self.project);
        let mut project = (*self.project).clone();
        for (i, fields) in batch {
            for (field, text) in fields {
                dest.assign(&mut project, i, field, text)?;
            }
        }
        project.manifest_modified = true;
        Ok(Self {
            project: project.into(),
            chapters: self.chapters.clone(),
            revision: self.revision + 1,
            glossary: Default::default(),
        })
    }
}
