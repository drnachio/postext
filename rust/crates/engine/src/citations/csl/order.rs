//! Stable primary ordering. Work numbers and disambiguation suffixes are
//! assigned only after the bibliography's sort keys have been evaluated.
use super::{
    Cite, Node, Processor, Result, Value, catalog::language, date::year, evaluate::Eval, list, present, s, scalar,
};
use crate::{CancellationToken, format_numeral};
use std::collections::BTreeMap;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use unicode_script::{Script, UnicodeScript};

pub(super) struct Work<'a> {
    pub data: &'a Value,
    pub id: &'a str,
    pub number: usize,
    pub suffix: String,
    pub ambiguous: bool,
    pub initials: bool,
    pub first_note: usize,
    pub previous: Option<usize>,
}
impl<'a> Work<'a> {
    pub fn eval(&'a self, p: &'a Processor, area: &'a Node, cite: &'a Cite) -> Eval<'a> {
        let mut ctx = Eval::new(p, area, self.data, cite, self.number);
        ctx.suffix = &self.suffix;
        ctx.ambiguous = self.ambiguous && !p.is_note();
        ctx.initials = self.initials && !ctx.bib;
        ctx
    }
}
fn priority(tag: &str, c: char) -> char {
    let lang = language(tag);
    match c.script() {
        Script::Cyrillic if matches!(lang, "ru" | "uk" | "mn" | "bg" | "sr") && !tag.starts_with("sr-Latn") => '1',
        Script::Arabic if lang == "ar" => '1',
        Script::Greek if lang == "el" => '1',
        Script::Hangul | Script::Han | Script::Hiragana | Script::Katakana if lang == "zh" || lang == "ko" => '1',
        Script::Latin => '2',
        Script::Katakana | Script::Hiragana | Script::Han if lang == "ja" => '3',
        Script::Greek => '4',
        Script::Cyrillic => '5',
        Script::Arabic | Script::Hebrew => '6',
        Script::Hangul | Script::Han | Script::Katakana | Script::Hiragana => '7',
        _ => '0',
    }
}
// CLDR 48 primary ordering for unified ideographs and Extension A.
// A fixed offset keeps rank keys disjoint from ordinary Unicode text.
fn han(tag: &str, c: char) -> Option<char> {
    const TABLE: &[u8; 2 * 2 * (0xa000 - 0x3400)] = include_bytes!("../../../data/han.bin");
    if !matches!(tag, "zh-CN" | "zh-TW") || !(0x3400..0xa000).contains(&(c as u32)) {
        return None;
    }
    let offset = (c as usize - 0x3400 + usize::from(tag == "zh-TW") * (0xa000 - 0x3400)) * 2;
    let rank = u16::from_le_bytes([TABLE[offset], TABLE[offset + 1]]);
    char::from_u32(if rank == 0 { 0x100000 + c as u32 } else { 0xf0000 + rank as u32 })
}
fn folded(tag: &str, text: &str) -> String {
    let mut out = String::new();
    if let Some(first) = text.chars().find(|c| c.is_alphanumeric()) {
        out.push(priority(tag, first));
    } else {
        return String::new();
    }
    if let Ok(num) = text.parse::<u64>() {
        return format!("0{num:020}");
    }
    for c in text.nfkd().filter(|c| !is_combining_mark(*c)) {
        if let Some(rank) = han(tag, c) {
            out.push(rank);
        } else if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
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
fn key(data: &Value, k: &str) -> String {
    let v = &data[k];
    if v.is_array() {
        names(v)
    } else if v.is_object() {
        year(v)
    } else {
        scalar(v)
    }
}
pub(super) fn sort(
    p: &Processor,
    area: &Node,
    works: &[Work<'_>],
    ids: &mut [usize],
    cancel: &CancellationToken,
) -> Result<()> {
    if ids.len() <= 1 {
        return Ok(());
    }
    let Some(sort) = area.child("sort") else {
        return Ok(());
    };
    let fields = sort.elements("key").collect::<Vec<_>>();
    let mut keys = BTreeMap::new();
    for &i in ids.iter() {
        cancel.check()?;
        let w = &works[i];
        let cite = Cite::default();
        let mut values = Vec::with_capacity(fields.len());
        for &n in &fields {
            let raw = if let Some(var) = n.attr("variable")
                && var != "citation-number"
            {
                key(w.data, var)
            } else {
                let mut eval = w.eval(p, area, &cite);
                eval.sorting = true;
                eval.node(n, 0)?.v.plain()
            };
            values.push(folded(p.tag, &raw));
        }
        keys.insert(i, values);
    }
    ids.sort_by(|i, j| {
        let (a, b) = (&keys[i], &keys[j]);
        for ((l, r), field) in a.iter().zip(b).zip(&fields) {
            if l != r {
                return if l.is_empty() || r.is_empty() {
                    l.is_empty().cmp(&r.is_empty())
                } else if field.get("sort") == "descending" {
                    r.cmp(l)
                } else {
                    l.cmp(r)
                };
            }
        }
        works[*i].number.cmp(&works[*j].number)
    });
    Ok(())
}
pub(super) fn disambiguate(area: &Node, works: &mut [Work<'_>], ids: &[usize]) {
    let mut authors = BTreeMap::<String, usize>::new();
    if area.is("disambiguate-add-givenname") && area.get("givenname-disambiguation-rule") != "by-cite" {
        let mut families = BTreeMap::<&str, std::collections::BTreeSet<&str>>::new();
        for work in works.iter() {
            let first = &work.data["author"][0];
            let family = s(&first["family"]);
            let given = s(&first["given"]);
            if !family.is_empty() && !given.is_empty() {
                families.entry(family).or_default().insert(given);
            }
        }
        for work in works.iter_mut() {
            work.initials = families.get(s(&work.data["author"][0]["family"])).is_some_and(|x| x.len() > 1);
        }
    }
    let mut years = BTreeMap::<(String, String), Vec<usize>>::new();
    for &i in ids {
        let item = works[i].data;
        let name = if present(&item["author"]) {
            names(&item["author"])
        } else if present(&item["editor"]) {
            names(&item["editor"])
        } else {
            scalar(&item["title"])
        };
        *authors.entry(name.clone()).or_default() += 1;
        years.entry((name, year(&item["issued"]))).or_default().push(i);
    }
    for ((name, _), group) in years {
        let add = group.len() > 1 && area.is("disambiguate-add-year-suffix");
        for (index, i) in group.into_iter().enumerate() {
            works[i].ambiguous = authors[&name] > 1;
            if add {
                works[i].suffix = format_numeral((index + 1) as i64, "alpha");
            }
        }
    }
}
