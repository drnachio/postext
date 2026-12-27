//! The chapters and the resources of one side of a join, with the numbers
//! that the layout counts the chapters by.
use super::Part;
use super::references::{rename_in, renamed};
use crate::math::numbering::{advance_heading, counted};
use crate::project::{Chapter, Document};
use crate::{Block, BlockKind, ParsedChapter, Parser, Result, Source};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::ops::Range;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub(super) struct Text {
    pub title: String,
    pub markdown: String,
    pub number: Option<u32>,
    /// Where a chapter without a number belongs.
    pub place: Option<Place>,
    /// The part that it comes from.
    pub source: usize,
}

/// A chapter without a number goes after the one with `number`, or before
/// it when it opens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub number: u32,
    pub before: bool,
}

#[derive(Default)]
pub(super) struct Side {
    pub texts: Vec<Text>,
    pub resources: Vec<Value>,
    /// The part that each resource comes from.
    pub origins: Vec<usize>,
    pub config: Value,
    pub start: Option<u32>,
}

/// The first title that takes a number, with the settings of its chapter.
struct Read {
    chapter: ParsedChapter,
    config: Value,
}

impl Read {
    fn new(markdown: &str, config: &Value) -> Result<Self> {
        let mut parser = Parser::new();
        let source = Source::new(markdown);
        let chapter = parser.read(0, &source, config)?;
        let config = crate::layout::chapter_settings(config, &chapter, None);
        Ok(Self { chapter: parser.read(0, &source, &config)?, config })
    }

    fn title(&self) -> Option<(usize, &Block)> {
        let mut blocks = self.chapter.blocks().enumerate();
        blocks.find(|(_, block)| block.kind == BlockKind::Heading(1) && counted(block, &self.config))
    }

    fn number(&self, counters: &mut [u32; 6]) -> Option<u32> {
        let mut number = None;
        for block in self.chapter.blocks() {
            if let BlockKind::Heading(level) = block.kind
                && advance_heading(counters, level, block, &self.config)
                && level == 1
            {
                number.get_or_insert(counters[0]);
            }
        }
        number
    }
}

/// The numbers that name the files: that of the chapter, or of the one
/// before it.
pub(super) fn file_numbers(numbers: &[Option<u32>]) -> Vec<u32> {
    let mut last = 0;
    numbers
        .iter()
        .map(|number| {
            last = number.unwrap_or(last);
            last
        })
        .collect()
}

/// The number that a file is named after, as in `03-dusk.md`.
fn file_number(name: &str) -> Option<u32> {
    let digits = name.bytes().take_while(u8::is_ascii_digit).count();
    let next = name[digits..].chars().next()?;
    ((1..=4).contains(&digits) && "-_ .".contains(next)).then(|| name[..digits].parse().ok()).flatten()
}

/// `00-dedicatoria.md` reads "Dedicatoria".
fn file_title(name: &str) -> String {
    let base = name.rsplit_once('.').map_or(name, |(base, _)| base);
    let base = if file_number(base).is_some() {
        base.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['-', '_', ' ', '.'])
    } else {
        base
    };
    let words = base.split(['-', '_']).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let mut letters = words.trim().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => name.to_owned(),
    }
}

/// Compare two file names: numbers by value, and letters without case or
/// marks.
fn by_name(a: &str, b: &str) -> Ordering {
    fn key(name: &str) -> Vec<(u8, u64, String)> {
        let plain: String = name.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase();
        let mut out = Vec::new();
        let mut rest = plain.as_str();
        while let Some(first) = rest.chars().next() {
            let digit = first.is_ascii_digit();
            let end = rest.find(|c: char| c.is_ascii_digit() != digit).unwrap_or(rest.len());
            let (piece, tail) = rest.split_at(end);
            out.push(if digit { (0, piece.parse().unwrap_or(u64::MAX), String::new()) } else { (1, 0, piece.into()) });
            rest = tail;
        }
        out
    }
    key(a).cmp(&key(b)).then_with(|| a.cmp(b))
}

/// `id`, or `id-2`, `id-3`… when it is taken.
pub(super) fn free(id: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(id) {
        return id.to_owned();
    }
    (2..).map(|n| format!("{id}-{n}")).find(|id| !taken(id)).unwrap_or_default()
}

impl Side {
    pub fn of(doc: &Document) -> Result<Self> {
        let config = doc.config().clone();
        let start = &doc.metadata()["start"]["headings"];
        let mut counters: [u32; 6] = std::array::from_fn(|level| {
            start[format!("h{}", level + 1)].as_u64().and_then(|n| n.try_into().ok()).unwrap_or(0)
        });
        let start = start["h1"].as_u64().and_then(|n| n.try_into().ok());
        let mut texts = Vec::new();
        for chapter in doc.chapters() {
            let markdown = chapter.source.text().into_owned();
            let number = Read::new(&markdown, &config)?.number(&mut counters);
            texts.push(Text { title: chapter.title.to_string(), markdown, number, place: None, source: 0 });
        }
        let resources: Vec<_> = doc.resources().iter().map(|resource| resource.metadata().clone()).collect();
        let mut out = Self { texts, origins: vec![0; resources.len()], resources, config, start };
        out.find_places();
        Ok(out)
    }

    /// After the numbered chapter before it, or else before the next one.
    fn find_places(&mut self) {
        let mut last = self.start;
        for text in &mut self.texts {
            match text.number {
                Some(_) => last = text.number,
                None => text.place = last.map(|number| Place { number, before: false }),
            }
        }
        let mut next = None;
        for text in self.texts.iter_mut().rev() {
            match text.number {
                Some(_) => next = text.number,
                None if text.place.is_none() => text.place = next.map(|number| Place { number, before: true }),
                None => (),
            }
        }
    }

    pub fn numbers(&self) -> Vec<Option<u32>> {
        self.texts.iter().map(|text| text.number).collect()
    }

    pub fn ids(&self) -> BTreeSet<&str> {
        self.resources.iter().filter_map(|resource| resource["id"].as_str()).collect()
    }

    /// Read several files as one part of `book`, in the order of their
    /// names. A loose chapter goes by the number that its title or its file
    /// gives, or after the last one. The design is that of the first book,
    /// with the fonts of the others. A resource with the name of one from
    /// an earlier file takes another name.
    pub fn gather(book: &Side, parts: &[Part]) -> Result<Self> {
        let mut order: Vec<usize> = (0..parts.len()).collect();
        order.sort_by(|a, b| by_name(parts[*a].name(), parts[*b].name()));
        let mut last = book.numbers().into_iter().flatten().max().unwrap_or(0);
        let first = order.iter().find_map(|index| match &parts[*index] {
            Part::Book { book, .. } => Some(book.config()),
            Part::Markdown { .. } => None,
        });
        let mut out = Side { config: first.unwrap_or(&book.config).clone(), ..Self::default() };
        let mut fonts = families(&out.config).to_vec();
        for index in order {
            match &parts[index] {
                Part::Markdown { name, markdown } => {
                    let markdown: String = markdown
                        .trim_start_matches('\u{feff}')
                        .replace("\r\n", "\n")
                        .replace('\r', "\n")
                        .nfc()
                        .collect();
                    let read = Read::new(&markdown, &book.config)?;
                    let named = file_number(name);
                    let number = read.title().zip(read.number(&mut [0; 6])).map(|((_, title), own)| {
                        if title.attrs.contains_key("startAt") { own } else { named.unwrap_or(last + 1) }
                    });
                    last = last.max(number.unwrap_or(0));
                    let heading = read.chapter.blocks().find(|block| block.kind == BlockKind::Heading(1));
                    let title = [
                        heading.map(|block| block.text.value.trim()),
                        read.chapter.front.metadata["title"].as_str().map(str::trim),
                    ];
                    let title = title.into_iter().flatten().find(|title| !title.is_empty()).map(str::to_owned);
                    let title = title.unwrap_or_else(|| file_title(name));
                    let place = named.filter(|_| number.is_none()).map(|number| Place { number, before: false });
                    out.texts.push(Text { title, markdown, number, place, source: index });
                }
                Part::Book { book, .. } => {
                    let mut side = Side::of(book)?;
                    last = side.numbers().into_iter().flatten().fold(last, u32::max);
                    let own: BTreeSet<String> = side.ids().into_iter().map(Into::into).collect();
                    for id in own.iter().filter(|id| out.ids().contains(id.as_str())).cloned().collect::<Vec<_>>() {
                        let to = free(&id, |id| out.ids().contains(id) || side.ids().contains(id));
                        side.rename(&id, &to)?;
                    }
                    for family in families(&side.config) {
                        if !fonts.iter().any(|old| same_name(old, family)) {
                            fonts.push(family.clone());
                        }
                    }
                    out.texts.extend(side.texts.into_iter().map(|text| Text { source: index, ..text }));
                    out.origins.extend(side.resources.iter().map(|_| index));
                    out.resources.append(&mut side.resources);
                }
            }
        }
        if !fonts.is_empty() {
            out.config["customFonts"] = json!(fonts);
        }
        Ok(out)
    }

    /// Give a resource another name, with every reference to it.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        for text in &mut self.texts {
            if let Some(next) = renamed(&text.markdown, from, to)? {
                text.markdown = next;
            }
        }
        for resource in &mut self.resources {
            if resource["id"] == from {
                resource["id"] = to.into();
            } else {
                rename_in(resource, from, to)?;
            }
        }
        Ok(())
    }

    /// Whether the numbered title of a chapter states its number.
    pub fn states_number(&self, markdown: &str) -> Result<bool> {
        Ok(Read::new(markdown, &self.config)?.title().is_some_and(|(_, title)| title.attrs.contains_key("startAt")))
    }

    /// The chapter with `{startAt=n}` in its first numbered title.
    pub fn with_number(&self, markdown: &str, number: u32) -> Result<String> {
        let read = Read::new(markdown, &self.config)?;
        let Some(place) = read.title().and_then(|(index, _)| read.chapter.range(index)) else {
            return Ok(markdown.to_owned());
        };
        let start = place.start.utf8;
        let line = markdown[start..].split('\n').next().unwrap_or_default().trim_end_matches([' ', '\t', '\r']);
        let attrs = line.strip_suffix('}').and_then(|inside| {
            let open = inside.rfind('{')?;
            (!inside[open + 1..].contains('}')).then(|| open + 1..inside.len())
        });
        let next = match attrs {
            None => format!("{line} {{startAt={number}}}"),
            Some(range) => {
                let own = &line[range.clone()];
                let own = match stated(own) {
                    Some(at) => format!("{}startAt={number}{}", &own[..at.start], &own[at.end..]),
                    None => format!("startAt={number} {}", own.trim()).trim().to_owned(),
                };
                format!("{}{{{own}}}", &line[..range.start - 1])
            }
        };
        Ok([&markdown[..start], &next, &markdown[start + line.len()..]].concat())
    }
}

/// The place of `startAt=…` in some attributes.
fn stated(attrs: &str) -> Option<Range<usize>> {
    for (start, key) in attrs.match_indices("startAt") {
        if attrs[..start].chars().next_back().is_some_and(|c| !c.is_whitespace()) {
            continue;
        }
        let Some(value) = attrs[start + key.len()..].trim_start().strip_prefix('=') else { continue };
        let value = value.trim_start();
        let from = attrs.len() - value.len();
        let quoted = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        let len = match quoted {
            Some(quote) => value[1..].find(quote).map(|n| n + 2),
            None => Some(value.find(char::is_whitespace).unwrap_or(value.len())),
        };
        return len.map(|len| start..from + len);
    }
    None
}

pub(super) fn families(config: &Value) -> &[Value] {
    config["customFonts"].as_array().map_or(&[], Vec::as_slice)
}

pub(super) fn same_name(a: &Value, b: &Value) -> bool {
    let name = |family: &Value| family["name"].as_str().unwrap_or_default().to_lowercase();
    name(a) == name(b)
}

/// The path of an added chapter: `03-dusk.md` in the folder of the others.
pub(super) fn chapter_path(
    folder: &str,
    number: u32,
    title: &str,
    widest: usize,
    taken: &mut BTreeSet<String>,
) -> String {
    let digits = widest.to_string().len().max(2);
    let slug = Some(Chapter::slug(title)).filter(|slug| !slug.is_empty()).unwrap_or_else(|| "chapter".into());
    let name = free(&format!("{number:0digits$}-{slug}"), |name| taken.contains(name));
    taken.insert(name.clone());
    format!("{folder}{name}.md")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_give_numbers_titles_and_an_order() {
        assert_eq!(
            (file_number("03-dusk.md"), file_number("2024.md"), file_number("dusk.md")),
            (Some(3), Some(2024), None)
        );
        assert_eq!(file_number("12345-a.md"), None);
        assert_eq!(
            (file_title("00-dedicatoria.md"), file_title("the_end.markdown")),
            ("Dedicatoria".into(), "The end".into())
        );
        let mut names = ["10-b.md", "Épica.md", "9-a.md", "epílogo.md", "02-c.md"];
        names.sort_by(|a, b| by_name(a, b));
        assert_eq!(names, ["02-c.md", "9-a.md", "10-b.md", "Épica.md", "epílogo.md"]);
    }

    #[test]
    fn a_title_states_its_number() {
        let side = Side { config: json!({"headingStyles": [{"id": "front", "numbered": false}]}), ..Side::default() };
        let set = |text: &str| side.with_number(text, 7).unwrap();
        assert_eq!(set("# Uno  \n\nTexto\n"), "# Uno {startAt=7}  \n\nTexto\n");
        assert_eq!(set("# A {style=front}\n\n# B {startAt=\"2\" #b}\n"), "# A {style=front}\n\n# B {startAt=7 #b}\n");
        assert_eq!(set("---\ntitle: X\n---\n\n# Uno {#uno}"), "---\ntitle: X\n---\n\n# Uno {startAt=7 #uno}");
        assert_eq!(set("```\n# no\n```\n"), "```\n# no\n```\n");
    }
}
