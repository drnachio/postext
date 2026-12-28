//! Stable primary ordering. Work numbers and disambiguation suffixes are
//! assigned only after the bibliography's sort keys have been evaluated.
use super::{
    Cite, Node, Processor, Result, Value,
    ambiguity::{Naming, People},
    catalog::language,
    date,
    evaluate::Eval,
    list, process, s, scalar,
};
use crate::{
    CancellationToken,
    language::collate::{Collator, Han},
};
use std::{cell::OnceCell, collections::BTreeMap};

pub(super) struct Work<'a> {
    pub data: &'a Value,
    pub id: &'a str,
    pub number: usize,
    pub suffix: String,
    /// How many conditions on `disambiguate` hold for it.
    pub ambiguous: usize,
    /// The works that read the same as this one once they are cited again.
    pub twins: Vec<usize>,
    /// The conditions that hold then.
    pub alike: usize,
    pub naming: Naming,
    /// Who its sort keys name.
    pub seen: People,
    /// The fields of people in its sort keys.
    pub met: Vec<String>,
    pub first_note: usize,
    /// Where it was cited last, in the notes and outside of them.
    pub previous: [Option<usize>; 2],
    /// Who its citation alone names first, none if nobody signs it.
    pub author: Option<Option<String>>,
    /// What it sorts by in a citation.
    pub keys: Option<Keys>,
}
/// What a work sorts by.
pub(super) struct Keys {
    /// The weight of each key.
    values: Vec<Option<Vec<u64>>>,
    /// The place after the first key that names somebody.
    named: Option<usize>,
    /// The names that it prints, where the style sets the works of an author
    /// together, empty where nobody signs it.
    author: Option<(Option<Vec<u64>>, String)>,
}
impl<'a> Work<'a> {
    pub fn eval(&'a self, p: &'a Processor, area: &'a Node, cite: &'a Cite) -> Eval<'a> {
        let mut ctx = Eval::new(p, area, self.data, cite, self.number);
        ctx.suffix = &self.suffix;
        ctx.ambiguous = self.ambiguous;
        ctx.naming = Some(&self.naming);
        if ctx.bib {
            ctx.seen = self.seen.clone();
        }
        ctx
    }
}
/// What a key sorts by: its letters, without accents, capitals or
/// punctuation. The spaces do count.
fn weight(collator: &Collator, text: &str) -> Option<Vec<u64>> {
    let mut words = String::with_capacity(text.len() + 1);
    let text = super::mark::stripped(text);
    for word in text.split_whitespace() {
        words += word;
        words.push('|');
    }
    if words.is_empty() && !text.is_empty() {
        words.push('|');
    }
    (!words.is_empty()).then(|| collator.key(&words).letters)
}
fn names(people: &Value) -> String {
    let mut out = String::new();
    for person in list(people) {
        for part in ["literal", "non-dropping-particle", "family", "given", "suffix"] {
            let v = s(&person[part]);
            if !v.is_empty() {
                out += v;
                out.push(' ');
            }
        }
    }
    out
}
fn key(p: &Processor, data: &Value, k: &str) -> String {
    let v = &data[k];
    if v.is_array() {
        names(v)
    } else if v.is_object() {
        date::order(v, |_| true)
    } else {
        let text = scalar(v);
        let from = |s: &str| s.find(|c: char| c.is_ascii_digit());
        match from(&text).filter(|_| super::number::holds(k)) {
            Some(at) => text[at..].chars().take_while(char::is_ascii_digit).collect(),
            None => super::mark::read(p, &text),
        }
    }
}
pub(super) fn sort(
    p: &Processor,
    area: &Node,
    works: &mut [Work<'_>],
    ids: &mut [usize],
    collator: &OnceCell<Collator>,
    cancel: &CancellationToken,
) -> Result<()> {
    if ids.len() <= 1 {
        return Ok(());
    }
    let Some(sort) = area.child("sort") else {
        return Ok(());
    };
    let fields = sort.elements("key").collect::<Vec<_>>();
    // One for all the sorts. Korean has no order of its own in the processor
    // of reference.
    let tag = if language(p.tag) == "ko" { "en" } else { p.tag };
    let han = match tag {
        "zh-CN" => Some(Han::Pinyin),
        "zh-TW" => Some(Han::Strokes),
        _ => None,
    };
    // A style that sets the works of an author together sorts by the names as
    // it prints them too, after the names of its own keys.
    let citing = area.tag == "citation";
    let grouped = citing && (area.get("collapse").starts_with("year") || area.has("cite-group-delimiter"));
    let cite = Cite::default();
    let mut keys = BTreeMap::new();
    for &i in ids.iter() {
        cancel.check()?;
        if keys.contains_key(&i) {
            continue;
        }
        // In the citations, every one after the first finds what it had.
        if let Some(known) = works[i].keys.take() {
            keys.insert(i, known);
            continue;
        }
        let collator = collator.get_or_init(|| Collator::new(tag, han).without_punctuation());
        let w = &works[i];
        let mut values = Vec::with_capacity(fields.len() + 1);
        let mut named = None;
        let mut seen = People::default();
        let mut met = Vec::new();
        for (at, &n) in fields.iter().enumerate() {
            let raw = if let Some(var) = n.attr("variable")
                && var != "citation-number"
            {
                if w.data[var].is_array() {
                    met.push(var.to_owned());
                }
                key(p, w.data, var)
            } else {
                let mut eval = w.eval(p, area, &cite);
                eval.sorting = true;
                eval.suffix = "";
                eval.naming = None;
                eval.met = Some(std::mem::take(&mut met));
                eval.limits = ["names-min", "names-use-first"].map(|key| n.attr(key).and_then(|v| v.parse().ok()));
                eval.seen = std::mem::take(&mut seen);
                let text = eval.node(n, 0)?.v.plain();
                seen = eval.seen;
                met = eval.met.unwrap_or_default();
                if !eval.role.is_empty() {
                    named = named.or(Some(at + 1));
                }
                text
            };
            values.push(weight(collator, &raw));
        }
        let mut author = None;
        if grouped {
            let name = match &w.author {
                Some(known) => known.clone(),
                None => {
                    let mut eval = w.eval(p, area, &cite);
                    eval.suffix = "";
                    eval.layout(process::layout(area, w.data)?, false)?;
                    eval.author()
                }
            };
            // Those that nobody signs stand together too.
            let name = name.unwrap_or_default();
            author = Some((weight(collator, &name), name));
        }
        if area.tag == "bibliography" {
            works[i].seen = seen;
            works[i].met = met;
        }
        keys.insert(i, Keys { values, named, author });
    }
    // The place of the first key that names somebody.
    let named = keys.values().filter_map(|v| v.named).min().unwrap_or(fields.len());
    let mut falling = fields.iter().map(|field| field.get("sort") == "descending").collect::<Vec<_>>();
    if grouped {
        falling.insert(named, false);
    }
    let weights = |i: &usize| {
        let v = &keys[i];
        let (before, after) = v.values.split_at(named);
        before.iter().chain(v.author.iter().map(|(weight, _)| weight)).chain(after)
    };
    ids.sort_by(|i, j| {
        for ((l, r), falling) in weights(i).zip(weights(j)).zip(&falling) {
            if l != r {
                return if l.is_none() || r.is_none() {
                    l.is_none().cmp(&r.is_none())
                } else if *falling {
                    r.cmp(l)
                } else {
                    l.cmp(r)
                };
            }
        }
        if citing { std::cmp::Ordering::Equal } else { works[*i].number.cmp(&works[*j].number) }
    });
    if grouped {
        // Each author stands where the first work of them does.
        let author = |i: &usize| keys[i].author.as_ref().map(|(_, name)| name);
        let mut first = BTreeMap::new();
        for (at, i) in ids.iter().enumerate() {
            first.entry(author(i)).or_insert(at);
        }
        let place = ids.iter().map(|i| (*i, first[&author(i)])).collect::<BTreeMap<_, _>>();
        ids.sort_by_key(|i| place[i]);
    }
    if citing {
        for (i, known) in keys {
            works[i].keys = Some(known);
        }
    }
    Ok(())
}
