use super::{
    Bibliography, CancellationToken, Cite, Cluster, Entry, Node, Output, Processor, Result, Rich, Value, Vertical,
    catalog::{invalid, language},
    evaluate::Position,
    finish,
    names::narrative,
    order::{self, Work},
    s,
};
use crate::{Error, citations::east};
use std::collections::{BTreeMap, BTreeSet};

fn layout<'a>(area: &'a Node, data: &Value) -> Result<&'a Node> {
    let tag = s(&data["language"]);
    area.elements("layout")
        .find(|n| n.get("locale").split_whitespace().any(|k| k.eq_ignore_ascii_case(tag) || k == language(tag)))
        .or_else(|| area.elements("layout").find(|n| !n.has("locale")))
        .or_else(|| area.child("layout"))
        .ok_or_else(|| invalid("missing layout"))
}
fn bibliography(
    p: &Processor,
    area: &Node,
    works: &[Work<'_>],
    order: &[usize],
    selection: Option<&[String]>,
    cancel: &CancellationToken,
) -> Result<Bibliography> {
    let allowed = selection.map(|ids| ids.iter().map(String::as_str).collect::<BTreeSet<_>>());
    let mut bib = Bibliography {
        hanging_indent: area.is("hanging-indent"),
        label_column: area.has("second-field-align"),
        entry_spacing: area.get("entry-spacing").parse().unwrap_or(1),
        entries: Vec::new(),
    };
    let mut previous = Rich::default();
    let mut total = 0usize;
    for &i in order {
        cancel.check()?;
        let w = &works[i];
        if allowed.as_ref().is_some_and(|a| !a.contains(w.id)) {
            continue;
        }
        let cite = Cite::default();
        let fmt = layout(area, w.data)?;
        let mut ctx = w.eval(p, area, &cite);
        let (mut label, mut body) = ctx.layout(fmt, bib.label_column)?;
        if let Some(sub) = area.attr("subsequent-author-substitute")
            && !previous.is_empty()
            && ctx.lead == previous
        {
            body.replace_lead(&previous, sub);
        }
        ctx.decorate(&mut body, fmt);
        previous = ctx.lead;
        finish::clean(p, &mut body, true);
        finish::clean(p, &mut label, true);
        let term = p.term("et-al", "", false);
        if term.contains('\u{a0}')
            && ["author", "editor"].into_iter().any(|key| super::list(&w.data[key]).iter().any(super::names::truncated))
        {
            let spaces = term.replace('\u{a0}', " ");
            body.map(|text| text.replace(&spaces, term));
        }
        total = total.saturating_add(body.bytes() + label.bytes());
        if total > 128 * 1024 * 1024 {
            return Err(Error::Limit("CSL bibliography"));
        }
        if !body.is_empty() || !label.is_empty() {
            bib.entries.push(Entry { id: w.id.into(), label, body, block: ctx.block });
        }
    }
    Ok(bib)
}
impl Rich {
    fn replace_lead(&mut self, lead: &Self, sub: &str) {
        let Some(first) = self.0.first_mut() else {
            return;
        };
        let prefix = lead.plain();
        if first.text.starts_with(&prefix) {
            first.text.replace_range(..prefix.len(), sub);
        }
    }
}
fn plain(c: &Cite) -> bool {
    c.prefix.is_empty() && c.suffix.is_empty() && c.locator.is_empty()
}
struct Citations<'a> {
    p: &'a Processor,
    area: &'a Node,
    works: Vec<Work<'a>>,
    index: BTreeMap<&'a str, usize>,
    last: Option<&'a Cite>,
    last_note: usize,
    cancel: &'a CancellationToken,
    empty_forms: Vec<usize>,
}
impl<'a> Citations<'a> {
    fn cluster(&mut self, c: &'a Cluster, serial: usize) -> Result<Rich> {
        let p = self.p;
        let mut queue = BTreeMap::<usize, std::collections::VecDeque<&Cite>>::new();
        let mut ids = Vec::new();
        for cite in &c.items {
            if let Some(&i) = self.index.get(cite.id.as_str()) {
                ids.push(i);
                queue.entry(i).or_default().push_back(cite);
            }
        }
        if ids.is_empty() {
            return Ok(Rich::default());
        }
        order::sort(p, self.area, &self.works, &mut ids, self.cancel)?;
        let fmt = layout(self.area, self.works[ids[0]].data)?;
        let composite = c.narrative && !p.is_note() && !p.is_numeric();
        let mut who = Rich::default();
        let mut result = Rich::default();
        let mut last_lead = Rich::default();
        let collapse = self.area.get("collapse");
        let ranges = p.is_numeric() && p.options.collapse_ranges.unwrap_or(collapse == "citation-number");
        let mut previous: Option<usize> = None;
        let mut range = false;
        let mut prev_plain = false;
        let mut last = None;
        let mut last_short = false;
        let mut empty = false;
        for (pos, &i) in ids.iter().enumerate() {
            self.cancel.check()?;
            let cite = queue.get_mut(&i).and_then(|v| v.pop_front()).ok_or_else(|| invalid("citation order"))?;
            let w = &mut self.works[i];
            let item_fmt = layout(self.area, w.data)?;
            let previous_cite = if pos > 0 {
                last
            } else if c.note_index == 0 || self.last_note == 0 || c.note_index <= self.last_note.saturating_add(1) {
                self.last
            } else {
                None
            };
            let same = previous_cite.filter(|v| v.id == cite.id);
            let current = if c.note_index == 0 { serial } else { c.note_index };
            let position = Position {
                subsequent: w.previous.is_some(),
                ibid: same.is_some_and(|v| v.locator == cite.locator),
                ibid_locator: same.is_some_and(|v| v.locator != cite.locator && !cite.locator.is_empty()),
                near: w.previous.is_some_and(|n| {
                    current.saturating_sub(n) <= self.area.get("near-note-distance").parse::<usize>().unwrap_or(5)
                }),
                first_note: w.first_note,
            };
            if w.previous.is_none() {
                w.first_note = c.note_index;
            }
            w.previous = Some(current);
            last = Some(cite);
            let mut ctx = w.eval(p, self.area, cite);
            ctx.position = position;
            ctx.suppress = (cite.suppress_author && !p.is_numeric()) || composite;
            let (_, mut body) = ctx.layout(item_fmt, false)?;
            if composite {
                let mut author = ctx.lead.clone();
                for run in &mut author.0 {
                    run.format = Default::default();
                }
                who.append(author, "; ");
            } else if c.narrative && p.is_numeric() && !p.is_note() {
                who.append(Rich::text(narrative(p, w.data)), "; ");
            }
            let mut sep = fmt.get("delimiter");
            if collapse.starts_with("year")
                && !ctx.lead.is_empty()
                && last_lead == ctx.lead
                && plain(cite)
                && prev_plain
            {
                let mut next = w.eval(p, self.area, cite);
                next.position = position;
                next.suppress = true;
                body = next.layout(item_fmt, false)?.1;
                sep = ", ";
            }
            last_lead = ctx.lead;
            if p.is_note()
                && position.subsequent
                && position.first_note == 0
                && body.is_empty()
                && !cite.suppress_author
                && !empty
            {
                body = Rich::text("[CSL STYLE ERROR: reference with no printed form.]");
                self.empty_forms.push(serial - 1);
                empty = true;
            }
            let short = p.is_note()
                && position.subsequent
                && body.first().is_some_and(east)
                && body.last().is_some_and(|c| c.is_ascii_digit());
            if last_short && short {
                sep = "";
            }
            last_short = short;
            finish::affixes(cite, &mut body, composite);
            let number = w.number;
            let consecutive = previous.is_some_and(|prev| prev.checked_add(1) == Some(number));
            let join = ranges && consecutive && plain(cite) && prev_plain;
            previous = Some(number);
            // A prefix on the first number is retained before the range.
            // Locators and suffixes still prevent a collapse.
            prev_plain = plain(cite) || (ranges && pos == 0 && cite.locator.is_empty() && cite.suffix.is_empty());
            if join
                && ids.get(pos + 1).is_some_and(|&j| {
                    self.works[j].number == number + 1
                        && queue.get(&j).and_then(|v| v.front()).is_some_and(|v| plain(v))
                })
            {
                range = true;
                continue;
            }
            if range {
                sep = "–";
                range = false;
            }
            result.append(body, sep);
        }
        self.last = if ids.len() == 1 { last } else { None };
        self.last_note = c.note_index;
        result.wrap(fmt.get("prefix"), fmt.get("suffix"));
        result.format(fmt);
        if p.is_numeric()
            && !p.is_note()
            && !p.style.locator
            && let Some(cite) = self.last
        {
            finish::locator(p, &mut result, cite);
        }
        if !who.is_empty() {
            let glue = if who.plain().contains(east) && p.is_numeric()
                || result.runs().first().is_some_and(|r| r.format.vertical == Vertical::Superscript)
            {
                ""
            } else {
                " "
            };
            if !result.is_empty() {
                who.push(Rich::text(glue));
                who.push(result);
            }
            result = who;
        }
        if composite
            && let Some(v) = last
            && !v.suffix.is_empty()
            && !result.is_empty()
        {
            let paren = result.last() == Some(')');
            if paren {
                result.pop();
            }
            finish::suffix(v, &mut result);
            if paren {
                result.literal(")");
            }
        }
        finish::clean(p, &mut result, false);
        Ok(result)
    }
}
pub(super) fn render(
    p: &Processor,
    items: &[Value],
    clusters: &[Cluster],
    selection: Option<&[String]>,
    cancel: &CancellationToken,
) -> Result<Output> {
    cancel.check()?;
    let mut records = BTreeMap::new();
    for item in items {
        cancel.check()?;
        let id = s(&item["id"]);
        if !id.is_empty() {
            records.insert(id, item);
        }
    }
    let area = p.style.root.child("citation").ok_or_else(|| invalid("citation"))?;
    let mut index = BTreeMap::new();
    let mut works = Vec::new();
    let mut missing = BTreeSet::new();
    let mut output = Output::default();
    for key in clusters
        .iter()
        .flat_map(|c| c.items.iter().map(|v| v.id.as_str()))
        .chain(selection.unwrap_or_default().iter().map(String::as_str))
    {
        if index.contains_key(key) {
            continue;
        }
        if let Some((&id, &data)) = records.get_key_value(key) {
            index.insert(id, works.len());
            works.push(Work {
                data,
                id,
                number: works.len() + 1,
                suffix: String::new(),
                ambiguous: false,
                initials: false,
                first_note: 0,
                previous: None,
            });
        } else if missing.insert(key) {
            output.unresolved.push(key.to_owned());
        }
    }
    let mut order = (0..works.len()).collect::<Vec<_>>();
    let bib = p.style.root.child("bibliography");
    if let Some(b) = bib {
        order::sort(p, b, &works, &mut order, cancel)?;
    }
    order::disambiguate(area, &mut works, &order);
    for (n, &i) in order.iter().enumerate() {
        works[i].number = n + 1;
        output.numbers.insert(works[i].id.to_string(), n + 1);
    }
    let mut session = Citations { p, area, index, works, last: None, last_note: 0, cancel, empty_forms: vec![] };
    let mut total = 0usize;
    for (i, c) in clusters.iter().enumerate() {
        cancel.check()?;
        let rendered = session.cluster(c, i + 1)?;
        total = total.saturating_add(rendered.bytes());
        if total > 128 * 1024 * 1024 {
            return Err(Error::Limit("CSL citations"));
        }
        output.citations.push(rendered);
    }
    if let Some(b) = bib {
        output.bibliography = bibliography(p, b, &session.works, &order, selection, cancel)?;
    }
    output.empty_forms = session.empty_forms;
    Ok(output)
}
