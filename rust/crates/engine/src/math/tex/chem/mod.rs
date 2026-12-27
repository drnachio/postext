//! Chemical formulas and physical units, written out as TeX. Follows the
//! mhchem parser. Its rules are data, see rust/migration/tex-macros.mjs.
mod output;
mod patterns;

use super::parser::bad;
use crate::{Error, Result};
use patterns::{Found, find};
use std::{collections::HashMap, sync::OnceLock};

const LENGTH: usize = 4096;
const DEPTH: usize = 24;

/// One piece of TeX. Rows of a table do not go in braces.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Piece {
    text: String,
    bare: bool,
}
type Out = Vec<Piece>;
fn piece(s: impl Into<String>) -> Piece {
    Piece { text: s.into(), bare: false }
}
pub(super) fn whole(all: &[Piece]) -> String {
    all.iter().map(|p| p.text.as_str()).collect()
}

struct Rule {
    actions: Vec<(&'static str, Option<&'static str>)>,
    next: &'static str,
    again: bool,
    onward: bool,
}
struct Machine {
    rules: Vec<Rule>,
    states: HashMap<&'static str, Vec<(&'static str, usize)>>,
}
fn machines() -> &'static HashMap<&'static str, Machine> {
    static ALL: OnceLock<HashMap<&'static str, Machine>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: HashMap<&'static str, Machine> = HashMap::new();
        let rows: Vec<Vec<&'static str>> = include_str!("../../../../data/tex/chemistry.tsv")
            .split_terminator('\n')
            .map(|r| r.split('\t').collect())
            .filter(|r: &Vec<_>| r.len() > 4)
            .collect();
        for r in &rows {
            let m = all.entry(r[0]).or_insert_with(|| Machine { rules: vec![], states: HashMap::new() });
            for state in r[2].split('|') {
                m.states.entry(state).or_default();
            }
        }
        for r in &rows {
            let Some(m) = all.get_mut(r[0]) else { continue };
            for state in r[2].split('|') {
                for pattern in r[1].split('|') {
                    let to = (pattern, m.rules.len());
                    if state == "*" {
                        m.states.values_mut().for_each(|s| s.push(to))
                    } else if let Some(s) = m.states.get_mut(state) {
                        s.push(to)
                    }
                }
            }
            let actions = r[5..].iter().map(|a| a.split_once('\u{241f}').map_or((*a, None), |(k, v)| (k, Some(v))));
            m.rules.push(Rule {
                actions: actions.collect(),
                next: r[3],
                again: r[4].contains('r'),
                onward: r[4].contains('c'),
            });
        }
        all
    })
}
/// What was read of one entity so far.
#[derive(Clone, Debug, Default)]
struct Buffer {
    a: String,
    b: String,
    p: String,
    o: String,
    q: String,
    d: String,
    kind: &'static str,
    text: String,
    rm: String,
    arrow: String,
    above: (String, String),
    below: (String, String),
    gap: bool,
    bond_first: bool,
    parens: i32,
}
impl Buffer {
    fn clear(&mut self) {
        *self = Self { parens: self.parens, bond_first: self.bond_first, ..Self::default() }
    }
}

pub(super) fn to_tex(source: &str, units: bool) -> Result<String> {
    if source.len() > LENGTH {
        return Err(Error::Limit("formula chemistry"));
    }
    let all = go(source, if units { "pu" } else { "ce" }, 0)?;
    let text = whole(&all);
    Ok(if text.is_empty() || all.iter().any(|p| p.bare) { text } else { format!("{{{text}}}") })
}
fn go(source: &str, name: &'static str, depth: usize) -> Result<Out> {
    if source.is_empty() {
        return Ok(vec![]);
    }
    if depth > DEPTH {
        return Err(Error::Limit("formula chemistry"));
    }
    let machine = machines().get(name).ok_or_else(|| bad("chemistry"))?;
    let text: String = source
        .chars()
        .map(|c| match c {
            '\n' => ' ',
            '−' | '–' | '—' | '‐' => '-',
            c => c,
        })
        .collect::<String>()
        .replace('…', "...");
    let mut rest = text.as_str();
    let mut state = "0";
    let mut buffer = Buffer::default();
    let mut out = vec![];
    let mut patience = 10;
    loop {
        let before = rest.len();
        let rules = machine.states.get(state).or_else(|| machine.states.get("*")).ok_or_else(|| bad("chemistry"))?;
        for (pattern, rule) in rules {
            let Some(found) = find(pattern, rest)? else { continue };
            let rule = &machine.rules[*rule];
            for (action, option) in &rule.actions {
                output::act(name, action, *option, &mut buffer, &found, &mut out, depth)?
            }
            if !rule.next.is_empty() {
                state = rule.next
            }
            if rest.is_empty() {
                return Ok(out);
            }
            if !rule.again {
                rest = &rest[found.used..]
            }
            if !rule.onward {
                break;
            }
        }
        patience = if rest.len() == before { patience - 1 } else { 10 };
        if patience == 0 {
            return Err(bad("chemistry"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules_name_known_patterns_and_actions() {
        for (name, m) in machines() {
            for (pattern, rule) in m.states.values().flatten() {
                for s in ["", "x", "1"] {
                    find(pattern, s).unwrap();
                }
                for (action, option) in &m.rules[*rule].actions {
                    let found = Found { groups: vec!["1/2".into(), "x".into(), String::new()], used: 0 };
                    let r = output::act(name, action, *option, &mut Buffer::default(), &found, &mut vec![], 0);
                    assert!(
                        *action == "bond" || *action == "r=" || *action == "operator" || r.is_ok(),
                        "{name} {action}"
                    );
                }
            }
        }
    }
    #[test]
    fn writes_the_tex_of_the_reference() {
        for (source, units, want) in [
            ("H2O", false, r"{\mathrm{H}{\vphantom{A}}_{\smash[t]{2}}\mathrm{O}}"),
            ("A <=> B", false, r"{\mathrm{A} {}\mathrel{\longrightleftharpoons}{} \mathrm{B}}"),
            ("123 kJ", true, r"{123~\mathrm{kJ}}"),
        ] {
            assert_eq!(to_tex(source, units).unwrap(), want);
        }
    }
}
