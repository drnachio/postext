//! The parts of a design and the settings that belong to each.
use serde_json::{Map, Value};
use std::sync::OnceLock;

macro_rules! parts {
    ($($(#[$doc:meta])* $part:ident $name:literal $keys:literal;)*) => {
        /// A part of a design: a group of the design panel.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[non_exhaustive]
        pub enum DesignPart { $($(#[$doc])* $part,)* }

        impl DesignPart {
            /// Every part, in the order of the panel.
            pub const ALL: &'static [Self] = &[$(Self::$part,)*];

            /// The name in a design file and on the command line.
            pub fn name(self) -> &'static str {
                match self { $(Self::$part => $name,)* }
            }

            /// Settings of the part. A dotted one claims a single field of
            /// a setting, and the plain one keeps the others.
            fn keys(self) -> &'static str {
                match self { $(Self::$part => $keys,)* }
            }
        }
    };
}

parts! {
    /// Size, margins, columns, floats and page templates.
    Page "page" "page layout pageTemplates dieCuts";
    /// Writing direction, binding and the CJK grid.
    Writing "writing" "cjk layout.writingMode page.binding";
    /// The palette and the contrast to keep.
    Colors "colors" "colorPalette contrast";
    /// The body text and the styles of its words.
    Text "text" "bodyText paragraphStyles chipStyles characterStyles markStyles codeStyle math footnotes links \
        lineNumbers citations symbolFont fontVariations";
    /// Where lines may break, and the quotation marks.
    Composition "composition" "bodyText.hyphenation.minWordLength bodyText.hyphenation.leftMin \
        bodyText.hyphenation.rightMin bodyText.hyphenation.capitalized bodyText.hyphenation.fewerHyphens \
        bodyText.hyphenation.ladders bodyText.hyphenation.maxConsecutive bodyText.hyphenation.ladderPenalty \
        bodyText.hyphenation.lastWord bodyText.hyphenation.lastWordPenalty bodyText.hyphenateAcrossColumns \
        bodyText.stacks bodyText.stackMinCharacters bodyText.stackPenalty bodyText.citationBreaks \
        bodyText.citationBreakPenalty bodyText.operatorBreaks bodyText.operatorBreakPenalty bodyText.wordTies \
        bodyText.wordTiePenalty typography";
    /// Titles, contents and the index.
    Headings "headings" "headings headingStyles toc index crossRefs";
    /// Bulleted and numbered lists.
    Lists "lists" "unorderedLists orderedLists";
    /// Captions, tables, diagrams, scores and videos.
    Figures "figures" "captionStyle tableStyle tableStyles diagramStyle diagrams diagramThemes scoreStyle scoreStyles \
        videoStyle labelStyles";
    /// Boxes and the looks of frames.
    Callouts "callouts" "calloutStyles frameLooks";
    /// Exercises.
    Exercises "exercises" "exerciseStyles exercises";
    /// Comics.
    Comics "comics" "comics";
    /// Running heads and feet.
    Running "running" "header footer";
    /// Part openers.
    Parts "parts" "parts";
    /// What each output does with the design.
    Output "output" "print pdfGeneration epubGeneration braille htmlViewer canvasViewer page.cutLines";
    /// The book in three dimensions.
    Folio "folio" "folio";
    /// The printed cover.
    Cover "cover" "cover";
    /// The baseline grid.
    Advanced "advanced" "page.baselineGrid";
}

impl DesignPart {
    /// The part with this name.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|part| part.name() == name)
    }

    /// The part that owns a setting (`page`) or one field of it
    /// (`page.binding`). `None` for those of the book itself, and for the
    /// fonts and chapter styles that travel with the parts.
    pub fn of(path: &str) -> Option<Self> {
        let whole = path.split('.').next().unwrap_or(path);
        let find = |path: &str| slots().iter().find(|slot| slot.path() == path).map(|slot| slot.part);
        find(path).or_else(|| find(whole))
    }
}

/// A setting that one part owns, or a single field of it.
pub(super) struct Slot {
    pub part: DesignPart,
    key: &'static str,
    /// The field of the setting, dotted when it is deeper.
    field: Option<&'static str>,
    /// The fields that other parts own.
    except: Vec<&'static str>,
}

/// Every slot, in the order of the parts.
pub(super) fn slots() -> &'static [Slot] {
    static SLOTS: OnceLock<Vec<Slot>> = OnceLock::new();
    SLOTS.get_or_init(|| {
        let all: Vec<_> =
            DesignPart::ALL.iter().flat_map(|part| part.keys().split_whitespace().map(|path| (*part, path))).collect();
        let slot = |&(part, path): &(DesignPart, &'static str)| {
            let (key, field) = path.split_once('.').map_or((path, None), |(key, field)| (key, Some(field)));
            let others = all.iter().filter_map(|(_, other)| other.split_once('.')).filter(|(k, _)| *k == path);
            Slot { part, key, field, except: others.map(|(_, field)| field).collect() }
        };
        all.iter().map(slot).collect()
    })
}

fn at<'a>(node: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(node, |node, key| node.as_object()?.get(key))
}

/// The object with a dotted field set, or removed. Objects left empty on
/// the way go too.
fn with(node: Option<Value>, path: &str, value: Option<Value>) -> Option<Value> {
    let mut object = match node {
        Some(Value::Object(object)) => object,
        _ => Map::new(),
    };
    let (key, rest) = path.split_once('.').map_or((path, None), |(key, rest)| (key, Some(rest)));
    let child = match rest {
        Some(rest) => with(object.get(key).cloned(), rest, value),
        None => value,
    };
    put(&mut object, key, child);
    (!object.is_empty()).then_some(Value::Object(object))
}

/// Set a member, or remove it and keep the order of the others.
pub(super) fn put(object: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(value) => _ = object.insert(key.into(), value),
        None => _ = object.shift_remove(key),
    }
}

impl Slot {
    fn path(&self) -> String {
        self.field.map_or_else(|| self.key.into(), |field| format!("{}.{field}", self.key))
    }

    /// The setting without the fields of other parts. `None` when unset.
    pub fn read(&self, config: &Value) -> Option<Value> {
        let value = config.get(self.key)?;
        if let Some(field) = self.field {
            return at(value, field).cloned();
        }
        if !value.is_object() {
            return Some(value.clone());
        }
        let claimed = self.except.iter().filter(|field| at(value, field).is_some());
        claimed.map(|field| (*field, None)).try_fold(value.clone(), |rest, (field, none)| with(Some(rest), field, none))
    }

    /// Set or remove the setting. The fields of other parts stay.
    pub fn write(&self, config: &mut Map<String, Value>, value: Option<Value>) {
        let current = config.get(self.key);
        let written = if let Some(field) = self.field {
            with(current.cloned(), field, value)
        } else if self.except.is_empty() {
            value
        } else {
            let keep = |field: &str| current.and_then(|node| at(node, field)).cloned();
            self.except.iter().fold(value.filter(Value::is_object), |merged, field| with(merged, field, keep(field)))
        };
        put(config, self.key, written);
    }
}
