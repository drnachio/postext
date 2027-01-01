//! Match Markdown addresses in the project catalog, independently of
//! filesystem access and raster decoding.
use super::{Document, Resource, Value, json};
use crate::{Block, BlockKind, markup::FigureWords};
use std::borrow::Cow;

pub(crate) fn decode_url(s: &str, component: bool) -> Option<String> {
    let b = s.as_bytes();
    let mut buffer = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let code = u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?;
            if component || !b";/?:@&=+$,#".contains(&code) {
                buffer.push(code);
                i += 3;
                continue;
            }
        }
        buffer.push(b[i]);
        i += 1;
    }
    String::from_utf8(buffer).ok()
}

/// Resolve URL escaping and remove the query and fragment of an image
/// reference. This only forms a lookup key. It is not a trusted file path.
pub fn picture_path(address: &str) -> String {
    let s = address.trim().split(['?', '#']).next().unwrap_or_default();
    let decoded = decode_url(s, false);
    let s = decoded.as_deref().unwrap_or(s);
    s.strip_prefix("./").unwrap_or(s).replace('\\', "/")
}
impl Resource {
    /// Apply one chapter's wording to the selected catalog entry. Omitted
    /// words inherit the edition value, including any short caption.
    pub fn with_figure_words(&self, words: Option<&FigureWords>) -> Cow<'_, Value> {
        let Some(words) = words else { return Cow::Borrowed(self.metadata()) };
        let mut spec = self.metadata().clone();
        if let Some(word) = &words.alt {
            spec["altText"] = word.text.as_ref().into();
            // The GFM adapter also understands the older alt spelling.
            if spec.get("alt").is_some() {
                spec["alt"] = spec["altText"].clone();
            }
        }
        if let Some(word) = &words.caption {
            spec["caption"] = word.text.as_ref().into();
            if let Some(short) = &word.short {
                spec["listCaption"] = short.as_ref().into();
            }
        }
        if let Some(word) = &words.note {
            spec["note"] = word.text.as_ref().into();
        }
        Cow::Owned(spec)
    }
}
impl Document {
    /// Match an image by original address, normalized address, file or stem,
    /// in that order. No resource data is opened.
    pub fn picture(&self, address: &str) -> Option<&Resource> {
        let path = picture_path(address);
        if path.is_empty() {
            return None;
        }
        let image =
            |r: &Resource| matches!(r.metadata()["kind"].as_str(), Some("bitmap" | "svg")) && r.file().is_some();
        let base = path.rsplit('/').next()?;
        let stem = base.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map_or(base, |(s, _)| s);
        self.resources()
            .iter()
            .find(|r| image(r) && (r.id() == address || r.id() == path))
            .or_else(|| {
                self.resources().iter().find(|r| {
                    image(r)
                        && r.file().is_some_and(|s| {
                            s.strip_suffix(&path).is_some_and(|head| head.is_empty() || head.ends_with('/'))
                        })
                })
            })
            .or_else(|| self.resource(stem).filter(|r| image(r)))
    }

    /// The original picture of a Markdown placement. Hosts can supply its
    /// file by catalogue id while the figure keeps its own reference key.
    pub(crate) fn markdown_picture(&self, block: &Block) -> Option<&Resource> {
        let model = block.model.as_deref().filter(|m| m["kind"] == "image")?;
        self.picture(model["file"].as_str()?)
    }

    /// The effective resource for a block, including inline Markdown tables
    /// and figures. A referenced image keeps its own alt text, placement and
    /// caption independently of the catalog entry. The parsed block is never
    /// mutated, so it remains reusable across editions.
    pub fn block_resource<'a>(&'a self, block: &'a Block) -> Option<Cow<'a, Value>> {
        let BlockKind::Resource(key) = &block.kind else { return None };
        let Some(model) = block.model.as_deref().filter(|m| m["kind"] != "figure") else {
            let words = block.figure.as_ref().and_then(|f| f.displayed.as_deref());
            return self.resource(key).map(|r| r.with_figure_words(words));
        };
        if model["kind"] == "diagram" {
            return Some(Cow::Owned(super::diagrams::fence(block, model, self.config())));
        }
        if block.has_table_gaps() {
            return Some(Cow::Owned(exercise_table(model, self.config())));
        }
        if model["kind"] != "image" {
            return Some(Cow::Borrowed(model));
        }
        let Some(picture) = self.markdown_picture(block) else {
            // The name after an image can be that of a picture of the book.
            return self.resource(key).map(|r| r.with_figure_words(None));
        };
        let mut spec = picture.metadata().clone();
        for field in ["caption", "note", "placement"] {
            spec.as_object_mut()?.shift_remove(field);
        }
        spec["id"] = key.as_ref().into();
        if let Some(alt) = model["alt"].as_str().filter(|s| !s.is_empty()) {
            spec["alt"] = alt.into();
            if spec.get("altText").is_some() {
                spec["altText"] = alt.into();
            }
            spec["decorative"] = false.into();
        }
        if let Some(link) = model.get("link") {
            spec["link"] = link.clone();
        }
        if let Some(title) = model["title"].as_str().filter(|s| !s.is_empty()) {
            spec["caption"] = title.into();
            spec["typeId"] = "figure".into();
        } else {
            let position = self.config()["markdown"]["figurePlacement"].as_str().unwrap_or("here");
            spec["placement"] = json!({"position":position});
            spec["typeId"] = "unnumbered".into();
        }
        Some(Cow::Owned(spec))
    }
}

/// Keep source markup in the parsed chapter only. A table can travel as
/// metadata without the laid-out cells, for instance in an exchange tree.
/// Replace just the recognised questions, preserving literal brackets,
/// links, code, emphasis and other cell markup around them.
fn exercise_table(model: &Value, cfg: &Value) -> Value {
    let teacher = crate::exercises::DigitalSettings::is_teacher(cfg);
    let mut table = model.clone();
    let rows = table["table"]["model"]["rows"].as_array_mut();
    for cell in rows.into_iter().flatten().filter_map(Value::as_array_mut).flatten() {
        let Some(raw) = cell["content"].as_str().filter(|s| s.contains("[[")) else { continue };
        let parsed = crate::Parser::cell_contents(raw, cfg, true);
        let source: Vec<_> = raw.encode_utf16().collect();
        let mut visible = Vec::with_capacity(source.len());
        let mut at = 0;
        for span in parsed.spans.iter() {
            if let crate::Inline::Object(kind, inner) = &span.role
                && kind.as_ref() == "gap"
                && let Some(range) = parsed.original_range(span.range.clone())
            {
                visible.extend_from_slice(&source[at..range.start]);
                visible.extend(crate::exercises::gap_label(inner, teacher).encode_utf16());
                at = range.end;
            }
        }
        if at > 0 {
            visible.extend_from_slice(&source[at..]);
            cell["content"] = String::from_utf16_lossy(&visible).into();
        }
    }
    table
}
