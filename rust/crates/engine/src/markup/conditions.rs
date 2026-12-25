//! Resolve active editions before tokenisation. A term with an unknown axis
//! never selects content, even with the inequality operator.
use super::rewrite::faults::Log;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;

pub(crate) struct Scope<'a> {
    pub axes: &'a Value,
    pub variables: &'a Value,
    pub variants: &'a Value,
    values: BTreeMap<&'a str, &'a str>,
    pub read_attrs: bool,
    /// What cannot be read, when somebody asks for it.
    pub log: Option<RefCell<Log>>,
    /// Keep the text of every version, without marks.
    pub plain: bool,
    /// Tell where the text of the versions stands.
    pub record: bool,
}

/// The value that each axis has when no version gives another.
fn defaults(axes: &Value) -> BTreeMap<&str, &str> {
    let mut values = BTreeMap::new();
    for (name, axis) in axes.as_object().into_iter().flatten() {
        if let Some(items) = axis["values"].as_array() {
            let pick = items.iter().find(|&v| v == &axis["default"]).or_else(|| items.first());
            if let Some(v) = pick.and_then(Value::as_str) {
                values.insert(name.as_str(), v);
            }
        }
    }
    values
}

impl<'a> Scope<'a> {
    pub fn new(config: &'a Value) -> Self {
        let c = &config["conditions"];
        let axes = &c["axes"];
        let variables = &config["variables"];
        let read_attrs = !c.is_null() || variables.as_object().is_some_and(|o| !o.is_empty());
        let mut values = defaults(axes);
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
        Self {
            axes,
            variables,
            variants: &c["variants"],
            values,
            read_attrs,
            log: None,
            plain: super::versions::plain(config),
            record: false,
        }
    }

    /// The same settings with the values of a variant.
    pub fn with(&self, variant: &'a Value) -> Self {
        let mut values = self.values.clone();
        values.extend(variant.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.as_str(), v.as_str()?))));
        Self { values, log: None, ..*self }
    }

    /// The same settings with one value.
    pub fn at(&self, axis: &'a str, value: &'a str) -> Self {
        let mut values = self.values.clone();
        values.insert(axis, value);
        Self { values, log: None, ..*self }
    }

    /// The settings of a declared version: its values over the defaults of
    /// the axes, for the output and the language of this one.
    pub fn declared(&self, variant: &'a Value) -> Self {
        let mut out = Self { values: defaults(self.axes), log: None, ..*self }.with(variant);
        for name in ["output", "locale"] {
            if let Some((name, value)) = self.values.get_key_value(name) {
                out.values.insert(name, value);
            }
        }
        out
    }

    /// The value of an axis in this version.
    pub fn value(&self, axis: &str) -> Option<&'a str> {
        self.values.get(axis).copied()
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

    /// The axis of a bare value: the first that lists it, or the output.
    pub(super) fn axis_of(&self, value: &str) -> Option<&'a str> {
        let lists = |axis: &Value| axis["values"].as_array().is_some_and(|items| items.iter().any(|v| v == value));
        let own = self.axes.as_object().and_then(|axes| axes.iter().find(|(_, axis)| lists(axis)));
        let output = matches!(value, "pdf" | "canvas" | "html" | "epub" | "print" | "screen");
        own.map(|(name, _)| name.as_str()).or(output.then_some("output"))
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

/// One test of a condition: `axis=value`, `axis!=value` or a bare value.
pub(crate) struct Test<'a> {
    pub axis: Option<&'a str>,
    pub negate: bool,
    value: &'a str,
}

impl<'a> Test<'a> {
    pub fn values(&self) -> impl Iterator<Item = &'a str> + use<'a> {
        self.value.split(|c: char| c.is_whitespace() || matches!(c, ',' | '|')).filter(|s| !s.is_empty())
    }
}

/// The tests of a condition, for the words that describe it.
pub(crate) struct Outline<'a> {
    tests: Vec<Test<'a>>,
    joined: bool,
}

impl<'a> Outline<'a> {
    pub fn read(source: &'a str) -> Self {
        let mut s = source.trim();
        let mut out = Self { tests: Vec::new(), joined: false };
        while !s.is_empty() {
            if eat(&mut s, "(") || eat(&mut s, ")") {
                continue;
            }
            if !s.starts_with("!=") && eat(&mut s, "!") {
                out.joined = true;
                continue;
            }
            let quoted = s.starts_with(['"', '\'']);
            let name = take(&mut s, true);
            if !quoted && ["not", "and", "or"].iter().any(|word| name.eq_ignore_ascii_case(word)) {
                out.joined |= name.eq_ignore_ascii_case("not") || !out.tests.is_empty();
                continue;
            }
            let negate = !quoted && eat(&mut s, "!=");
            let explicit = negate || !quoted && eat(&mut s, "=");
            let value = if explicit { take(&mut s, false) } else { name };
            out.tests.push(Test { axis: explicit.then_some(name), negate, value });
        }
        out
    }
    pub fn tests(&self) -> &[Test<'a>] {
        &self.tests
    }
    /// The condition when it is a single test.
    pub fn single(&self) -> Option<&Test<'a>> {
        self.tests.first().filter(|_| self.tests.len() == 1 && !self.joined)
    }
    /// The axes that it names, each once.
    pub fn axes(&self, scope: &Scope<'a>) -> Vec<&'a str> {
        let mut out = Vec::new();
        for test in &self.tests {
            let named = test.axis.map(|axis| vec![axis]);
            for axis in named.unwrap_or_else(|| test.values().filter_map(|v| scope.axis_of(v)).collect()) {
                if !out.contains(&axis) {
                    out.push(axis);
                }
            }
        }
        out
    }
}
