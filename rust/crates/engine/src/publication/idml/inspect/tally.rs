use super::super::{
    resources::StyleResolver,
    spreads::Item,
    story::{Inline, Paragraph, Story},
    xml::Node,
};
use super::StoryCount;
use crate::utf16::Utf16 as _;
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Tally<'a> {
    pub fonts: IndexMap<(String, String), usize>,
    pub paragraph: HashMap<&'a str, usize>,
    pub character: HashMap<&'a str, usize>,
    pub languages: IndexMap<String, usize>,
    pub refs: HashSet<&'a str>,
    pub items: Vec<&'a Item>,
    pub conditions: usize,
    pub changes: usize,
    pub hidden: usize,
    pub tags: usize,
    pub variables: usize,
}

impl<'a> Tally<'a> {
    pub fn story(&mut self, story: &'a Story, resolver: &mut StyleResolver<'_>) -> StoryCount {
        let mut count = StoryCount { paragraphs: story.paragraphs.len(), ..Default::default() };
        let mut stack: Vec<&[Paragraph]> = vec![&story.paragraphs];
        while let Some(paragraphs) = stack.pop() {
            for p in paragraphs {
                if let Some(key) = p.paragraph_style.as_deref() {
                    *self.paragraph.entry(key).or_default() += 1
                }
                for r in &p.runs {
                    let mut chars = 0;
                    for inline in &r.content {
                        match inline {
                            Inline::Text { text } => chars += text.utf16_len(),
                            Inline::Footnote { paragraphs } => {
                                count.footnotes += 1;
                                stack.push(paragraphs)
                            }
                            Inline::Endnote { .. } => count.endnotes += 1,
                            Inline::Note { .. } => count.notes += 1,
                            Inline::Table { table } => {
                                count.tables += 1;
                                for cell in &table.cells {
                                    stack.push(&cell.paragraphs);
                                    self.items.extend(&cell.items)
                                }
                            }
                            Inline::Item { item } => {
                                count.anchored += 1;
                                self.items.push(item)
                            }
                            Inline::IndexMark { .. } => count.index_marks += 1,
                            Inline::Variable { result, .. } => {
                                count.variables += 1;
                                chars += result.utf16_len()
                            }
                            Inline::Destination { .. } | Inline::Special { .. } => {}
                        }
                    }
                    count.characters += chars;
                    if let Some(key) = r.character_style.as_deref() {
                        *self.character.entry(key).or_default() += 1
                    }
                    self.conditions += usize::from(!r.conditions.is_empty());
                    self.changes += usize::from(r.change.is_some());
                    self.hidden += usize::from(r.hidden == Some(true));
                    self.tags += usize::from(!r.tags.is_empty());
                    if r.cross_reference.is_some() {
                        self.refs.insert(r.link_source.as_deref().unwrap_or(""));
                    }
                    if chars != 0 {
                        let props = resolver.run(p, r);
                        let mut family = String::new();
                        if let Some(font) = props.property("AppliedFont") {
                            for v in &font.children {
                                if let Node::Text(s) = v {
                                    family.push_str(s)
                                }
                            }
                        }
                        let style = props.attr("FontStyle").unwrap_or("Regular");
                        *self.fonts.entry((family.trim().into(), style.into())).or_default() += chars;
                        if let Some(lang) = props.attr("AppliedLanguage").filter(|s| !s.is_empty()) {
                            *self.languages.entry(lang.into()).or_default() += chars;
                        }
                    }
                }
            }
        }
        self.variables += count.variables;
        count
    }
}
