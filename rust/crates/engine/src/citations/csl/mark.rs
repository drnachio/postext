//! What a text says of itself, kept in it until the reference is whole:
//! quotation marks, emphasis and words that keep their letters. The signs
//! are Unicode noncharacters, which mean nothing in a text and are taken out
//! of the input, so that a change of case or a full stop sees one string
//! whatever stands around it.
use super::{Cluster, Formatting, Processor, Rich, Run, Vertical};
use serde_json::Value;
use std::borrow::Cow;

/// In an abbreviation whose stop keeps an ordinary space after it.
pub(super) const UNBOUND: char = '\u{fdd0}';
/// The quotation marks of the locale around other words, and inside them.
pub(super) const OPEN: char = '\u{fdd1}';
pub(super) const INNER: char = '\u{fdd2}';
/// The end of a quotation of the text. The second one takes a full stop in.
const CLOSE: char = '\u{fdd3}';
const CLOSE_IN: char = '\u{fdd4}';
/// The end of one that the style sets.
const SHUT: char = '\u{fdd5}';
const SHUT_IN: char = '\u{fdd6}';
/// Letters that keep their case.
pub(super) const KEEP: char = '\u{fdd7}';
pub(super) const KEEP_END: char = '\u{fdd8}';
/// The end of what the style sets in italics or bold.
pub(super) const EDGE: char = '\u{fdd9}';
/// The end of a quotation of the style, seen from outside the group it ends.
const LOOSE: char = '\u{fdda}';
const LOOSE_IN: char = '\u{fddb}';
/// Before a sign that the style sets as a text: it does not meet another.
pub(super) const SOLID: char = '\u{fddc}';
/// After the suffix of a text in italics or bold: the sign before the text
/// that follows does not meet it.
pub(super) const SEALED: char = '\u{fddd}';
/// A no-break space of the language that is kept in a list.
pub(super) const BOUND: char = '\u{fdde}';
pub(super) const TIED: &str = "\u{fdde}";
/// Before a bracket of the style or of the author, not of a field.
const BRACKET: char = '\u{fddf}';
/// The first of the tags. Each one is followed by the sign that ends it.
const TAGS: u32 = 0xfde0;
#[rustfmt::skip]
const WRITTEN: [(&str, &str); 8] = [
    ("<i>", "</i>"), ("<b>", "</b>"), ("<u>", "</u>"), ("<sc>", "</sc>"), ("<sup>", "</sup>"), ("<sub>", "</sub>"),
    ("<span style=\"font-variant:small-caps;\">", "</span>"), ("<span style=\"font-variant: small-caps;\">", "</span>"),
];
const PLAIN: &str = "<span class=\"nocase\">";
/// Words without the italics, the bold or the capitals of the style.
const BARE: &str = "<span class=\"nodecor\">";

pub(super) fn is(c: char) -> bool {
    matches!(c, '\u{fdd0}'..='\u{fdef}')
}
fn sign(n: u32) -> char {
    char::from_u32(TAGS + n).unwrap_or(EDGE)
}
/// One more level of letters that keep their case, or one less. Those that
/// a title sets in small capitals keep it too.
pub(super) fn keeps(c: char) -> Option<bool> {
    match c {
        KEEP | '\u{fde6}' => Some(true),
        KEEP_END | '\u{fde7}' => Some(false),
        _ => None,
    }
}
/// Whether a sign ends a quotation.
fn shuts(c: char) -> bool {
    matches!(c, CLOSE | CLOSE_IN | SHUT | SHUT_IN | LOOSE | LOOSE_IN)
}
/// An affix. In notes its brackets know when they are inside others.
pub(super) fn affix<'a>(p: &Processor, s: &'a str) -> Cow<'a, str> {
    if !p.is_note() || !s.contains(['(', ')']) {
        return s.into();
    }
    let mut out = String::with_capacity(s.len() + 6);
    for c in s.chars() {
        if matches!(c, '(' | ')') {
            out.push(BRACKET);
        }
        out.push(c);
    }
    out.into()
}
/// The text without its signs.
pub(super) fn stripped(s: &str) -> Cow<'_, str> {
    if s.contains(is) { s.chars().filter(|c| !is(*c)).collect::<String>().into() } else { s.into() }
}

/// The works without these signs, if any of them has one.
pub(super) fn plain_items(items: &[Value]) -> Cow<'_, [Value]> {
    fn has(v: &Value) -> bool {
        match v {
            Value::String(text) => text.contains(is),
            Value::Array(all) => all.iter().any(has),
            Value::Object(fields) => fields.values().any(has),
            _ => false,
        }
    }
    fn clean(v: &mut Value) {
        match v {
            Value::String(text) => text.retain(|c| !is(c)),
            Value::Array(all) => all.iter_mut().for_each(clean),
            Value::Object(fields) => fields.iter_mut().filter(|(key, _)| *key != "id").for_each(|(_, v)| clean(v)),
            _ => (),
        }
    }
    let mut out = Cow::Borrowed(items);
    if items.iter().any(has) {
        out.to_mut().iter_mut().for_each(clean);
    }
    out
}
/// The citations without them.
pub(super) fn plain_clusters(clusters: &[Cluster]) -> Cow<'_, [Cluster]> {
    let mut out = Cow::Borrowed(clusters);
    if clusters.iter().flat_map(|c| &c.items).any(|v| [&v.locator, &v.prefix, &v.suffix].iter().any(|s| s.contains(is)))
    {
        for cite in out.to_mut().iter_mut().flat_map(|c| &mut c.items) {
            for text in [&mut cite.locator, &mut cite.prefix, &mut cite.suffix] {
                text.retain(|c| !is(c));
            }
        }
    }
    out
}

/// A part of a text that opens and is still waiting for its end.
struct Waiting {
    /// The tag, or the kind of quotation mark.
    kind: u32,
    at: usize,
    /// What it says if nothing ends it.
    source: &'static str,
}

/// The space that French sets before a sign, on the line of its word.
fn french(s: &str) -> Cow<'_, str> {
    if ![" :", " ;", " ?", " !", " »", "« "].iter().any(|sign| s.contains(sign)) {
        return s.into();
    }
    let mut out = String::with_capacity(s.len() + 2);
    let mut all = s.chars().peekable();
    let mut last = None;
    while let Some(c) = all.next() {
        let narrow = c == ' ' && (last == Some('«') || all.peek().is_some_and(|c| ":;?!»".contains(*c)));
        out.push(if narrow { '\u{202f}' } else { c });
        last = Some(c);
    }
    out.into()
}
/// Read the emphasis and the quotation marks of a field.
pub(super) fn read(p: &Processor, raw: &str) -> String {
    let raw = &*french(raw);
    // A reference has the marks of the document, whatever the layout's are.
    let [open, close, inner, inner_close] = std::array::from_fn(|i| p.read[i].as_str());
    let marked = |q: &str| !q.is_empty() && raw.contains(q);
    if !raw.contains(['<', '"', '\'']) && !marked(open) && !marked(inner) {
        return raw.into();
    }
    // What stands at each place of the text: a piece of it or a sign.
    let mut out = Vec::<(char, &str)>::new();
    let mut waiting = Vec::<Waiting>::new();
    let end = if p.option("punctuation-in-quote") { CLOSE_IN } else { CLOSE };
    let mut start = 0;
    let mut at = 0;
    // The character before, none at the start of a tag.
    let mut last = None;
    while let Some(c) = raw[at..].chars().next() {
        let tail = &raw[at..];
        let next = |len: usize| raw[at + len..].chars().next();
        let mut hit: Option<(usize, u32, bool, &'static str)> = None;
        if c == '<' {
            if tail.starts_with(PLAIN) {
                hit = Some((PLAIN.len(), 90, true, PLAIN));
            } else if tail.starts_with(BARE) {
                hit = Some((BARE.len(), 91, true, BARE));
            } else if let Some((n, tag)) = (0..).zip(WRITTEN).find(|(_, tag)| tail.starts_with(tag.0)) {
                hit = Some((tag.0.len(), n, true, tag.0));
            } else if tail.starts_with("</span>") {
                let kind = waiting.iter().rev().map(|w| w.kind).find(|k| matches!(k, 6 | 7 | 90 | 91));
                hit = kind.map(|kind| ("</span>".len(), kind, false, ""));
            } else if let Some((n, tag)) = (0..).zip(WRITTEN).find(|(_, tag)| tail.starts_with(tag.1)) {
                hit = Some((tag.1.len(), n, false, ""));
            }
        } else if matches!(c, '"' | '\'') {
            let kind = if c == '"' { 100 } else { 101 };
            let opens =
                last.is_none_or(|c: char| c.is_whitespace() || c == '(') && next(1).is_some_and(|c| !c.is_whitespace());
            let ends =
                !last.is_some_and(char::is_whitespace) && (c == '"' || !next(1).is_some_and(char::is_alphanumeric));
            if opens {
                hit = Some((1, kind, true, if c == '"' { "\"" } else { "'" }));
            } else if ends {
                hit = Some((1, kind, false, ""));
            }
        } else if !close.is_empty() && open != close {
            for (kind, a, b) in [(102, open, close), (103, inner, inner_close)] {
                if tail.starts_with(a) && !a.is_empty() {
                    hit = Some((a.len(), kind, true, "own"));
                } else if tail.starts_with(b)
                    && !b.is_empty()
                    && !(b == "’" && next(3).is_some_and(char::is_alphanumeric))
                {
                    hit = Some((b.len(), kind, false, ""));
                }
                if hit.is_some() {
                    break;
                }
            }
        }
        let known = |kind: u32| waiting.iter().rposition(|w| w.kind == kind);
        if let Some((len, kind, true, source)) = hit {
            out.push(('\0', &raw[start..at]));
            waiting.push(Waiting { kind, at: out.len(), source });
            // The words themselves, until its end is found.
            out.push(('\0', &raw[at..at + len]));
            last = if kind < 100 { last.filter(|c| c.is_alphanumeric()) } else { None };
            at += len;
            start = at;
        } else if let Some((len, kind, _, _)) = hit
            && let Some(depth) = known(kind)
        {
            out.push(('\0', &raw[start..at]));
            let begin = &waiting[depth];
            let (a, b) = match kind {
                90 => (KEEP, KEEP_END),
                91 => (sign(12), sign(13)),
                103 => (INNER, end),
                100.. => (OPEN, end),
                _ => {
                    let n = if kind > 5 { 3 } else { kind };
                    (sign(2 * n), sign(2 * n + 1))
                }
            };
            debug_assert!(!begin.source.is_empty());
            out[begin.at].0 = a;
            out.push((b, ""));
            waiting.truncate(depth);
            last = Some('x');
            at += len;
            start = at;
        } else {
            at += c.len_utf8();
            last = Some(c);
        }
    }
    out.push(('\0', &raw[start..]));
    let mut text = String::with_capacity(raw.len() + 8);
    for (mark, words) in out {
        if mark != '\0' {
            text.push(mark);
        } else if words.contains('\'') {
            text += &words.replace('\'', "’");
        } else {
            text += words;
        }
    }
    text
}

/// What a point does after a character: nothing, or it takes its place.
#[derive(PartialEq)]
enum Meeting {
    Both,
    First,
    Second,
}
fn meet(x: char, y: char) -> Meeting {
    match (x, y) {
        _ if x == y => Meeting::First,
        ('!' | '?' | ':' | ';', '.') | ('。' | '！' | '？', '.') => Meeting::First,
        (';' | '!' | '?', ':') => Meeting::First,
        (';' | ':', '!' | '?') => Meeting::Second,
        _ => Meeting::Both,
    }
}

impl Rich {
    /// Put a mark of the style after what is written, as its delimiters
    /// and suffixes are: one full stop is enough, wherever it stands.
    pub(super) fn literal(&mut self, s: &str) {
        let Some(c) = s.chars().next() else {
            return;
        };
        let rest = &s[c.len_utf8()..];
        if !matches!(c, '.' | ',' | ';' | ':' | '!' | '?') || self.0.is_empty() {
            self.join(Self::text(s));
            return;
        }
        // Look through the signs at the end.
        let mut place = None;
        let mut closed = None;
        let mut edge = false;
        'runs: for (i, run) in self.0.iter().enumerate().rev() {
            for (at, x) in run.text.char_indices().rev() {
                if shuts(x) {
                    closed = Some(x);
                    place = Some((i, at));
                } else if x == EDGE {
                    edge = true;
                } else if !is(x) {
                    self.point((i, at + x.len_utf8(), x), (c, rest), closed.zip(place), edge);
                    return;
                }
            }
            if i == 0 {
                break 'runs;
            }
        }
        self.join(Self::text(s));
    }
    fn point(
        &mut self,
        (run, at, x): (usize, usize, char),
        (y, rest): (char, &str),
        closed: Option<(char, (usize, usize))>,
        edge: bool,
    ) {
        let meeting = meet(x, y);
        // Inside a quotation it goes after any emphasis that ends there.
        let place = closed.map_or((run, at), |(_, place)| place);
        let closed = closed.map(|(sign, _)| sign);
        let text = &mut self.0[run].text;
        match closed {
            Some(CLOSE_IN | SHUT_IN | LOOSE_IN) if matches!(y, '.' | ',' | '!' | '?') => {
                match meeting {
                    Meeting::Both => self.0[place.0].text.insert(place.1, y),
                    Meeting::First => (),
                    Meeting::Second => text.replace_range(at - x.len_utf8()..at, y.encode_utf8(&mut [0; 4])),
                }
                self.join(Self::text(rest));
            }
            // A quotation of the style leaves its pauses outside.
            Some(SHUT | LOOSE) if matches!(x, ',' | ';' | ':') => {
                text.truncate_at(at, x);
                let mut out = String::new();
                if meeting != Meeting::Second {
                    out.push(x);
                }
                if meeting != Meeting::First {
                    out.push(y);
                }
                self.join(Self::text(out + rest));
            }
            _ => {
                let once = match closed {
                    Some(CLOSE | CLOSE_IN | LOOSE | LOOSE_IN) => meeting == Meeting::First,
                    Some(_) => x == y,
                    None if edge => x == y,
                    None if meeting == Meeting::Second => {
                        text.truncate_at(at, x);
                        false
                    }
                    None => meeting == Meeting::First,
                };
                if !once {
                    self.join(Self::text(y.to_string()));
                }
                self.join(Self::text(rest));
            }
        }
    }
    /// Close a group: the marks around it meet the last character, whoever
    /// set that in italics or in quotation marks.
    pub(super) fn loosen(&mut self) {
        for run in self.0.iter_mut().rev() {
            let end = run.text.trim_end_matches(is).len();
            if run.text[end..].contains([EDGE, SEALED, SHUT, SHUT_IN]) {
                let tail = run.text.split_off(end);
                run.text.extend(tail.chars().filter(|c| !matches!(*c, EDGE | SEALED)).map(|c| match c {
                    SHUT => LOOSE,
                    SHUT_IN => LOOSE_IN,
                    _ => c,
                }));
            }
            if end > 0 {
                break;
            }
        }
    }
    /// The affixes that an author writes, with the marks of the language.
    pub(super) fn quoted(mut self, p: &Processor) -> Self {
        self.map(|t| affix(p, &read(p, t)).into_owned());
        self
    }
    /// Close the text in the quotation marks of the style.
    pub(super) fn quote(&mut self, p: &Processor) {
        if self.is_empty() || p.quotes()[0].is_empty() {
            return;
        }
        let end = if p.option("punctuation-in-quote") { SHUT_IN } else { SHUT };
        if let Some(first) = self.0.first_mut() {
            first.text.insert(0, OPEN);
        }
        if let Some(last) = self.0.last_mut() {
            last.text.push(end);
        }
    }
    /// Whether a quotation ends here.
    pub(super) fn closes(&self) -> bool {
        self.0.iter().rev().flat_map(|run| run.text.chars().rev()).take_while(|c| is(*c)).any(shuts)
    }
    /// Take away the form that the style gives a name or a title, as in the
    /// words of a sentence. What the title has of its own stays, and so
    /// does the form of the term for other authors.
    pub(super) fn unstyle(&mut self, others: Option<&str>) {
        for run in &mut self.0 {
            if !others.is_some_and(|term| run.format.italic && same(&run.text, term)) {
                run.format = Formatting::default();
            }
        }
        let style = |c| matches!(c, SHUT | SHUT_IN | LOOSE | LOOSE_IN);
        let end = self.0.iter().enumerate().rev().find_map(|(i, run)| Some((i, run.text.rfind(style)?)));
        let start = self.0.iter().enumerate().find_map(|(i, run)| Some((i, run.text.find(OPEN)?)));
        if let Some(((i, from), (k, to))) = start.zip(end).filter(|(start, end)| start < end) {
            self.0[k].text.remove(to);
            self.0[i].text.remove(from);
        }
    }
    /// Turn the signs into runs and into the marks of the language.
    pub(super) fn resolve(&mut self, p: &Processor) {
        if !self.0.iter().any(|r| r.text.contains(is)) {
            return;
        }
        let terms = p.quotes();
        let mut out = Vec::<Run>::with_capacity(self.0.len() + 2);
        // Whether each open quotation uses the outer marks.
        let mut quotes = Vec::<bool>::new();
        let mut tags = [0usize; 7];
        // How many brackets are open: "(as Beta [1990])".
        let mut depth = 0usize;
        for run in std::mem::take(&mut self.0) {
            if !run.text.contains(is) && tags == [0; 7] {
                out.push(run);
                continue;
            }
            let mut text = String::new();
            let mut format = set(run.format, &tags);
            let mut chars = run.text.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    BRACKET => match chars.next_if(|c| matches!(c, '(' | ')')) {
                        Some('(') => {
                            text.push(if depth.is_multiple_of(2) { '(' } else { '[' });
                            depth += 1;
                        }
                        Some(_) => {
                            text.push(if depth > 0 && depth.is_multiple_of(2) { ']' } else { ')' });
                            depth = depth.saturating_sub(1);
                        }
                        None => (),
                    },
                    OPEN | INNER => {
                        let outer = quotes.last().map_or(c == OPEN, |outer| !outer);
                        quotes.push(outer);
                        text += terms[if outer { 0 } else { 2 }];
                    }
                    _ if shuts(c) => text += terms[if quotes.pop().unwrap_or(true) { 1 } else { 3 }],
                    _ if is(c) && c as u32 >= TAGS => {
                        let n = c as u32 - TAGS;
                        if !text.is_empty() {
                            out.push(Run { text: std::mem::take(&mut text), format, href: run.href.clone() });
                        }
                        let count = &mut tags[(n / 2) as usize];
                        *count = if n.is_multiple_of(2) { *count + 1 } else { count.saturating_sub(1) };
                        format = set(run.format, &tags);
                    }
                    UNBOUND | BOUND => text.push(c),
                    _ if is(c) => (),
                    _ => text.push(c),
                }
            }
            if !text.is_empty() {
                out.push(Run { text, format, href: run.href });
            }
        }
        self.0 = out;
    }
}
/// Whether a text is a term, with the spaces and signs that keep it whole.
fn same(text: &str, term: &str) -> bool {
    let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace() && !is(*c)).collect::<String>();
    bare(text) == bare(term)
}
/// The emphasis of a text stands out from that of the style.
fn set(mut f: Formatting, tags: &[usize; 7]) -> Formatting {
    if tags[6] > 0 {
        f = Formatting { vertical: f.vertical, ..Formatting::default() };
    }
    let odd = |n: usize| tags[n] % 2 == 1;
    f.italic ^= odd(0);
    f.bold ^= odd(1);
    f.underline ^= odd(2);
    f.small_caps ^= odd(3);
    if tags[4] > 0 {
        f.vertical = Vertical::Superscript;
    } else if tags[5] > 0 {
        f.vertical = Vertical::Subscript;
    }
    f
}
trait TruncateAt {
    /// Remove the character that ends at a place.
    fn truncate_at(&mut self, end: usize, c: char);
}
impl TruncateAt for String {
    fn truncate_at(&mut self, end: usize, c: char) {
        self.replace_range(end - c.len_utf8()..end, "");
    }
}
