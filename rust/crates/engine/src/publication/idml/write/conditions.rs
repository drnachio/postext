//! The versions of a book as conditional text, and its variables as text
//! variables. Each value of an axis is a condition in the colour of the
//! axis, and each declared version a set of them. InDesign shows text while
//! any of its conditions shows, which is how the values of one axis combine.
//! A test on several axes, or one within another, is a condition of its own.
use super::{
    Writer,
    markup::{Attr, attr},
};
use crate::{
    Snapshot,
    markup::{Outline, Scope, review, versions},
};
use indexmap::IndexMap;
use serde_json::Value;
use std::{collections::HashMap, fmt::Write, ops::Range, sync::Arc};

/// InDesign quotes a name once in Self, and the identifier again
/// when it is a member of a space-separated list of references.
fn identifier(name: &str) -> String {
    name.replace('%', "%25").replace(':', "%3a")
}
fn member(id: &str) -> String {
    id.replace('%', "%25").replace(' ', "%20")
}

/// The conditions of a range of text.
#[derive(Debug, PartialEq)]
pub(super) struct Mark {
    applied: String,
    /// The active version leaves the text out.
    pub hidden: bool,
}

impl Mark {
    pub fn attr(&self, out: &mut String) {
        attr(out, "AppliedConditions", Attr(&self.applied))
    }
}

/// One place that prints a variable.
#[derive(Debug, PartialEq)]
pub(super) struct Printed {
    range: Range<usize>,
    name: String,
    /// Its value without the marks of its Markdown.
    value: String,
}

/// Where the text of a run changes its conditions or its variable.
#[derive(Clone, Debug)]
pub(super) struct Cut {
    /// First byte of the text of the run.
    pub at: usize,
    pub mark: Option<Arc<Mark>>,
    pub variable: Option<Arc<Printed>>,
}

struct Condition {
    id: String,
    name: String,
    color: String,
    labels: Vec<(&'static str, String)>,
    shown: bool,
    /// Whether each declared version shows it.
    sets: Vec<bool>,
}

#[derive(Default)]
struct Chapter {
    /// Disjoint ranges of the body, in order.
    parts: Vec<(Range<usize>, Option<Arc<Mark>>)>,
    variables: Vec<Arc<Printed>>,
    /// Where the body starts, in UTF-16 units.
    front: usize,
}

/// What a book says about its versions, for its stories and the design map.
#[derive(Default)]
pub(super) struct Plan {
    /// By what each condition tests.
    conditions: IndexMap<String, Condition>,
    marks: HashMap<String, Arc<Mark>>,
    chapters: Vec<Chapter>,
    sets: Vec<String>,
    active: Option<usize>,
    /// Variables that take their value from an axis.
    follow: Vec<String>,
    /// Changing conditional text does not redraw the selected answer key.
    audience_exercises: bool,
    /// Number of changed placements which must survive the writer.
    pub alternatives: usize,
}

/// The conditions around a block.
#[derive(Clone)]
pub(super) struct Place {
    chapter: usize,
    /// Those of the whole block, for the words that it generates.
    pub whole: Option<Arc<Mark>>,
}

fn printed(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            '*' | '_' | '`' | '~' => (),
            c if c.is_whitespace() => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ')
                }
            }
            c => out.push(c),
        }
    }
    out.truncate(out.trim_end().len());
    out
}

struct Reader<'a> {
    plan: Plan,
    config: &'a Value,
    active: Scope<'a>,
    variants: Vec<Scope<'a>>,
}

impl<'a> Reader<'a> {
    fn add(
        &mut self,
        key: String,
        name: String,
        axis: &str,
        labels: Vec<(&'static str, String)>,
        shows: impl Fn(&Scope<'_>) -> bool,
    ) -> usize {
        if let Some(at) = self.plan.conditions.get_index_of(&key) {
            return at;
        }
        let taken = |name: &str| self.plan.conditions.values().any(|c| c.name == name);
        let mut unique = name.clone();
        let mut n = 2;
        while taken(&unique) {
            unique = format!("{name} ({n})");
            n += 1;
        }
        let condition = Condition {
            id: format!("Condition/{}", identifier(&unique)),
            name: unique,
            color: review::color(self.config, axis).to_owned(),
            labels,
            shown: shows(&self.active),
            sets: self.variants.iter().map(&shows).collect(),
        };
        self.plan.conditions.insert_full(key, condition).0
    }

    fn value(&mut self, axis: &str, value: &str) -> usize {
        let declared = &self.config["conditions"]["axes"][axis];
        let word = |v: &'a Value, own: &str| {
            v.as_str().filter(|s| !s.is_empty()).map_or_else(|| own.to_owned(), str::to_owned)
        };
        let name = format!("{}: {}", word(&declared["label"], axis), word(&declared["labels"][value], value));
        let labels = vec![("postext:axis", axis.to_owned()), ("postext:value", value.to_owned())];
        self.add(format!("{axis}={value}"), name, axis, labels, |s| s.value(axis) == Some(value))
    }

    /// The mark of text that shows where all the conditions hold.
    fn mark(&mut self, when: &[String]) -> Option<Arc<Mark>> {
        let axes = self.active.axes.as_object()?;
        let mut named: Vec<&str> = Vec::new();
        for source in when {
            for axis in Outline::read(source).axes(&self.active) {
                if let Some((axis, _)) = axes.get_key_value(axis)
                    && !named.contains(&axis.as_str())
                {
                    named.push(axis)
                }
            }
        }
        let holds = |s: &Scope<'_>| when.iter().all(|source| s.test(source));
        let mut found = Vec::new();
        if let [axis] = named[..] {
            let all: Vec<_> = axes[axis]["values"].as_array()?.iter().filter_map(Value::as_str).collect();
            let shown: Vec<_> = all.iter().copied().filter(|v| holds(&self.active.at(axis, v))).collect();
            if shown.len() == all.len() {
                return None;
            }
            found.extend(shown.into_iter().map(|v| self.value(axis, v)));
        }
        if found.is_empty() {
            let axis = *named.first()?;
            let source = match when {
                [one] => one.clone(),
                _ => when.iter().map(|s| format!("({s})")).collect::<Vec<_>>().join(" and "),
            };
            let labels = vec![("postext:when", source.clone())];
            found.push(self.add(format!("when:{source}"), source, axis, labels, holds));
        }
        let of = |i: &usize| &self.plan.conditions[*i];
        let applied = found.iter().map(|i| member(&of(i).id)).collect::<Vec<_>>().join(" ");
        let hidden = !found.iter().any(|i| of(i).shown);
        let mark = self
            .plan
            .marks
            .entry(applied)
            .or_insert_with_key(|applied| Arc::new(Mark { applied: applied.clone(), hidden }));
        Some(mark.clone())
    }

    fn chapter(&mut self, body: &str, front: usize) {
        let found = versions::read(body, self.config);
        let mut chapter = Chapter { front, ..Default::default() };
        for part in found.parts {
            let mark = self.mark(&part.when);
            paint(&mut chapter.parts, part.range, mark);
        }
        for (range, name) in found.variables {
            if !self.config["variables"][&name].is_string() {
                if !self.plan.follow.contains(&name) {
                    self.plan.follow.push(name)
                }
            } else if let Some(value) = self.active.variable(&name).map(printed).filter(|v| !v.is_empty()) {
                chapter.variables.push(Arc::new(Printed { range, name, value }))
            }
        }
        self.plan.chapters.push(chapter)
    }
}

/// Put a part over those before it, which it may cut. Lines that follow each
/// other under the same conditions are one part.
fn paint(parts: &mut Vec<(Range<usize>, Option<Arc<Mark>>)>, new: Range<usize>, mark: Option<Arc<Mark>>) {
    let mut tail = Vec::new();
    while let Some((range, old)) = parts.pop_if(|(range, _)| range.end > new.start) {
        if range.end > new.end {
            tail.push((new.end.max(range.start)..range.end, old.clone()))
        }
        if range.start < new.start {
            parts.push((range.start..new.start, old));
            break;
        }
    }
    match parts.last_mut() {
        Some((range, old)) if *old == mark && new.start <= range.end + 1 => range.end = new.end,
        _ => parts.push((new, mark)),
    }
    parts.extend(tail.into_iter().rev())
}

impl Plan {
    /// Read the versions of a book. None when its text says nothing of them.
    pub fn read(view: &Snapshot) -> Option<Self> {
        let config = view.document().config();
        if config["conditions"].is_null() && config["variables"].is_null() {
            return None;
        }
        let active = Scope::new(config);
        let declared = config["conditions"]["variants"].as_object();
        let mut reader = Reader {
            plan: Plan::default(),
            config,
            variants: declared.into_iter().flatten().map(|(_, v)| active.declared(v)).collect(),
            active,
        };
        if versions::plain(config) {
            // Every value, printed or not: whoever opens the document sees
            // the axes whole, and an import gets them back.
            reader.plan.sets = declared.into_iter().flatten().map(|(name, _)| name.clone()).collect();
            let current = config["conditions"]["active"].as_str();
            reader.plan.active = reader.plan.sets.iter().position(|name| Some(name.as_str()) == current);
            for (axis, declared) in config["conditions"]["axes"].as_object().into_iter().flatten() {
                for value in declared["values"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    reader.value(axis, value);
                }
            }
        }
        for index in 0..view.document().chapter_count() {
            let front = view.chapter(index).map(|c| c.front.body).unwrap_or_default();
            let source = view.document().chapter(index).map(|c| c.source.text());
            reader.chapter(source.as_deref().and_then(|s| s.get(front.utf8..)).unwrap_or_default(), front.utf16)
        }
        let mut plan = reader.plan;
        plan.audience_exercises =
            plan.conditions.contains_key("audience=teacher") && !view.exercises().all().is_empty();
        let used = |c: &Chapter| !c.parts.is_empty() || !c.variables.is_empty();
        (plan.audience_exercises || plan.chapters.iter().any(used) || !plan.follow.is_empty()).then_some(plan)
    }

    /// Only two alternatives with one axis are mutually exclusive here.
    /// More axes can require a condition for a combination of values.
    pub fn classroom(&self, view: &Snapshot) -> Option<(String, [Arc<Mark>; 2])> {
        use crate::exercises::Kind;
        let config = view.document().config();
        let c = &config["conditions"];
        if !self.audience_exercises
            || self.sets.len() != 2
            || c["axes"].as_object()?.len() != 1
            || c["axes"]["audience"]["values"].as_array()?.len() != 2
            || self.follow.iter().any(|name| config["variables"][name]["$by"] != "audience")
            || view.exercises().all().iter().any(|e| !matches!(e.kind, Kind::Choice | Kind::TrueFalse | Kind::Gaps))
        {
            return None;
        }
        let current = self.active?;
        let variant = self.sets.get(1 - current)?;
        let mark = |key: &str| {
            let item = self.conditions.get(key)?;
            (item.sets[current] != item.sets[1 - current])
                .then(|| Arc::new(Mark { applied: member(&item.id), hidden: !item.shown }))
        };
        let teacher = mark("audience=teacher")?;
        let student = mark("audience=student")?;
        if student.hidden == teacher.hidden || teacher.hidden == view.exercises().digital.teacher {
            return None;
        }
        let pair = if teacher.hidden { [student, teacher] } else { [teacher, student] };
        Some((variant.clone(), pair))
    }

    /// InDesign 20.4 can extend a visible condition across the next
    /// unmarked words up to the following use of the same condition.
    /// An empty condition list works only until Adobe rewrites the IDML.
    pub fn shared_after(&self, previous: &Mark) -> Option<Arc<Mark>> {
        if previous.hidden || self.alternatives == 0 {
            return None;
        }
        let teacher = member(&self.conditions.get("audience=teacher")?.id);
        let student = member(&self.conditions.get("audience=student")?.id);
        (previous.applied == teacher || previous.applied == student)
            .then(|| Arc::new(Mark { applied: format!("{teacher} {student}"), hidden: false }))
    }

    /// The conditions of a block from its range in the chapter.
    pub fn place(&self, chapter: usize, start: usize, end: usize) -> Option<Place> {
        let own = self.chapters.get(chapter)?;
        let (start, end) = (start.checked_sub(own.front)?, end.checked_sub(own.front)?);
        let part = own.parts.partition_point(|p| p.0.end <= start);
        let whole = own.parts.get(part).filter(|p| p.0.start <= start && p.0.end + 1 >= end).and_then(|p| p.1.clone());
        Some(Place { chapter, whole })
    }

    /// Cut a run where its conditions change. `map` has the place in the
    /// chapter of each unit of its text, or -1.
    pub fn cuts(&self, place: &Place, text: &str, map: &[i64]) -> Vec<Cut> {
        let Some(chapter) = self.chapters.get(place.chapter) else { return vec![] };
        let mut out: Vec<Cut> = Vec::new();
        let mut unit = 0;
        for (at, c) in text.char_indices() {
            let source = map.get(unit).and_then(|n| usize::try_from(*n).ok()?.checked_sub(chapter.front));
            unit += c.len_utf16();
            let Some(source) = source else { continue };
            let part = chapter.parts.partition_point(|p| p.0.end <= source);
            let mark = chapter.parts.get(part).filter(|p| p.0.start <= source).and_then(|p| p.1.clone());
            let variable = chapter.variables.partition_point(|v| v.range.end <= source);
            let variable = chapter.variables.get(variable).filter(|v| v.range.start <= source).cloned();
            if out.last().is_none_or(|c| c.mark != mark || c.variable != variable) {
                // What comes before the first known place goes with it.
                let at = if out.is_empty() { 0 } else { at };
                out.push(Cut { at, mark, variable })
            }
        }
        if out.is_empty() && place.whole.is_some() {
            out.push(Cut { at: 0, mark: place.whole.clone(), variable: None });
        }
        if out.iter().all(|c| c.mark.is_none() && c.variable.is_none()) { vec![] } else { out }
    }

    fn colour(hex: &str) -> [u8; 3] {
        let hex = hex.trim_start_matches('#');
        let short = hex.len() < 6;
        std::array::from_fn(|i| {
            let digits = if short {
                hex.get(i..i + 1).map(|d| d.repeat(2))
            } else {
                hex.get(i * 2..i * 2 + 2).map(str::to_owned)
            };
            digits.and_then(|d| u8::from_str_radix(&d, 16).ok()).unwrap_or(0)
        })
    }

    /// The conditions and their sets, for the design map.
    fn xml(&self, out: &mut String) {
        if self.conditions.is_empty() {
            return;
        }
        for c in self.conditions.values() {
            let name = Attr(&c.name);
            let id = Attr(&c.id);
            out.push_str(&format!(r#"<Condition Self="{id}" Name="{name}" IndicatorMethod="UseHighlight" UnderlineIndicatorAppearance="Wavy" Visible="{}"><Properties><IndicatorColor type="list">"#, c.shown));
            for part in Self::colour(&c.color) {
                write!(out, r#"<ListItem type="double">{part}</ListItem>"#).expect("String writer");
            }
            out.push_str("</IndicatorColor><Label>");
            for (key, value) in &c.labels {
                write!(out, r#"<KeyValuePair Key="{key}" Value="{}"/>"#, Attr(value)).expect("String writer");
            }
            out.push_str("</Label></Properties></Condition>");
        }
        for (i, set) in self.sets.iter().enumerate() {
            let name = Attr(set);
            let id = identifier(set);
            let id = Attr(&id);
            write!(
                out,
                r#"<ConditionSet Self="ConditionSet/{id}" Name="{name}"><Properties><SetConditions type="list">"#
            )
            .expect("String writer");
            for c in self.conditions.values() {
                write!(out, r#"<ListItem type="list"><ListItem type="object">{}</ListItem><ListItem type="boolean">{}</ListItem></ListItem>"#, Attr(&c.id), c.sets[i]).expect("String writer");
            }
            out.push_str("</SetConditions></Properties></ConditionSet>");
        }
        out.push_str(r#"<ConditionalTextPreference ShowConditionIndicators="ShowIndicators""#);
        match self.active.and_then(|i| self.sets.get(i)) {
            Some(name) => attr(out, "ActiveConditionSet", format_args!("ConditionSet/{}", Attr(&identifier(name)))),
            None => attr(out, "ActiveConditionSet", "n"),
        }
        out.push_str("/>");
    }
}

impl Writer<'_> {
    /// Write the value of a variable as an instance of it.
    pub(super) fn variable(&mut self, out: &mut String, printed: &Printed) {
        let id = self.ids.next();
        self.variables.entry(printed.name.clone()).or_insert_with(|| printed.value.clone());
        let (name, value) = (Attr(&printed.name), Attr(&printed.value));
        write!(out, r#"<TextVariableInstance Self="{id}" Name="{name}" ResultText="{value}" AssociatedTextVariable="dTextVariablen{name}"/>"#).expect("String writer");
    }

    pub(super) fn conditions(&mut self) {
        let Some(plan) = self.plan else { return };
        let out = &mut self.book.variables;
        for (name, value) in &self.variables {
            let (name, value) = (Attr(name), Attr(value));
            write!(out, r#"<TextVariable Self="dTextVariablen{name}" Name="{name}" VariableType="CustomTextType"><CustomTextVariablePreference Contents="{value}"/></TextVariable>"#).expect("String writer");
        }
        plan.xml(out);
        if plan.alternatives != 0 && self.paired.len() == plan.alternatives {
            if plan.audience_exercises {
                self.warn("exercise.hiddenAnswers", "The all-conditions master contains hidden answers. For learners, export only the active student edition from Postext.");
            }
            return;
        }
        if plan.audience_exercises {
            self.warn("exercise.byAudience", "Switching audiences in InDesign changes text but keeps the original exercise markings. For learners, export only the active student edition from Postext.");
        }
        for name in &plan.follow {
            self.warn("variable.byAxis", format!("The variable \"{name}\" takes its value from an axis: it is set as the text the active version prints, since an InDesign text variable keeps one value whatever the condition set"));
        }
    }
}

impl Printed {
    pub fn is(&self, text: &str) -> bool {
        self.value == text
    }
}

/// Settings to compose a book with for an editable document that holds all
/// of its versions. The text of each of them is kept and
/// [`Format::Idml`](crate::publication::Format::Idml) marks it with its
/// conditions; the active version is the one that shows. Returns whether
/// the settings change, which they do not for a book without axes or with
/// its review marked.
pub fn every_version(config: &mut Value) -> bool {
    let conditions = &config["conditions"];
    let axes = conditions["axes"].as_object().is_some_and(|axes| !axes.is_empty());
    if !axes || conditions["review"] == true || versions::plain(config) {
        return false;
    }
    config["conditions"]["review"] = "plain".into();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inner_part_takes_its_place_in_an_outer_one() {
        let mark = |name: &str| Some(Arc::new(Mark { applied: name.into(), hidden: false }));
        let (a, b) = (mark("a"), mark("b"));
        let mut parts = Vec::new();
        paint(&mut parts, 0..10, a.clone());
        paint(&mut parts, 11..20, a.clone());
        paint(&mut parts, 4..6, b.clone());
        paint(&mut parts, 14..20, None);
        assert_eq!(parts, [(0..4, a.clone()), (4..6, b), (6..14, a), (14..20, None)]);
        assert_eq!(printed("*Ada*  \\*L\n"), "Ada *L");
        assert_eq!(Plan::colour("#c0392b"), [192, 57, 43]);
        assert_eq!(Plan::colour("#f0a"), [255, 0, 170]);
    }
}
