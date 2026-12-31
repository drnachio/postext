//! Decode the existing outline selection. Positions are UTF-16 offsets
//! within the original chapter, including any front matter.
use crate::commands::{bad, index, integer, number, text};
use postext_engine::{
    Document, Error, ExportOptions, Result,
    publication::course::{CourseItem, CourseLayout, ScormVersion},
};
use serde_json::Value;

fn fields(value: &Value, allowed: &[&str]) -> Result<()> {
    for name in value.as_object().ok_or_else(|| bad("SCORM object"))?.keys() {
        if !allowed.contains(&name.as_str()) {
            return Err(bad(name));
        }
    }
    Ok(())
}

fn items(doc: &Document, list: &Value, depth: usize) -> Result<Vec<CourseItem>> {
    if depth > 64 {
        return Err(Error::Limit("course organization depth"));
    }
    let mut out = vec![];
    for item in list.as_array().ok_or_else(|| bad("SCORM items"))? {
        let title = text(item, "title")?.to_owned();
        if let Some(children) = item.get("children") {
            fields(item, &["title", "children"])?;
            out.push(CourseItem::Group { title, children: items(doc, children, depth + 1)? });
        } else {
            fields(item, &["title", "doc", "range"])?;
            let chapter = index(item, "doc")?;
            let source = &doc.chapter(chapter).ok_or(Error::InvalidPosition)?.source;
            let range = if let Some(range) = item.get("range") {
                fields(range, &["start", "end"])?;
                Some(index(range, "start")?..integer(range, "end", source.len().utf16)?)
            } else {
                None
            };
            out.push(CourseItem::Unit { title, chapter, range });
        }
    }
    Ok(out)
}

pub(super) fn decode(doc: &Document, settings: &Value, options: &mut ExportOptions) -> Result<()> {
    let course = &mut options.course;
    for (key, value) in settings.as_object().ok_or_else(|| bad("scorm"))? {
        match key.as_str() {
            "version" => {
                course.version = match text(settings, key)? {
                    "1.2" => ScormVersion::V12,
                    "2004" => ScormVersion::V2004,
                    _ => return Err(bad(key)),
                }
            }
            "layout" => {
                course.layout = match text(settings, key)? {
                    "fixed" => CourseLayout::Fixed,
                    "reflowable" => CourseLayout::Reflowable,
                    _ => return Err(bad(key)),
                }
            }
            "coverFile" => options.cover = Some(doc.file(text(settings, key)?)?),
            "items" => course.items = Some(items(doc, value, 0)?),
            "passingScore" => course.passing_score = Some(number(settings, key)?),
            _ => return Err(bad(key)),
        }
    }
    Ok(())
}
