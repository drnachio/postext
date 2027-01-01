use super::{
    BlockSettings, DigitalSettings, Exercise, Exercises, Issue, Kind, Slot, SlotKind, grid,
    random::Random,
    settings::{Settings, alphabetical, words},
};
use crate::{Block, BlockId, BlockKind, CancellationToken, Inline, ParsedChapter, Result, Styles, markup::ListKind};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

pub(super) type Overrides = BTreeMap<BlockId, BlockSettings>;
pub(super) type Body<'a> = Vec<(BlockId, &'a Block)>;
const BASE: usize = 1_600_000_000;
pub(crate) fn resolve<'a>(
    chapters: &[Arc<ParsedChapter>],
    styles: &'a Styles,
    local: impl Fn(usize) -> &'a Styles,
    locale: &str,
    cancel: &CancellationToken,
) -> Result<Exercises> {
    let mut result = Exercises::empty(styles, locale);
    let start = &styles.start;
    let mut heads = start.headings.unwrap_or_default();
    let mut counters = BTreeMap::new();
    for (key, counter) in &start.statements {
        if let Some(name) = key.strip_prefix("exercise:") {
            counters.insert(name.to_owned(), counter.value.into());
        }
    }
    for (i, c) in chapters.iter().enumerate() {
        result.append(c, local(i), locale, cancel, &mut heads, &mut counters)?;
    }
    Ok(result)
}
impl Exercises {
    pub(super) fn settings<'a>(
        &self,
        style: &'a Value,
        styles: &'a Styles,
        locale: &'a str,
        width: f64,
    ) -> Settings<'a> {
        let config = &*styles.settings;
        let scale = 72. / styles.page.dpi;
        Settings {
            style,
            cfg: config,
            digits: styles.numerals,
            locale,
            teacher: self.digital.teacher,
            seed: config["exercises"]["seed"].as_f64().unwrap_or(1.).floor() as i64,
            size: styles.body.text.size * scale,
            line: styles.body.text.leading * scale,
            width,
            vertical: styles.body.writing.vertical(),
        }
    }
    /// A number in the digits of the book.
    #[cfg(feature = "publication")]
    pub(crate) fn number(&self, styles: &Styles, n: usize) -> String {
        self.settings(self.digital.style(None), styles, &styles.locale, 0.).num(n)
    }
    fn empty(styles: &Styles, locale: &str) -> Self {
        Self {
            values: vec![],
            blocks: BTreeMap::new(),
            outside: vec![],
            solutions: vec![],
            digital: DigitalSettings::new(&styles.settings, locale),
        }
    }
    /// Read a chapter independently, with fresh counters and without font
    /// access. A book snapshot also carries counters across chapter boundaries.
    pub fn read(chapter: &ParsedChapter, styles: &Styles, locale: &str, cancel: &CancellationToken) -> Result<Self> {
        let mut result = Self::empty(styles, locale);
        result.append(chapter, styles, locale, cancel, &mut [0; 6], &mut BTreeMap::new())?;
        Ok(result)
    }
    fn append(
        &mut self,
        c: &ParsedChapter,
        styles: &Styles,
        locale: &str,
        cancel: &CancellationToken,
        heads: &mut [u32; 6],
        counters: &mut BTreeMap<String, i64>,
    ) -> Result<()> {
        let config = &*styles.settings;
        let locale = config["locale"].as_str().unwrap_or(locale);
        let page = &styles.page;
        let mut container = 0;
        let mut open_page = false;
        let mut ordinal = 0;
        let mut after = 0;
        let mut area = BASE - 1;
        let mut pending = Vec::new();
        let resets = self.digital.counters();
        let scale = 72. / page.dpi;
        let mut measure = None;
        for (i, b) in c.blocks().enumerate() {
            if i % 64 == 0 {
                cancel.check()?;
            }
            match &b.kind {
                BlockKind::Begin(name) => {
                    container += 1;
                    open_page |= &**name == "composedPage";
                }
                BlockKind::End(name) if &**name == "composedPage" => open_page = false,
                _ => (),
            }
            if i < after {
                continue;
            }
            if matches!(&b.kind, BlockKind::Begin(name) if matches!(&**name, "solution" | "hint")) {
                self.outside.push(BlockId { chapter: c.number, index: i });
            }
            let solved = matches!(&b.kind,BlockKind::Directive(name) if name.as_ref()=="solutions");
            let whole_book = solved && b.attrs.get("scope").is_some_and(|v| v == "book");
            if solved {
                self.solutions.push((BlockId { chapter: c.number, index: i }, whole_book));
            }
            if whole_book {
                // The list and its lines are two boxes, with no slot in them.
                pending.clear();
                area += 2;
            }
            if solved || matches!(b.kind, BlockKind::Heading(1)) && pending.iter().any(|p: &Deferred| p.on_heading) {
                flush(&mut self.values, &mut pending, &mut area);
            }
            if let BlockKind::Heading(n) = b.kind {
                crate::math::numbering::advance_heading(heads, n, b, &styles.settings);
                for (key, level) in &resets {
                    if n <= *level {
                        counters.remove(*key);
                    }
                }
            }
            if !matches!(&b.kind,BlockKind::Begin(name) if &**name=="exercise") {
                continue;
            }
            let style = self.digital.style(b.attrs.get("style"));
            let width = *measure
                .get_or_insert_with(|| page.frames(0, false).first().map_or(1., |r| page.writing.measure(*r) * scale));
            let mut settings = self.settings(style, styles, locale, width);
            settings.width = settings.measure();
            let n = &style["number"];
            let count = counters.entry(n["counter"].as_str().unwrap_or("exercise").to_owned()).or_default();
            *count = b.attrs.get("n").and_then(|s| s.parse().ok()).unwrap_or_else(|| count.saturating_add(1));
            let shown = settings.local(&crate::layout::number(*count, n["format"].as_str().unwrap_or("decimal")));
            let number = n["template"]
                .as_str()
                .unwrap_or("{n}")
                .replace("{n}", &shown)
                .replace("{h1}", &heads[0].to_string())
                .replace("{h2}", &heads[1].to_string());
            let anchor = b.attrs.get("id").filter(|s| !s.is_empty()).cloned();
            let label = n["label"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| words(locale)["exercise"]["exercise"].as_str())
                .unwrap_or("Exercise");
            let mut item = Exercise {
                start: BlockId { chapter: c.number, index: i },
                end: c.len(),
                id: container,
                ordinal,
                anchor_text: anchor.as_ref().map(|_| format!("{label} {number}")),
                style: style["id"].as_str().unwrap_or("exercise").into(),
                number,
                kind: Kind::Open,
                slots: vec![],
                key: String::new(),
                solution: vec![],
                hints: vec![],
                anchor,
                title: b.attrs.get("title").cloned(),
                mark: b.attrs.get("mark").cloned(),
                categories: vec![],
                grids: vec![],
                truth: self.digital.truth(style),
                legacy_areas: vec![],
                overlay: None,
                keys: vec![],
                issues: vec![],
            };
            let first = area;
            item.expand(c, b, &settings, &mut self.blocks, &mut area, cancel)?;
            let over_page = item.overlay.is_some();
            if over_page && !open_page {
                // Nothing shows it, so nothing can be answered.
                item.slots.clear();
                item.keys.clear();
                item.key.clear();
                item.overlay = Some(Default::default());
            }
            if let Some((list, name)) = config["exerciseStyles"].as_array().zip(b.attrs.get("style"))
                && !list.iter().any(|s| s["id"] == **name)
            {
                item.issues.push((item.start, Issue::UnknownStyle(name.clone())));
            }
            let setting = |prop: &str| {
                style["solutions"][prop].as_str().or_else(|| config["exercises"]["solutions"][prop].as_str())
            };
            let placement = setting("placement").unwrap_or("none");
            let deferred = Deferred {
                index: self.values.len(),
                on_heading: placement == "chapterEnd",
                first,
                last: area,
                full: setting("layout") != Some("compact"),
            };
            match placement {
                _ if over_page => (),
                "chapterEnd" | "directive" => pending.push(deferred),
                "after" | "inverted" => {
                    let shown = deferred.emit(&mut item, &mut area);
                    area += usize::from(shown);
                }
                _ => (),
            }
            after = item.end;
            ordinal += 1;
            self.values.push(item);
        }
        if pending.iter().any(|p| p.on_heading) {
            flush(&mut self.values, &mut pending, &mut area)
        }
        Ok(())
    }
}
// Keep box IDs stable for 1.x exercise payloads. Worked answers are
// separate from student response slots in the native model.
struct Deferred {
    index: usize,
    on_heading: bool,
    first: usize,
    last: usize,
    full: bool,
}
impl Deferred {
    fn emit(&self, e: &mut Exercise, area: &mut usize) -> bool {
        if e.key.is_empty() {
            for (i, s) in e.slots.iter().enumerate() {
                if let Some(b) = s.area {
                    e.legacy_areas.push((i, *area + (b - self.first)));
                }
            }
            *area += self.last - self.first;
        }
        let worked = if self.full { e.solution.len() } else { 0 };
        if e.key.is_empty() && worked == 0 {
            return false;
        }
        *area += 1 + usize::from(worked > usize::from(e.key.is_empty()));
        true
    }
}
fn flush(ex: &mut [Exercise], pending: &mut Vec<Deferred>, area: &mut usize) {
    if !pending.is_empty() {
        *area += 1;
        for p in pending.drain(..) {
            p.emit(&mut ex[p.index], area);
        }
    }
}
fn kind(name: &str) -> Option<Kind> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "choice" | "multiplechoice" | "mcq" | "quiz" | "test" => Kind::Choice,
        "truefalse" | "tf" | "true-false" => Kind::TrueFalse,
        "gaps" | "gap" | "cloze" | "blanks" | "fill" => Kind::Gaps,
        "mark" => Kind::Mark,
        "match" | "matching" | "pairs" => Kind::Match,
        "sort" | "sorting" | "classify" | "categories" => Kind::Sort,
        "order" | "ordering" | "sequence" => Kind::Order,
        "scramble" => Kind::Scramble,
        "open" | "free" | "essay" | "answer" => Kind::Open,
        "wordsearch" | "word-search" => Kind::WordSearch,
        "crossword" | "crossword-puzzle" => Kind::Crossword,
        "arithmetic" | "operations" | "column" | "vertical" => Kind::Arithmetic,
        _ => return None,
    })
}
pub(crate) fn pair(s: &str) -> Option<(&str, &str)> {
    let marks = ["->", "→", "⟶"].iter().filter_map(|sep| Some((s.find(sep)?, sep.len())));
    let (at, length) = marks.min()?;
    Some((s[..at].trim(), s[at + length..].trim()))
}
fn has_gap(b: &Block) -> bool {
    b.text.spans.iter().any(|s| matches!(&s.role,Inline::Object(k,_) if &**k=="gap"))
}
fn is_task(b: &Block) -> bool {
    matches!(b.kind, BlockKind::ListItem(ListKind::Task(_), ..))
}
fn is_list(b: &Block) -> bool {
    matches!(b.kind, BlockKind::ListItem(..))
}
pub(super) fn attr<'a>(b: &'a Block, k: &str) -> &'a str {
    b.attrs.get(k).map_or("", String::as_str)
}
pub(super) fn options(s: &str) -> (Vec<String>, Vec<usize>, bool) {
    let mut raw = vec![];
    let mut word = String::new();
    let mut depth = 0usize;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                word.push('|');
                continue;
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '|' if depth == 0 => {
                raw.push(word.trim().to_owned());
                word.clear();
                continue;
            }
            _ => (),
        }
        word.push(c);
    }
    raw.push(word.trim().to_owned());
    for v in &mut raw {
        if let Some((base, _)) = v.strip_prefix('{').and_then(|w| w.strip_suffix('}')).and_then(|w| w.split_once('|')) {
            *v = base.to_owned();
        }
    }
    let mut right = vec![];
    if raw.len() > 1 {
        for (n, v) in raw.iter_mut().enumerate() {
            if let Some(inner) = v.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
                right.push(n + 1);
                *v = inner.trim().into();
            }
        }
    }
    let choice = !right.is_empty();
    if !choice {
        right.extend(1..=raw.len());
    }
    (raw, right, choice)
}
pub(super) fn gap_text(values: &[String], first: usize, choice: bool, show: bool) -> String {
    if show {
        values[first - 1].clone()
    } else if choice {
        format!("({})", values.join(" / "))
    } else {
        "________".into()
    }
}
pub(crate) fn visible_text(b: &Block) -> String {
    b.text
        .runs()
        .map(|(s, text)| match &s.role {
            Inline::Object(k, inner) if &**k == "gap" => options(inner).0.into_iter().next().unwrap_or_default(),
            // Its source stands for a formula where only text can be.
            Inline::Math(tex) if text == "\u{fffc}" => tex.to_string(),
            // A chip says its words, and a drawing says none.
            Inline::Object(k, label) if &**k == "chip" => crate::markup::inline_affix(label).value.to_string(),
            Inline::Object(k, _) if matches!(&**k, "swatch" | "icon") => String::new(),
            _ => text.to_owned(),
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

impl Exercise {
    fn expand(
        &mut self,
        c: &ParsedChapter,
        start: &Block,
        s: &Settings<'_>,
        over: &mut Overrides,
        area: &mut usize,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let mut layer = 0;
        let mut internal = None;
        // The level of an exercise inside this one, set as part of it.
        let mut nested = None;
        // Where the fence of a container parts the body.
        let mut breaks = vec![];
        let mut body = vec![];
        let mut lead = vec![];
        let mut leading = true;
        let mut bank = start.attrs.contains_key("bank") && attr(start, "bank") != "false";
        let mut paragraph_groups = 0;
        let mut text = false;
        let mut has_tasks = false;
        let mut pairs = false;
        let mut gaps = false;
        for index in self.start.index + 1..c.len() {
            if index % 32 == 0 {
                cancel.check()?;
            }
            let b = c.block(index).unwrap();
            let id = BlockId { index, ..self.start };
            match &b.kind {
                BlockKind::Begin(n) => {
                    text = false;
                    leading = false;
                    layer += 1;
                    if internal.is_some() {
                        continue;
                    }
                    if nested.is_none() && matches!(n.as_ref(), "hint" | "solution") {
                        internal = Some((layer, n.as_ref() == "solution"));
                    } else if nested.is_none() && n.as_ref() == "exercise" {
                        nested = Some(layer);
                        self.issues.push((id, Issue::Nested));
                    } else {
                        breaks.push(body.len());
                    }
                    continue;
                }
                BlockKind::End(_) => {
                    if layer == 0 {
                        self.end = index + 1;
                        break;
                    }
                    if internal.is_some_and(|(level, _)| level == layer) {
                        internal = None;
                    } else if nested == Some(layer) {
                        nested = None;
                    } else if internal.is_none() {
                        breaks.push(body.len());
                    }
                    layer -= 1;
                    continue;
                }
                BlockKind::Directive(n) if n.as_ref() == "bank" && nested.is_none() => {
                    over.entry(id).or_default().hidden = true;
                    bank = true;
                    text = false;
                    leading = false;
                    continue;
                }
                _ => (),
            }
            if let Some((_, solution)) = internal {
                let target = if solution { &mut self.solution } else { &mut self.hints };
                let value = visible_text(b);
                if !value.is_empty() {
                    target.push(value);
                }
                over.entry(id).or_default().hidden = !s.teacher || !solution;
                continue;
            }
            let gap = has_gap(b);
            if leading && b.kind == BlockKind::Paragraph && !gap {
                lead.push((id, b));
                continue;
            }
            leading = false;
            let paragraph = layer == 0 && b.kind == BlockKind::Paragraph;
            if paragraph && !text {
                paragraph_groups += 1;
            }
            text = paragraph;
            gaps |= gap;
            has_tasks |= is_task(b);
            pairs |= is_list(b) && pair(&b.text.value).is_some();
            body.push((id, b));
        }
        if let Some(name) = start.attrs.get("type").filter(|name| kind(name).is_none()) {
            self.issues.push((self.start, Issue::UnknownType(name.clone())));
        }
        self.kind = kind(attr(start, "type")).unwrap_or(if has_tasks {
            Kind::Choice
        } else if pairs {
            Kind::Match
        } else if gaps {
            Kind::Gaps
        } else {
            Kind::Open
        });
        if self.kind == Kind::Open && lead.len() > 1 {
            let mut rest = lead.split_off(1);
            breaks.iter_mut().for_each(|at| *at += rest.len());
            paragraph_groups += 1;
            rest.append(&mut body);
            body = rest;
        }
        if let Some(&(id, _)) = lead.first().or_else(|| body.first()) {
            let style = &s.style["number"];
            let mut prefix = String::new();
            if style["show"] != false {
                if style["label"] == true {
                    prefix.push_str(words(s.locale)["exercise"]["exercise"].as_str().unwrap_or("Exercise"));
                    prefix.push(' ');
                } else if let Some(v) = style["label"].as_str().filter(|v| !v.is_empty()) {
                    prefix.push_str(v);
                    prefix.push(' ');
                }
                prefix.push_str(&self.number);
                prefix.push_str(
                    style["suffix"].as_str().unwrap_or(if style["shape"].as_str().is_none_or(|v| v == "none") {
                        "."
                    } else {
                        ""
                    }),
                );
                prefix.push(' ');
            }
            if let Some(title) = &self.title {
                prefix.push_str(title);
                prefix.push(' ');
            }
            over.entry(id).or_default().prefix = prefix;
        }
        let lists: Vec<_> = body.iter().copied().filter(|(_, b)| is_list(b)).collect();
        for &(id, b) in &lists {
            if !self.reads(b, s)? {
                self.issues.push((id, Issue::UnreadItem(b.text.value.clone())));
            }
        }
        let before = *area;
        let mut keys = vec![];
        let example = start.attrs.contains_key("example") && attr(start, "example") != "false";
        if !lead.is_empty() || self.title.is_some() || s.style["number"]["show"] != false {
            *area += 1;
        }
        match self.kind {
            Kind::Choice if has_tasks => {
                self.choices(&body, &breaks, start, s, over, &mut keys);
                *area += self.slots.len() + lists.iter().filter(|(_, b)| !is_task(b)).count();
            }
            Kind::TrueFalse => {
                self.binary(&lists, s, over, &mut keys);
                *area += usize::from(!lists.is_empty())
            }
            Kind::Gaps | Kind::Choice | Kind::Mark => self.blanks(&body, example, s, over, &mut keys),
            Kind::Open | Kind::Sort | Kind::Scramble => {
                *area += paragraph_groups;
                keys = self.areas(&lists, &body, start, s, over, area);
            }
            Kind::Order => {
                self.sequence(&lists, start, s, over, &mut keys);
                *area += usize::from(!lists.is_empty());
            }
            Kind::Match | Kind::WordSearch | Kind::Crossword | Kind::Arithmetic => {
                *area += 1;
                grid::make(self, &lists, start, s, over, *area, cancel)?;
                if let Some((id, _)) = lists.first()
                    && !self.grids.is_empty()
                {
                    over.entry(*id).or_default().grid = Some(0);
                    if matches!(self.kind, Kind::Match | Kind::Arithmetic) {
                        for &(id, _) in &lists {
                            over.entry(id).or_default().hidden = true;
                        }
                    }
                }
                keys = std::mem::take(&mut self.key).split('\n').filter(|v| !v.is_empty()).map(str::to_owned).collect();
            }
        }
        if !matches!(self.kind, Kind::Open | Kind::Sort | Kind::Scramble) {
            *area += paragraph_groups;
        }
        if self.kind == Kind::Crossword || self.kind == Kind::WordSearch && !start.attrs.contains_key("hidden") {
            *area += 1;
        }
        if self.kind == Kind::Sort || bank && gaps {
            *area += 2;
        }
        let arabic = self.kind == Kind::Order && s.lang() == "ar";
        self.key = keys.join(if arabic { "؛ " } else { " · " });
        self.keys = keys;
        let read = |b: &Block| self.reads(b, s);
        let unanswered = match self.kind {
            Kind::Choice if has_tasks => self.slots.iter().any(|s| s.correct.is_empty()),
            Kind::Choice | Kind::Gaps | Kind::Mark => !gaps,
            Kind::TrueFalse => !has_tasks,
            Kind::Match => !lists.iter().any(|(_, b)| pair(&b.text.value).is_some_and(|(a, _)| !a.is_empty())),
            Kind::Order => self.slots.len() < 2,
            Kind::Scramble => lists.is_empty(),
            Kind::Sort | Kind::WordSearch | Kind::Crossword | Kind::Arithmetic => {
                let mut any = false;
                for (_, b) in &lists {
                    any |= read(b)?;
                }
                !any
            }
            Kind::Open => false,
        };
        if unanswered {
            self.issues.push((self.start, Issue::NoAnswer));
        }
        if super::overlay::asked(&start.attrs) {
            *area = before;
            self.lay_over(start, &body, over, area);
        }
        Ok(())
    }
}

impl Exercise {
    /// Whether this kind of exercise finds what it needs in an item. The
    /// words of a gap are its answer, not a part of the item.
    pub(super) fn reads(&self, item: &Block, s: &Settings<'_>) -> Result<bool> {
        let text = &*item.text.value;
        Ok(match self.kind {
            Kind::Match => pair(text).is_some(),
            Kind::Sort => text.contains([':', '：']),
            Kind::WordSearch | Kind::Crossword => {
                let word = text.split([':', '：']).next().unwrap_or_default();
                word.chars().any(|c| !c.is_whitespace() && !matches!(c, '-' | '‐'))
            }
            Kind::Arithmetic => grid::operation(text, s)?,
            _ => true,
        })
    }
    fn choices(
        &mut self,
        body: &Body<'_>,
        breaks: &[usize],
        start: &Block,
        s: &Settings<'_>,
        over: &mut Overrides,
        keys: &mut Vec<String>,
    ) {
        let mut questions: Vec<Vec<_>> = vec![];
        let mut depth = None;
        for (i, &(id, b)) in body.iter().enumerate() {
            if breaks.contains(&i) {
                depth = None;
            }
            if let BlockKind::ListItem(kind, level, _) = b.kind {
                if let ListKind::Task(done) = kind {
                    if depth != Some(level) {
                        questions.push(vec![]);
                        depth = Some(level);
                    }
                    questions.last_mut().unwrap().push((id, b, done));
                } else if depth.is_some_and(|d| level < d) {
                    depth = None;
                }
            } else {
                depth = None;
            }
        }
        let select = attr(start, "select").trim().to_lowercase();
        let shuffled = s.style["options"]["shuffle"] == true;
        for (i, q) in questions.iter().enumerate() {
            let mut slot = Slot::new(SlotKind::Choice, format!("q{}", i + 1));
            slot.options = q.len();
            let order = if shuffled {
                Random::new(s.seed, self.ordinal, "q", Some(i)).order(q.len(), false)
            } else {
                (0..q.len()).collect()
            };
            let mut answers = vec![];
            for (position, &k) in order.iter().enumerate() {
                let id = q[position].0;
                let (_, b, correct) = q[k];
                let label = s.label(position, false);
                let name = format!("{}o{}", slot.key, position + 1);
                slot.place(id, None, name, label.clone());
                let text = visible_text(b);
                let change = over.entry(id).or_default();
                if shuffled {
                    change.replacement = Some(text.clone());
                }
                change.marker = Some(if s.teacher && correct {
                    format!("✓ {label}")
                } else if label.is_empty() {
                    "☐".into()
                } else {
                    label
                });
                if correct {
                    slot.correct.push(position + 1);
                    let bare = s.label(position, true);
                    answers.push(if bare.is_empty() { text } else { bare });
                }
            }
            slot.multiple = match select.as_str() {
                "many" | "multiple" => true,
                "one" | "single" => false,
                _ => slot.correct.len() > 1,
            };
            let key = if questions.len() == 1 && slot.correct.len() == 1 && s.style["options"]["labels"] != "none" {
                let pos = slot.correct[0] - 1;
                format!("{} {}", s.label(pos, false), visible_text(q[order[pos]].1))
            } else {
                let label = if questions.len() > 1 { format!("{} ", s.num(i + 1)) } else { String::new() };
                format!("{label}{}", answers.join(", "))
            };
            keys.push(key);
            self.slots.push(slot);
        }
    }
    fn binary(&mut self, lists: &Body<'_>, s: &Settings<'_>, over: &mut Overrides, keys: &mut Vec<String>) {
        for (i, &(id, b)) in lists.iter().filter(|(_, b)| is_task(b)).enumerate() {
            let right = usize::from(!matches!(b.kind, BlockKind::ListItem(ListKind::Task(true), ..)));
            let mut slot = Slot::new(SlotKind::TrueFalse, format!("tf{}", i + 1));
            slot.correct.push(right + 1);
            for (k, name) in ["t", "f"].iter().enumerate() {
                slot.place(id, None, format!("{}{name}", slot.key), self.truth[k].clone());
            }
            let marker = if s.teacher {
                self.truth[right].clone()
            } else {
                format!("{} ☐  {} ☐", self.truth[0], self.truth[1])
            };
            over.entry(id).or_default().marker = Some(marker);
            self.slots.push(slot);
            keys.push(format!("{} {}", s.num(i + 1), self.truth[right]));
        }
    }
    fn blanks(
        &mut self,
        body: &Body<'_>,
        example: bool,
        s: &Settings<'_>,
        over: &mut Overrides,
        keys: &mut Vec<String>,
    ) {
        let mut n = 0;
        let mut answers = vec![];
        for &(id, b) in body {
            let mut marks = vec![];
            for (span, (run, text)) in b.text.runs().enumerate() {
                if let Inline::Object(k, inner) = &run.role
                    && &**k == "gap"
                {
                    n += 1;
                    let (values, right, choice) = options(inner);
                    answers.push(values[right[0] - 1].clone());
                    let show = self.kind == Kind::Mark || s.teacher || (example && n == 1);
                    let label = gap_text(&values, right[0], choice, show);
                    over.entry(id).or_default().changes.insert(span, label.clone());
                    if self.kind == Kind::Mark {
                        marks.push((span, label, true));
                        continue;
                    }
                    if !choice && example && n == 1 && !s.teacher {
                        continue;
                    }
                    let mut slot = Slot::new(if choice { SlotKind::Choice } else { SlotKind::Gap }, format!("g{n}"));
                    if choice {
                        slot.correct = right;
                        slot.options = values.len();
                        for (j, v) in values.into_iter().enumerate() {
                            slot.place(id, Some(span), format!("{}o{}", slot.key, j + 1), v);
                        }
                    } else {
                        slot.accept = values;
                        slot.place(id, Some(span), slot.key.clone(), label);
                    }
                    self.slots.push(slot);
                } else if self.kind == Kind::Mark && matches!(run.role, Inline::Text | Inline::Mark(_)) {
                    marks.extend(text.unicode_words().map(|w| (span, w.into(), false)));
                }
            }
            for (span, value, correct) in marks {
                let mut slot = Slot::new(SlotKind::Mark, format!("w{}", self.slots.len() + 1));
                if correct {
                    slot.correct.push(1);
                }
                slot.place(id, Some(span), slot.key.clone(), value);
                self.slots.push(slot);
            }
        }
        for (i, a) in answers.iter().enumerate().filter(|(_, v)| !v.is_empty()) {
            keys.push(if answers.len() > 1 { format!("{} {a}", s.num(i + 1)) } else { a.clone() });
        }
    }
    fn sequence(
        &mut self,
        lists: &Body<'_>,
        start: &Block,
        s: &Settings<'_>,
        over: &mut Overrides,
        keys: &mut Vec<String>,
    ) {
        let depth = |b: &Block| if let BlockKind::ListItem(_, n, _) = b.kind { n } else { u8::MAX };
        let top = lists.iter().map(|(_, b)| depth(b)).min();
        let items: Vec<_> = lists.iter().filter(|(_, b)| Some(depth(b)) == top).collect();
        let order = if attr(start, "shuffle") == "false" {
            (0..items.len()).collect()
        } else {
            Random::new(s.seed, self.ordinal, "order", None).order(items.len(), true)
        };
        for (i, k) in order.into_iter().enumerate() {
            let id = items[i].0;
            let mut slot = Slot::new(SlotKind::Rank, format!("o{}", i + 1));
            let rank = s.num(k + 1);
            slot.accept.push((k + 1).to_string());
            if rank != slot.accept[0] {
                slot.accept.push(rank.clone());
            }
            let blank = if s.teacher { rank.clone() } else { "___".into() };
            slot.place(id, None, slot.key.clone(), blank.clone());
            let change = over.entry(id).or_default();
            change.marker = Some(blank);
            change.replacement = Some(visible_text(items[k].1));
            self.slots.push(slot);
            keys.push(rank);
        }
    }
    fn areas(
        &mut self,
        lists: &Body<'_>,
        body: &Body<'_>,
        start: &Block,
        s: &Settings<'_>,
        over: &mut Overrides,
        area: &mut usize,
    ) -> Vec<String> {
        let mut keys = vec![];
        let mut bank = vec![];
        let sort = self.kind == Kind::Sort;
        let open = self.kind == Kind::Open;
        let bare = open && attr(start, "area") == "none";
        let area_kind = match attr(start, "area") {
            "" if start.attrs.contains_key("cells") && s.style["area"]["kind"] != "tianzige" => "grid",
            "" => s.style["area"]["kind"].as_str().unwrap_or("lines"),
            other => other,
        };
        let spacing = s.pt(
            &s.style["area"]["spacing"],
            s.line * if !sort && matches!(area_kind, "tianzige" | "grid") { 1.2 } else { 1.35 },
        );
        let count = if open { lists.len().max(1) } else { lists.len() };
        if sort {
            *area += 1;
        }
        for i in 0..count {
            let id = lists
                .get(i)
                .or_else(|| body.last())
                .map_or(BlockId { index: (self.start.index + 1).min(self.end - 1), ..self.start }, |e| e.0);
            let name = if open {
                "t"
            } else if sort {
                "c"
            } else {
                "sc"
            };
            let mut slot = Slot::new(SlotKind::Text, format!("{name}{}", i + 1));
            slot.bare = bare;
            slot.line_pt = Some(spacing);
            slot.paper = super::Paper::parse(if sort { "lines" } else { area_kind });
            slot.rows = if open {
                super::print::leading_number(attr(start, "lines"))
                    .map(|n| n.trunc() as u64)
                    .filter(|n| *n > 0)
                    .or_else(|| s.style["area"]["lines"].as_u64())
                    .unwrap_or(3)
                    .clamp(1, 1000) as usize
            } else {
                1
            };
            if open {
                if let Some(answer) = self.solution.get(i) {
                    slot.accept.push(answer.clone());
                }
            } else {
                *area += 1;
                let value = visible_text(lists[i].1);
                let read = lists[i].1.text.value.contains([':', '：']);
                let change = over.entry(id).or_default();
                if sort {
                    if !read {
                        continue;
                    }
                    let Some((name, items)) = value.split_once([':', '：']) else {
                        continue;
                    };
                    let name = name.trim().to_owned();
                    let words: Vec<_> = items
                        .split([',', ';', '、', '，', '；', '،', '؛'])
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(str::to_owned)
                        .collect();
                    bank.extend(words.iter().map(|w| (name.clone(), w.clone(), id)));
                    keys.push(format!("{name}: {}", words.join(", ")));
                    self.categories.push(name.clone());
                    change.replacement = Some(if s.teacher { value } else { format!("{name}: ___________") });
                    slot.accept = words;
                } else {
                    let parts: Vec<_> = if value.contains('/') {
                        value.split('/').map(str::trim).filter(|s| !s.is_empty()).collect()
                    } else {
                        value.split_whitespace().collect()
                    };
                    let order = Random::new(s.seed, self.ordinal, "scramble", Some(i)).order(parts.len(), true);
                    let sentence = parts.join(" ");
                    change.replacement = Some(if s.teacher {
                        sentence.clone()
                    } else {
                        order.iter().map(|&j| parts[j]).collect::<Vec<_>>().join(" / ")
                    });
                    keys.push(format!("{} {sentence}", s.num(i + 1)));
                    slot.accept.extend(Some(sentence).filter(|s| !s.is_empty()));
                }
            }
            *area += 1;
            slot.area = Some(*area);
            over.entry(id).or_default().answer = Some(self.slots.len());
            slot.place(id, None, slot.key.clone(), String::new());
            self.slots.push(slot);
        }
        if sort {
            let rows = self.slots.iter().map(|s| s.accept.len()).max().unwrap_or(1).max(1);
            for slot in &mut self.slots {
                slot.rows = rows;
            }
            let order = match s.style["bank"]["order"].as_str() {
                Some("written") => (0..bank.len()).collect(),
                Some("alpha") => alphabetical(&bank.iter().map(|b| b.1.as_str()).collect::<Vec<_>>(), s.locale),
                _ => Random::new(s.seed, self.ordinal, "bank", None).order(bank.len(), true),
            };
            let mut labels = vec![];
            for (i, k) in order.into_iter().enumerate() {
                let (name, label, id) = &bank[k];
                let mut slot = Slot::new(SlotKind::Category, format!("s{}", i + 1));
                slot.accept.push(name.clone());
                slot.place(*id, None, slot.key.clone(), label.clone());
                labels.push(label.as_str());
                self.slots.push(slot);
            }
            if let Some((id, _)) = lists.first() {
                over.entry(*id).or_default().prefix.push_str(&format!("{}  ", labels.join(" ")));
            }
        }
        keys
    }
}
