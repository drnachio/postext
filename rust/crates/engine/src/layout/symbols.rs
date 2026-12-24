//! Pictures set as symbols in a line of text. The composer knows nothing of
//! the publication's resources: the file and the proportions of a picture
//! travel with its span.
use super::objects;
use crate::{
    Document, Inline,
    markup::Text,
    paragraph::symbol::{ASPECT, FILE, SOURCE},
};
use std::sync::Arc;

pub(super) fn attach(text: &mut Text, doc: &Document) {
    if !text.value.contains('\u{2064}') {
        return;
    }
    let wanted = |s: &crate::markup::Span| {
        matches!(&s.role, Inline::Object(kind, _) if &**kind == "icon") && s.attrs.contains_key("resource")
    };
    if !text.spans.iter().any(wanted) {
        return;
    }
    for span in Arc::make_mut(&mut text.spans).iter_mut().filter(|s| wanted(s)) {
        let Some(resource) = doc.resource(span.attrs["resource"].trim()) else { continue };
        let spec = resource.editorial(doc);
        let media = match spec["kind"].as_str() {
            Some("bitmap") => &spec["bitmap"],
            Some("svg") => &spec["svg"],
            Some(_) => continue,
            None if spec["bitmap"].is_object() => &spec["bitmap"],
            None => &spec["svg"],
        };
        if let Some(file) = spec["file"].as_str().or_else(|| media["fileId"].as_str()) {
            span.attrs.insert(FILE.into(), file.into());
        } else if let Some(source) = media.as_str() {
            span.attrs.insert(SOURCE.into(), source.into());
        } else {
            continue;
        }
        let (width, height) = (objects::value(&media["width"], 0.), objects::value(&media["height"], 0.));
        if width > 0. && height > 0. {
            span.attrs.insert(ASPECT.into(), (width / height).to_string());
        }
    }
}
