//! What each choice changes in the list of chapters.
use super::references::{named, named_by, rename_in, renamed, shown_in};
use super::side::{Place, Side, families, file_numbers, free, same_name};
use super::{Action, Choice, Clash, Issue, Problem};
use crate::{Error, Result};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Where a chapter that follows the chapter `number` goes: before the first
/// one with a larger number, or after the last numbered one, before what
/// closes the book.
fn after(numbers: &[Option<u32>], number: u32) -> usize {
    let next = file_numbers(numbers).into_iter().position(|n| n > number);
    next.or_else(|| numbers.iter().rposition(Option::is_some).map(|last| last + 1)).unwrap_or(numbers.len())
}

/// The chapter that one without a number is added after.
fn place(book: &Side, place: Option<Place>) -> Option<usize> {
    let numbers = book.numbers();
    let Some(place) = place else { return numbers.len().checked_sub(1) };
    let own = if place.before { numbers.iter().position(|n| *n == Some(place.number)) } else { None };
    let last = place.number.saturating_sub(u32::from(place.before));
    own.unwrap_or_else(|| after(&numbers, last)).checked_sub(1)
}

fn title_key(title: &str) -> String {
    let plain: String = title.nfd().filter(|c| !is_combining_mark(*c)).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A chapter takes the place of the one with its number, or its own place.
/// One without a number takes that of the chapter with its title, or goes
/// where its place in the part says.
pub(super) fn propose(book: &Side, part: &Side) -> Vec<Choice> {
    let numbers = book.numbers();
    let mut taken = BTreeSet::new();
    let choice = |text: &super::side::Text| {
        if let Some(number) = text.number {
            let action = if numbers.contains(&Some(number)) { Action::Replace } else { Action::Add };
            return Choice { action, target: super::Target::Number(number) };
        }
        let key = title_key(&text.title);
        let mut same = (0..numbers.len()).filter(|i| numbers[*i].is_none() && !taken.contains(i));
        match same.find(|i| !key.is_empty() && title_key(&book.texts[*i].title) == key) {
            Some(index) => {
                taken.insert(index);
                Choice { action: Action::Replace, target: super::Target::Chapter(Some(index)) }
            }
            None => Choice { action: Action::Add, target: super::Target::Chapter(place(book, text.place)) },
        }
    };
    part.texts.iter().map(choice).collect()
}

/// The chapter of the book that a choice replaces.
pub(super) fn replaced(book: &Side, choice: &Choice) -> Option<usize> {
    if choice.action != Action::Replace {
        return None;
    }
    match choice.target {
        super::Target::Chapter(index) => index.filter(|index| *index < book.texts.len()),
        super::Target::Number(number) => book.texts.iter().position(|text| text.number == Some(number)),
    }
}

/// The first problem of each choice that does not fit.
pub(super) fn problems(book: &Side, part: &Side, choices: &[Choice]) -> Vec<Issue> {
    let numbers = book.numbers();
    let (mut seen, mut places) = (BTreeSet::new(), BTreeSet::new());
    let mut out = Vec::new();
    for (chapter, choice) in choices.iter().enumerate() {
        let replaces = choice.action == Action::Replace;
        let numbered = part.texts[chapter].number.is_some();
        let problem = match choice.target {
            _ if choice.action == Action::Skip => None,
            super::Target::Chapter(_) if numbered => Some(Problem::Numbered),
            super::Target::Chapter(None) => replaces.then_some(Problem::NoSuchChapter),
            super::Target::Chapter(Some(index)) => {
                let again = replaces && !places.insert(index);
                match numbers.get(index) {
                    None => Some(Problem::NoSuchChapter),
                    Some(Some(_)) if replaces => Some(Problem::Unnumbered),
                    _ => again.then_some(Problem::SamePlace),
                }
            }
            super::Target::Number(number) => {
                let known = numbers.contains(&Some(number));
                let again = !seen.insert(number);
                if number == 0 {
                    Some(Problem::BadNumber)
                } else if again || (known && !replaces) {
                    Some(Problem::SameNumber)
                } else if replaces && !known {
                    Some(Problem::NoSuchChapter)
                } else {
                    (replaces && !numbered).then_some(Problem::Unnumbered)
                }
            }
        };
        out.extend(problem.map(|problem| Issue { chapter, problem }));
    }
    out
}

/// The resources that a part names in each chapter, with those that each of
/// them names in turn.
pub(super) struct Uses {
    chapters: Vec<BTreeSet<String>>,
    resources: BTreeMap<String, BTreeSet<String>>,
}

impl Uses {
    pub fn of(side: &Side) -> Result<Self> {
        let known = side.ids();
        let chapters = side.texts.iter().map(|text| named(&text.markdown, &known)).collect::<Result<_>>()?;
        let mut resources = BTreeMap::new();
        for resource in &side.resources {
            resources.insert(resource["id"].as_str().unwrap_or_default().to_owned(), named_by(resource, &known)?);
        }
        Ok(Self { chapters, resources })
    }

    /// What some chapters bring.
    pub fn brought(&self, chapters: impl Iterator<Item = usize>) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut queue: Vec<&String> = chapters.flat_map(|index| &self.chapters[index]).collect();
        while let Some(id) = queue.pop() {
            if out.insert(id.clone()) {
                queue.extend(self.resources.get(id).into_iter().flatten());
            }
        }
        out
    }
}

fn chosen(choices: &[Choice]) -> impl Iterator<Item = usize> {
    choices.iter().enumerate().filter(|(_, choice)| choice.action != Action::Skip).map(|(index, _)| index)
}

/// The resources of the part with the name of one that the book still
/// uses: in another chapter, in its design, or in another of its resources.
/// The part's takes the place of one that only the replaced chapters use.
pub(super) fn clashes(book: &Side, own: &Uses, part: &Side, uses: &Uses, choices: &[Choice]) -> Vec<Clash> {
    let gone: BTreeSet<usize> = choices.iter().filter_map(|choice| replaced(book, choice)).collect();
    let brought = uses.brought(chosen(choices));
    let (known, theirs) = (book.ids(), part.ids());
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    for id in part.resources.iter().filter_map(|r| r["id"].as_str()).filter(|id| brought.contains(*id)) {
        let kept = own.chapters.iter().enumerate().any(|(index, ids)| !gone.contains(&index) && ids.contains(id))
            || shown_in(&book.config, id)
            || own.resources.iter().any(|(name, ids)| name != id && !brought.contains(name) && ids.contains(id));
        if known.contains(id) && kept {
            let to = free(id, |id| known.contains(id) || theirs.contains(id) || taken.contains(id));
            taken.insert(to.clone());
            out.push(Clash { id: id.to_owned(), rename: to });
        }
    }
    out
}

/// The clashes whose new name is no identifier, or that of another one.
pub(super) fn bad_names(
    book: &Side,
    part: &Side,
    clashes: &[Clash],
    renames: &BTreeMap<String, String>,
) -> Vec<String> {
    let valid = |name: &str| {
        let mut letters = name.chars();
        letters.next().is_some_and(|c| c.is_alphanumeric() || c == '_')
            && letters.all(|c| c.is_alphanumeric() || "_.:-".contains(c))
    };
    let names: Vec<&str> =
        clashes.iter().map(|clash| renames.get(&clash.id).unwrap_or(&clash.rename).as_str()).collect();
    let (known, theirs) = (book.ids(), part.ids());
    let bad = clashes.iter().enumerate().filter(|(index, _)| {
        let name = names[*index];
        !valid(name) || known.contains(name) || theirs.contains(name) || names[..*index].contains(&name)
    });
    bad.map(|(_, clash)| clash.id.clone()).collect()
}

/// A chapter that the book takes.
pub(super) struct Step {
    /// The chapter that it replaces, by its place before the join.
    pub replaces: Option<usize>,
    /// Its place after the steps before it.
    pub index: usize,
    pub part: usize,
    pub markdown: String,
    /// Its number, or the one that its file is named after.
    pub number: u32,
}

pub(super) struct Plan {
    pub steps: Vec<Step>,
    pub resources: Vec<Value>,
    /// The part that each resource comes from.
    pub origins: Vec<usize>,
    pub renamed: Vec<Clash>,
    /// The families of the part that the book lacks.
    pub fonts: Vec<Value>,
}

struct Slot {
    number: Option<u32>,
    part: Option<usize>,
    original: Option<usize>,
}

pub(super) fn plan(book: &Side, part: &Side, uses: &Uses, choices: &[Choice], renamed_ids: Vec<Clash>) -> Result<Plan> {
    let brought = uses.brought(chosen(choices));
    let mut texts: Vec<String> = part.texts.iter().map(|text| text.markdown.clone()).collect();
    let mut resources = Vec::new();
    let mut origins = Vec::new();
    for (resource, origin) in part.resources.iter().zip(&part.origins) {
        if resource["id"].as_str().is_some_and(|id| brought.contains(id)) {
            resources.push(resource.clone());
            origins.push(*origin);
        }
    }
    for Clash { id, rename } in &renamed_ids {
        for text in &mut texts {
            if let Some(next) = renamed(text, id, rename)? {
                *text = next;
            }
        }
        for resource in &mut resources {
            if resource["id"] == id.as_str() {
                resource["id"] = rename.as_str().into();
            } else {
                rename_in(resource, id, rename)?;
            }
        }
    }
    let mut slots: Vec<Slot> = book
        .numbers()
        .into_iter()
        .enumerate()
        .map(|(index, number)| Slot { number, part: None, original: Some(index) })
        .collect();
    let mut steps: Vec<(usize, Option<usize>, usize)> = Vec::new();
    let number = |index: usize| match choices[index].target {
        super::Target::Number(number) => Some(number),
        super::Target::Chapter(_) => None,
    };
    // Those with a number first, in its order. Those placed by position go
    // next, in the order of the part.
    let mut order: Vec<usize> = chosen(choices).collect();
    order.sort_by_key(|index| number(*index).map_or((1, 0), |number| (0, number)));
    for index in order {
        let replaces = replaced(book, &choices[index]);
        let own = number(index).filter(|_| part.texts[index].number.is_some());
        let at = if let Some(original) = replaces {
            let at = slots.iter().position(|slot| slot.original == Some(original));
            let at = at.ok_or(Error::InvalidPosition)?;
            slots[at] = Slot { number: own, part: Some(index), original: replaces };
            at
        } else {
            let at = match choices[index].target {
                super::Target::Number(number) => {
                    after(&slots.iter().map(|slot| slot.number).collect::<Vec<_>>(), number)
                }
                super::Target::Chapter(anchor) => {
                    let anchor = anchor.and_then(|anchor| slots.iter().position(|slot| slot.original == Some(anchor)));
                    let start = anchor.map_or(0, |at| at + 1);
                    let earlier = |slot: &&Slot| slot.original.is_none() && slot.part.is_some_and(|part| part < index);
                    start + slots[start..].iter().take_while(earlier).count()
                }
            };
            slots.insert(at, Slot { number: own, part: Some(index), original: None });
            at
        };
        steps.push((index, replaces, at));
    }
    let named_after = file_numbers(&slots.iter().map(|slot| slot.number).collect::<Vec<_>>());
    // The number that each place gives by itself.
    let mut counter = book.start.unwrap_or(0);
    let mut natural = BTreeMap::new();
    for slot in &slots {
        if let Some(number) = slot.number {
            natural.extend(slot.part.map(|part| (part, counter + 1)));
            counter = number;
        }
    }
    let mut out = Vec::new();
    for (index, replaces, at) in steps {
        let mut markdown = std::mem::take(&mut texts[index]);
        let slot = slots.iter().position(|slot| slot.part == Some(index)).unwrap_or(0);
        let place = number(index).unwrap_or(named_after[slot]);
        if part.texts[index].number.is_some()
            && (natural.get(&index) != Some(&place) || part.states_number(&markdown)?)
        {
            markdown = part.with_number(&markdown, place)?;
        }
        out.push(Step { replaces, index: at, part: index, markdown, number: place });
    }
    let own = families(&book.config);
    let fonts = families(&part.config).iter().filter(|family| !own.iter().any(|old| same_name(old, family)));
    Ok(Plan { steps: out, resources, origins, renamed: renamed_ids, fonts: fonts.cloned().collect() })
}
