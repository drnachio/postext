//! Telling apart the works whose citations would read the same (CSL 1.0.2,
//! "Disambiguation"): more names, given names, the title and at last a
//! letter after the year.
use super::{Cite, Node, Processor, Result, Value, list, names, order::Work, s};
use crate::{CancellationToken, format_numeral};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// How the first names of a work are set beyond what the style asks for.
#[derive(Clone, Default)]
pub(super) struct Naming {
    /// Who else is named, where given names are told apart everywhere.
    pub others: Option<Arc<People>>,
    /// The least number of names to show.
    pub shown: usize,
    /// For each name, none, the initials or the whole given name.
    pub given: Vec<u8>,
}
impl Naming {
    pub fn level(&self, name: usize) -> u8 {
        self.given.get(name).copied().unwrap_or(0)
    }
    fn set(&mut self, name: usize, level: u8) {
        if self.given.len() <= name {
            self.given.resize(name + 1, 0);
        }
        self.given[name] = level;
    }
}
/// Every person that the works name, by family.
#[derive(Clone, Default)]
pub(super) struct People {
    families: BTreeMap<String, BTreeSet<(String, String)>>,
    /// Only the first name of a list is told apart.
    primary: bool,
    /// Never the whole given name.
    short: bool,
    /// "J.K." and "J K" are one person where the style sets initials.
    pub initials: bool,
}
impl People {
    pub fn add(&mut self, person: &Value) {
        let given = s(&person["given"]);
        if !given.is_empty() {
            let first = names::initials(given, ".", true, true);
            let whole = if self.initials { names::initials(given, ". ", false, true) } else { given.to_owned() };
            self.families.entry(names::family(person)).or_default().insert((first, whole));
        }
    }
    /// How much of a given name its family name needs in a place of a list.
    pub fn level(&self, person: &Value, place: usize) -> u8 {
        let given = s(&person["given"]);
        if given.is_empty() || self.primary && place > 0 {
            return 0;
        }
        let Some(group) = self.families.get(&names::family(person)) else {
            return 0;
        };
        let first = names::initials(given, ".", true, true);
        match (group.len(), group.iter().filter(|(other, _)| *other == first).count()) {
            (0 | 1, _) => 0,
            (_, 0 | 1) => INITIALS,
            _ if !self.short => WHOLE,
            (all, same) => u8::from(all > same),
        }
    }
    pub fn join(&mut self, people: &[Value]) {
        people.iter().for_each(|person| self.add(person));
    }
}
/// More conditions than any style needs.
const CONDITIONS: usize = 4;
const INITIALS: u8 = 1;
pub(super) const WHOLE: u8 = 2;

struct Round<'a, 'w> {
    p: &'a Processor,
    area: &'a Node,
    works: &'a mut [Work<'w>],
    /// Given names are tried citation by citation.
    given: bool,
    names: bool,
    initials: bool,
    /// Whether the citations are those of works cited before.
    subsequent: bool,
    /// What each work read as last, for a first citation and a later one,
    /// until something changes for it.
    known: Vec<[Option<Reading<'w>>; 2]>,
    cancel: &'a CancellationToken,
}
/// The citation of a work alone, and the people it names.
type Reading<'w> = (Arc<str>, &'w Value);
type Classes = Vec<Vec<usize>>;

impl<'w> Round<'_, 'w> {
    fn cited(&mut self, i: usize) -> Result<Reading<'w>> {
        let place = usize::from(self.subsequent);
        if let Some(known) = &self.known[i][place] {
            return Ok(known.clone());
        }
        let (text, named, _) = self.read(i)?;
        let reading = (text.into(), named);
        self.known[i][place] = Some(reading.clone());
        Ok(reading)
    }
    /// A work about to change what it reads as.
    fn work(&mut self, i: usize) -> &mut Work<'w> {
        self.known[i] = [None, None];
        self.works[i].author = None;
        &mut self.works[i]
    }
    /// The citation, its people and every list of people that it reads.
    fn read(&mut self, i: usize) -> Result<(String, &'w Value, Vec<String>)> {
        self.cancel.check()?;
        let cite = Cite::default();
        let work = &self.works[i];
        let mut eval = work.eval(self.p, self.area, &cite);
        eval.suffix = "";
        eval.met = Some(Vec::new());
        eval.position.subsequent = self.subsequent;
        let layout = super::process::layout(self.area, work.data)?;
        // Italics and quotation marks do not tell two works apart.
        let text = super::mark::stripped(&eval.layout(layout, false)?.1.plain()).into_owned();
        let (role, met) = (eval.role, eval.met.take().unwrap_or_default());
        let data: &'w Value = work.data;
        let author = eval.author();
        let named = &data[role];
        if !self.subsequent {
            self.works[i].author = Some(author);
        }
        Ok((text, named, met))
    }
    fn classes(&mut self, ids: &[usize]) -> Result<Classes> {
        let mut at = BTreeMap::new();
        let mut out = Classes::new();
        for &i in ids {
            let class = *at.entry(self.cited(i)?.0).or_insert_with(|| {
                out.push(Vec::new());
                out.len() - 1
            });
            out[class].push(i);
        }
        Ok(out)
    }
    fn change(&mut self, ids: &[usize], change: impl Fn(&mut Naming)) {
        for &i in ids {
            change(&mut self.work(i).naming);
        }
    }
    /// Go on from a step, name by name, until every work is alone. What
    /// does not tell any of them apart is not kept.
    fn resolve(&mut self, ids: &[usize], mut step: (usize, u8)) -> Result<()> {
        let kept = ids.iter().map(|&i| self.works[i].naming.clone()).collect::<Vec<_>>();
        let mut people = Vec::with_capacity(ids.len());
        for &i in ids {
            people.push(list(self.cited(i)?.1));
        }
        let most = people.iter().map(|names| names.len()).max().unwrap_or(0);
        // A person in the same place of all the lists tells none apart. The
        // works of a collaboration share thousands. Where one list ends, the
        // others say "et al.".
        let least = people.iter().map(|names| names.len()).min().unwrap_or(0);
        // The language of a work sets the order of a name.
        let tongue = |i: usize| s(&self.works[i].data["language"]);
        let same = ids.iter().all(|&i| tongue(i) == tongue(ids[0]));
        let alike = |&k: &usize| same && people.iter().all(|names| names[k] == people[0][k]);
        let shared = (0..least).take_while(alike).count();
        let shared = if shared == least && least < most { least.saturating_sub(1) } else { shared };
        if step.0 < shared && (self.given || self.names) {
            step = (shared - 1, WHOLE);
        }
        loop {
            let (name, level) = step;
            if level < WHOLE && self.given {
                let next = if self.initials { level + 1 } else { WHOLE };
                step = (name, next);
                self.change(ids, |n| n.set(name, next));
            } else if self.names && name + 1 < most {
                step = (name + 1, 0);
                for (&i, kept) in ids.iter().zip(&kept) {
                    self.work(i).naming.given.clone_from(&kept.given);
                }
                self.change(ids, |n| n.shown = name + 2);
            } else {
                break;
            }
            let classes = self.classes(ids)?;
            if classes.len() > 1 {
                for class in classes.into_iter().filter(|class| class.len() > 1) {
                    self.resolve(&class, step)?;
                }
                return Ok(());
            }
        }
        for (&i, kept) in ids.iter().zip(kept) {
            self.work(i).naming = kept;
        }
        Ok(())
    }
    /// Have as many conditions on `disambiguate` hold as it takes.
    fn conditions(&mut self, class: &[usize]) -> Result<()> {
        let mut left = vec![class.to_vec()];
        for level in 1..=CONDITIONS {
            for class in std::mem::take(&mut left) {
                for &i in &class {
                    self.work(i).ambiguous = level;
                }
                left.extend(self.classes(&class)?.into_iter().filter(|class| class.len() > 1));
            }
        }
        Ok(())
    }
    /// The given names that a family name needs wherever it is cited.
    fn everywhere(&mut self, ids: &[usize], primary: bool, short: bool) -> Result<()> {
        let mut people = Vec::new();
        let mut all = People { primary, short, initials: self.initials, ..People::default() };
        // Where only first names count, those of every list do.
        let count = |named: &[Value]| if primary { named.len().min(1) } else { named.len() };
        // Everyone that the citations and the order of the list read.
        for &i in ids {
            let (_, named, met) = self.read(i)?;
            let named = list(named);
            people.push((i, &named[..count(named)]));
            for field in met.iter().chain(&self.works[i].met) {
                let named = list(&self.works[i].data[field]);
                all.join(&named[..count(named)]);
            }
        }
        let all = Arc::new(all);
        for &i in ids {
            self.work(i).naming.others = Some(all.clone());
        }
        for (i, named) in people {
            for (at, person) in named.iter().enumerate() {
                let level = all.level(person, at);
                if level > 0 {
                    let level = if self.initials { level } else { WHOLE };
                    self.work(i).naming.set(at, level);
                }
            }
        }
        Ok(())
    }
}

/// Settle the names, the condition and the letter of every work. The works
/// come in the order of the list, which is the order of the letters.
pub(super) fn disambiguate(
    p: &Processor,
    area: &Node,
    works: &mut [Work<'_>],
    ids: &[usize],
    cancel: &CancellationToken,
) -> Result<()> {
    let given = area.is("disambiguate-add-givenname");
    let names = area.is("disambiguate-add-names");
    let letters = area.is("disambiguate-add-year-suffix");
    if ids.len() < 2 || !(given || names || letters || p.style.ambiguous) {
        return Ok(());
    }
    let rule = area.get("givenname-disambiguation-rule");
    let by_cite = matches!(rule, "" | "by-cite");
    let (primary, short) = (rule.starts_with("primary"), rule.ends_with("with-initials"));
    let initials = area.has("initialize-with") || p.style.root.has("initialize-with") || p.style.initials;
    let known = works.iter().map(|_| [None, None]).collect();
    let mut round =
        Round { p, area, works, given: given && by_cite, names, initials, subsequent: false, known, cancel };
    if given && !by_cite {
        round.everywhere(ids, primary, short)?;
    }
    let again = |classes: Classes| classes.into_iter().filter(|class| class.len() > 1).collect::<Classes>();
    let mut left = again(round.classes(ids)?);
    if given || names {
        for class in &left {
            round.resolve(class, (0, 0))?;
        }
        left = again(round.classes(ids)?);
    }
    if p.is_note() && (given || names) {
        // The short form of a work cited again names its authors alone.
        round.subsequent = true;
        for class in again(round.classes(ids)?) {
            round.resolve(&class, (0, 0))?;
        }
        round.subsequent = false;
        left = again(round.classes(ids)?);
    }
    if p.style.ambiguous && !left.is_empty() {
        for class in &left {
            round.conditions(class)?;
        }
        left = again(round.classes(ids)?);
    }
    if p.style.ambiguous && p.is_note() {
        round.subsequent = true;
        for class in again(round.classes(ids)?) {
            let first = class.iter().map(|&i| round.works[i].ambiguous).collect::<Vec<_>>();
            round.conditions(&class)?;
            for (&i, first) in class.iter().zip(first) {
                let work = round.work(i);
                work.alike = std::mem::replace(&mut work.ambiguous, first);
                work.twins = class.iter().copied().filter(|&other| other != i).collect();
            }
        }
    }
    if letters {
        for class in left {
            for (n, i) in class.into_iter().enumerate() {
                works[i].suffix = format_numeral(n as i64 + 1, "alpha");
            }
        }
    }
    Ok(())
}
