//! Inspect an IDML model before choosing how to import it.
mod model;
mod tally;
use super::{
    Document,
    design::plain,
    geometry::ItemIndex,
    order::ReadingOrder,
    resources::{ColorModel, NestedKind, Paint, StyleResolver},
    spreads::{GraphicKind, Item, ItemKind},
    story::{Direction, Orientation},
};
use indexmap::IndexMap;
pub use model::*;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use tally::Tally;

impl GraphicKind {
    /// Original local element name, including IDML's acronym casing.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "Image",
            Self::Pdf => "PDF",
            Self::Eps => "EPS",
            Self::Svg => "SVG",
            Self::Wmf => "WMF",
            Self::Pict => "PICT",
            Self::ImportedPage => "ImportedPage",
            Self::Movie => "Movie",
            Self::Sound => "Sound",
            Self::Graphic => "Graphic",
        }
    }
}
#[derive(Default)]
struct Features {
    vertical: usize,
    rtl: usize,
    text_paths: usize,
    pasteboard: usize,
    hidden: usize,
    effects: usize,
    interactive: usize,
    nested: usize,
    grep: usize,
    lines: usize,
}
impl Summary {
    fn stories<'a>(
        &mut self,
        doc: &'a Document,
        order: &ReadingOrder<'a>,
        usage: &mut Tally<'a>,
        features: &mut Features,
    ) {
        let mut pending = order.iter().collect::<Vec<_>>();
        pending.reverse();
        let mut seen = HashSet::new();
        let mut resolver = StyleResolver::new(&doc.resources.styles);
        while let Some(e) = pending.pop() {
            if !seen.insert(e.story.id.as_str()) {
                continue;
            }
            pending.extend(e.anchored.iter().rev().filter_map(|a| order.get(a.story)));
            let count = usage.story(e.story, &mut resolver);
            self.characters += count.characters;
            self.footnotes += count.footnotes;
            self.tables += count.tables;
            self.endnotes += count.endnotes;
            self.index_marks += count.index_marks;
            self.anchored_objects += count.anchored;
            let f = e.flags;
            features.text_paths += usize::from(f.text_path);
            features.vertical += usize::from(e.story.orientation == Orientation::Vertical);
            features.rtl += usize::from(e.story.direction == Direction::Rtl);
            if f.master {
                continue;
            }
            features.pasteboard += usize::from(f.pasteboard);
            features.hidden += usize::from(f.hidden || f.hidden_layer);
            if f.unplaced || f.pasteboard || f.hidden || f.hidden_layer || f.anchored {
                continue;
            }
            self.readable_stories += 1;
            if self.main_story.as_ref().is_none_or(|m| count.characters > m.characters) {
                let mut pages: Vec<_> =
                    e.frames.iter().filter_map(|x| (x.page_index >= 0).then_some(x.page_index)).collect();
                pages.sort_unstable();
                pages.dedup();
                self.main_story = Some(MainStory {
                    id: e.story.id.clone(),
                    characters: count.characters,
                    paragraphs: count.paragraphs,
                    frames: e.frames.len(),
                    pages,
                });
            }
        }
        self.cross_references = usage.refs.len();
    }
    fn pages(&mut self, doc: &Document) {
        let mut sizes = IndexMap::<(u64, u64), PageSize>::new();
        let mut applied = HashMap::<&str, usize>::new();
        let rounded = |v: f64| ((v * 1000.) + 0.5).floor() / 1000.;
        for page in doc.layout.pages() {
            self.pages += 1;
            self.page_names.push(page.name.clone());
            let (width, height) = (rounded(page.bounds.width()), rounded(page.bounds.height()));
            sizes.entry((width.to_bits(), height.to_bits())).or_insert(PageSize { width, height, pages: 0 }).pages += 1;
            if let Some(key) = page.applied_master.as_deref() {
                *applied.entry(key).or_default() += 1
            }
        }
        self.page_sizes = sizes.into_values().collect();
        self.page_sizes.sort_by_key(|s| Reverse(s.pages));
        let names: HashMap<_, _> =
            doc.layout.master_spreads.iter().filter_map(|m| m.name.as_ref().map(|n| (m.id.as_str(), n))).collect();
        self.masters = doc
            .layout
            .master_spreads
            .iter()
            .map(|m| Master {
                name: m.name.as_ref().unwrap_or(&m.id).clone(),
                based_on: m.based_on.as_ref().map(|s| names.get(s.as_str()).copied().unwrap_or(s).clone()),
                pages: m.pages.len(),
                items: m.items.len(),
                applied_to: applied.get(m.id.as_str()).copied().unwrap_or_default(),
            })
            .collect()
    }
    fn artwork<'a>(&mut self, index: &ItemIndex<'a>, usage: &mut Tally<'a>, features: &mut Features) {
        let doc = index.document();
        let mut layers = HashMap::<&str, usize>::new();
        let mut styles = HashMap::<&str, usize>::new();
        let files: HashSet<_> = doc.files.keys().filter_map(|s| s.rsplit('/').next().map(str::to_lowercase)).collect();
        let mut add = |item: &'a Item| {
            if let Some(style) = item.object_style.as_deref() {
                *styles.entry(style).or_default() += 1
            }
            features.effects +=
                usize::from(!item.effects.is_empty() || item.opacity < 100. || item.blend_mode.is_some());
            features.interactive += usize::from(matches!(
                item.kind,
                ItemKind::Button
                    | ItemKind::MultiStateObject
                    | ItemKind::TextBox
                    | ItemKind::CheckBox
                    | ItemKind::RadioButton
                    | ItemKind::ComboBox
                    | ItemKind::ListBox
                    | ItemKind::SignatureField
            ));
            let Some(g) = item.graphic.as_ref() else { return };
            let pics = &mut self.pictures;
            pics.total += 1;
            let format = g.link.as_ref().and_then(|l| l.format.as_deref()).unwrap_or_else(|| g.kind.as_str());
            *pics.formats.entry(format.into()).or_default() += 1;
            if g.data.is_some() {
                pics.embedded += 1
            } else {
                pics.linked += 1;
                if !g.link.as_ref().is_some_and(|l| files.contains(&l.name.to_lowercase())) {
                    pics.missing += 1
                }
            }
        };
        for (_, place) in index.iter() {
            add(place.item);
            if place.parents.is_empty()
                && let Some(layer) = place.item.layer.as_deref()
            {
                *layers.entry(layer).or_default() += 1
            }
        }
        while let Some(item) = usage.items.pop() {
            add(item);
            usage.items.extend(&item.children)
        }
        self.layers = doc
            .design
            .layers
            .iter()
            .map(|l| Layer {
                name: l.name.clone(),
                visible: l.visible,
                printable: l.printable,
                items: layers.get(l.id.as_str()).copied().unwrap_or_default(),
            })
            .collect();
        self.object_styles = doc
            .resources
            .styles
            .object
            .values()
            .map(|s| ObjectUse {
                id: s.id.clone(),
                path: s.path(),
                items: styles.get(s.id.as_str()).copied().unwrap_or_default(),
            })
            .collect();
    }
    fn resources(&mut self, doc: &Document, usage: &mut Tally<'_>, features: &mut Features) {
        let r = &doc.resources;
        for s in r.swatches.values() {
            match &s.paint {
                Paint::Color(c) if c.special.is_none() && !s.name.is_empty() => {
                    if c.model == ColorModel::Spot {
                        self.swatches.spot += 1
                    } else {
                        self.swatches.process += 1
                    }
                }
                Paint::Tint(_) => self.swatches.tint += 1,
                Paint::Gradient(_) if !s.name.is_empty() => self.swatches.gradient += 1,
                Paint::MixedInk(_) => self.swatches.mixed_ink += 1,
                _ => {}
            }
        }
        for rule in r.styles.paragraph.values().flat_map(|s| s.nested.iter().flatten()) {
            match rule.kind {
                NestedKind::Nested => features.nested += 1,
                NestedKind::Grep => features.grep += 1,
                NestedKind::Line => features.lines += 1,
            }
        }
        self.paragraph_styles = r
            .styles
            .paragraph
            .values()
            .map(|s| ParagraphUse {
                id: s.id.clone(),
                path: s.path(),
                paragraphs: usage.paragraph.get(s.id.as_str()).copied().unwrap_or_default(),
            })
            .collect();
        self.character_styles = r
            .styles
            .character
            .values()
            .map(|s| CharacterUse {
                id: s.id.clone(),
                path: s.path(),
                runs: usage.character.get(s.id.as_str()).copied().unwrap_or_default(),
            })
            .collect();
        let status: HashMap<_, _> = r
            .fonts
            .iter()
            .filter_map(|f| f.status.as_ref().map(|status| ((f.family.as_str(), f.style.as_str()), status)))
            .collect();
        self.fonts = usage
            .fonts
            .drain(..)
            .map(|((family, style), characters)| {
                let status = status.get(&(family.as_str(), style.as_str())).copied().cloned();
                FontUse { family, style, characters, status }
            })
            .collect();
        self.fonts.sort_by_key(|f| Reverse(f.characters));
        let mut languages: Vec<_> = usage.languages.drain(..).collect();
        languages.sort_by_key(|(_, n)| Reverse(*n));
        self.languages = languages.into_iter().map(|(key, _)| plain(&key).into()).collect()
    }
    fn review(&mut self, u: &Tally<'_>, f: Features) {
        use AttentionCode::*;
        let missing = self.fonts.iter().filter(|v| v.status.as_deref().is_some_and(|s| s != "Installed")).count();
        let features = [
            (NestedStyles, f.nested),
            (GrepStyles, f.grep),
            (LineStyles, f.lines),
            (TextOnPath, f.text_paths),
            (Effects, f.effects),
            (Conditions, u.conditions),
            (TrackedChanges, u.changes),
            (TextVariables, u.variables),
            (CrossReferences, u.refs.len()),
            (VerticalText, f.vertical),
            (RightToLeft, f.rtl),
            (MissingLinks, self.pictures.missing),
            (MissingFonts, missing),
            (HiddenContent, f.hidden + u.hidden),
            (PasteboardContent, f.pasteboard),
            (Gradients, self.swatches.gradient),
            (SpotColours, self.swatches.spot),
            (Interactive, f.interactive),
            (XmlTags, u.tags),
        ];
        self.attention = features
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(code, count)| Attention { code, count })
            .collect()
    }
}
impl Document {
    /// Inventory the authored content and resources without composing pages.
    pub fn inspect(&self) -> Summary {
        self.item_index().inspect()
    }
}
impl ItemIndex<'_> {
    /// Reuse an existing index to inspect the document and its reading order.
    pub fn inspect(&self) -> Summary {
        let doc = self.document();
        let p = &doc.resources.preferences;
        let mut summary = Summary {
            title: doc.title.clone(),
            author: doc.author.clone(),
            product: doc
                .design
                .product
                .as_deref()
                .map(|s| s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>())
                .filter(|s| !s.is_empty()),
            spreads: doc.layout.spreads.len(),
            facing_pages: p.facing_pages,
            binding: if p.right_to_left { Binding::Right } else { Binding::Left },
            stories: doc.stories.len(),
            hyperlinks: doc.design.hyperlinks.len(),
            index_topics: doc.design.topics.len(),
            warnings: doc.warnings.len(),
            ..Summary::default()
        };
        let mut bookmarks = doc.design.bookmarks.iter().collect::<Vec<_>>();
        while let Some(b) = bookmarks.pop() {
            summary.bookmarks += 1;
            bookmarks.extend(&b.children)
        }
        let mut usage = Tally::default();
        let mut features = Features::default();
        summary.stories(doc, &self.reading_order(), &mut usage, &mut features);
        summary.pages(doc);
        summary.artwork(self, &mut usage, &mut features);
        summary.resources(doc, &mut usage, &mut features);
        summary.review(&usage, features);
        summary
    }
}
