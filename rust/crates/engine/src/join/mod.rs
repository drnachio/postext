//! Chapters of other books and loose chapters added to a book.
//!
//! A part of a book can be written or converted apart. Each of its chapters
//! takes its place by its number, or replaces the chapter that has it. The
//! resources that its text names come along, and one with the name of a
//! resource that the book still uses takes another name, with every
//! reference to it. The design stays that of the book. Only the font
//! families that it lacks are added.
mod plan;
mod references;
mod side;

use crate::project::Document;
use crate::{Error, Result};
use serde_json::{Value, json};
use side::{Side, chapter_path, same_name};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// One file to join.
#[derive(Clone, Debug)]
pub enum Part {
    /// A book, whose chapters keep the numbers that it gives them.
    Book {
        /// The name of the file, which gives its order among the parts.
        name: String,
        /// The book in the language of the one that it joins.
        book: Document,
    },
    /// One chapter. A name such as `03-dusk.md` gives its number when its
    /// title does not.
    Markdown {
        /// The name of the file.
        name: String,
        /// Its text.
        markdown: String,
    },
}

impl Part {
    /// The name of the file.
    pub fn name(&self) -> &str {
        match self {
            Self::Book { name, .. } | Self::Markdown { name, .. } => name,
        }
    }
}

/// What becomes of a chapter of the parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A new chapter of the book.
    Add,
    /// In place of a chapter of the book.
    Replace,
    /// Left out.
    Skip,
}

/// Where a chapter goes, or which one it replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The number of the chapter.
    Number(u32),
    /// For a chapter without a number, the chapter of the book that it
    /// replaces or that it goes after. `None` is the start of the book.
    Chapter(Option<usize>),
}

/// The choice for one chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// What to do with it.
    pub action: Action,
    /// Where.
    pub target: Target,
}

/// Why a choice does not fit the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem {
    /// The book has no such chapter to replace or to go after.
    NoSuchChapter,
    /// The book or another chapter of the parts has the number.
    SameNumber,
    /// Numbers start at one.
    BadNumber,
    /// A chapter without a number would replace one that has it, and those
    /// after it would lose one.
    Unnumbered,
    /// Another chapter of the parts replaces the same one.
    SamePlace,
    /// A chapter with a number goes by it, not by a place.
    Numbered,
}

/// A choice that does not fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Issue {
    /// The chapter of the parts.
    pub chapter: usize,
    /// What is wrong.
    pub problem: Problem,
}

/// A resource that takes another name in the book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// Its name in the part.
    pub id: String,
    /// Its name in the book.
    pub rename: String,
}

/// A chapter of either side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its title.
    pub title: String,
    /// The number that the layout gives it. A cover or a prologue has none.
    pub number: Option<u32>,
    /// Its file in the book, or the name of its part.
    pub file: String,
    /// The resources that it brings. Empty for those of the book.
    pub resources: Vec<String>,
}

/// What some choices would do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Review {
    /// The chapter of the book that each one replaces.
    pub replaces: Vec<Option<usize>>,
    /// The resources to rename, with the name proposed for each.
    pub clashes: Vec<Clash>,
    /// The choices that do not fit.
    pub problems: Vec<Issue>,
    /// The clashes whose name in `renames` cannot be used.
    pub bad_names: Vec<String>,
}

/// A chapter of the book after the join.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Its title.
    pub title: String,
    /// Its file.
    pub file: String,
    /// Its number, or that of the numbered chapter before it.
    pub number: u32,
}

/// The files of a book after a join.
#[derive(Clone, Debug)]
pub struct Joined {
    /// Every file of the book.
    pub files: BTreeMap<String, Arc<[u8]>>,
    /// Those that are new or changed.
    pub written: BTreeSet<String>,
    /// The new chapters.
    pub added: Vec<Placed>,
    /// The chapters with another text.
    pub replaced: Vec<Placed>,
    /// The resources that came, by their name in the book.
    pub resources: Vec<String>,
    /// Those that changed their name.
    pub renamed: Vec<Clash>,
    /// The families that the book did not have.
    pub fonts: Vec<String>,
}

/// A book and the parts to join to it.
///
/// ```
/// use postext_engine::{Chapter, Document, join::{Action, Join, Part}};
/// let book = Document::book("Guide", "en", vec![
///     Chapter::new("chapters/01-one.md", "One", "# One\n"),
///     Chapter::new("chapters/02-three.md", "Three", "# Three {startAt=3}\n"),
/// ], serde_json::json!({}))?;
/// let join = Join::new(&book, vec![Part::Markdown { name: "02-two.md".into(), markdown: "# Two\n".into() }])?;
/// let choices = join.propose();
/// assert_eq!(choices[0].action, Action::Add);
/// let joined = join.apply(&choices, &Default::default())?;
/// assert_eq!(joined.added[0].file, "chapters/02-two.md");
/// # Ok::<(), postext_engine::Error>(())
/// ```
pub struct Join {
    book: Document,
    parts: Vec<Part>,
    own: Side,
    part: Side,
    own_uses: plan::Uses,
    uses: plan::Uses,
}

impl Join {
    /// Read the book and the parts, in the order of their names.
    pub fn new(book: &Document, parts: Vec<Part>) -> Result<Self> {
        for (name, doc) in parts.iter().filter_map(|part| match part {
            Part::Book { name, book } => Some((name.as_str(), book)),
            Part::Markdown { .. } => None,
        }) {
            if !doc.manifest()["design"].is_null() {
                return Err(Error::Manifest(format!("{name} is a design file: it has no chapters")));
            }
        }
        if book.manifest()["version"] == 1 {
            return Err(Error::Manifest("a book with a single file has no list of chapters to join".into()));
        }
        let own = Side::of(book)?;
        let part = Side::gather(&own, &parts)?;
        let (own_uses, uses) = (plan::Uses::of(&own)?, plan::Uses::of(&part)?);
        Ok(Self { book: book.clone(), parts, own, part, own_uses, uses })
    }

    /// The chapters of the book.
    pub fn book(&self) -> Vec<Entry> {
        let files = self.book.chapters().map(|chapter| chapter.file.to_string());
        let texts = self.own.texts.iter().zip(files);
        texts
            .map(|(text, file)| Entry { title: text.title.clone(), number: text.number, file, resources: vec![] })
            .collect()
    }

    /// The chapters of the parts, in the order of the choices.
    pub fn chapters(&self) -> Vec<Entry> {
        let entry = |(index, text): (usize, &side::Text)| {
            let used = self.uses.brought([index].into_iter());
            let ids = self.part.resources.iter().filter_map(|resource| resource["id"].as_str());
            Entry {
                title: text.title.clone(),
                number: text.number,
                file: self.parts[text.source].name().to_owned(),
                resources: ids.filter(|id| used.contains(*id)).map(Into::into).collect(),
            }
        };
        self.part.texts.iter().enumerate().map(entry).collect()
    }

    /// The choice that each chapter gets when nobody makes another one. A
    /// chapter takes the place of the one with its number, or is added.
    pub fn propose(&self) -> Vec<Choice> {
        plan::propose(&self.own, &self.part)
    }

    fn check(&self, choices: &[Choice]) -> Result<()> {
        let count = self.part.texts.len();
        if choices.len() == count {
            Ok(())
        } else {
            Err(Error::Manifest(format!("{count} chapters need {count} choices")))
        }
    }

    /// What some choices would do. `renames` has the names for the clashes
    /// that do not take the proposed one.
    pub fn review(&self, choices: &[Choice], renames: &BTreeMap<String, String>) -> Result<Review> {
        self.check(choices)?;
        let clashes = plan::clashes(&self.own, &self.own_uses, &self.part, &self.uses, choices);
        Ok(Review {
            replaces: choices.iter().map(|choice| plan::replaced(&self.own, choice)).collect(),
            problems: plan::problems(&self.own, &self.part, choices),
            bad_names: plan::bad_names(&self.own, &self.part, &clashes, renames),
            clashes,
        })
    }

    /// The book with the chosen chapters. Its manifest is edited, so that
    /// its other editions, its covers and its view stay as they were.
    pub fn apply(&self, choices: &[Choice], renames: &BTreeMap<String, String>) -> Result<Joined> {
        let review = self.review(choices, renames)?;
        if let Some(issue) = review.problems.first() {
            return Err(Error::Manifest(format!("chapter {}: {:?}", issue.chapter + 1, issue.problem)));
        }
        if !review.bad_names.is_empty() {
            return Err(Error::Manifest(format!("names that cannot be used: {}", review.bad_names.join(", "))));
        }
        let mut clashes = review.clashes;
        for clash in &mut clashes {
            if let Some(name) = renames.get(&clash.id) {
                clash.rename.clone_from(name);
            }
        }
        let plan = plan::plan(&self.own, &self.part, &self.uses, choices, clashes)?;
        let files = self.book.files()?;
        let mut out = Joined {
            files: files.clone(),
            written: BTreeSet::new(),
            added: vec![],
            replaced: vec![],
            resources: vec![],
            renamed: vec![],
            fonts: plan.fonts.iter().filter_map(|family| Some(family["name"].as_str()?.to_owned())).collect(),
        };
        let mut manifest = self.book.manifest().clone();
        self.chapter_list(&mut manifest, &plan, &mut out);

        let mut moved: Vec<BTreeMap<String, String>> = vec![BTreeMap::new(); self.parts.len()];
        let mut brought = Vec::new();
        for (mut resource, origin) in plan.resources.into_iter().zip(plan.origins) {
            self.bring(&mut resource, origin, &files, &mut moved, &mut out)?;
            brought.push(resource);
        }
        out.resources = brought.iter().filter_map(|resource| Some(resource["id"].as_str()?.to_owned())).collect();
        let comes = |resource: &Value| out.resources.iter().any(|id| resource["id"] == id.as_str());
        let mut resources: Vec<Value> = manifest["resources"].as_array().cloned().unwrap_or_default();
        resources.retain(|resource| !comes(resource));
        resources.extend(brought);
        manifest["resources"] = resources.into();
        // The words that the book had for a replaced resource go with it.
        for entry in
            manifest.get_mut("localized").and_then(Value::as_object_mut).into_iter().flat_map(|map| map.values_mut())
        {
            let Some(words) = entry.get_mut("resources").and_then(Value::as_array_mut) else { continue };
            words.retain(|resource| !comes(resource));
            if words.is_empty() {
                entry.as_object_mut().map(|entry| entry.shift_remove("resources"));
            }
        }
        self.fonts(&mut manifest, plan.fonts, &files, &mut moved, &mut out)?;

        crate::project::whole_numbers(&mut manifest);
        let mut text = serde_json::to_string_pretty(&manifest).map_err(|e| Error::Manifest(e.to_string()))?;
        text.push('\n');
        put(&mut out, "preset.json", text.into_bytes().into());
        out.renamed = plan.renamed;
        Ok(out)
    }

    /// Edit the chapters of the edition, and write their files.
    fn chapter_list(&self, manifest: &mut Value, plan: &plan::Plan, out: &mut Joined) {
        let files: Vec<String> = self.book.chapters().map(|chapter| chapter.file.to_string()).collect();
        let list = &mut manifest["chapters"];
        let list = if list.is_object() {
            let of = |list: &Value| -> Vec<Option<String>> {
                list.as_array().into_iter().flatten().map(|c| c["file"].as_str().map(Into::into)).collect()
            };
            let own: Vec<_> = files.iter().cloned().map(Some).collect();
            let key = list.as_object().and_then(|map| map.iter().find(|(_, list)| of(list) == own));
            let key = key.map_or_else(|| self.book.locale().to_owned(), |(key, _)| key.clone());
            &mut list[key]
        } else {
            list
        };
        let mut specs: Vec<Value> = list.as_array().cloned().unwrap_or_default();
        let folder = files.first().map_or("chapters/", |file| file.rfind('/').map_or("", |at| &file[..=at])).to_owned();
        let folder = if folder.is_empty() { "chapters/".to_owned() } else { folder };
        let mut taken: BTreeSet<String> = out
            .files
            .keys()
            .filter_map(|file| file.strip_prefix(&folder))
            .map(|name| name.strip_suffix(".md").unwrap_or(name).to_owned())
            .collect();
        let numbers = self.own.numbers().into_iter().flatten().chain(plan.steps.iter().map(|step| step.number));
        let widest = numbers.max().unwrap_or(0).max((specs.len() + plan.steps.len()) as u32) as usize;
        for step in &plan.steps {
            let title = &self.part.texts[step.part].title;
            let file = match step.replaces {
                Some(original) => {
                    specs[step.index]["title"] = title.as_str().into();
                    files[original].clone()
                }
                None => {
                    let file = chapter_path(&folder, step.number, title, widest, &mut taken);
                    specs.insert(step.index, json!({"title": title, "file": file}));
                    file
                }
            };
            put(out, &file, step.markdown.as_bytes().into());
            let placed = Placed { title: title.clone(), file, number: step.number };
            if step.replaces.is_some() { &mut out.replaced } else { &mut out.added }.push(placed);
        }
        *list = specs.into();
    }

    /// Copy the files that a declaration names, and point it at them.
    fn bring(
        &self,
        node: &mut Value,
        origin: usize,
        own: &BTreeMap<String, Arc<[u8]>>,
        moved: &mut [BTreeMap<String, String>],
        out: &mut Joined,
    ) -> Result<()> {
        match node {
            Value::String(path) => {
                if let Some(to) = moved[origin].get(path.as_str()) {
                    path.clone_from(to);
                } else if let Part::Book { book, .. } = &self.parts[origin]
                    && path.contains('.')
                    && book.file_names()?.contains(path.as_str())
                {
                    let data = book.file(path)?;
                    let to = free_path(path, &data, own, &out.written);
                    moved[origin].insert(path.clone(), to.clone());
                    put(out, &to, data);
                    *path = to;
                }
            }
            Value::Array(list) => {
                for node in list {
                    self.bring(node, origin, own, moved, out)?;
                }
            }
            Value::Object(object) => {
                for node in object.values_mut() {
                    self.bring(node, origin, own, moved, out)?;
                }
            }
            _ => (),
        }
        Ok(())
    }

    /// Add the families that the book lacks: with their files, or in the
    /// settings when they have none.
    fn fonts(
        &self,
        manifest: &mut Value,
        mut missing: Vec<Value>,
        own: &BTreeMap<String, Arc<[u8]>>,
        moved: &mut [BTreeMap<String, String>],
        out: &mut Joined,
    ) -> Result<()> {
        let mut bundled = Vec::new();
        for (origin, part) in self.parts.iter().enumerate() {
            let Part::Book { book, .. } = part else { continue };
            for family in book.manifest()["fonts"].as_array().into_iter().flatten() {
                let Some(at) = missing.iter().position(|wanted| same_name(wanted, family)) else { continue };
                missing.remove(at);
                let mut family = family.clone();
                self.bring(&mut family, origin, own, moved, out)?;
                bundled.push(family);
            }
        }
        let mut add = |path: [&str; 2], families: Vec<Value>| {
            if families.is_empty() {
                return;
            }
            let node = if path[0].is_empty() { &mut *manifest } else { &mut manifest[path[0]] };
            let mut list = node[path[1]].as_array().cloned().unwrap_or_default();
            list.extend(families);
            node[path[1]] = list.into();
        };
        add(["", "fonts"], bundled);
        add(["config", "customFonts"], missing);
        Ok(())
    }
}

fn put(out: &mut Joined, path: &str, data: Arc<[u8]>) {
    out.files.insert(path.to_owned(), data);
    out.written.insert(path.to_owned());
}

/// `path`, or `name-2.ext`, `name-3.ext`… when the book has other data there.
fn free_path(path: &str, data: &[u8], own: &BTreeMap<String, Arc<[u8]>>, written: &BTreeSet<String>) -> String {
    let taken = |path: &str| written.contains(path) || own.get(path).is_some_and(|old| **old != *data);
    let name = path.rfind('/').map_or(0, |at| at + 1);
    let (base, ext) = path[name..].rfind('.').map_or((path, ""), |dot| path.split_at(name + dot));
    if !taken(path) {
        return path.to_owned();
    }
    (2..).map(|n| format!("{base}-{n}{ext}")).find(|path| !taken(path)).unwrap_or_default()
}

#[cfg(test)]
mod tests;
