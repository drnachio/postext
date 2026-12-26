//! Group by effective typography rather than source IDs alone. Keep each
//! group's first concrete paragraph and the union of its direct overrides.
mod classify;
mod names;
use super::super::{
    format::{CharacterFormat, ParagraphFormat, StyleResolver},
    spreads::Item,
};
use super::{
    CancellationToken, Document, Inline, Paragraph, Plan, Result, Run, checkpoint, prefix, setup::rounded,
    threads::dominant,
};
use crate::utf16::Utf16 as _;
use indexmap::IndexSet;
pub(super) use names::{italic, weight};
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Role {
    Body,
    Heading(u8),
    List,
    Quote,
    Caption,
    Style,
}

pub(super) fn own_text(p: &Paragraph) -> String {
    p.runs
        .iter()
        .flat_map(|r| &r.content)
        .filter_map(|i| match i {
            Inline::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[derive(Debug)]
pub(super) struct Look<'p> {
    pub path: String,
    pub name: &'p str,
    pub pf: ParagraphFormat,
    pub cf: CharacterFormat,
    pub weight: u16,
    pub italic: bool,
    pub paragraphs: usize,
    pub characters: usize,
    pub sentences: usize,
    pub tabbed: usize,
    pub role: Role,
    pub reason: &'static str,
    pub id: Option<String>,
    pub sample: String,
    pub first: &'p Paragraph,
    pub overrides: IndexSet<&'p str>,
    pub gaps: HashMap<i64, usize>,
}

fn direct(name: &str) -> bool {
    matches!(
        name,
        "PointSize"
            | "FontStyle"
            | "Justification"
            | "LeftIndent"
            | "RightIndent"
            | "FirstLineIndent"
            | "SpaceBefore"
            | "SpaceAfter"
            | "FillColor"
            | "FillTint"
            | "Tracking"
            | "Capitalization"
            | "Hyphenation"
            | "DropCapLines"
            | "DropCapCharacters"
            | "ParagraphDirection"
            | "BulletsAndNumberingListType"
            | "HorizontalScale"
            | "VerticalScale"
            | "BaselineShift"
            | "Skew"
    )
}
fn bits(n: f64) -> u64 {
    if n == 0. { 0 } else { n.to_bits() }
}

impl<'p> Look<'p> {
    // Preserve the host's grouping fields without building a flattened string.
    // Group identity is always checked, including after a hash match.
    fn key(&self) -> impl Hash + Eq + '_ {
        let (p, c) = (&self.pf, &self.cf);
        (
            (
                self.first.paragraph_style.as_deref().unwrap_or(""),
                c.font_family.as_deref().unwrap_or(""),
                &c.font_style,
                bits(c.point_size),
                bits(rounded(c.leading, 100.)),
                c.fill_color.as_deref().unwrap_or(""),
                c.fill_tint.map(bits),
                bits(c.tracking),
                c.capitalization,
            ),
            (
                p.justification,
                bits(p.left_indent),
                bits(p.right_indent),
                bits(p.first_line_indent),
                bits(p.space_before),
                bits(p.space_after),
                p.direction,
                p.hyphenation,
            ),
            p.drop_cap.as_ref().map(|d| (bits(d.characters), bits(d.lines))),
            p.list.as_ref().map(|l| {
                (
                    l.kind,
                    l.level,
                    l.bullet.as_deref().unwrap_or(""),
                    l.number_format.as_deref().unwrap_or(""),
                    l.expression.as_deref().unwrap_or(""),
                    l.continues,
                    bits(l.start_at),
                    l.numbering_list.as_deref().unwrap_or(""),
                )
            }),
            p.tabs.iter().map(|t| (bits(t.position), t.alignment, &t.leader)).collect::<Vec<_>>(),
            (
                p.rule_above.is_some(),
                p.rule_below.is_some(),
                p.shading.as_ref().map(|s| &s.color),
                p.span_columns.as_deref().unwrap_or(""),
            ),
        )
    }
    fn new(doc: &'p Document, resolver: &mut StyleResolver<'_>, p: &'p Paragraph, r: Option<&'p Run>) -> Self {
        let pf = resolver.paragraph(p).paragraph_format();
        let cf = match r {
            Some(run) => resolver.run(p, run).character_format(),
            None => resolver.paragraph(p).character_format(),
        };
        let style = p.paragraph_style.as_ref().and_then(|id| doc.resources.styles.paragraph.get(id));
        let mut overrides = IndexSet::new();
        overrides.extend(p.props.attrs.keys().filter(|k| direct(k)).map(String::as_str));
        if let Some(run) = r.filter(|r| r.character_style.is_none()) {
            overrides.extend(run.props.attrs.keys().filter(|k| direct(k)).map(String::as_str));
            if run.props.properties.contains_key("AppliedFont") {
                overrides.insert("AppliedFont");
            }
        }
        Self {
            first: p,
            pf,
            weight: weight(&cf.font_style),
            italic: italic(&cf.font_style) || cf.skew != 0.,
            cf,
            overrides,
            name: style.map_or("", |s| &s.name),
            path: style.map_or_else(|| "[none]".into(), |s| s.path()),
            paragraphs: 0,
            characters: 0,
            sentences: 0,
            tabbed: 0,
            role: Role::Style,
            reason: "",
            id: None,
            sample: String::new(),
            gaps: HashMap::new(),
        }
    }
    fn count(&mut self, para: &Paragraph) {
        let text = own_text(para);
        self.paragraphs += 1;
        self.characters += text.utf16_len();
        let trimmed = text.trim();
        if trimmed.ends_with(['.', '!', '?', '…', ':', ';', '»', '”', '"', '。', '！', '？']) {
            self.sentences += 1
        }
        if text.contains('\t') {
            self.tabbed += 1
        }
        if self.sample.is_empty() && !trimmed.is_empty() {
            self.sample = prefix(trimmed, 60).to_owned()
        }
    }
    pub fn space_above(&self) -> f64 {
        let before = self.pf.space_before;
        if before <= 0. {
            return 0.;
        }
        self.gaps.iter().max_by_key(|(gap, n)| (*n, *gap)).map_or(before, |(&gap, _)| before.max(gap as f64 / 100.))
    }
}

/// A borrowed identity is only valid for this immutable analysis.
#[derive(Clone, Copy)]
struct Identity<'a>(&'a Paragraph);
impl PartialEq for Identity<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}
impl Eq for Identity<'_> {}
impl Hash for Identity<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.0, state)
    }
}

pub(super) struct Looks<'p> {
    pub all: Vec<Look<'p>>,
    pub body: Option<usize>,
    pub resolver: StyleResolver<'p>,
    pub doc: &'p Document,
    by_paragraph: HashMap<Identity<'p>, usize>,
    by_format: HashMap<u64, Vec<usize>>,
}
impl<'p> Looks<'p> {
    pub fn read(plan: &'p Plan<'_>, cancel: &CancellationToken) -> Result<Self> {
        let mut out = Self {
            doc: plan.doc,
            all: Vec::new(),
            body: None,
            resolver: StyleResolver::new(&plan.doc.resources.styles),
            by_paragraph: HashMap::new(),
            by_format: HashMap::new(),
        };
        let mut seen = HashSet::new();
        let mut main = HashSet::new();
        for (i, t) in plan.stories.iter().enumerate() {
            if seen.insert(t.story.id.as_str()) {
                out.walk(plan, &t.paragraphs, &mut seen, (plan.main == Some(i)).then_some(&mut main), 0, cancel)?;
            }
        }
        out.classify(&main);
        Ok(out)
    }
    pub fn ensure(&mut self, p: &'p Paragraph) -> usize {
        if let Some(&v) = self.by_paragraph.get(&Identity(p)) {
            return v;
        }
        let mut look = Look::new(self.doc, &mut self.resolver, p, dominant(p));
        let mut hasher = DefaultHasher::new();
        look.key().hash(&mut hasher);
        let entries = self.by_format.entry(hasher.finish()).or_default();
        let idx = if let Some(&i) = entries.iter().find(|&&i| self.all[i].key() == look.key()) {
            self.all[i].overrides.extend(look.overrides.drain(..));
            i
        } else {
            let i = self.all.len();
            entries.push(i);
            self.all.push(look);
            i
        };
        self.by_paragraph.insert(Identity(p), idx);
        idx
    }
    fn walk(
        &mut self,
        plan: &'p Plan<'_>,
        paragraphs: &'p [Paragraph],
        seen: &mut HashSet<&'p str>,
        mut main: Option<&mut HashSet<usize>>,
        depth: usize,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let mut previous: Option<f64> = None;
        for p in paragraphs {
            checkpoint(cancel)?;
            let id = self.ensure(p);
            let look = &mut self.all[id];
            look.count(p);
            if let Some(keys) = &mut main {
                keys.insert(id);
            }
            if let Some(after) = previous {
                let gap = rounded((after + look.pf.space_before) * 100., 1.) as i64;
                *look.gaps.entry(gap).or_default() += 1;
            }
            previous = Some(look.pf.space_after);
            if depth > 8 {
                continue;
            }
            for object in p.runs.iter().flat_map(|r| &r.content) {
                match object {
                    Inline::Footnote { paragraphs } => self.walk(plan, paragraphs, seen, None, depth + 1, cancel)?,
                    Inline::Endnote { paragraphs, .. } => self.walk(plan, paragraphs, seen, None, depth + 1, cancel)?,
                    Inline::Table { table } => {
                        for cell in &table.cells {
                            self.walk(plan, &cell.paragraphs, seen, None, depth + 1, cancel)?;
                        }
                    }
                    Inline::Item { item } => self.anchored(plan, item, seen, depth + 1, cancel)?,
                    _ => {}
                }
            }
        }
        Ok(())
    }
    fn anchored(
        &mut self,
        plan: &'p Plan<'_>,
        item: &'p Item,
        seen: &mut HashSet<&'p str>,
        depth: usize,
        cancel: &CancellationToken,
    ) -> Result<()> {
        if let Some(frame) = &item.text_frame
            && let Some(s) = self.doc.stories.get(&frame.story)
            && seen.insert(&s.id)
        {
            self.walk(plan, plan.paragraphs(&s.id).unwrap_or(&s.paragraphs), seen, None, depth, cancel)?;
        }
        for child in &item.children {
            self.anchored(plan, child, seen, depth, cancel)?;
        }
        Ok(())
    }
}
