use super::{
    Bibliography, CancellationToken, Cite, Cluster, Entry, Node, Output, Processor, Result, Rich, Value, Vertical,
    ambiguity,
    catalog::{invalid, language},
    date::year,
    evaluate::Position,
    finish, mark,
    names::narrative,
    order::{self, Work},
    particle, s,
};
use crate::{Error, citations::east, language::collate::Collator};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) fn layout<'a>(area: &'a Node, data: &Value) -> Result<&'a Node> {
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
    let mut previous = None::<String>;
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
        ctx.repeated = previous.as_deref().zip(area.attr("subsequent-author-substitute"));
        let (mut label, mut body) = ctx.layout(fmt, bib.label_column)?;
        ctx.decorate(&mut body, fmt);
        body.resolve(ctx.p);
        label.resolve(ctx.p);
        let block = ctx.block;
        previous = ctx.named;
        finish::clean(p, &mut body, true);
        finish::clean(p, &mut label, true);
        // A sign that stood after a title or a name that the work lacks.
        if bib.label_column
            && body
                .runs()
                .first()
                .is_some_and(|r| r.text.starts_with([':', '.', ',', ';']) && r.text[1..].starts_with(' '))
        {
            body.0[0].text.remove(0);
            body.trim_start();
        }
        total = total.saturating_add(body.bytes() + label.bytes());
        if total > 128 * 1024 * 1024 {
            return Err(Error::Limit("CSL bibliography"));
        }
        bib.entries.push(Entry { id: w.id.into(), label, body, block });
    }
    Ok(bib)
}
/// Whether a letter of a year comes right after another one.
fn follows(a: &str, b: &str) -> bool {
    let place =
        |s: &str| s.bytes().fold(0u32, |n, c| n.wrapping_mul(26).wrapping_add(u32::from(c.wrapping_sub(b'a')) + 1));
    place(a).wrapping_add(1) == place(b)
}
/// One citation of a cluster.
struct Said<'a> {
    cite: &'a Cite,
    work: usize,
    body: Rich,
    /// The names that open it, if it has any.
    names: Rich,
    /// It leaves out the names of the one before it.
    joined: bool,
    /// It is only the letter of a year.
    letter: bool,
    /// It prints more than names, years and places.
    told: bool,
    /// The number of an earlier note, where the citation says no more.
    short: Option<usize>,
}
/// The last citation of its kind.
#[derive(Clone, Copy, Default)]
struct Last<'a> {
    cite: Option<&'a Cite>,
    note: usize,
    /// How many citations that note has.
    count: usize,
}
struct Citations<'a> {
    p: &'a Processor,
    area: &'a Node,
    works: Vec<Work<'a>>,
    index: BTreeMap<&'a str, usize>,
    /// What stands last in the notes and, apart from it, outside of them. A
    /// caption before the first note has no note number.
    last: [Last<'a>; 2],
    collator: OnceCell<Collator>,
    cancel: &'a CancellationToken,
    empty_forms: Vec<usize>,
    /// The number that the last citation of each work goes back to, zero in
    /// the note of the first one. None where there is only that one.
    ends: Vec<Option<usize>>,
}
impl<'a> Citations<'a> {
    /// Whether nothing follows the work itself. A style that prints no
    /// locators does not see them.
    fn plain(&self, c: &Cite) -> bool {
        c.suffix.is_empty() && (c.locator.is_empty() || !self.p.style.locator)
    }
    /// Whether the short form of a work reads as that of another one. The
    /// number of a note tells them apart where the last citation has it.
    fn again(&self, i: usize) -> bool {
        let numbered = self.p.style.note_numbers && !self.p.options.unnumbered_notes;
        let last = self.ends[i];
        match self.works[i].twins[..] {
            [] => false,
            [other] => !numbered || last == Some(0) || last == self.ends[other],
            _ => true,
        }
    }
    /// Where the work has been cited before.
    fn position(&mut self, i: usize, cite: &Cite, before: Option<&Cite>, current: usize, note: usize) -> Position {
        let w = &mut self.works[i];
        let same = before.filter(|v| v.id == cite.id);
        let place =
            |v: &Cite| (v.locator.clone(), if v.locator.is_empty() { String::new() } else { v.label().to_owned() });
        let near = self.area.get("near-note-distance").parse::<usize>().unwrap_or(5);
        let kind = self.p.outside(note);
        let previous = w.previous[kind];
        let position = Position {
            subsequent: previous.is_some(),
            ibid: same.is_some_and(|v| place(v) == place(cite)),
            ibid_locator: same.is_some_and(|v| place(v) != place(cite) && !cite.locator.is_empty()),
            near: previous.is_some_and(|n| current.saturating_sub(n) <= near),
            // A work first cited in this very note has no note to go to.
            first_note: if w.first_note == note { 0 } else { w.first_note },
        };
        w.previous[kind] = Some(current);
        position
    }
    /// The citations of a cluster in the order of the style, and the author
    /// that a narrative one names in the text.
    fn said(&mut self, c: &'a Cluster, serial: usize, composite: bool) -> Result<(Vec<Said<'a>>, Rich)> {
        let p = self.p;
        let mut queue = BTreeMap::<usize, VecDeque<&Cite>>::new();
        let mut ids = Vec::new();
        for cite in &c.items {
            if let Some(&i) = self.index.get(cite.id.as_str()) {
                ids.push(i);
                queue.entry(i).or_default().push_back(cite);
            }
        }
        order::sort(p, self.area, &mut self.works, &mut ids, &self.collator, self.cancel)?;
        let collapse = self.area.get("collapse");
        let current = if c.note_index == 0 { serial } else { c.note_index };
        // In the next note, "ibid." needs a note with one citation alone.
        let kind = p.outside(c.note_index);
        let last = self.last[kind];
        let here = c.note_index == last.note;
        let next = c.note_index == 0 || last.note == 0 || c.note_index == last.note + 1;
        let mut before = last.cite.filter(|_| here || next && last.count == 1);
        let mut who = Rich::default();
        let mut out = Vec::<Said<'a>>::with_capacity(ids.len());
        for (at, &i) in ids.iter().enumerate() {
            self.cancel.check()?;
            let cite = queue.get_mut(&i).and_then(VecDeque::pop_front).ok_or_else(|| invalid("citation order"))?;
            let same = before.is_some_and(|last| last.id == cite.id);
            let mut position = self.position(i, cite, before, current, c.note_index);
            before = Some(cite);
            let w = &self.works[i];
            let fmt = layout(self.area, w.data)?;
            let mut ctx = w.eval(p, self.area, cite);
            ctx.position = position;
            if position.subsequent && self.again(i) {
                ctx.ambiguous = ctx.ambiguous.max(w.alike);
            }
            ctx.suppress = cite.suppress_author && !p.is_numeric() || composite && at == 0;
            ctx.printed = at > 0 || !cite.prefix.is_empty();
            let suppressed = ctx.suppress;
            let (_, mut body) = ctx.layout(fmt, false)?;
            if body.is_empty() && same && !position.ibid && p.is_note() {
                // A style that only knows "ibid." and "see note 3" has no
                // other word for the work just cited in this very note.
                position.ibid = true;
                ctx = w.eval(p, self.area, cite);
                ctx.position = position;
                body = ctx.layout(fmt, false)?.1;
            }
            if composite && at == 0 {
                who = ctx.lead.clone();
                who.unstyle(ctx.cut_short.then(|| p.term("et-al", "", false)));
            }
            let names = if ctx.role.is_empty() { Rich::default() } else { ctx.lead };
            let last =
                out.last().filter(|last| collapse.starts_with("year") && !names.is_empty() && last.names == names);
            let joined = last.is_some();
            let letter = collapse.starts_with("year-suffix")
                && last.is_some_and(|last| {
                    let other = &self.works[last.work];
                    let issued = |w: &Work<'_>| year(&w.data["issued"]);
                    !w.suffix.is_empty() && !other.suffix.is_empty() && issued(w) == issued(other)
                });
            if letter || joined && !suppressed {
                let mut next = w.eval(p, self.area, cite);
                next.position = position;
                next.ambiguous = ctx.ambiguous;
                next.suppress = true;
                next.letter = letter;
                body = next.layout(fmt, false)?.1;
            }
            let told = ctx.told;
            let goes_back = || {
                // "同3" and no more.
                let text = super::mark::stripped(&body.plain()).into_owned();
                text.strip_suffix(&position.first_note.to_string())
                    .is_some_and(|word| !word.is_empty() && word.chars().all(east))
            };
            let short =
                (p.is_note() && position.subsequent && self.plain(cite) && goes_back()).then_some(position.first_note);
            if !std::ptr::eq(p, ctx.p) {
                body.resolve(ctx.p);
            }
            out.push(Said { cite, work: i, body, names, joined, letter, told, short });
        }
        if p.is_note()
            && let Some(first) = out.first_mut()
            && first.body.is_empty()
            && !first.cite.suppress_author
            && first.cite.prefix.is_empty()
            && first.cite.suffix.is_empty()
        {
            first.body = Rich::text("[CSL STYLE ERROR: reference with no printed form.]");
            self.empty_forms.push(serial - 1);
        }
        for v in &mut out {
            finish::affixes(p, v.cite, &mut v.body, composite);
            let w = &mut self.works[v.work];
            if w.first_note == 0 {
                w.first_note = c.note_index;
            }
        }
        let count = ids.len() + if here { last.count } else { 0 };
        self.last[kind] = Last { cite: before, note: c.note_index, count };
        Ok((out, who))
    }
    /// Set the citations one after another, those of an author or of
    /// consecutive numbers together.
    fn join(&self, said: &[Said<'a>], delimiter: &str, composite: bool) -> Rich {
        let p = self.p;
        let collapse = self.area.get("collapse");
        let numbers = p.is_numeric() && p.options.collapse_ranges.unwrap_or(collapse == "citation-number");
        let ranged = collapse == "year-suffix-ranged";
        // Whether a citation goes on counting from the one before it.
        let counts = |k: usize| {
            let (Some(v), Some(last)) = (said.get(k), said.get(k.wrapping_sub(1))) else { return false };
            let (work, other) = (&self.works[v.work], &self.works[last.work]);
            v.cite.prefix.is_empty()
                && self.plain(v.cite)
                && self.plain(last.cite)
                && if numbers {
                    work.number == other.number + 1
                } else {
                    ranged && v.letter && follows(&other.suffix, &work.suffix)
                }
        };
        let runs = (0..said.len() + 1).map(counts).collect::<Vec<_>>();
        let after = self.area.attr("after-collapse-delimiter");
        let pause = after.filter(|_| self.p.style.locator).unwrap_or(delimiter);
        let after = after.filter(|_| !numbers);
        let group = self.area.attr("cite-group-delimiter").unwrap_or(if after.is_some() { delimiter } else { ", " });
        // Numbers of notes stand one after another without a sign, except
        // where 1.x breaks the row that they make.
        let row = |k: usize| {
            said.get(k).zip(said.get(k.wrapping_sub(1))).and_then(|(v, last)| {
                let numbers = v.short.filter(|_| v.cite.prefix.is_empty()).zip(last.short)?;
                Some(numbers.0 == numbers.1 + 1)
            })
        };
        let bare = |k: usize| match (row(k), row(k + 1)) {
            (Some(false), Some(true)) => row(k + 2) != Some(false),
            (Some(next), after) => next || after.is_none(),
            _ => false,
        };
        let mut out = Rich::default();
        let mut last: Option<(&Said<'a>, bool)> = None;
        for (k, v) in said.iter().enumerate() {
            if runs[k] && runs[k + 1] {
                last = Some((v, last.is_some_and(|(_, joined)| joined) || v.joined));
                continue;
            }
            let mut sep = match last {
                _ if runs[k] && runs[k - 1] => "–",
                _ if bare(k) => "",
                Some((last, _))
                    if v.letter && v.cite.prefix.is_empty() && self.plain(last.cite) && self.plain(v.cite) =>
                {
                    self.area.attr("year-suffix-delimiter").unwrap_or(delimiter)
                }
                Some((last, true)) if !v.joined || !last.cite.locator.is_empty() => {
                    after.unwrap_or(if v.joined { group } else { delimiter })
                }
                Some(_) if v.joined && v.told && !self.area.has("cite-group-delimiter") => delimiter,
                Some((last, _))
                    if v.joined
                        || self.area.has("cite-group-delimiter") && !v.names.is_empty() && last.names == v.names =>
                {
                    group
                }
                // A place or words of the author end the row of numbers.
                Some((last, _))
                    if p.is_numeric()
                        && !(numbers && last.cite.locator.is_empty())
                        && !(last.cite.suffix.is_empty() && v.cite.prefix.is_empty() && self.plain(v.cite)) =>
                {
                    pause
                }
                _ => delimiter,
            };
            let suffix = last.filter(|_| !composite).map_or("", |(last, _)| &last.cite.suffix);
            // The author joins this citation to the one before it.
            let joins =
                v.cite.prefix.starts_with([',', '.', ';']) && (suffix.is_empty() || suffix.ends_with([',', '.', ';']));
            let ends = suffix.ends_with([',', '.', ';']);
            if ends {
                sep = sep.trim_start_matches([',', ';', '，', '；']);
            } else if joins {
                sep = "";
            }
            if joins && ends {
                out.join(Rich::text(sep));
                out.join(v.body.clone());
            } else {
                if !suffix.is_empty() && out.closes() {
                    // The pause is not part of what the author quotes.
                    out.join(Rich::text(std::mem::take(&mut sep)));
                }
                out.append(v.body.clone(), sep);
            }
            last = Some((v, v.joined));
        }
        out
    }
    fn cluster(&mut self, c: &'a Cluster, serial: usize) -> Result<Rich> {
        let p = self.p;
        let known = |cite: &&Cite| self.index.contains_key(cite.id.as_str());
        let Some(first) = c.items.iter().find(known) else {
            return Ok(Rich::default());
        };
        let last = c.items.iter().rfind(known);
        let numbered = c.narrative && p.is_numeric() && !p.is_note();
        let composite = c.narrative && !p.is_note() && !p.is_numeric();
        let mut names = Rich::default();
        for cite in c.items.iter().filter(|_| numbered) {
            if let Some(&i) = self.index.get(cite.id.as_str()) {
                names.append(Rich::text(narrative(p, self.works[i].data)), "; ");
            }
        }
        let (said, author) = self.said(c, serial, composite)?;
        let mut who = if numbered { names } else { author };
        let fmt = layout(
            self.area,
            said.first().map_or(self.works[self.index[first.id.as_str()]].data, |v| self.works[v.work].data),
        )?;
        let mut result = self.join(&said, fmt.get("delimiter"), composite);
        result.wrap(&mark::affix(p, fmt.get("prefix")), &mark::affix(p, fmt.get("suffix")));
        result.format(fmt);
        if p.is_numeric()
            && !p.is_note()
            && !p.style.locator
            && let [only] = &said[..]
        {
            finish::locator(p, &mut result, only.cite);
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
                who.join(Rich::text(glue));
                who.join(result);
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
            finish::suffix(p, v, &mut result, finish::apart);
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
    let mut apart = Vec::with_capacity(items.len());
    for item in items {
        cancel.check()?;
        apart.push(particle::apart(item));
    }
    let mut records = BTreeMap::new();
    for item in items.iter().zip(&apart).map(|(item, own)| own.as_ref().unwrap_or(item)) {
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
                ambiguous: 0,
                twins: Vec::new(),
                alike: 0,
                naming: Default::default(),
                seen: Default::default(),
                met: Vec::new(),
                first_note: 0,
                previous: [None; 2],
                author: None,
                keys: None,
            });
        } else if missing.insert(key) {
            output.unresolved.push(key.to_owned());
        }
    }
    let mut order = (0..works.len()).collect::<Vec<_>>();
    let bib = p.style.root.child("bibliography");
    let collator = OnceCell::new();
    if let Some(b) = bib {
        order::sort(p, b, &mut works, &mut order, &collator, cancel)?;
    }
    ambiguity::disambiguate(p, area, &mut works, &order, cancel)?;
    for (n, &i) in order.iter().enumerate() {
        works[i].number = n + 1;
        output.numbers.insert(works[i].id.to_string(), n + 1);
    }
    let mut firsts = vec![[None::<usize>; 2]; works.len()];
    let mut ends = vec![None::<usize>; works.len()];
    for cluster in clusters.iter().filter(|_| p.is_note()) {
        for &i in cluster.items.iter().filter_map(|v| index.get(v.id.as_str())) {
            let first = &mut firsts[i][p.outside(cluster.note_index)];
            if let Some(first) = *first {
                ends[i] = Some(if first == cluster.note_index { 0 } else { first });
            } else {
                *first = Some(cluster.note_index);
            }
        }
    }
    let mut session =
        Citations { p, area, index, works, last: [Last::default(); 2], collator, cancel, empty_forms: vec![], ends };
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
