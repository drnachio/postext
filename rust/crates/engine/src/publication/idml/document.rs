use super::{
    CancellationToken, Code, Limits, Package, Result, Warning, checkpoint,
    design::DesignMap,
    resources::Resources,
    spreads::Spreads,
    story::{self, Story},
    xml::{Budget, Element},
};
use indexmap::IndexMap;
use serde::Serialize;

/// An owned InDesign authoring model. Coordinates are in typographic points.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// Package declarations, including destinations inside stories.
    #[serde(flatten)]
    pub design: DesignMap,
    /// Original inks, styles, preferences and font names.
    #[serde(flatten)]
    pub resources: Resources,
    /// Template and ordinary spreads with their objects.
    #[serde(flatten)]
    pub layout: Spreads,
    /// Stories in design-map order.
    #[serde(with = "indexmap::map::serde_seq")]
    pub stories: IndexMap<String, Story>,
    /// Other archive members, keyed by their normalized path.
    #[serde(with = "indexmap::map::serde_seq")]
    pub files: IndexMap<String, Vec<u8>>,
    /// Recoverable issues in processing order.
    pub warnings: Vec<Warning>,
    /// First title from the XMP packet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// First creator from the XMP packet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

fn metadata(root: &Element, field: &str) -> Option<String> {
    let holder = root.descendants().find(|v| v.local() == field)?;
    let value = holder.descendants().find(|v| v.local() == "li")?.text();
    let text = value.trim();
    (!text.is_empty()).then(|| text.to_owned())
}
impl Document {
    /// Read IDML bytes in memory with the default admission limits.
    pub fn read(data: &[u8]) -> Result<Self> {
        Self::read_with(data, Limits::default(), &CancellationToken::new())
    }
    /// Open an owned document with explicit budgets and cancellation.
    /// No part of the resulting document borrows the archive.
    pub fn read_with(data: &[u8], limits: Limits, cancel: &CancellationToken) -> Result<Self> {
        Package::open_with(data, limits, cancel)?.document(limits, cancel)
    }
}
impl Package<'_> {
    /// Read the full authoring model. All XML parts share one node budget.
    /// ZIP member and expanded-byte limits were checked when opening.
    pub fn document(&self, limits: Limits, cancel: &CancellationToken) -> Result<Document> {
        const XMP: &str = "META-INF/metadata.xml";
        let mut budget = Budget::new(limits, cancel);
        let mut design = DesignMap::read(self, &mut budget)?;
        let mut warnings = Vec::new();
        let resources = Resources::read(self, &design.parts, &mut warnings, &mut budget)?;
        let layout =
            Spreads::read(self, &design.parts, resources.preferences.facing_pages, &mut warnings, &mut budget)?;
        let stories = story::read(self, &mut design, &mut warnings, &mut budget)?;
        let (title, author) = match budget.part(self, XMP) {
            Ok(Some(xml)) => (metadata(&xml.root, "title"), metadata(&xml.root, "creator")),
            Ok(None) => (None, None),
            Err(err) if matches!(err.code, Code::TooLarge | Code::Cancelled) => return Err(err),
            Err(_) => {
                warnings.push(Warning {
                    code: "metadata".into(),
                    message: "META-INF/metadata.xml cannot be read; the document has no title from it".into(),
                    part: Some(XMP.into()),
                });
                (None, None)
            }
        };
        let mut files = IndexMap::new();
        for name in self.names() {
            if name == "mimetype"
                || name.as_bytes().last_chunk::<4>().is_some_and(|ext| ext.eq_ignore_ascii_case(b".xml"))
            {
                continue;
            }
            if let Some(bytes) = self.bytes_limited(name, cancel, limits.max_part_bytes, &mut budget.remaining)? {
                files.insert(name.into(), bytes);
            }
        }
        checkpoint(cancel)?;
        Ok(Document { design, resources, layout, stories, files, warnings, title, author })
    }
}
