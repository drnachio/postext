//! The printed lists of a glossary. An entry is a paragraph with its
//! headword, its definition and the pages where the text uses it. Those
//! pages come from the marks that the uses leave in the text.
pub(crate) mod margin;
use super::{
    Content, Item, Outline, Plan,
    book_index::{Folios, Mark, Use, Words, labels, locators},
    contents::stamp,
    passages::{Container, Margins, Seat},
};
use crate::{
    BlockId, BlockKind, Composer, Diagnostic, Document, Paragraph, ParagraphStyle, ParsedChapter, Parser, Result,
    SourceRange, Styles,
    language::{collate::Collator, tag::normalized},
    markup::{
        Marks, Runs, Text,
        glossary::{Kind, definition, field, headword, kind},
    },
    style::{Rows, text_locale},
    vdt::{Generated, GeneratedKind, LineRole, Role},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

/// The index that the uses of the entries are marked in.
const INDEX: &str = "postext-glossary";

struct Entry {
    id: Arc<str>,
    /// The list it prints in.
    list: String,
    head: String,
    /// What defines it, in the order printed.
    parts: Vec<String>,
    /// The last part is the unit of a symbol.
    unit: bool,
    sort: String,
    /// What it says beside the text, where definitions are set there.
    beside: Option<String>,
    uses: Vec<Use>,
    see: Vec<usize>,
    also: Vec<usize>,
}

fn plain(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned).or_else(|| v.as_number().map(ToString::to_string))
}

/// Names written as a list, or in one text with commas.
fn names(v: &Value) -> Vec<String> {
    let all: Vec<_> = match v {
        Value::String(s) => s.split(',').map(str::to_owned).collect(),
        Value::Array(list) => list.iter().filter_map(plain).collect(),
        _ => vec![],
    };
    all.iter().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect()
}

fn ends(text: &str) -> bool {
    text.trim_end().ends_with(['.', '!', '?'])
}

impl Entry {
    fn read(id: &str, v: &Value, margin: &Value) -> Self {
        let get = |key: &str| field(v, key);
        let kind = kind(v);
        let beside = (margin["enabled"] == true).then(|| definition(id, v, margin["headword"] != false)).flatten();
        let head = headword(id, v);
        let unit = get("unit").filter(|s| kind == Kind::Symbol && !s.is_empty());
        let long = get("long").filter(|_| kind == Kind::Acronym);
        let written = |s: &String| !s.is_empty();
        let parts = [long, get("description")].into_iter().flatten().filter(written);
        let list = get("list").filter(written).unwrap_or_else(|| {
            match kind {
                Kind::Acronym => "abbreviations",
                Kind::Symbol => "symbols",
                Kind::Term => "main",
            }
            .into()
        });
        Self {
            id: id.into(),
            list,
            unit: unit.is_some(),
            parts: parts.chain(unit).collect(),
            sort: get("sort")
                .unwrap_or_else(|| Parser::snippet(&head, &Value::Null).value.replace('$', "").trim().into()),
            head,
            beside,
            uses: vec![],
            see: vec![],
            also: vec![],
        }
    }
}

/// The entries that a `:::terms` block defines, in the order written.
fn defined(model: &Value) -> Vec<(String, &Value)> {
    let entries: Vec<(String, &Value)> = match model {
        Value::Array(list) => list.iter().filter_map(|v| Some((field(v, "id")?, v))).collect(),
        Value::Object(map) => map.iter().map(|(id, v)| (id.clone(), v)).collect(),
        _ => vec![],
    };
    entries
        .into_iter()
        .map(|(id, v)| (id.trim().into(), v))
        .filter(|(id, v): &(String, _)| !id.is_empty() && v.is_object())
        .collect()
}

pub(super) struct Glossary {
    entries: Vec<Entry>,
    lists: BTreeMap<BlockId, Vec<usize>>,
    /// The entries by the names their marks give them.
    named: HashMap<String, usize>,
    words: Words,
    labels: [String; 2],
}

/// Where a list is set.
pub(super) struct Room<'a> {
    pub width: f64,
    /// The text around it.
    pub body: &'a ParagraphStyle,
    /// The text settings of the box it stands in.
    pub frame: Option<&'a Value>,
    pub flowing: bool,
    /// The first paragraph takes no indent here.
    pub flush: bool,
}

/// Name of the anchor of an entry, which its uses lead to.
pub(super) fn anchor(id: &str) -> String {
    format!("gls-{id}")
}

impl Glossary {
    /// The lists that stand at `places`, and the anchors of their entries.
    pub fn build(
        doc: &Document,
        chapters: &[Arc<ParsedChapter>],
        marks: &[Mark],
        places: &[BlockId],
        warnings: &mut Vec<Diagnostic>,
    ) -> Self {
        let mut entries: Vec<Entry> = vec![];
        let mut named = HashMap::new();
        let mut wanted = vec![];
        let mut add = |id: String, v: &Value, at: Option<SourceRange>| {
            if named.contains_key(&id) {
                return;
            }
            let also = if v["seeAlso"].is_null() { &v["see-also"] } else { &v["seeAlso"] };
            wanted.push((names(&v["see"]), names(also), at));
            entries.push(Entry::read(&id, v, &doc.config()["glossary"]["margin"]));
            named.insert(id, entries.len() - 1);
        };
        // Those of the longer book go first.
        for (id, v) in doc.context().and_then(|c| c.glossary.as_deref()).into_iter().flat_map(|c| &c.entries) {
            add(id.clone(), v, None);
        }
        for chapter in chapters {
            for (index, b) in chapter.blocks().enumerate() {
                let (BlockKind::Directive(name), Some(model)) = (&b.kind, &b.model) else { continue };
                if name.as_ref() != "terms" {
                    continue;
                }
                for (id, v) in defined(model) {
                    add(id, v, chapter.range(index));
                }
            }
        }
        for (e, (see, also, range)) in entries.iter_mut().zip(wanted) {
            for (list, targets) in [(&mut e.see, see), (&mut e.also, also)] {
                for target in targets {
                    if let Some(&n) = named.get(&target) {
                        list.push(n);
                        continue;
                    }
                    let text = format!("the glossary has no entry {target}");
                    let warning = Diagnostic::warning("glossarySeeUnknown", text)
                        .with("id", e.id.as_ref())
                        .with("target", target.as_str());
                    warnings.push(match range {
                        Some(range) => warning.at(range),
                        None => warning,
                    });
                }
            }
        }
        // A mark cannot write the quotes and exclamations of an id.
        let marked: HashMap<_, _> =
            entries.iter().enumerate().map(|(n, e)| (e.id.replace(['"', '!'], ""), n)).collect();
        for (n, mark) in marks.iter().enumerate().filter(|(_, m)| &*m.index == INDEX) {
            if let Some(&e) = mark.path.first().and_then(|id| marked.get(id)) {
                entries[e].uses.push(Use { from: n, to: n, main: false });
            }
        }
        let config = doc.config();
        let index = &config["index"];
        let tag = index["locale"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| text_locale(config, doc.locale()));
        let mut out =
            Self { entries, named: marked, lists: BTreeMap::new(), words: Words::new(index, tag), labels: labels(tag) };
        let mut collator = None;
        for &id in places {
            let names =
                chapters[id.chapter].block(id.index).and_then(|b| b.attrs.get("list")).map_or("", String::as_str);
            let names: Vec<_> = names.split([' ', ',', '\t']).filter(|s| !s.is_empty()).collect();
            let every = config["glossary"]["onlyUsed"] == false;
            // Symbols are set apart unless they are asked for.
            let holds = |e: &Entry| if names.is_empty() { e.list != "symbols" } else { names.contains(&&*e.list) };
            let mut chosen: Vec<_> = (0..out.entries.len())
                .filter(|&n| holds(&out.entries[n]) && (every || !out.entries[n].uses.is_empty()))
                .collect();
            let first = names.first().copied().unwrap_or("main");
            let default = if first == "symbols" { "definition" } else { "alphabetical" };
            if config["glossary"]["lists"][first]["sort"].as_str().unwrap_or(default) == "alphabetical" {
                let collator = collator.get_or_insert_with(|| Collator::new(&normalized(tag), None));
                chosen.sort_by_cached_key(|&n| collator.key(&out.entries[n].sort));
            }
            if !chosen.is_empty() {
                out.lists.insert(id, chosen);
            }
        }
        out
    }

    fn marked(&self, id: &str) -> Option<usize> {
        self.named.get(id).copied()
    }

    /// The entries that print, with the list that holds each.
    pub fn printed(&self) -> impl Iterator<Item = (BlockId, &str, &str)> {
        self.lists
            .iter()
            .flat_map(move |(&id, list)| list.iter().map(move |&n| (id, &*self.entries[n].id, &*self.entries[n].head)))
    }

    fn text(&self, doc: &Document, (marks, places): (&[Mark], &Folios), e: &Entry) -> Text {
        let config = doc.config();
        let cfg = &config["glossary"];
        let index = &config["index"];
        let plain = Marks::default();
        let mut runs = Runs::default();
        let mut head = Parser::snippet(&e.head, config);
        if cfg["boldHeadword"] != false {
            for span in Arc::make_mut(&mut head.spans) {
                span.marks.bold = true;
            }
        }
        runs.extend(&head);
        let list = if cfg["lists"][&e.list]["pages"] == false {
            vec![]
        } else {
            locators(&e.uses, places, index["mergeRanges"] != false)
        };
        let separator = cfg["separator"].as_str().unwrap_or("\u{2002}");
        let mut stop = "";
        // The pages close the definition, before its last full stop.
        if !e.parts.is_empty() {
            runs.own(separator, &plain);
        }
        for (i, part) in e.parts.iter().enumerate() {
            let last = i + 1 == e.parts.len();
            if i > 0 {
                let after = ends(&e.parts[i - 1]);
                runs.own(
                    if e.unit && last {
                        ", "
                    } else if after {
                        " "
                    } else {
                        ". "
                    },
                    &plain,
                );
            }
            let mut part = part.as_str();
            if last
                && !list.is_empty()
                && let Some(open) = part.trim().strip_suffix('.')
            {
                (part, stop) = (open, ".");
            }
            runs.extend(&Parser::snippet(part, config));
        }
        if !list.is_empty() {
            let before = if e.parts.is_empty() { separator } else { cfg["pagesSeparator"].as_str().unwrap_or(", ") };
            runs.own(before, &plain);
            for (i, l) in list.iter().enumerate() {
                if i > 0 {
                    runs.push(&self.words.between, &plain);
                }
                let label = l.label(&self.words.range, index["rangeFormat"] == "chicago");
                let mark = &marks[l.mark];
                // The pages of a longer book are only words here.
                let target = (mark.block != BlockId::ELSEWHERE).then(|| mark.target());
                runs.linked(&label, &plain, target.as_deref());
            }
            runs.push(stop, &plain);
        }
        let label = Marks { italic: self.words.italic, ..Marks::default() };
        for (word, targets) in self.labels.iter().zip([&e.see, &e.also]) {
            if targets.is_empty() {
                continue;
            }
            runs.own(if runs.last().is_some_and(ends) { " " } else { ". " }, &plain);
            runs.own(word, &label);
            runs.own(" ", &plain);
            for (i, &target) in targets.iter().enumerate() {
                if i > 0 {
                    runs.own("; ", &plain);
                }
                runs.extend(&Parser::snippet(&self.entries[target].head, config));
            }
        }
        runs.finish()
    }

    /// The entries of a list without their pages.
    #[cfg(feature = "publication")]
    pub(super) fn rows(&self, doc: &Document, outline: &Outline, at: BlockId) -> Vec<Text> {
        let chosen = self.lists.get(&at).into_iter().flatten();
        chosen.map(|&n| self.text(doc, (&outline.marks, &[]), &self.entries[n])).collect()
    }

    /// The container its entries stand in: the style named for them, or the
    /// text of the book with the turned lines hung under the headword.
    fn container(styles: &Styles, named: Option<&str>, frame: Option<&Value>) -> Result<Option<Container>> {
        if let Some(name) = named {
            return Ok(styles.named_in(name, frame)?.map(Container::of));
        }
        let em = |n: f64| json!({"value": n, "unit": "em"});
        let own = json!({
            "textAlign": "left",
            "firstLineIndent": em(0.),
            "hangingIndent": em(1.5),
            "spaceBetween": em(0.35),
            "marginTop": em(0.5),
            "snapToGrid": false,
        });
        let style = styles.body.named(&own, &styles.settings["bodyText"], &styles.page, &styles.locale)?;
        Ok(Some(Container::of(Arc::new(style))))
    }

    pub fn append(
        &self,
        list: &mut Vec<Item>,
        margins: &mut Margins,
        plan: &Plan<'_>,
        worker: &mut Composer,
        (id, end): (BlockId, usize),
        room: Room<'_>,
    ) -> Result<usize> {
        let Some(chosen) = self.lists.get(&id) else { return Ok(0) };
        let named = plan.doc.config()["glossary"]["paragraphStyle"].as_str().filter(|s| !s.is_empty());
        let container = Self::container(plan.styles, named, room.frame)?;
        if let Some(c) = container.as_ref().filter(|c| room.flowing && c.before != 0.) {
            margins.push(list.len(), c.before);
        }
        for (i, &n) in chosen.iter().enumerate() {
            let e = &self.entries[n];
            let mut style = container.as_ref().map_or(room.body, |c| &c.style).clone();
            style.rows = Some(Rows::Free);
            if let Some(c) = &container {
                let closes = i + 1 == chosen.len();
                let seat = Seat { opens: i == 0, closes, own: true, flowing: room.flowing };
                c.space(&mut style, seat, room.body.after);
            }
            if i == 0 && room.flush && style.indent == 0. {
                style.first_indent = 0.;
            }
            let text = self.text(plan.doc, plan.outline.located(plan.places), e);
            let mut paragraph = worker.short(&text, &style, room.width)?;
            address(&mut paragraph, end);
            let generated = Generated {
                ordinal: i,
                kind: GeneratedKind::Glossary(e.id.clone()),
                design: None,
                code: None,
                text,
                before: false,
                source: 0..end,
            };
            list.push(Item {
                skip: 0.,
                id,
                role: Role::Paragraph,
                anchor: Some(anchor(&e.id).into()),
                style: Arc::new(style),
                content: Content::Text {
                    paragraph,
                    kind: LineRole::Generated,
                    marker: None,
                    generated: Some(Arc::new(generated)),
                },
            });
        }
        Ok(chosen.len())
    }
}

/// The type of the entries of a glossary. None for a style that is unknown.
#[cfg(feature = "publication")]
pub(crate) fn entries(styles: &Styles, named: Option<&str>) -> Result<Option<Arc<ParagraphStyle>>> {
    Ok(Glossary::container(styles, named, None)?.map(|c| c.style))
}

/// The last line of an entry stands for the whole directive, and the lines
/// above it for the place where it begins.
fn address(p: &mut Paragraph, end: usize) {
    let last = p.lines.len().saturating_sub(1);
    for (i, line) in Arc::make_mut(&mut p.lines).iter_mut().enumerate() {
        stamp(Arc::make_mut(line), 0, if i == last { end } else { 0 });
    }
}

/// Set an entry again for a column of another measure. The lines before the
/// cut are placed already.
pub(super) fn remeasure(item: &mut Item, worker: &mut Composer, width: f64, cut: usize) -> Result<bool> {
    let Content::Text { paragraph, generated: Some(generated), .. } = &mut item.content else { return Ok(false) };
    if !matches!(generated.kind, GeneratedKind::Glossary(_)) {
        return Ok(false);
    }
    let text = &generated.text;
    let start = if cut == 0 { 0 } else { paragraph.lines.get(cut).ok_or(crate::Error::InvalidPosition)?.plain.start };
    let part = text.part(start..text.units());
    let mut style = item.style.as_ref().clone();
    if cut > 0 {
        style.first_indent = style.indent;
    }
    let mut fresh = worker.short(&part, &style, width)?;
    let mut lines = paragraph.lines[..cut].to_vec();
    for line in Arc::make_mut(&mut fresh.lines) {
        Arc::make_mut(line).within(&part, text, start);
        lines.push(line.clone());
    }
    fresh.depth = lines.iter().map(|l| l.height).sum();
    fresh.lines = lines.into();
    address(&mut fresh, generated.source.end);
    *paragraph = fresh;
    Ok(true)
}

#[cfg(test)]
mod tests;
