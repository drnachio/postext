//! Validate each bounded run map before using it. Source restrictions
//! travel with visible text so protected labels cannot become free text.
mod citations;
use super::super::inline;
use super::statement::{Edges, GENERATED};
use super::{
    Base, CancellationToken, ChangeKind, Diagnostic, Edit, Plans, Record, Result, Value, WordVariant, array,
    diff::{self, Hunk},
    invalid, marks, number, source, string, utf16,
};
use std::ops::Range;
const OBJECT: u16 = 0xfffc;

// A box may start a new Word paragraph at a line alignment
// change. This pair represents the same painted break. An added
// paragraph without a matching source break remains a real edit.
pub(super) fn unchanged(written: &str, returned: &str, fixed: bool) -> bool {
    if written == returned {
        return true;
    }
    if !fixed || !returned.contains('\u{2029}') {
        return false;
    }
    written.chars().eq(returned.chars().map(|c| if c == '\u{2029}' { '\n' } else { c }))
}
struct Atom<'a> {
    visible: Range<usize>,
    source: Range<usize>,
    kind: &'a str,
    fingerprint: Option<&'a str>,
}
pub(super) struct View<'a> {
    pub raw: &'a Value,
    pub original: &'a [u16],
    pub rec: std::borrow::Cow<'a, Record>,
    pub before: Vec<u16>,
    updated: Option<Vec<u16>>,
    location: Vec<u32>,
    edges: Edges,
    pub range: Range<usize>,
    atoms: Vec<Atom<'a>>,
    pub code: bool,
    recovered: bool,
    title_caps: bool,
}
fn valid(text: &[u16], range: Range<usize>) -> Result<Range<usize>> {
    if range.start > range.end || !diff::boundary(text, range.start) || !diff::boundary(text, range.end) {
        return Err(invalid("invalid review range"));
    }
    Ok(range)
}
impl<'a> View<'a> {
    fn new(
        raw: &'a Value,
        rec: &'a Record,
        original: &'a [u16],
        fixed: bool,
        fields: &mut super::field::Fields,
    ) -> Result<Self> {
        let before: Vec<u16> = string(&raw["text"])?.encode_utf16().collect();
        let updated = (!unchanged(string(&raw["text"])?, &rec.text, fixed)).then(|| rec.text.encode_utf16().collect());
        let pair = array(&raw["range"])?;
        if pair.len() != 2 {
            return Err(invalid("review range needs two offsets"));
        }
        let mut range = valid(original, number(&pair[0])?..number(&pair[1])?)?;
        let mapping = array(&raw["m"])?;
        let code =
            raw["role"].as_str().is_some_and(|s| s == "code" || s.starts_with("code:") || s == "attr:code:title");
        let mut recovered = false;
        // Older titled listings used the intermediate line offset after
        // stripping index marks (#2456). Trust a single later run only
        // when it spans precisely the authored line in the verified
        // snapshot. Do not search the source for matching text.
        if code
            && let [first, count] = mapping
            && let Some(n) = first.as_u64().and_then(|v| usize::try_from(v).ok())
            && n > range.start
            && number(count)? == before.len()
            && range.len() == before.len()
            && let Some(end) = n.checked_add(before.len())
            && original.get(n..end) == Some(&before)
            && original.get(n - 1) == Some(&10)
            && matches!(original.get(end), None | Some(10 | 13))
            && !before.iter().any(|&u| matches!(u, 10 | 13))
        {
            range = n..end;
            recovered = true;
        }
        if !mapping.len().is_multiple_of(2) {
            return Err(invalid("incomplete review run"));
        }
        let mut location = Vec::with_capacity(before.len());
        for pair in mapping.as_chunks::<2>().0 {
            let len = number(&pair[1])?;
            if len == 0 || len > before.len() - location.len() {
                return Err(invalid("review run exceeds visible text"));
            }
            if pair[0] == -1 {
                location.resize(location.len() + len, GENERATED);
            } else {
                let start = number(&pair[0])?;
                if !range.contains(&start) || len > range.end - start || start + len >= GENERATED as usize {
                    return Err(invalid("review run escapes source range"));
                }
                location.extend((start..start + len).map(|pos| pos as u32));
            }
        }
        if location.len() != before.len() {
            return Err(invalid("incomplete visible text map"));
        }
        let edges =
            if fixed { Edges::recover(fields, raw, original, &range, &before, &location)? } else { Edges::default() };
        let mut atoms = vec![];
        if !raw["atoms"].is_null() {
            let entries = array(&raw["atoms"])?;
            for (i, a) in entries.iter().enumerate() {
                let at = number(&a["at"])?;
                if edges.spacer(a, at, &before, &location) {
                    continue;
                }
                let spans = valid(original, number(&a["start"])?..number(&a["end"])?)?;
                let limit = entries.get(i + 1).map(|v| number(&v["at"])).transpose()?.unwrap_or(before.len());
                if !range.contains(&spans.start)
                    || spans.end > range.end
                    || spans.is_empty()
                    || at >= limit
                    || limit > before.len()
                {
                    return Err(invalid("invalid review atom"));
                }
                let mut end = at + 1;
                while end < limit && (location[end] == GENERATED || spans.contains(&(location[end] as usize))) {
                    end += 1;
                }
                atoms.push(Atom {
                    visible: valid(&before, at..end)?,
                    source: spans,
                    kind: string(&a["kind"])?,
                    fingerprint: a["hash"].as_str(),
                });
            }
        }
        edges.clear(&mut location);
        let mut view = Self {
            raw,
            original,
            rec: std::borrow::Cow::Borrowed(rec),
            before,
            updated,
            location,
            edges,
            range,
            atoms,
            code,
            recovered,
            title_caps: false,
        };
        // Full title validation is stricter than checking isolated
        // painted addresses. Never use a partial or mixed projection.
        if fixed
            && raw["role"] == "callout"
            && view.atoms.is_empty()
            && fields.at(raw, original)?.is_some_and(|field| field.exact_title(&view.range))
            && view.capital_title()
        {
            view.title_caps = true;
        } else {
            view.check_units(fixed)?;
        }
        if fixed && (view.updated.is_some() || !rec.comments.is_empty()) {
            view.restore_spaces();
        }
        Ok(view)
    }
    // A closing break forces justification up to a frame boundary.
    // Office can drop it without the author joining the two words.
    // Restore it in the returned stream before recording the next
    // part's offsets. Never change the actual runs or source map.
    fn keep_closing_break(&mut self, part: &Value, left: &Record, next: &Self) -> bool {
        if self.code
            || self.range.end > next.range.start
            || !part["text"].as_str().is_some_and(|s| s.ends_with('\n'))
            || self.location.last() != Some(&GENERATED)
            || self.atom(self.before.len() - 1).is_some()
            || left.text.is_empty()
            || left.text.ends_with(['\u{2029}', ' '])
            || next.after().is_empty()
            || next.before.is_empty()
        {
            return false;
        }
        if !left.text.ends_with('\n')
            && let Some(after) = &mut self.updated
        {
            after.push(10);
        }
        true
    }

    // A block may continue on a different physical page in Word. The
    // old side, edited side and source use independent coordinates.
    // Append only validated maps. Do not copy visible runs or page XML.
    fn extend(&mut self, mut other: Self) {
        let before = self.before.len();
        let after = self.after().len();
        if self.updated.is_some() || other.updated.is_some() {
            self.updated.get_or_insert_with(|| self.before.clone()).extend_from_slice(other.after());
        }
        self.edges.extend(before, other.edges, other.before.len());
        self.before.append(&mut other.before);
        self.location.append(&mut other.location);
        self.range = self.range.start.min(other.range.start)..self.range.end.max(other.range.end);
        self.atoms.extend(other.atoms.into_iter().map(|mut atom| {
            atom.visible = before + atom.visible.start..before + atom.visible.end;
            atom
        }));
        let record = &other.rec;
        if !record.held.is_empty()
            || !record.equations.is_empty()
            || !record.comments.is_empty()
            || !record.tracked.is_empty()
        {
            let dest = self.rec.to_mut();
            dest.held.extend(record.held.iter().map(|pos| after + pos));
            dest.equations.extend(record.equations.iter().map(|(&at, eq)| (after + at, eq.clone())));
            dest.comments.extend(record.comments.iter().map(|(id, from, to)| (id.clone(), after + from, after + to)));
            dest.tracked.extend(record.tracked.iter().map(|(from, to)| (after + from, after + to)));
        }
    }

    pub(super) fn after(&self) -> &[u16] {
        self.updated.as_deref().unwrap_or(&self.before)
    }
    // The shaper uppercases one UTF-16 unit at a time. Authenticate
    // the complete spelling and contiguous source order, allowing
    // only unowned line breaks introduced by the fixed writer.
    fn capital_title(&self) -> bool {
        let mut at = self.range.start;
        let mut changed = false;
        for (&unit, &address) in self.before.iter().zip(&self.location) {
            if address == GENERATED && unit == 10 {
                continue;
            }
            if at == self.range.end || address as usize != at {
                return false;
            }
            let original = self.original[at];
            if crate::paragraph::upper_unit(original, true) != unit {
                return false;
            }
            changed |= original != unit;
            at += 1;
        }
        changed && at == self.range.end
    }
    fn check_units(&mut self, fixed: bool) -> Result<()> {
        // The facsimile writer stores paint offsets. A citation may
        // repeat a single source position for a whole label, a math
        // drawing points to its opening delimiter, and a box can be
        // reordered. Keep only individually verified addresses. No
        // search or offset interpolation for painted substitutions.
        let mut last = None;
        for i in 0..self.location.len() {
            let v = self.location[i];
            if v == GENERATED || self.atom(i).is_some() {
                continue;
            }
            let n = v as usize;
            if let Some((old, pos)) = last {
                if !fixed && n <= old {
                    return Err(invalid("non-monotone source offsets"));
                }
                if fixed && n == old {
                    self.location[pos] = GENERATED;
                    self.location[i] = GENERATED;
                    continue;
                }
            }
            last = Some((n, i));
            let a = self.original[n];
            let b = self.before[i];
            if a != b
                && !(matches!(a, 9 | 10 | 13 | 32 | 0xa0 | 0x2028 | 0x202f)
                    && matches!(b, 9 | 10 | 32 | 0xa0 | 0x2028 | 0x202f))
            {
                if fixed {
                    self.location[i] = GENERATED;
                    continue;
                }
                return Err(invalid(format!(
                    "visible character disagrees with source in fragment {} at {n}",
                    self.raw["id"]
                )));
            }
        }
        Ok(())
    }
    fn restore_spaces(&mut self) {
        // A missing space can only be recovered between two adjacent
        // addresses that leave exactly one whitespace unit in the source.
        let mut left = None;
        let mut gap = None;
        for i in 0..self.before.len() {
            let pair =
                self.atom(i).map(|a| (a.source.start, a.source.end)).or_else(|| self.source(i).map(|p| (p, p + 1)));
            if let Some((start, end)) = pair {
                if let (Some(pos), Some(line)) = (left, gap)
                    && start == pos + 1
                    && matches!(self.original.get(pos), Some(9 | 10 | 13 | 32 | 0xa0 | 0x2028 | 0x202f))
                {
                    self.location[line] = pos as u32;
                }
                left = Some(end);
                gap = None;
            } else if self.before[i] == 10 {
                gap = Some(i);
            }
        }
    }
    // The writer uses the same no-break space for a formula's place as
    // an author may type beside it. Move an ambiguous edit only along
    // equal pairs, without crossing another change or synthetic text.
    fn align_holders(&self, changes: &mut [Hunk], marked: bool) {
        if self.atoms.is_empty() {
            return;
        }
        let after = self.after();
        let movable = |i| self.source(i).is_some() || self.atom(i).is_some();
        let touches = |a, end| {
            self.atoms
                .get(self.atoms.partition_point(|atom| atom.visible.end <= a))
                .is_some_and(|atom| atom.visible.start < end)
        };
        let mismatch = |i: usize, j: usize| {
            let placeholder = matches!(self.before[i], 0xa0 | 0x2060) && self.atom(i).is_some();
            i64::from(placeholder != self.rec.held.binary_search(&j).is_ok())
        };
        for k in 0..changes.len() {
            let h = changes[k];
            if h.a == h.end || (!marked && !touches(h.a, h.end)) {
                continue;
            }
            let (lo, from) = if k == 0 { (0, 0) } else { (changes[k - 1].end, changes[k - 1].to) };
            let (hi, until) = changes.get(k + 1).map_or((self.before.len(), after.len()), |next| (next.a, next.b));
            let mut left = 0;
            while h.a - left > lo
                && h.b - left > from
                && movable(h.a - left - 1)
                && self.before[h.end - left - 1] == after[h.to - left - 1]
            {
                left += 1;
            }
            let mut right = 0;
            while h.end + right < hi
                && h.to + right < until
                && movable(h.end + right)
                && self.before[h.a + right] == after[h.b + right]
            {
                right += 1;
            }
            if left + right == 0 || !touches(h.a - left, h.end + right) {
                continue;
            }
            // Moving one unit pairs the old left endpoint and unpairs
            // the right. Track the difference from the leftmost score.
            // Surviving marks take precedence over avoiding an atom.
            let mut penalty = 0;
            let mut best = (i64::MAX, usize::MAX);
            for offset in 0..=left + right {
                let a = h.a - left + offset;
                let b = h.b - left + offset;
                let end = h.end - left + offset;
                let to = h.to - left + offset;
                let score = (2 * penalty + i64::from(touches(a, end)), offset.abs_diff(left));
                if score < best
                    && diff::boundary(&self.before, a)
                    && diff::boundary(&self.before, end)
                    && diff::boundary(after, b)
                    && diff::boundary(after, to)
                {
                    best = score;
                    changes[k] = Hunk { a, b, end, to };
                }
                if marked && offset < left + right {
                    penalty += mismatch(a, b) - mismatch(end, to);
                }
            }
        }
    }
    fn trim_breaks(&self, mut h: Hunk) -> Option<Hunk> {
        let same = |i: usize, j: usize| {
            self.before[i] == 10
                && match self.after()[j] {
                    0x2029 => true,
                    32 => self.source(i).is_some(),
                    _ => false,
                }
        };
        while h.a < h.end && h.b < h.to && same(h.a, h.b) {
            h.a += 1;
            h.b += 1;
        }
        while h.a < h.end && h.b < h.to && same(h.end - 1, h.to - 1) {
            h.end -= 1;
            h.to -= 1;
        }
        (h.a != h.end || h.b != h.to).then_some(h)
    }
    fn atom(&self, i: usize) -> Option<&Atom<'a>> {
        let n = self.atoms.partition_point(|a| a.visible.end <= i);
        self.atoms.get(n).filter(|a| a.visible.contains(&i))
    }
    /// The atom at `i`: the text it prints, its source and whether it is the
    /// end of a line.
    pub(super) fn whole(&self, i: usize) -> Option<(Range<usize>, Range<usize>, bool)> {
        self.atom(i).map(|a| (a.visible.clone(), a.source.clone(), matches!(a.kind, "line" | "break")))
    }
    pub(super) fn source(&self, i: usize) -> Option<usize> {
        let n = *self.location.get(i)?;
        (n != GENERATED && self.atom(i).is_none()).then_some(n as usize)
    }
    pub(super) fn span(&self, r: Range<usize>) -> Option<Range<usize>> {
        let start = self.source(r.start)?;
        if r.is_empty() {
            return Some(start..start);
        }
        if !r.clone().enumerate().all(|(i, j)| self.source(j) == Some(start + i)) {
            return None;
        }
        Some(start..start + r.len())
    }
    fn insertion(&self, h: Hunk) -> usize {
        let left =
            (0..h.a).rev().find_map(|i| self.atom(i).map(|a| a.source.end).or_else(|| self.source(i).map(|v| v + 1)));
        let right =
            (h.end..self.before.len()).find_map(|i| self.atom(i).map(|a| a.source.start).or_else(|| self.source(i)));
        match (left, right) {
            (Some(l), Some(r)) if l != r && self.atom(h.a).is_some() => r,
            (Some(l), Some(r)) if l < r => {
                // A link's two boundaries are distinct source addresses.
                // Keep inserted text on the side of its Word run.
                let gap = &self.original[l..r];
                let run = self.rec.runs.partition_point(|(_, end, _)| *end <= h.b);
                let linked = self.rec.runs.get(run).is_some_and(|(start, _, f)| *start <= h.b && !f.href.is_empty());
                if (gap == [91] && linked)
                    || (gap.starts_with(&[93, 40]) && gap.ends_with(&[41]) && !linked)
                    || (gap.iter().all(|u| source::space(*u)) && h.a > 0 && source::space(self.before[h.a - 1]))
                {
                    r
                } else {
                    l
                }
            }
            (Some(l), _) => l,
            (None, Some(r)) => r,
            (None, None) => self.range.start,
        }
    }
    fn words(&self) -> Vec<Range<usize>> {
        let mut words = vec![];
        let mut pos = 0;
        let mut open = None;
        let mut prev = None;
        // Every part came from a Rust string, so the concatenated
        // UTF-16 sequence also contains only complete scalars.
        for c in char::decode_utf16(self.before.iter().copied()).flatten() {
            let source = self.source(pos);
            let is_word = diff::word(c) && source.is_some();
            if (!is_word || prev != source)
                && let Some(start) = open.take()
            {
                words.push(start..pos);
            }
            if is_word && open.is_none() {
                open = Some(pos);
            }
            prev = source.map(|s| s + c.len_utf16());
            pos += c.len_utf16();
        }
        if let Some(start) = open {
            words.push(start..pos);
        }
        words
    }
    fn widened(&self, changes: &[Hunk]) -> Vec<Hunk> {
        if changes.is_empty() {
            return vec![];
        }
        let words = self.words();
        let mut clusters: Vec<(usize, usize, Hunk, Hunk)> = Vec::new();
        for &h in changes {
            let (mut s, mut e) = (h.a, h.end);
            let first = words.partition_point(|r| r.end <= h.a);
            for w in words[first..].iter().take_while(|r| r.start < h.end) {
                if h.touches(w.start, w.end) {
                    s = s.min(w.start);
                    e = e.max(w.end);
                }
            }
            if let Some(g) = clusters.last_mut()
                && s <= g.1
            {
                g.1 = g.1.max(e);
                g.3 = h;
            } else {
                clusters.push((s, e, h, h));
            }
        }
        clusters
            .into_iter()
            .map(|(a, end, left, right)| {
                if self.title_caps {
                    // Group word corrections but keep unedited mixed-case
                    // letters at both ends in the original spelling.
                    Hunk { a: left.a, end: right.end, b: left.b, to: right.to }
                } else {
                    Hunk { a, end, b: left.b - (left.a - a), to: right.to + (end - right.end) }
                }
            })
            .collect()
    }
    fn equations(&self, raw: &[Hunk], out: &mut Plans) -> Result<()> {
        for atom in self.atoms.iter().filter(|a| a.kind == "math" && self.before[a.visible.start] == OBJECT) {
            if raw.iter().any(|h| h.touches(atom.visible.start, atom.visible.end)) {
                continue;
            }
            let at = diff::through(raw, atom.visible.start);
            if let Some((tex, fingerprint)) = self.rec.equations.get(&at) {
                if atom.fingerprint == Some(fingerprint.as_str()) {
                    continue;
                }
                let source = utf16(&self.original[atom.source.clone()])?;
                if let Some(edit) = super::equation::contribution(atom.source.clone(), &source, tex) {
                    out.edits.push(edit);
                }
            }
        }
        Ok(())
    }
    fn edit(&self, h: Hunk, field: Option<&super::field::Field>, notes: &super::typed::Notes) -> Result<Vec<Edit>> {
        let from = h.a..h.end;
        let old = utf16(&self.before[from.clone()])?;
        let mut text = utf16(&self.after()[h.b..h.to])?;
        let tracked = self.rec.tracked.iter().any(|&(s, e)| s < h.to && e > h.b || (s == e && s >= h.b && s <= h.to));
        let kind = if tracked {
            ChangeKind::Tracked
        } else if self.raw["role"] != "verse" && (text.contains('\u{2029}') || old.contains('\u{2029}')) {
            ChangeKind::Paragraph
        } else {
            ChangeKind::Text
        };
        let reject = |reason: &'static str, pos: usize| Edit {
            at: pos..pos,
            text: text.clone(),
            kind,
            citation: None,
            issue: Some(super::Issue::Rejected(reason, old.clone())),
        };
        let generated = |i: usize| {
            self.location.get(i) == Some(&GENERATED)
                && self.atom(i).is_none()
                && !source::space(self.before[i])
                && !matches!(self.before[i], 45 | 0xad | 0x640 | 0x2010 | 0x2029)
        };
        if self.edges.protects(&from, self.before.len())
            || from.clone().any(generated)
            || (from.is_empty() && h.a > 0 && generated(h.a - 1) && generated(h.a))
        {
            return Ok(vec![reject("generated", self.insertion(h))]);
        }
        let replaced = if self.rec.replaced
            && !self.code
            && field.is_none()
            && self.raw["target"]["kind"] == "markdown"
            && from == (0..self.before.len())
            && h.b == 0
            && h.to == self.after().len()
            && !from.is_empty()
        {
            super::cut::replacement(self)
        } else {
            None
        };
        let mut more = Vec::new();
        let mut at = if let Some(range) = &replaced {
            range.clone()
        } else if from.is_empty() {
            let pos = self.insertion(h);
            if h.a != 0 && self.source(h.a - 1).is_none() && self.source(h.a).is_none() && h.a < self.before.len() {
                return Ok(vec![reject("generated", pos)]);
            }
            pos..pos
        } else if let Some(r) = self.span(from.clone()) {
            r
        } else if field.is_none()
            && let Some(mut all) = super::cut::pieces(self, from.clone(), !text.is_empty())
        {
            // The marks between the pieces stay; what is typed goes to the
            // place of the first.
            more = all.split_off(1);
            // Marks left around nothing go with what they marked.
            let mut taken = all[0].end;
            if text.is_empty() && !more.is_empty() {
                all[0] = marks::enclosing(self.original, all[0].clone());
                taken = all[0].end;
            }
            for r in &mut more {
                let wide = marks::enclosing(self.original, r.clone());
                if wide.start >= taken {
                    *r = wide;
                }
                taken = r.end;
            }
            all.remove(0)
        } else if let Some(a) = self.atom(h.a) {
            if from == a.visible && text.is_empty() {
                a.source.clone()
            } else {
                return Ok(vec![reject("generated", a.source.end)]);
            }
        } else {
            return Ok(vec![reject("non-contiguous", self.insertion(h))]);
        };
        valid(self.original, at.clone())?;
        let plain = field.is_some_and(super::field::Field::callout);
        let objects = (h.b..h.to).filter(|&i| self.after()[i] == OBJECT);
        let labels: Vec<_> = objects.map(|i| notes.at(&self.rec, i).map(|n| n.0.as_str())).collect();
        let markdown = !self.code && !plain && field.is_none() && self.raw["target"]["kind"] == "markdown";
        if labels.contains(&None) || !labels.is_empty() && !markdown {
            return Ok(vec![reject("unmapped-object", at.start)]);
        }
        if text.is_empty() && !at.is_empty() && more.is_empty() && !self.code && !plain {
            at = marks::enclosing(self.original, at);
        }
        if let Some(field) = field {
            field.quote(&mut text, h.b.checked_sub(1).map(|p| self.after()[p]));
        }
        // A new paragraph stands outside the marks of the one it parts from,
        // and the space that parted the words goes.
        if from.is_empty() && !self.code && !plain {
            let line = &self.original[self.range.start..source::line_end(self.original, self.range.start)];
            let first = self.range.start + source::marker(&source::text(line));
            if text.starts_with('\u{2029}') {
                let end = if h.a == self.before.len() { self.range.end } else { at.start };
                at = end..end;
                while at.start > first && self.original[at.start - 1] == 32 {
                    at.start -= 1;
                }
            }
            if text.ends_with(['\u{2029}', '\n']) {
                if h.a == 0 {
                    at = first..first;
                }
                while at.end < self.range.end && matches!(self.original[at.end], 9 | 32) {
                    at.end += 1;
                }
            }
        }
        let text = if self.code || plain {
            text.replace('\u{2029}', "\n")
        } else if self.raw["role"] == "verse" {
            // A line that is parted stays in its stanza.
            let mut line = String::new();
            for (i, part) in text.split('\u{2029}').enumerate() {
                if i == 0 {
                    line.push_str(part);
                    continue;
                }
                line.push('\n');
                let rest = part.trim_start_matches('\u{2002}');
                line.extend(part[..part.len() - rest.len()].chars().map(|_| ' '));
                line.push_str(rest);
            }
            inline::escape(&line)
        } else {
            inline::escape(&text).replace('\n', "\\\n").replace('\u{2029}', &self.parting())
        };
        let mut labels = labels.into_iter().flatten();
        let text = text.split('\u{fffc}').enumerate().fold(String::new(), |mut out, (i, part)| {
            out.push_str(if i > 0 { labels.next().unwrap_or_default() } else { "" });
            out + part
        });
        let text = if replaced.is_some()
            && let [(0, end, f)] = self.rec.runs.as_slice()
            && *end == h.to
        {
            marks::wrap(&text, f)
        } else {
            text
        };
        match super::field::Room::of(self.raw, self.original, self.range.start).fit(text.clone()) {
            Some(text) => {
                let more =
                    more.into_iter().map(|at| Edit { at, text: String::new(), kind, citation: None, issue: None });
                Ok(std::iter::once(Edit { at, text, kind, citation: None, issue: None }).chain(more).collect())
            }
            None => {
                let issue = Some(super::Issue::Rejected("fence-attribute", old));
                Ok(vec![Edit { at: at.start..at.start, text, kind, citation: None, issue }])
            }
        }
    }
    /// Of two marks side by side, the change is the one that calls a note
    /// typed in the file.
    fn called(&self, h: Hunk, notes: &super::typed::Notes) -> Hunk {
        let new = |i: usize| self.after().get(i) == Some(&OBJECT) && notes.at(&self.rec, i).is_some();
        if notes.is_empty() || h.a != h.end || h.to != h.b + 1 || self.after()[h.b] != OBJECT || new(h.b) {
            return h;
        }
        if h.b > 0 && h.a > 0 && new(h.b - 1) {
            Hunk { a: h.a - 1, end: h.end - 1, b: h.b - 1, to: h.to - 1 }
        } else if new(h.to) {
            Hunk { a: h.a + 1, end: h.end + 1, b: h.b + 1, to: h.to + 1 }
        } else {
            h
        }
    }
    /// What parts two paragraphs in the source: a blank line, or the marker
    /// of another item of the same list or of the same quotation.
    fn parting(&self) -> String {
        // A map can start at the item's first word, after its marker.
        let start = source::line_start(self.original, self.range.start);
        let line = source::text(&self.original[start..source::line_end(self.original, start)]);
        if let Some(item) = source::Item::of(&line) {
            return format!("\n{}", item.mark(1));
        }
        if line.trim_start().starts_with('>') { "\n>\n> ".into() } else { "\n\n".into() }
    }
    fn comments(&self, raw: &[Hunk], out: &mut Plans) {
        if self.rec.comments.is_empty() {
            return;
        }
        let reverse: Vec<_> = raw.iter().copied().map(Hunk::reverse).collect();
        for (id, a, b) in &self.rec.comments {
            let start = diff::through(&reverse, *a);
            let end = diff::through(&reverse, *b);
            if let Some(from) = self.source(start)
                && let Some(last) = end.checked_sub(1).and_then(|p| self.source(p))
                && from <= last
            {
                out.comments.push((id.clone(), from..last + 1));
            }
        }
    }
}
// Join consecutive, surviving parts of the same facsimile source block.
// Keep the first occurrence order even if Word or the producer interleaved
// boxes. A missing part, another target or a different role is a boundary.
fn ordered<'b, 'a>(base: &'b Base<'a>, fixed: bool) -> std::borrow::Cow<'b, [(&'a Value, &'a Record)]> {
    use std::{borrow::Cow, collections::BTreeMap};
    if !fixed || base.fragments.len() < 2 {
        return Cow::Borrowed(&base.fragments);
    }
    let mut groups = BTreeMap::new();
    let mut marked: Vec<_> = base
        .fragments
        .iter()
        .copied()
        .enumerate()
        .map(|(i, (f, r))| {
            let first = f["block"].as_str().filter(|s| !s.is_empty()).map_or(i, |k| *groups.entry(k).or_insert(i));
            ((first, f["part"].as_u64().unwrap_or(u64::MAX)), (f, r))
        })
        .collect();
    if marked.is_sorted_by_key(|row| row.0) {
        return Cow::Borrowed(&base.fragments);
    }
    marked.sort_by_key(|row| row.0);
    Cow::Owned(marked.into_iter().map(|(_, v)| v).collect())
}
fn follows(a: &Value, b: &Value) -> bool {
    a["block"].as_str().is_some_and(|s| !s.is_empty())
        && a["block"] == b["block"]
        && a["target"] == b["target"]
        && a["role"] == b["role"]
        // A second picture can print the same field again. Joining
        // both bookmarks would manufacture a single long caption.
        && !((figure_text(a)||super::field::callout_key(a["role"].as_str().unwrap_or_default()).is_some()) && a["range"] == b["range"])
        && a["part"].as_u64().and_then(|n| n.checked_add(1)).is_some_and(|n| b["part"].as_u64() == Some(n))
}

fn figure_text(f: &Value) -> bool {
    matches!(f["role"].as_str(), Some("caption" | "note"))
        && matches!(f["target"]["kind"].as_str(), Some("markdown" | "resource"))
}

pub(super) fn plan(
    base: &Base<'_>,
    variant: WordVariant,
    cancel: &CancellationToken,
    diagnostics: &mut Vec<Diagnostic>,
    protected: &std::collections::BTreeSet<&str>,
    notes: &super::typed::Notes,
    marked_holders: bool,
) -> Result<Plans> {
    let original = base.text.encode_utf16().collect::<Vec<_>>();
    let mut plans = Plans::default();
    let fixed = variant == WordVariant::Facsimile;
    let sorted = ordered(base, fixed);
    let mut fields = super::field::Fields::default();
    let mut copies = super::copies::Copies::default();
    let mut figures = super::copies::Copies::default();
    let mut callouts = super::copies::Copies::default();
    let mut parts = sorted.iter().copied().peekable();
    while let Some((f, rec)) = parts.next() {
        cancel.check()?;
        let mut v = View::new(f, rec, &original, fixed, &mut fields)?;
        plans.recovered += usize::from(v.recovered);
        let field = fields.at(f, &original)?;
        let mut previous = f;
        let mut left = rec;
        let mut breaks = Vec::new();
        let mut continuations = Vec::new();
        while fixed
            && let Some(&(raw, record)) = parts.peek()
            && follows(previous, raw)
            && (protected.contains(string(&f["id"])?) || fields.at(raw, &original)? == field)
        {
            cancel.check()?;
            let next = View::new(raw, record, &original, true, &mut fields)?;
            plans.recovered += usize::from(next.recovered);
            if v.keep_closing_break(previous, left, &next) {
                breaks.push((v.before.len() - 1, v.after().len() - 1));
            }
            left = record;
            continuations.push(marks::fixed::Part { before: v.before.len(), after: v.after().len(), raw, record });
            v.extend(next);
            previous = raw;
            parts.next();
        }
        let callout = super::field::callout_key(f["role"].as_str().unwrap_or_default()).is_some();
        // A partially capitalised title with mismatched paint addresses
        // is not evidence for the original spelling, even letter by letter.
        let mixed_title = fixed
            && callout
            && !v.title_caps
            && field.as_ref().is_some_and(|field| field.exact_title(&v.range))
            && v.location.iter().zip(&v.before).any(|(&n, &c)| n == GENERATED && !source::space(c));
        if (figure_text(f) || callout) && f["target"]["kind"] == "markdown" && (field.is_none() || mixed_title) {
            let (reason, code, property) = if callout {
                ("ambiguous-callout-map", "docxAmbiguousCallout", "title or label")
            } else {
                ("ambiguous-figure-map", "docxAmbiguousFigure", "caption or note")
            };
            if let Some(after) = v.updated.as_ref() {
                plans.edits.push(Edit {
                    at: 0..0,
                    kind: ChangeKind::Text,
                    text: utf16(after)?,
                    citation: None,
                    issue: Some(super::Issue::Rejected(reason, utf16(&v.before)?)),
                });
            }
            if v.updated.is_some() || !v.rec.comments.is_empty() || !v.rec.equations.is_empty() {
                diagnostics.push(Diagnostic::warning(
                    code,
                    format!("Fragment {} has no matching {property} in the exported Markdown.", f["id"]),
                ));
            }
            continue;
        }
        if fixed && protected.contains(string(&f["id"])?) {
            // Validate the entire view above even if its contribution is
            // rejected. Neither comments nor equations have a safe owner.
            if let Some(after) = v.updated.as_ref() {
                plans.edits.push(Edit {
                    at: v.range.start..v.range.start,
                    kind: ChangeKind::Text,
                    text: utf16(after)?,
                    citation: None,
                    issue: Some(super::Issue::Rejected("ambiguous-heading-map", utf16(&v.before)?)),
                });
            }
            if v.updated.is_some() || !v.rec.comments.is_empty() || !v.rec.equations.is_empty() {
                diagnostics.push(Diagnostic::warning(
                    "docxAmbiguousHeading",
                    format!(
                        "Skipped overlapping title fields in fragment {}. Export a new facsimile to review this title.",
                        f["id"]
                    ),
                ));
            }
            continue;
        }
        if fixed && (v.updated.is_some() || !v.rec.comments.is_empty()) && !std::ptr::eq(f, previous) {
            v.restore_spaces();
        }
        let mut changes = if let Some(updated) = &v.updated {
            // A whole paragraph replaced in the editor loses its bookmark.
            // Words coincidentally shared by the old and new paragraphs
            // do not divide that replacement into independent changes.
            let whole = v.rec.replaced
                && !fixed
                && v.atoms.is_empty()
                && !v.location.contains(&GENERATED)
                && !updated.iter().any(|u| matches!(*u, 0x2029 | OBJECT));
            let seq = if whole {
                vec![Hunk { a: 0, end: v.before.len(), b: 0, to: updated.len() }]
            } else {
                diff::between_breaks(&v.before, updated, &breaks, cancel)?
            };
            if variant == WordVariant::Facsimile {
                seq.into_iter().filter_map(|h| v.trim_breaks(h)).collect()
            } else {
                seq
            }
        } else {
            vec![]
        };
        let begin = plans.edits.len();
        v.align_holders(&mut changes, marked_holders);
        let edits = v.widened(&changes);
        let mut pending = edits.as_slice();
        while let Some((h, rest)) = pending.split_first() {
            if field.is_none()
                && !v.code
                && !v.atoms.is_empty()
                && f["target"]["kind"] == "markdown"
                && let Some((used, proposals)) = citations::read(&v, pending)?
            {
                plans.edits.extend(proposals);
                pending = &pending[used..];
                continue;
            }
            pending = rest;
            let edits = v.edit(v.called(*h, notes), field.as_ref(), notes)?;
            plans
                .edits
                .extend(edits.into_iter().filter(|e| e.issue.is_some() || !e.at.is_empty() || !e.text.is_empty()));
        }
        v.equations(&changes, &mut plans)?;
        v.comments(&changes, &mut plans);
        if !v.code && !callout {
            if fixed && field.is_none() {
                marks::fixed::plan(&v, &continuations, &changes, &edits, &mut plans)?;
            } else if !fixed {
                marks::plan(&v, &changes, &edits, &mut plans, diagnostics)?;
            }
        }
        let printed_attribute =
            !fixed && field.is_some() && f["role"].as_str().is_some_and(|role| role.starts_with("attr:heading:"));
        if let Some(field) = field.as_ref().filter(|field| !field.safe(&plans.edits[begin..])) {
            plans.edits.truncate(begin);
            plans.edits.push(Edit {
                at: v.range.start..v.range.start,
                kind: ChangeKind::Text,
                text: utf16(v.after())?,
                citation: None,
                issue: Some(super::Issue::Rejected(field.syntax(), utf16(&v.before)?)),
            });
        } else if let Some(field) = field
            && begin < plans.edits.len()
        {
            plans.fields.push(field);
        }
        // Unchanged prints are silent. Comments on every bookmark were
        // mapped above, including the ones that share a source interval.
        if let Some(updated) = &v.updated {
            if printed_attribute {
                copies.record(&v.range, utf16(updated)?, plans.edits.split_off(begin));
            } else if callout {
                callouts.record(&v.range, utf16(updated)?, plans.edits.split_off(begin));
            } else if figure_text(f) {
                figures.record(&v.range, utf16(updated)?, plans.edits.split_off(begin));
            }
        }
    }
    copies.finish(&mut plans.edits, "heading-copies");
    figures.finish(&mut plans.edits, "figure-copies");
    callouts.finish(&mut plans.edits, "callout-copies");
    plans.edits.sort_by_key(|e| (e.at.start, e.at.end));
    plans.original = original;
    Ok(plans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utf16::Utf16 as _;
    use serde_json::json;
    fn part(label: &str, n: usize, at: usize, text: &str) -> Value {
        let len = text.utf16_len();
        json!({"id":format!("{label}-{n}"),"block":label,"part":n,"role":"body",
            "target":{"kind":"markdown","chapter":0},"text":text,"range":[at,at+len],"m":[at,len]})
    }
    fn seen(text: &str) -> Record {
        Record { text: text.to_owned(), units: text.utf16_len(), complete: true, ..Default::default() }
    }
    fn review(base: &Base<'_>) -> Plans {
        plan(
            base,
            WordVariant::Facsimile,
            &CancellationToken::new(),
            &mut vec![],
            &Default::default(),
            &Default::default(),
            false,
        )
        .unwrap()
    }
    fn citation(source: &str, before: &str, after: &str) -> Plans {
        let start = "🦊 ".utf16_len();
        let text = format!("🦊 {source}.");
        let end = start + source.utf16_len();
        let mut a = part("body", 0, 0, &format!("🦊 {before}."));
        a["range"] = json!([0, end + 1]);
        a["m"] = json!([0, start, -1, before.utf16_len(), end, 1]);
        a["atoms"] = json!([{"at":start,"kind":"citation","start":start,"end":end}]);
        let r = seen(&format!("🦊 {after}."));
        review(&Base { id: "book.md", text: &text, fragments: vec![(&a, &r)] })
    }

    #[test]
    fn only_the_authored_words_in_a_citation_have_addresses() {
        let raw = "[see also @clock, 346–47; and @map, chap. 9]";
        let printed = "see also The time, 346–47; and The atlas, chap. 9";
        let result = citation(raw, printed, "see too The time, 356–47; and The atlas, chap. 11");
        let mut got = result.original.clone();
        let mut found = std::collections::BTreeSet::new();
        for edit in result.edits.iter().rev() {
            assert!(edit.issue.is_none());
            let item = edit.citation.as_ref().unwrap();
            found.insert((item.key.as_str(), item.part.unwrap()));
            got.splice(edit.at.clone(), edit.text.encode_utf16());
        }
        assert_eq!(found, [("clock", "prefix"), ("clock", "locator"), ("map", "locator")].into());
        assert_eq!(utf16(&got).unwrap(), "🦊 [see too @clock, 356–47; and @map, chap. 11].");
    }

    #[test]
    fn ambiguous_and_reformatted_locators_stay_for_the_author_to_review() {
        for (raw, before, after, code) in [
            ("[@clock, 37; @map, 37]", "Clock, 37 and Map, 37", "Clock, 32 and Map, 37", "citation"),
            ("[@clock, 346--47]", "Clock, 346–47", "Clock, 346–48", "citation-part"),
            ("[@clock, 37]", "Clock, 37", "Clock, 3@7", "citation-part"),
            ("[@clock, 37]", "Clock, 37", "Cloud, 37", "citation"),
        ] {
            let result = citation(raw, before, after);
            assert_eq!(result.edits.len(), 1, "{after}");
            let edit = &result.edits[0];
            assert!(matches!(edit.issue, Some(super::super::Issue::Rejected(c, _)) if c == code), "{after}");
            assert!(edit.citation.as_ref().unwrap().key.contains("clock"));
        }
    }

    #[test]
    fn prose_cannot_own_a_figure_even_with_an_in_range_address() {
        let mut a = part("a", 0, 0, "River.");
        a["role"] = "caption".into();
        let b = part("b", 0, 8, "After.");
        let (r, s) = (seen("Ocean."), seen("Later."));
        let base = Base { id: "book.md", text: "River.\n\nAfter.", fragments: vec![(&a, &r), (&b, &s)] };
        let out = review(&base);
        assert!(matches!(out.edits[0].issue, Some(super::super::Issue::Rejected("ambiguous-figure-map", _))));
        assert!(out.edits[1..].iter().all(|edit| edit.at.start >= 8 && edit.issue.is_none()));
        assert!(out.edits.len() > 1);
    }

    #[test]
    fn a_detached_dash_cannot_replace_the_list_marker_below_it() {
        let open = ":::callout{type=\"card\"}\n";
        let at = open.utf16_len();
        let text = format!("{open}- First\n:::");
        let mut a = part("a", 0, at, "Lemma 1 -");
        a["range"] = json!([at, at + 1]);
        a["m"] = json!((0..9).flat_map(|_| [at, 1]).collect::<Vec<_>>());
        let r = seen("Lemma 1 +");
        let out = review(&Base { id: "book.md", text: &text, fragments: vec![(&a, &r)] });
        assert_eq!(out.edits.len(), 1);
        assert!(matches!(out.edits[0].issue, Some(super::super::Issue::Rejected("generated", _))));
    }

    #[test]
    fn a_single_authored_letter_can_also_appear_in_the_label() {
        let open = ":::callout{type=\"card\"}\n";
        let at = open.utf16_len();
        for ch in ['a', '1', 'L', '.', 'b'] {
            let text = format!("{open}{ch}\n:::");
            for mark in ["", "\t✓"] {
                let shown = format!("Lemma\u{a0}1. {ch}{mark}");
                let mut a = part("a", 0, at, &shown);
                a["range"] = json!([at, at + 1]);
                a["m"] = json!((0..shown.utf16_len()).flat_map(|_| [at, 1]).collect::<Vec<_>>());
                if !mark.is_empty() {
                    a["atoms"] = json!([{"at":10,"kind":"tab","start":at,"end":at+1}]);
                }
                let r = seen(&format!("Lemma\u{a0}1. X{mark}"));
                let out = review(&Base { id: "book.md", text: &text, fragments: vec![(&a, &r)] });
                assert_eq!(out.edits.len(), 1);
                let edit = &out.edits[0];
                assert_eq!(edit.at, at..at + 1, "{shown:?}");
                assert!(edit.issue.is_none());
                assert_eq!(edit.text, "X");
            }
        }
    }

    fn closing_break(left: &str, gap: &str, right: &str, first: &str, second: &str) -> Plans {
        let n = left.utf16_len();
        let mut a = part("body", 0, 0, &format!("{left}\n"));
        a["range"] = json!([0, n]);
        a["m"] = json!([0, n, -1, 1]);
        let b = part("body", 1, n + gap.utf16_len(), right);
        let src = format!("{left}{gap}{right}");
        let (r, mut s) = (seen(first), seen(second));
        s.comments.push(("proof".into(), 0, second.utf16_len()));
        review(&Base { id: "book.md", text: &src, fragments: vec![(&b, &s), (&a, &r)] })
    }
    #[test]
    fn closing_break_lost_between_frames_preserves_source_and_next_comment() {
        for gap in [" ", "   ", "\u{a0}", "\t", "\n"] {
            let out = closing_break("Sea🦉", gap, "land", "Sea🦉", "land");
            assert!(out.edits.is_empty(), "{gap:?}");
            let n = 5 + gap.utf16_len();
            assert_eq!(out.comments, [("proof".to_owned(), n..n + 4)], "{gap:?}");
        }
    }
    #[test]
    fn closing_break_lost_with_other_edits_preserves_both_words() {
        for (first, second) in [("the", "shore"), ("our", "coast"), ("our", "shore")] {
            let out = closing_break("the", " ", "coast", first, second);
            let mut value = String::from("the coast");
            for edit in out.edits.iter().rev() {
                assert!(edit.issue.is_none());
                value.replace_range(edit.at.clone(), &edit.text);
            }
            assert_eq!(value, format!("{first} {second}"));
        }
    }
    #[test]
    fn closing_break_preserves_a_split_word_without_adding_a_space() {
        let mut a = part("body", 0, 0, "inter-\n");
        a["range"] = json!([0, 5]);
        a["m"] = json!([0, 5, -1, 2]);
        let b = part("body", 1, 5, "national");
        let (r, s) = (seen("inter-"), seen("national"));
        let out = review(&Base { id: "book.md", text: "international", fragments: vec![(&a, &r), (&b, &s)] });
        assert!(out.edits.is_empty());
    }
    #[test]
    fn an_authored_break_still_belongs_to_the_source() {
        let mut a = part("body", 0, 0, "day\n");
        a["range"] = json!([0, 5]);
        a["m"] = json!([0, 3, -1, 1]);
        a["atoms"] = json!([{"at":3,"kind":"break","start":3,"end":5}]);
        let b = part("body", 1, 5, "light");
        let (r, s) = (seen("day"), seen("light"));
        let out = review(&Base { id: "book.md", text: "day\\\nlight", fragments: vec![(&a, &r), (&b, &s)] });
        assert_eq!(out.edits.len(), 1);
        assert!(out.edits[0].issue.is_none());
        assert_eq!(out.edits[0].at, 3..5);
        assert!(out.edits[0].text.is_empty());
    }
    #[test]
    fn an_inside_break_still_allows_a_word_join() {
        let mut a = part("body", 0, 0, "day\nlight");
        a["m"] = json!([0, 3, -1, 1, 4, 5]);
        let r = seen("daylight");
        let out = review(&Base { id: "book.md", text: "day light", fragments: vec![(&a, &r)] });
        assert_eq!(out.edits.len(), 1);
        assert_eq!(out.edits[0].at, 3..4);
        assert!(out.edits[0].issue.is_none());
    }
    #[test]
    fn widen_a_word_across_part_boundaries_in_either_direction() {
        for (left, right, returned, other) in [
            ("反被贾", "环辱骂", "反光", "环辱骂"),
            ("擇定明日", "寅時入殮大吉", "擇定明日", "寅時入殮春"),
            ("咱們說", "一說", "咱春", "一說"),
            ("inter", "national", "inter", "stellar"),
        ] {
            let src = format!("{left}{right}");
            let a = part("body", 0, 0, left);
            let b = part("body", 1, left.utf16_len(), right);
            let (r, s) = (seen(returned), seen(other));
            let out = review(&Base { id: "book.md", text: &src, fragments: vec![(&b, &s), (&a, &r)] });
            assert_eq!(out.edits.len(), 1);
            let edit = &out.edits[0];
            assert_eq!(edit.at, 0..src.utf16_len(), "{src}");
            assert_eq!(edit.text, format!("{returned}{other}"));
            assert!(edit.issue.is_none());
        }
    }
    #[test]
    fn moving_text_between_boxes_is_not_a_source_edit() {
        let a = part("body", 0, 0, "ABCDE");
        let b = part("body", 1, 5, "FGHI");
        let (r, mut s) = (seen("AB"), seen("CDEFGHI"));
        s.comments.push(("proof".into(), 2, 5));
        let out = review(&Base { id: "book.md", text: "ABCDEFGHI", fragments: vec![(&a, &r), (&b, &s)] });
        assert!(out.edits.is_empty());
        assert_eq!(out.comments, [("proof".to_owned(), 4..7)]);
    }
    #[test]
    fn a_gap_in_parts_or_another_block_is_a_boundary() {
        for (id, number) in [("body", 2), ("later", 1)] {
            let a = part("body", 0, 0, "ABCDE");
            let b = part(id, number, 5, "FGHI");
            let (r, s) = (seen("ABCDZ"), seen("FGHI"));
            let out = review(&Base { id: "book.md", text: "ABCDEFGHI", fragments: vec![(&a, &r), (&b, &s)] });
            assert_eq!(out.edits.len(), 1);
            assert_eq!(out.edits[0].at, 0..5);
        }
    }
}
