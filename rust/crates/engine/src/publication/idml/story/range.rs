use super::super::design::reference;
use super::{Change, CrossReference, Element, Inline, Paragraph, Properties, Run, Special};
use crate::utf16::Utf16 as _;
use std::sync::Arc;

#[derive(Default, Clone)]
struct Wrap {
    link: Option<String>,
    cross_reference: Option<CrossReference>,
    tags: Vec<String>,
    change: Option<Change>,
    hidden: bool,
    endnote_range: Option<String>,
}
#[derive(Clone, Default)]
pub(super) struct Scope {
    paragraph: Arc<Properties>,
    character: Arc<Properties>,
    wrapper: Arc<Wrap>,
    // XML events identify range boundaries even when the authored
    // values on both sides are identical.
    key: (usize, usize),
}
impl Scope {
    pub fn enter(&self, el: &mut Element, serial: usize) -> Self {
        let mut next = self.clone();
        let kind = el.local();
        match kind {
            "ParagraphStyleRange" => {
                next.paragraph = Arc::new(Properties::take_range(el));
                next.character = Arc::default();
                next.key.0 = 0;
                return next;
            }
            "CharacterStyleRange" => {
                next.character = Arc::new(Properties::take_range(el));
                next.key.0 = serial;
                return next;
            }
            "HyperlinkTextSource" | "CrossReferenceSource" => {
                let wrap = Arc::make_mut(&mut next.wrapper);
                if let Some(id) = el.nonempty("Self") {
                    wrap.link = Some(id.into())
                }
                if kind == "CrossReferenceSource" {
                    wrap.cross_reference = Some(CrossReference { format: el.reference("AppliedFormat") })
                }
            }
            "XMLElement" => {
                let tag = el.attr("MarkupTag").unwrap_or("");
                let tag = tag.strip_prefix("XMLTag/").unwrap_or(tag);
                if tag.is_empty() {
                    return next;
                }
                Arc::make_mut(&mut next.wrapper).tags.push(tag.into());
            }
            "Change" => {
                let change = match el.attr("ChangeType") {
                    Some("InsertedText") => Change::Inserted,
                    Some("DeletedText") => Change::Deleted,
                    Some("MovedText") => Change::Moved,
                    _ => return next,
                };
                Arc::make_mut(&mut next.wrapper).change = Some(change);
            }
            "HiddenText" => Arc::make_mut(&mut next.wrapper).hidden = true,
            "EndnoteRange" => {
                let Some(range) = el.reference("SourceEndnote").or_else(|| el.reference("Self")) else { return next };
                Arc::make_mut(&mut next.wrapper).endnote_range = Some(range)
            }
            _ => return next,
        }
        next.key.1 = serial;
        next
    }
    fn conditions(&self) -> Vec<String> {
        let p = &self.character;
        if let Some(list) = p.attrs.get("AppliedConditions") {
            list.split_whitespace().filter_map(reference).map(|s| s.replace("%20", " ").replace("%25", "%")).collect()
        } else if let Some(list) = p.properties.get("AppliedConditions") {
            list.named("ListItem").map(Element::text).filter(|s| reference(s).is_some()).collect()
        } else {
            Vec::new()
        }
    }
    fn run(&self) -> Run {
        let wrap = &self.wrapper;
        Run {
            props: self.character.clone(),
            character_style: style(&self.character, "AppliedCharacterStyle"),
            content: Vec::new(),
            conditions: self.conditions(),
            link_source: wrap.link.clone(),
            cross_reference: wrap.cross_reference.clone(),
            tags: wrap.tags.clone(),
            change: wrap.change,
            hidden: wrap.hidden.then_some(true),
        }
    }
}
fn style(props: &Properties, key: &str) -> Option<String> {
    props.attrs.get(key).and_then(|s| reference(s)).map(String::from)
}

#[derive(Default)]
pub(super) struct Flow {
    pub paragraphs: Vec<Paragraph>,
    open: bool,
    previous: Option<(usize, usize)>,
}
impl Flow {
    fn ensure(&mut self, scope: &Scope) {
        if !self.open {
            self.paragraphs.push(Paragraph {
                props: scope.paragraph.clone(),
                paragraph_style: style(&scope.paragraph, "AppliedParagraphStyle"),
                endnote_range: scope.wrapper.endnote_range.clone(),
                ..Paragraph::default()
            });
            self.open = true;
            self.previous = None;
        }
    }
    pub fn end(&mut self, scope: &Scope) {
        self.ensure(scope);
        if let Some(kind) = scope
            .character
            .attrs
            .get("ParagraphBreakType")
            .or_else(|| scope.paragraph.attrs.get("ParagraphBreakType"))
            .filter(|v| !v.is_empty() && *v != "None")
        {
            self.paragraphs.last_mut().unwrap().break_after = Some(kind.clone());
        }
        self.open = false;
    }
    fn current(&mut self, scope: &Scope) -> &mut Vec<Inline> {
        self.ensure(scope);
        let para = self.paragraphs.last_mut().unwrap();
        if self.previous != Some(scope.key) {
            para.runs.push(scope.run());
            self.previous = Some(scope.key);
        }
        &mut para.runs.last_mut().unwrap().content
    }
    pub fn push(&mut self, scope: &Scope, inline: Inline) {
        self.current(scope).push(inline)
    }
    pub fn text(&mut self, scope: &Scope, mut value: String) {
        if value.is_empty() {
            return;
        }
        let content = self.current(scope);
        let mut start = 0;
        for (i, c) in value.char_indices() {
            let character = match c {
                '\u{2028}' => Special::ForcedLineBreak,
                '\u{ad}' => Special::DiscretionaryHyphen,
                '\u{2011}' => Special::NonbreakingHyphen,
                '\u{200b}' => Special::DiscretionaryLineBreak,
                _ => continue,
            };
            if i > start {
                append(content, value[start..i].into())
            }
            content.push(Inline::Special { character, code: None });
            start = i + c.len_utf8()
        }
        if start > 0 {
            value.drain(..start);
        }
        if !value.is_empty() {
            append(content, value)
        }
    }
}
fn append(inlines: &mut Vec<Inline>, value: String) {
    if let Some(Inline::Text { text }) = inlines.last_mut() {
        text.push_str(&value)
    } else {
        inlines.push(Inline::Text { text: value })
    }
}
/// Plain text without field expansions or notes. Explicit paragraph and
/// forced line breaks become newlines, and right-indent tabs become tabs.
pub fn plain_text(paragraphs: &[Paragraph]) -> String {
    let mut out = String::new();
    visit_plain(paragraphs, |s| out.push_str(s));
    out
}

pub(crate) fn plain_len_utf16(paragraphs: &[Paragraph]) -> usize {
    let mut total = 0usize;
    visit_plain(paragraphs, |s| total = total.saturating_add(s.utf16_len()));
    total
}

fn visit_plain(paragraphs: &[Paragraph], mut push: impl FnMut(&str)) {
    for (i, p) in paragraphs.iter().enumerate() {
        if i != 0 {
            push("\n")
        }
        for r in &p.runs {
            for item in &r.content {
                match item {
                    Inline::Text { text } => push(text),
                    Inline::Special { character, .. } => match character {
                        Special::ForcedLineBreak => push("\n"),
                        Special::RightIndentTab => push("\t"),
                        Special::NonbreakingHyphen => push("\u{2011}"),
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
    }
}
