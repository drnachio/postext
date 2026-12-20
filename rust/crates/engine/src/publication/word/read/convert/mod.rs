//! Conversion is deliberately separate from review. This path imports
//! what Word displays and does not consult the private source map.
mod paragraph;
mod table;

use super::{
    Block, CancellationToken, Chapter, ChapterMode, Error, Import, ImportOptions, Index, Item, Paragraph, Result,
    Value, WordDocument,
    contents::extension,
    inline::{Runs, guard},
    targets::{Role, Targets, clean},
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Block,
    List,
    Markup,
}
#[derive(Default)]
struct Chunks {
    text: String,
    last: Option<Kind>,
}
impl Chunks {
    fn push(&mut self, kind: Kind, text: &str) {
        if let Some(last) = self.last {
            self.text.push('\n');
            if last != kind || kind == Kind::Block {
                self.text.push('\n');
            }
        }
        self.last = Some(kind);
        self.text.push_str(text);
    }
}
struct Group {
    role: Role,
    title: Option<String>,
    chunks: Chunks,
    verse_lines: bool,
    continuing: bool,
}
#[derive(Default)]
struct Names {
    seen: BTreeSet<String>,
    next: Index<u64>,
}
impl Names {
    fn unique(&mut self, base: &str) -> String {
        if self.seen.insert(base.into()) {
            return base.into();
        }
        let (stem, start) = base
            .rsplit_once('-')
            .and_then(|(a, b)| b.parse::<u32>().ok().map(|n| (a, u64::from(n) + 1)))
            .unwrap_or((base, 2));
        let next = self.next.entry(stem.into()).or_insert(start);
        *next = (*next).max(start);
        loop {
            let id = format!("{stem}-{next}");
            *next += 1;
            if self.seen.insert(id.clone()) {
                return id;
            }
        }
    }
}
#[derive(Clone, Copy)]
enum Recent {
    Image(usize),
    Table(usize),
}
struct Converter<'a> {
    rules: Targets<'a>,
    options: &'a ImportOptions,
    cancel: &'a CancellationToken,
    out: Import,
    explicit_chapters: bool,
    title: Option<String>,
    chunks: Chunks,
    notes: Vec<String>,
    note_count: usize,
    group: Option<Group>,
    depth: usize,
    counters: Index<[Option<i64>; 9]>,
    indent: Vec<(usize, usize)>,
    names: Names,
    pending: Option<String>,
    recent: Option<Recent>,
    remaining: usize,
}
pub(super) fn run(doc: &WordDocument, options: &ImportOptions, cancel: &CancellationToken) -> Result<Import> {
    let template = options.template.as_ref().or(doc.template.as_ref()).unwrap_or(&Value::Null);
    if !template.is_null() && template["version"] != 1 {
        return Err(super::invalid("expected a version 1 style template"));
    }
    let rules = Targets::new(doc, template, &options.config);
    let explicit_chapters = doc.blocks.iter().any(|b| matches!(b,Block::Text(p) if rules.role(p)==Role::Chapter));
    let out = Import {
        title: doc.title.clone(),
        author: doc.author.clone(),
        chapters: vec![],
        pictures: vec![],
        tables: vec![],
        diagnostics: doc.diagnostics.clone(),
        skipped_pictures: vec![],
        dropped_heading_notes: 0,
    };
    let mut c = Converter {
        rules,
        options,
        cancel,
        out,
        explicit_chapters,
        title: None,
        chunks: Chunks::default(),
        notes: vec![],
        note_count: 0,
        group: None,
        depth: 0,
        counters: Index::new(),
        indent: vec![],
        names: Names { seen: options.existing_ids.iter().cloned().collect(), ..Default::default() },
        pending: None,
        recent: None,
        remaining: doc.output_limit,
    };
    c.blocks(&doc.blocks)?;
    c.flush(None);
    if c.out.chapters.is_empty() {
        c.out.chapters.push(Chapter::new("chapter-1.md", options.untitled.as_str(), ""));
    }
    Ok(c.out)
}

impl Converter<'_> {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.remaining = self.remaining.checked_sub(n).ok_or(Error::Limit("Word conversion size"))?;
        Ok(())
    }
    fn blocks(&mut self, blocks: &[Block]) -> Result<()> {
        for block in blocks {
            self.cancel.check()?;
            match block {
                Block::Text(p) => self.paragraph(p)?,
                Block::Table(grid) => self.table(grid)?,
            }
        }
        Ok(())
    }
    fn push(&mut self, kind: Kind, text: &str) {
        self.recent = None;
        if kind != Kind::List {
            self.indent.clear();
        }
        if let Some(g) = &mut self.group {
            g.chunks.push(kind, text);
        } else {
            self.chunks.push(kind, text);
        }
    }
    fn close(&mut self) {
        let Some(g) = self.group.take() else {
            return;
        };
        if g.chunks.last.is_none() && g.title.is_none() {
            return;
        }
        let mut opening = match g.role {
            Role::Callout(id, _) => {
                let title = g.title.map_or_else(String::new, |s| format!(" title=\"{}\"", clean(&s)));
                format!(":::callout{{type=\"{id}\"{title}}}")
            }
            Role::Verse(style) => {
                let mut attrs = vec![];
                if !style.is_empty() {
                    attrs.push(format!("style=\"{style}\""));
                }
                if g.verse_lines {
                    attrs.push("layout=lines".into());
                }
                if attrs.is_empty() { ":::verse".into() } else { format!(":::verse{{{}}}", attrs.join(" ")) }
            }
            Role::Paragraphs(id) => format!(":::paragraphs{{style=\"{id}\"}}"),
            _ => return,
        };
        if !g.chunks.text.is_empty() {
            opening.push('\n');
            opening.push_str(&g.chunks.text);
        }
        opening.push_str("\n:::");
        self.push(Kind::Block, &opening);
    }
    fn group(&mut self, role: Role, title: Option<String>) {
        if title.is_none() && self.group.as_ref().is_some_and(|g| g.role == role) {
            return;
        }
        self.close();
        self.group = Some(Group { role, title, chunks: Chunks::default(), verse_lines: false, continuing: false });
    }
    fn flush_caption(&mut self) {
        if let Some(text) = self.pending.take() {
            self.push(Kind::Block, &guard(&text));
        }
    }
    fn flush(&mut self, next: Option<String>) {
        self.close();
        self.flush_caption();
        for note in self.notes.drain(..) {
            self.chunks.push(Kind::Block, &note);
        }
        let mut body = std::mem::take(&mut self.chunks).text;
        if !body.trim().is_empty() || self.title.is_some() {
            if !body.is_empty() {
                body.push('\n');
            }
            let file = format!("chapter-{}.md", self.out.chapters.len() + 1);
            let name = self.title.take().unwrap_or_else(|| self.options.untitled.clone());
            self.out.chapters.push(Chapter::new(file, name, body));
        }
        self.indent.clear();
        self.recent = None;
        self.title = next;
    }
    fn picture(&mut self, index: usize) -> Result<()> {
        if self.rules.options["images"] == false {
            return Ok(());
        }
        let original = &self.rules.doc.pictures[index];
        self.charge(original.id.len() + original.path.len() + original.alt.as_ref().map_or(0, String::len))?;
        let mut p = original.clone();
        if extension(&p.path) == "bin" {
            self.out.skipped_pictures.push(p.path.rsplit('/').next().unwrap_or(&p.path).into());
            return Ok(());
        }
        let mut name = slug(p.alt.as_deref().unwrap_or_default());
        if name.is_empty() {
            name = slug(&p.id);
        }
        if !name.bytes().any(|c| c.is_ascii_lowercase())
            || matches!(name.split('-').next(), Some("image" | "imagen" | "picture" | "figure"))
        {
            name = format!("fig-{}", self.out.pictures.len() + 1);
        }
        p.id = self.names.unique(&name);
        p.caption = self.pending.take();
        self.push(Kind::Block, &format!("::resource{{id=\"{}\"}}", p.id));
        self.recent = Some(Recent::Image(self.out.pictures.len()));
        self.out.pictures.push(p);
        Ok(())
    }
    fn caption(&mut self, text: String) {
        let slot = match self.recent {
            Some(Recent::Image(i)) => Some(&mut self.out.pictures[i].caption),
            Some(Recent::Table(i)) => Some(&mut self.out.tables[i].caption),
            None => None,
        };
        if let Some(slot) = slot
            && slot.is_none()
        {
            *slot = Some(text);
        } else {
            self.flush_caption();
            self.pending = Some(text);
        }
    }
    fn marker(&mut self, id: &str, level: usize, cell: bool) -> String {
        let Some((base, starts)) = self.rules.doc.numbering.ids.get(id) else {
            return "- ".into();
        };
        let Some(&(true, first)) = self.rules.doc.numbering.levels.get(&(base.clone(), level)) else {
            return "- ".into();
        };
        let k = if cell { format!("cell:{id}") } else { format!("list:{id}") };
        let levels = self.counters.entry(k).or_default();
        let start = if cell { first } else { starts.get(&level).copied().unwrap_or(first) };
        let n = levels[level].map_or(start, |i| i.saturating_add(1));
        levels[level] = Some(n);
        if !cell {
            levels[level + 1..].fill(None);
        }
        format!("{n}. ")
    }
}
fn slug(s: &str) -> String {
    let stem = s
        .rsplit_once('.')
        .filter(|(_, end)| (2..=4).contains(&end.len()) && end.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map_or(s, |(s, _)| s);
    Chapter::slug(stem)
        .split('-')
        .take(4)
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(40)
        .collect::<String>()
        .trim_end_matches('-')
        .into()
}
