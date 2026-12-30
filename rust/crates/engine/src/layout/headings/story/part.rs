//! The page of a part as a story. Its design prints the attributes of the
//! fence, which are its number and its title.
use super::{Design, HeadingSource, Projected, Range, Words, page_items};
use crate::{
    BlockId, Error, Result,
    article::Front,
    layout::{
        design,
        furniture::{PageTotals, RunningChapter, running_text},
    },
    style::Styles,
};

struct Fence<'a> {
    part: crate::Part,
    attrs: &'a std::collections::BTreeMap<String, String>,
    styles: &'a Styles,
    front: Front<'a>,
    total: PageTotals,
}

impl Words for Fence<'_> {
    fn words(&self, template: &str, _rich: bool) -> String {
        let mut out = String::new();
        for piece in template.split_inclusive('}') {
            let Some((before, field)) = piece.strip_suffix('}').and_then(|s| s.rsplit_once('{')) else {
                out.push_str(piece);
                continue;
            };
            out.push_str(before);
            let known = match field {
                "number" => Some(self.part.number.to_string()),
                "titleText" => Some(self.part.title.to_string()),
                _ => match field.strip_prefix("attr.") {
                    Some(key) => Some(self.attrs.get(key).cloned().unwrap_or_default()),
                    None => design::number_field(field, self.part.numeric_value(), self.styles),
                },
            };
            let other = || {
                let token = &piece[before.len()..];
                running_text(token, "", &self.total, &self.front, &RunningChapter::default(), Some(&self.part))
            };
            out.push_str(&known.unwrap_or_else(other));
        }
        out
    }
    fn attribute(&self, template: &str, rich: bool) -> Option<(String, Range<usize>)> {
        let field = template.trim().strip_prefix('{')?.strip_suffix('}')?;
        let key = if field == "number" { field } else { field.strip_prefix("attr.")? };
        (!rich && self.attrs.contains_key(key)).then(|| (key.to_owned(), 0..0))
    }
}

/// Whether the design of a part prints its number.
pub(crate) fn numbered(styles: &Styles) -> bool {
    let list = styles.settings["parts"]["design"]["elements"].as_array().map_or(&[][..], Vec::as_slice);
    page_items(list).steps.iter().any(|&i| {
        let text = list[i]["content"].as_str().unwrap_or_default();
        list[i]["kind"] == "text" && (text.contains("{number") || text.contains("{partNumber"))
    })
}

/// A part as the attributes of its fence have it. Its colours are those of
/// the styles that it is read with.
fn fence(id: BlockId, b: &crate::Block) -> crate::Part {
    let attr = |name: &str| b.attrs.get(name).map_or("", |v| v.trim());
    crate::Part {
        block: id,
        opening: None,
        title: attr("title").into(),
        title_range: 0..0,
        number: attr("number").into(),
        palette: Default::default(),
        style: None,
    }
}

impl HeadingSource<'_> {
    /// The part that a heading stands in.
    pub fn part_of(&self, id: BlockId) -> Option<crate::Part> {
        if let Some((&at, _)) = self.outline.parts.range(..id).next_back() {
            return self.chapters[at.chapter].block(at.index).map(|b| fence(at, b));
        }
        let part = self.styles.start.part.as_ref()?;
        Some(crate::Part {
            block: BlockId::ELSEWHERE,
            opening: None,
            title: part.title.clone(),
            title_range: 0..0,
            number: part.number.clone(),
            palette: Default::default(),
            style: None,
        })
    }

    /// The page of a part, unless the book has no design for it.
    pub fn part(&self, id: BlockId) -> Result<Option<Projected>> {
        let defs = self.styles.settings["parts"]["design"]["elements"].as_array().map_or(&[][..], Vec::as_slice);
        if defs.is_empty() {
            return Ok(None);
        }
        let b = self.chapters[id.chapter].block(id.index).ok_or(Error::InvalidPosition)?;
        let part = fence(id, b);
        let words = Fence {
            part,
            attrs: &b.attrs,
            styles: self.styles,
            front: Front::new(self.doc, self.chapters.first().map(AsRef::as_ref), &self.styles.locale),
            total: PageTotals::new(self.styles, Default::default()),
        };
        let page = &self.styles.page;
        let to_flow = page.page_to_flow(page.trim());
        let body = self.styles.part_body()?;
        let frames = self.frames(to_flow.bounds(page.trim()));
        let design = Design {
            source: *self,
            defs,
            frames,
            area: to_flow.bounds(page.content_area(0)),
            content: to_flow.bounds(body.page.content_area(0)),
            depth: 0.,
            level: 0,
            marker: None,
            words: &words,
        };
        let drawn = design.project()?;
        Ok(Some(Projected {
            name: None,
            listed: true,
            hidden: !drawn.elements.iter().any(super::Element::is_title),
            prefix: String::new(),
            elements: drawn.elements,
            columns: drawn.columns,
            sheet: drawn.sheet,
        }))
    }
}
