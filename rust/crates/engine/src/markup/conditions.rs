//! Resolve active editions before tokenisation. A term with an unknown axis
//! never selects content, even with the inequality operator.
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) struct Scope<'a> {
    axes: &'a Value,
    variables: &'a Value,
    values: BTreeMap<&'a str, &'a str>,
    pub read_attrs: bool,
}

impl<'a> Scope<'a> {
    pub fn new(config: &'a Value) -> Self {
        let c = &config["conditions"];
        let axes = &c["axes"];
        let variables = &config["variables"];
        let read_attrs = !c.is_null() || variables.as_object().is_some_and(|o| !o.is_empty());
        let mut values = BTreeMap::new();
        if let Some(axes) = axes.as_object() {
            for (name, axis) in axes {
                if let Some(items) = axis["values"].as_array() {
                    let pick = items.iter().find(|&v| v == &axis["default"]).or_else(|| items.first());
                    if let Some(v) = pick.and_then(Value::as_str) {
                        values.insert(name.as_str(), v);
                    }
                }
            }
        }
        let active = &c["active"];
        let variant = active.as_str().map_or(active, |key| &c["variants"][key]);
        if let Some(variant) = variant.as_object() {
            for (name, v) in variant {
                if let Some(v) = v.as_str() {
                    values.insert(name, v);
                }
            }
        }
        if let Some(output) = c["output"].as_str() {
            values.insert("output", output);
        }
        values.entry("output").or_insert("pdf");
        if read_attrs && let Some(locale) = config["locale"].as_str() {
            values.entry("locale").or_insert(locale);
        }
        Self { axes, variables, values, read_attrs }
    }

    pub fn variable(&self, name: &str) -> Option<&'a str> {
        let v = &self.variables[name];
        if let Some(value) = v.as_str() {
            return Some(value);
        }
        v["$by"]
            .as_str()
            .and_then(|axis| self.values.get(axis))
            .and_then(|value| v[*value].as_str())
            .or_else(|| v["$default"].as_str())
    }

    fn accepts(&self, axis: Option<&str>, value: &str) -> bool {
        let key = axis
            .or_else(|| {
                self.axes
                    .as_object()?
                    .iter()
                    .find(|(_, axis)| axis["values"].as_array().is_some_and(|items| items.iter().any(|v| v == value)))
                    .map(|(k, _)| k.as_str())
            })
            .unwrap_or("output");
        let Some(&actual) = self.values.get(key) else {
            return false;
        };
        if value == actual {
            return true;
        }
        match key {
            "output" => {
                matches!((value, actual), ("print" | "pdf" | "canvas", "pdf" | "canvas") | ("screen", "html" | "epub"))
            }
            "locale" => {
                actual.eq_ignore_ascii_case(value)
                    || actual.get(..value.len()).is_some_and(|p| p.eq_ignore_ascii_case(value))
                        && actual.as_bytes().get(value.len()) == Some(&b'-')
            }
            _ => false,
        }
    }

    pub fn test(&self, expr: &str) -> bool {
        let mut s = expr.trim_start();
        self.expr(&mut s, 0)
    }

    // Consume every operand even when the answer is known. Disjunction has
    // lower precedence than adjacent terms or an explicit conjunction.
    fn expr(&self, s: &mut &str, depth: usize) -> bool {
        if depth >= 64 {
            *s = "";
            return true;
        }
        let (mut any, mut all, mut invert) = (false, true, false);
        while !s.is_empty() {
            let yes = if eat(s, ")") {
                break;
            } else if eat(s, "(") {
                self.expr(s, depth + 1)
            } else if eat(s, "!") {
                invert = !invert;
                continue;
            } else {
                let name = take(s, true);
                if name.eq_ignore_ascii_case("not") {
                    invert = !invert;
                    continue;
                }
                if name.eq_ignore_ascii_case("and") {
                    continue;
                }
                if name.eq_ignore_ascii_case("or") {
                    any |= all;
                    all = true;
                    continue;
                }
                let ne = eat(s, "!=");
                let explicit = ne || eat(s, "=");
                let value = if explicit { take(s, false) } else { name };
                let known = !explicit || matches!(name, "locale" | "output") || !self.axes[name].is_null();
                known
                    && (ne
                        ^ value
                            .split(|c: char| c.is_whitespace() || matches!(c, ',' | '|'))
                            .filter(|w| !w.is_empty())
                            .any(|w| self.accepts(explicit.then_some(name), w)))
            };
            all &= yes ^ invert;
            invert = false;
        }
        any || all
    }
}

fn eat(s: &mut &str, mark: &str) -> bool {
    if let Some(rest) = s.strip_prefix(mark) {
        *s = rest.trim_start();
        true
    } else {
        false
    }
}

fn take<'a>(s: &mut &'a str, name: bool) -> &'a str {
    let Some(c) = s.chars().next() else {
        return "";
    };
    if matches!(c, '"' | '\'') {
        let rest = &s[1..];
        let (word, tail) = rest.split_once(c).unwrap_or((rest, ""));
        *s = tail.trim_start();
        return word;
    }
    let cut = s
        .find(|ch: char| ch.is_whitespace() || matches!(ch, '(' | ')') || name && matches!(ch, '=' | '!'))
        .unwrap_or(s.len());
    let (word, tail) = s.split_at(cut.max(c.len_utf8()));
    *s = tail.trim_start();
    word
}
