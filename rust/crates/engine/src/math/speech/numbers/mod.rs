//! Numbers in words, as each language builds them.
mod ordinals;
mod words;

use std::collections::HashMap;

type List = Vec<&'static str>;

pub(super) struct Numbers {
    language: &'static str,
    zero: &'static str,
    /// Between the two numbers of a fraction.
    pub vulgar: &'static str,
    between: &'static str,
    ones: List,
    tens: List,
    large: List,
    special: HashMap<&'static str, List>,
}
/// What the rule that asks for a number wants it to agree with.
#[derive(Clone, Copy, Default)]
pub(super) struct Agreement<'a> {
    pub gender: Option<&'a str>,
    pub fraction: bool,
}

impl Numbers {
    pub fn new(language: &'static str, lines: &'static str) -> Option<Self> {
        let mut lists: HashMap<_, List> = HashMap::new();
        for line in lines.lines() {
            let (name, words) = line.split_once('\t')?;
            lists.insert(name, words.split('\x1f').collect());
        }
        let mut list = |name| lists.remove(name);
        let one = |list: Option<List>| list.and_then(|l| l.first().copied());
        Some(Self {
            language,
            zero: one(list("zero"))?,
            vulgar: one(list("vulgar"))?,
            between: one(list("between"))?,
            ones: list("ones")?,
            tens: list("tens")?,
            large: list("large")?,
            special: lists,
        })
    }
    fn one(&self, at: f64) -> &'static str {
        word(&self.ones, at)
    }
    fn ten(&self, at: f64) -> &'static str {
        word(&self.tens, at)
    }
    fn special(&self, name: &str, at: f64) -> &'static str {
        self.special.get(name).map_or("", |list| word(list, at))
    }
}
fn word(list: &[&'static str], at: f64) -> &'static str {
    if at < 0. { "" } else { list.get(at as usize).copied().unwrap_or("") }
}
/// A number as JavaScript writes it.
pub(super) fn digits(number: f64) -> String {
    if number.abs() < 1e21 { number.to_string() } else { format!("{number:e}").replace('e', "e+") }
}
