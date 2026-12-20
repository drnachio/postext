//! Document-wide definitions, before resolving story-local destinations.
mod languages;
mod model;
mod parts;
use super::{
    CancellationToken, Code, Error, Limits, Package, Result, package,
    xml::{Budget, Element, Part},
};
use indexmap::IndexMap;
pub use languages::language_tag;
pub use model::*;

pub(super) fn plain(value: &str) -> &str {
    value.strip_prefix("$ID/").unwrap_or(value)
}
pub(super) fn reference(value: &str) -> Option<&str> {
    (!matches!(value, "" | "n")).then_some(value)
}

impl Element {
    pub(super) fn string(&self, key: &str) -> String {
        self.attr(key).unwrap_or_default().into()
    }
    pub(super) fn plain(&self, key: &str) -> String {
        plain(self.attr(key).unwrap_or_default()).into()
    }
    pub(super) fn reference(&self, key: &str) -> Option<String> {
        self.attr(key).and_then(reference).map(String::from)
    }
    pub(super) fn property_text(&self, key: &str) -> Option<String> {
        self.property(key).map(|p| p.text().trim().to_owned()).filter(|s| !s.is_empty())
    }
    pub(super) fn labels(&self) -> Option<IndexMap<String, String>> {
        let pairs = self
            .property("Label")?
            .named("KeyValuePair")
            .map(|x| (x.string("Key"), x.string("Value")))
            .collect::<IndexMap<_, _>>();
        (!pairs.is_empty()).then_some(pairs)
    }
}

fn product(doc: &Part) -> Option<String> {
    for pi in doc.prolog.iter().filter(|x| x.pi == "aid") {
        for (start, _) in pi.data.match_indices("product") {
            if start > 0 && !pi.data[..start].ends_with(char::is_whitespace) {
                continue;
            }
            let tail = pi.data[start + 7..].trim_start();
            if let Some(q) = tail.strip_prefix('=').and_then(|v| v.trim_start().strip_prefix('"'))
                && let Some((name, _)) = q.split_once('"')
                && !name.is_empty()
            {
                return Some(name.into());
            }
        }
    }
    None
}

fn bookmarks(el: &Element) -> Vec<Bookmark> {
    el.named("Bookmark")
        .map(|b| Bookmark {
            name: b.string("Name"),
            destination: b.reference("Destination").unwrap_or_default(),
            children: bookmarks(b),
        })
        .collect()
}
fn topics(el: &Element, path: &mut Vec<String>, out: &mut IndexMap<String, Topic>) {
    for item in el.named("Topic") {
        let name = item.string("Name");
        if let Some(key) = item.attr("Self").filter(|s| !s.is_empty() && !out.contains_key(*s)) {
            let cross_references = item
                .named("CrossReference")
                .map(|x| {
                    let custom = x.plain("CustomTypeString");
                    IndexReference {
                        kind: x.string("CrossReferenceType"),
                        topic: x.reference("ReferencedTopic").unwrap_or_default(),
                        custom_text: (!custom.is_empty()).then_some(custom),
                    }
                })
                .collect();
            out.insert(
                key.into(),
                Topic {
                    id: key.into(),
                    name: name.clone(),
                    sort_order: item.string("SortOrder"),
                    path: path.clone(),
                    cross_references,
                },
            );
        }
        path.push(name);
        topics(item, path, out);
        path.pop();
    }
}

pub(super) fn destination(el: &Element) -> Option<Destination> {
    use DestinationKind::*;
    let kind = match el.local() {
        "HyperlinkURLDestination" => Url,
        "HyperlinkPageDestination" => Page,
        "HyperlinkExternalPageDestination" => External,
        "HyperlinkTextDestination" => Text,
        "ParagraphDestination" => Paragraph,
        _ => return None,
    };
    Some(Destination {
        id: el.string("Self"),
        name: el.string("Name"),
        kind,
        url: if kind == Url { el.attr("DestinationURL").map(String::from) } else { None },
        page: if kind == Page { el.reference("DestinationPage") } else { None },
        story: None,
        document_path: if kind == External {
            el.attr("DocumentPath").filter(|s| !s.is_empty()).map(|s| plain(s).into())
        } else {
            None
        },
        page_index: if kind == External { el.number("DestinationPageIndex") } else { None },
    })
}
fn section(el: &Element) -> Section {
    Section {
        id: el.string("Self"),
        page_start: el.reference("PageStart").unwrap_or_default(),
        length: el.number("Length").unwrap_or(0.0).round().max(0.0) as usize,
        continue_numbering: el.boolean("ContinueNumbering").unwrap_or(true),
        page_number_start: el.number("PageNumberStart"),
        page_number_style: el
            .property_text("PageNumberStyle")
            .or_else(|| el.attr("PageNumberStyle").filter(|v| !v.is_empty()).map(String::from))
            .unwrap_or_else(|| "Arabic".into()),
        prefix: el.string("SectionPrefix"),
        include_prefix: el.boolean("IncludeSectionPrefix") == Some(true),
        marker: el.string("Marker"),
    }
}
fn visibility(el: &Element) -> IndexMap<String, bool> {
    let mut out = IndexMap::new();
    if let Some(list) = el.property("SetConditions") {
        for pair in list.named("ListItem") {
            let mut values = pair.named("ListItem").map(|v| v.text().trim().to_owned());
            if let Some(id) = values.next().filter(|s| !s.is_empty()) {
                out.insert(id, values.next().as_deref() == Some("true"));
            }
        }
        for pair in list.named("VisibilityPair") {
            if let Some(id) = pair.attr("Condition").filter(|s| !s.is_empty()) {
                out.insert(id.into(), pair.boolean("Visibility") != Some(false));
            }
        }
    }
    out
}
impl DesignMap {
    pub(super) fn read(pkg: &Package<'_>, budget: &mut Budget<'_>) -> Result<Self> {
        let part =
            budget.part(pkg, "designmap.xml")?.ok_or_else(|| Error::new(Code::MissingPart, "missing design map"))?;
        let root = &part.root;
        if root.local() != "Document" {
            return Err(Error::new(Code::Malformed, "expected a Document root").at("designmap.xml"));
        }
        let mut map = Self {
            dom_version: root.string("DOMVersion"),
            bookmarks: bookmarks(root),
            story_list: root.attr("StoryList").unwrap_or_default().split_whitespace().map(String::from).collect(),
            product: product(&part),
            name: root.attr("Name").filter(|s| !s.is_empty()).map(String::from),
            cmyk_profile: root.attr("CMYKProfile").filter(|s| !s.is_empty()).map(|s| plain(s).into()),
            rgb_profile: root.attr("RGBProfile").filter(|s| !s.is_empty()).map(|s| plain(s).into()),
            ..Default::default()
        };
        for el in root.elements() {
            let tag = el.local();
            if let Some(src) = el.attr("src")
                && el.name.contains(':')
            {
                if package::path(src).is_none() {
                    return Err(Error::new(Code::UnsafePath, "part reference leaves package").at(src));
                }
                map.parts.insert(tag, src);
                continue;
            }
            map.push(el);
        }
        Ok(map)
    }

    fn push(&mut self, el: &Element) {
        let key = el.attr("Self").unwrap_or("");
        let name = || el.string("Name");
        if let Some(d) = destination(el) {
            if !key.is_empty() {
                self.destinations.entry(key.into()).or_insert(d);
            }
            return;
        }
        match el.local() {
            "Language" if !key.is_empty() => {
                let name = el.plain("Name");
                self.languages.insert(key.into(), Language { tag: language_tag(&name), name });
            }
            "Layer" => self.layers.push(Layer {
                id: key.into(),
                name: name(),
                visible: el.boolean("Visible") != Some(false),
                locked: el.boolean("Locked") == Some(true),
                printable: el.boolean("Printable") != Some(false),
                ignore_wrap: el.boolean("IgnoreWrap") == Some(true),
            }),
            "Section" => self.sections.push(section(el)),
            "Hyperlink" => self.hyperlinks.push(Hyperlink {
                id: key.into(),
                name: name(),
                source: el.reference("Source").unwrap_or_default(),
                destination: el
                    .property_text("Destination")
                    .filter(|s| s != "n")
                    .or_else(|| el.reference("Destination")),
                hidden: el.boolean("Hidden") == Some(true),
            }),
            "Index" => topics(el, &mut Vec::new(), &mut self.topics),
            "Condition" if !key.is_empty() => {
                self.conditions.entry(key.into()).or_insert_with(|| Condition {
                    id: key.into(),
                    name: name(),
                    visible: el.boolean("Visible") != Some(false),
                    label: el.labels(),
                });
            }
            "ConditionSet" if !key.is_empty() => {
                self.condition_sets.push(ConditionSet { id: key.into(), name: name(), visibility: visibility(el) })
            }
            "ConditionalTextPreference" => {
                if let Some(s) = el.reference("ActiveConditionSet") {
                    self.active_condition_set = Some(s)
                }
            }
            "TextVariable" if !key.is_empty() => {
                self.text_variables.entry(key.into()).or_insert_with(|| Variable {
                    name: name(),
                    kind: el.string("VariableType"),
                    contents: el
                        .child("CustomTextVariablePreference")
                        .and_then(|v| v.attr("Contents"))
                        .map(|v| plain(v).into()),
                });
            }
            "CrossReferenceFormat" if !key.is_empty() => {
                self.cross_reference_formats.entry(key.into()).or_insert_with(|| ReferenceFormat {
                    name: name(),
                    blocks: el
                        .named("BuildingBlock")
                        .map(|b| {
                            let text = b.plain("CustomText");
                            BuildingBlock { kind: b.string("BlockType"), text: (!text.is_empty()).then_some(text) }
                        })
                        .collect(),
                });
            }
            "NumberingList" if !key.is_empty() => {
                self.numbering_lists.entry(key.into()).or_insert_with(|| NumberingList {
                    id: key.into(),
                    name: el.plain("Name"),
                    continue_across_stories: el.boolean("ContinueNumbersAcrossStories") == Some(true),
                    continue_across_documents: el.boolean("ContinueNumbersAcrossDocuments") == Some(true),
                });
            }
            _ => {}
        }
    }
}

impl Package<'_> {
    /// Read the design map alone. Its references do not require reading
    /// the stories, spreads or resources that they identify.
    pub fn design_map(&self, limits: Limits, cancel: &CancellationToken) -> Result<DesignMap> {
        DesignMap::read(self, &mut Budget::new(limits, cancel))
    }
}
