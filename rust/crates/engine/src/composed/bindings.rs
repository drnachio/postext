//! Page and module ownership is a property of the parsed Markdown. The
//! indices remain in logical order even when placement changes the order
//! in which a compositor visits frames.
use super::Module;
use crate::{Block, BlockKind, Error, Offset, ParsedChapter, Result, Source, SourceRange, markup::Attributes};
use postext_parse::attrs::scan_directive_attrs;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// An opening page or module marker and its authored attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fence {
    /// Opening line, without the line separator.
    pub range: SourceRange,
    /// Values as read, including flags and the id shorthand.
    pub attrs: Attributes,
    /// The last value for each key, excluding quotes. Flags cover the key.
    pub sources: BTreeMap<String, SourceRange>,
}
impl Fence {
    /// Template ID, empty when absent.
    pub fn template(&self) -> &str {
        self.attrs.get("template").map_or("", |s| s.trim())
    }
    /// Span of the value, falling back to the opening line.
    pub fn at(&self, key: &str) -> SourceRange {
        self.sources.get(key).copied().unwrap_or(self.range)
    }
}

/// Frame marker, including empty and nested boxes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSource {
    /// Opening marker in the parsed chapter.
    pub block: usize,
    /// Slot name within the page, scoped to a module when applicable.
    pub slot: Option<String>,
    /// Authored style, tab, title and other frame overrides.
    pub fence: Fence,
}

/// One occurrence in Markdown, before any repeated grid is expanded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Slot name, scoped to the owning module when present.
    pub slot: String,
    /// Original slot attribute value.
    pub source: SourceRange,
    /// Half-open block range. A frame's own markers are excluded.
    pub indices: Range<usize>,
    /// Opening frame marker for a frame, otherwise absent.
    pub fence: Option<usize>,
    /// Direct children with independent slots, for matching paired grids.
    pub inner: Vec<Piece>,
}

/// All occurrences of a named slot on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    /// First use, including the original local spelling in a module.
    pub source: SourceRange,
    /// Block indices in source order.
    pub indices: Vec<usize>,
}

/// Unslotted content local to one page or one module instance.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    /// Block indices before any frame takes a heading or the contents.
    pub unassigned: Vec<usize>,
    /// First direct, unslotted heading for levels one through six.
    pub headings: [Option<usize>; 6],
}
impl Scope {
    /// First unslotted heading of the named level, such as h2.
    pub fn heading(&self, take: &str) -> Option<usize> {
        let [b'h', level @ b'1'..=b'6'] = take.as_bytes() else { return None };
        self.headings[(level - b'1') as usize]
    }
}

/// Reason an authored module name was replaced by a generated name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    /// A separator or whitespace occurred in the name.
    Invalid,
    /// Another instance on the page already owns this name.
    Taken,
}

/// A module opener. Invalid names retain their spelling in the fence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleUse {
    /// Opening line and its attributes.
    pub fence: Fence,
    /// Effective name, empty for an illegal nested instance.
    pub name: String,
    /// Cause of a name substitution, if applicable.
    pub rejected: Option<NameError>,
}

/// Content of one module placed on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleSource {
    /// Identity of the instance.
    pub instance: ModuleUse,
    /// Half-open block range, including both markers.
    pub blocks: Range<usize>,
    /// Content destined for this module's own frames.
    pub scope: Scope,
}

/// Source-side page, independent of geometry, fonts and recto/verso choice.
/// Positions are absolute within the original chapter, including front matter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSource {
    /// Opening marker.
    pub fence: Fence,
    /// Zero-based ordinal within the chapter.
    pub index: usize,
    /// Half-open block range including both markers.
    pub blocks: Range<usize>,
    /// Entire page, through the closing marker or point of recovery.
    pub range: SourceRange,
    /// Missing explicit closing marker.
    pub unclosed: bool,
    /// Authored spread flag. A resolved design can override it.
    pub spread: bool,
    /// Named content grouped by slot.
    pub slots: BTreeMap<String, Slot>,
    /// Authored frame openings, including nested frames.
    pub frames: Vec<FrameSource>,
    /// All slot occurrences in source order.
    pub pieces: Vec<Piece>,
    /// Content before applying takes and flow rules.
    pub scope: Scope,
    /// Contents directives in the page scope.
    pub toc: Vec<usize>,
    /// Direct module instances in Markdown order.
    pub modules: Vec<ModuleSource>,
    /// Illegal nested modules. Their content belongs to the enclosing one.
    pub nested: Vec<ModuleUse>,
}
impl PageSource {
    /// Module inputs to [`super::Catalog::expand`].
    pub fn uses(&self) -> impl ExactSizeIterator<Item = Module<'_>> {
        self.modules.iter().map(|m| Module { name: &m.instance.name, template: m.instance.fence.template() })
    }
    /// Unslotted blocks taken by a heading or table of contents frame.
    pub fn taken(&self, take: &str) -> &[usize] {
        if take == "toc" {
            return &self.toc;
        }
        let [b'h', level @ b'1'..=b'6'] = take.as_bytes() else { return &[] };
        self.scope.headings[(level - b'1') as usize].as_slice()
    }
}

pub(crate) fn attributes(source: &Source, range: SourceRange, block: &Block) -> Result<BTreeMap<String, SourceRange>> {
    let mut result = BTreeMap::new();
    if block.attrs.is_empty() {
        return Ok(result);
    }
    let raw = source.slice(range.bytes())?;
    let line = raw.split('\n').next().unwrap_or_default();
    let open = if matches!(block.kind, BlockKind::Heading(_)) { line.rfind('{') } else { line.find('{') };
    let Some((at, end)) = open.zip(line.rfind('}')).filter(|(i, j)| i < j) else { return Ok(result) };
    let blob = &line[at + 1..end];
    let base = range.start + Offset::len_of(&line[..at + 1]);
    let mut tokens = Vec::new();
    scan_directive_attrs(blob, &mut tokens);
    for token in tokens {
        let key = if token.is_id_shorthand { "id" } else { &blob[token.key_start..token.key_end] };
        let (start, end) = if token.has_value {
            (
                Offset { utf8: token.val_start, utf16: token.val_start_u16 as usize },
                Offset { utf8: token.val_end, utf16: token.val_end_u16 as usize },
            )
        } else {
            (
                Offset { utf8: token.key_start, utf16: token.start_u16 as usize },
                Offset { utf8: token.key_end, utf16: token.end_u16 as usize },
            )
        };
        result.insert(key.to_owned(), SourceRange { chapter: range.chapter, start: base + start, end: base + end });
    }
    Ok(result)
}

#[derive(Default)]
struct Names {
    counts: BTreeMap<String, usize>,
    used: BTreeSet<String>,
}
impl Names {
    fn open(&mut self, fence: Fence, nested: bool) -> ModuleUse {
        if nested {
            return ModuleUse { fence, name: String::new(), rejected: None };
        }
        let template = fence.template();
        let ordinal = self.counts.entry(template.to_owned()).or_default();
        *ordinal += 1;
        let requested = fence.attrs.get("name").map(|s| s.trim()).filter(|s| !s.is_empty());
        let rejected = requested.and_then(|s| {
            if s.contains(|c: char| c.is_whitespace() || matches!(c, '.' | '#' | '[' | ']' | '\u{feff}')) {
                Some(NameError::Invalid)
            } else if self.used.contains(s) {
                Some(NameError::Taken)
            } else {
                None
            }
        });
        let name = if let Some(s) = requested.filter(|_| rejected.is_none()) {
            s.to_owned()
        } else {
            let mut k = *ordinal;
            loop {
                let name = format!("{template}[{k}]");
                if !self.used.contains(&name) {
                    break name;
                }
                k += 1
            }
        };
        self.used.insert(name.clone());
        ModuleUse { fence, name, rejected }
    }
}

// One flat index per active page. Deliberately avoid recursing through
// nested authored containers or scanning forward once for each opener.
struct Reader<'a> {
    chapter: &'a ParsedChapter,
    source: &'a Source,
    first: usize,
    items: Vec<(&'a Block, usize)>,
}
impl Reader<'_> {
    fn range(&self, k: usize) -> Result<SourceRange> {
        self.chapter.range(k).ok_or(Error::InvalidPosition)
    }
    fn fence(&self, k: usize) -> Result<Fence> {
        let range = self.range(k)?;
        let block = self.items[k - self.first].0;
        Ok(Fence { range, attrs: block.attrs.clone(), sources: attributes(self.source, range, block)? })
    }
    fn indices(&self, k: usize) -> (Range<usize>, Option<usize>) {
        let (block, end) = self.items[k - self.first];
        if matches!(&block.kind,BlockKind::Begin(s) if &**s=="frame") {
            (k + 1..end.max(k + 1), Some(k))
        } else {
            (k..end + 1, None)
        }
    }
    fn piece(&self, k: usize, owner: Option<&str>, outer: bool) -> Result<Option<Piece>> {
        let block = self.items[k - self.first].0;
        if !matches!(
            &block.kind,
            BlockKind::Resource(_) | BlockKind::Heading(_) | BlockKind::Begin(_) | BlockKind::Code(_)
        ) || matches!(&block.kind,BlockKind::Begin(s) if &**s=="module")
        {
            return Ok(None);
        }
        let Some(slot) = block.attrs.get("slot").map(|s| s.trim()).filter(|s| !s.is_empty()) else { return Ok(None) };
        let mut range = self.range(k)?;
        // A heading's visual block ends before the attribute blob.
        // Its next sibling gives the hard upper bound for this line.
        if matches!(block.kind, BlockKind::Heading(_)) {
            range.end = self.range(k + 1)?.start;
        }
        let source = attributes(self.source, range, block)?.remove("slot").unwrap_or(range);
        let slot = owner.map_or_else(|| slot.to_owned(), |name| format!("{name}.{slot}"));
        let (indices, fence) = self.indices(k);
        let mut inner = vec![];
        if outer && fence.is_some() {
            let mut j = indices.start;
            while j < indices.end {
                if let Some(piece) = self.piece(j, owner, false)? {
                    inner.push(piece)
                }
                j = self.items[j - self.first].1 + 1;
            }
        }
        Ok(Some(Piece { slot, source, indices, fence, inner }))
    }

    fn read(&self, index: usize) -> Result<PageSource> {
        let mut names = Names::default();
        let fence = self.fence(self.first)?;
        let last = self.first + self.items.len() - 1;
        let closing = self.range(last)?;
        let mut page = PageSource {
            spread: fence.attrs.get("spread").is_some_and(|s| !s.trim().eq_ignore_ascii_case("false")),
            index,
            blocks: self.first..last + 1,
            range: SourceRange { end: closing.end, ..fence.range },
            unclosed: closing.start == closing.end
                || !matches!(&self.items.last().unwrap().0.kind,BlockKind::End(s) if &**s=="composedPage"),
            fence,
            slots: BTreeMap::new(),
            frames: vec![],
            pieces: vec![],
            scope: Scope::default(),
            toc: vec![],
            modules: vec![],
            nested: vec![],
        };
        // The parser scopes names before assigning pieces. Even a
        // module hidden inside an ordinary container reserves its name.
        let mut openings = BTreeMap::new();
        let mut owner = None::<(usize, String)>;
        for (i, (block, end)) in self.items.iter().enumerate() {
            let at = self.first + i;
            if owner.as_ref().is_some_and(|(to, _)| at >= *to) {
                owner = None
            }
            if let BlockKind::Begin(tag) = &block.kind {
                match tag.as_ref() {
                    "module" => {
                        let instance = names.open(self.fence(at)?, owner.is_some());
                        if owner.is_none() {
                            owner = Some((*end, instance.name.clone()))
                        }
                        openings.insert(at, instance);
                    }
                    "frame" => {
                        let fence = self.fence(at)?;
                        let slot = fence.attrs.get("slot").map(|s| s.trim()).filter(|s| !s.is_empty()).map(|slot| {
                            owner.as_ref().map_or_else(|| slot.to_owned(), |(_, name)| format!("{name}.{slot}"))
                        });
                        page.frames.push(FrameSource { block: at, slot, fence });
                    }
                    _ => (),
                }
            }
        }
        let mut k = self.first + 1;
        let mut module = None::<usize>;
        while k < last {
            let (block, end) = self.items[k - self.first];
            if let Some(m) = module
                && k + 1 == page.modules[m].blocks.end
            {
                module = None;
                k += 1;
                continue;
            }
            if let Some(instance) = openings.remove(&k) {
                if module.is_some() {
                    page.nested.push(instance);
                } else {
                    module = Some(page.modules.len());
                    page.modules.push(ModuleSource { instance, blocks: k..end + 1, scope: Scope::default() });
                }
                k += 1;
                continue;
            }
            if matches!(&block.kind,BlockKind::End(s) if &**s=="module") {
                k += 1;
                continue;
            }
            let owner = module.map(|m| page.modules[m].instance.name.as_str());
            if let Some(piece) = self.piece(k, owner, true)? {
                page.slots
                    .entry(piece.slot.clone())
                    .or_insert_with(|| Slot { source: piece.source, indices: vec![] })
                    .indices
                    .extend(piece.indices.clone());
                page.pieces.push(piece);
            } else {
                let scope = if let Some(m) = module { &mut page.modules[m].scope } else { &mut page.scope };
                if let BlockKind::Heading(level @ 1..=6) = block.kind {
                    scope.headings[(level - 1) as usize].get_or_insert(k);
                }
                if module.is_none() && matches!(&block.kind,BlockKind::Directive(s) if &**s=="toc") {
                    page.toc.push(k);
                }
                scope.unassigned.extend(self.indices(k).0);
            }
            k = end + 1;
        }
        Ok(page)
    }
}

impl ParsedChapter {
    /// Gather page and module content without laying it out. Supply the
    /// same source revision used for parsing. Ordinary chapters allocate
    /// no page index. Ranges include the original front matter offset.
    pub fn composed_pages(&self, source: &Source) -> Result<Vec<PageSource>> {
        self.page_sources(source).collect()
    }

    /// Read one authored page or spread at a time in source order using
    /// the same chapter revision. The iterator stores only the active
    /// container's block index and can be dropped after any page.
    pub fn page_sources<'a>(&'a self, source: &'a Source) -> impl Iterator<Item = Result<PageSource>> + 'a {
        let mut reader = Reader { chapter: self, source, first: 0, items: vec![] };
        let mut blocks = self.blocks().enumerate();
        let mut stack = vec![];
        let mut index = 0;
        std::iter::from_fn(move || {
            reader.items.clear();
            for (k, b) in blocks.by_ref() {
                if reader.items.is_empty() {
                    if !matches!(&b.kind,BlockKind::Begin(s) if &**s=="composedPage") {
                        continue;
                    }
                    reader.first = k;
                }
                reader.items.push((b, k));
                match &b.kind {
                    BlockKind::Begin(_) => stack.push(k - reader.first),
                    BlockKind::End(_) => {
                        let Some(at) = stack.pop() else { return Some(Err(Error::InvalidPosition)) };
                        reader.items[at].1 = k;
                        if stack.is_empty() {
                            break;
                        }
                    }
                    _ => (),
                }
            }
            if reader.items.is_empty() {
                return None;
            }
            for at in stack.drain(..) {
                reader.items[at].1 = self.len() - 1;
            }
            let page = reader.read(index);
            index += 1;
            Some(page)
        })
    }
}
