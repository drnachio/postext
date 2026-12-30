//! Emphasis that crosses the edge of a link or of a word with its reading.
//! 1.x takes both out of a text and reads the emphasis of what is left. A text
//! in which one crosses the other is read here in the same way: the brackets
//! of each link and of each base become two marks, and the address and the
//! reading leave the text. Source positions stay exact.
use super::{
    Attributes, Format, Inline, Reader, annotations, balloon, close, flanks, gfm, pairs, units, whole::MARKS, word,
};
use crate::markup::extended::attrs;
use crate::markup::text::Start;
use postext_parse::arena::OPT_GFM;

const OPEN: char = '\u{e1a3}';
const CLOSE: char = '\u{e1a4}';
const BASE: char = '\u{e1c0}';
const READ: char = '\u{e1c1}';
const EDGES: [char; 4] = [OPEN, CLOSE, BASE, READ];

struct Link {
    /// Null for an address that is not well formed.
    url: Option<String>,
    /// Units of the source from the closing bracket to the next word.
    skipped: usize,
}

/// A word with its reading.
struct Reading {
    rt: String,
    /// Those of the long form.
    attrs: Option<Attributes>,
    /// Units of the source before the base, and after it.
    sides: [usize; 2],
    short: bool,
}

/// A base that is being read.
struct Inside {
    reading: usize,
    start: Start,
    /// The format of the text around the base.
    around: Format,
    /// Whether the open link contains the base.
    linked: bool,
}

/// What a bracket of the text belongs to.
enum Bracket {
    Link,
    Base,
}

/// The links and the readings of a text whose brackets are marks.
#[derive(Default)]
pub(super) struct Links {
    all: Vec<Link>,
    next: usize,
    open: Option<usize>,
    readings: Vec<Reading>,
    read: usize,
    inside: Vec<Inside>,
    /// Units of the addresses passed, less one for each mark.
    pub skipped: usize,
}

/// The format of words in a link. Raised words stay raised.
pub(super) fn linked(f: &Format, url: &str) -> Format {
    let mut inner = f.clone();
    match &f.role {
        Inline::Mark(name) if matches!(&**name, "sup" | "sub") => {
            inner.attrs.insert("href".into(), url.into());
        }
        _ => inner.role = Inline::Link(url.into()),
    }
    inner
}

/// Runs of marks that a text on its own opens and does not close, or closes
/// and did not open.
fn unpaired(text: &str) -> bool {
    let mut open: Vec<(char, usize)> = vec![];
    let mut before = None;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if c == '\\' {
            before = chars.next().map(|(_, c)| c);
            continue;
        }
        if !"*_~^+".contains(c) {
            before = Some(c);
            continue;
        }
        let mut count = 1;
        while chars.next_if(|&(_, next)| next == c).is_some() {
            count += 1;
        }
        let after = text[at + count..].chars().next();
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() && !super::unspaced(c));
        let (mut opens, mut closes) =
            (after.is_none_or(|c| !c.is_whitespace()), before.is_none_or(|c| !c.is_whitespace()));
        match c {
            '*' => (opens, closes) = (opens && flanks(before, after), closes && flanks(after, before)),
            '_' => (opens, closes) = (opens && !word(before), closes && !word(after)),
            _ => (),
        }
        if closes && let Some(i) = open.iter().rposition(|&run| run == (c, count)) {
            open.truncate(i);
        } else if opens {
            // More kinds than these at once are none that pair.
            if open.len() == 16 {
                return true;
            }
            open.push((c, count));
        } else if closes {
            return true;
        }
        before = Some(c);
    }
    !open.is_empty()
}

impl Links {
    /// This format with the link that is open.
    fn linked(&self, f: &Format) -> Option<Format> {
        let url = self.all[self.open?].url.as_deref()?;
        match &f.role {
            Inline::Text | Inline::Ruby(..) => (),
            Inline::Mark(name) if matches!(&**name, "sup" | "sub") => (),
            // A mark inside the link keeps its kind.
            Inline::Mark(_) if f.attrs.get("href").is_none_or(|own| own != url) => (),
            _ => return None,
        }
        Some(linked(f, url))
    }
}

impl Reader<'_, '_> {
    /// The same text with marks for its links and its readings, when emphasis
    /// can cross one.
    pub(super) fn crossed(&mut self, raw: &str) -> Option<(String, Links)> {
        let addresses = raw.contains("](") || self.opts.has(OPT_GFM) && !self.opts.links.is_empty();
        let readings = raw.contains(":ruby[") || raw.contains('{') && raw.contains('|');
        if self.opts.balloon
            || self.context == super::Context::Design
            || !(addresses || readings)
            || !raw.contains(MARKS)
            || raw.contains(EDGES)
        {
            return None;
        }
        let kept = std::mem::replace(&mut self.fuel, raw.len().saturating_mul(8).saturating_add(256));
        let found = self.take_links(raw);
        self.fuel = kept;
        found
    }

    fn take_links(&mut self, raw: &str) -> Option<(String, Links)> {
        let mut out = String::with_capacity(raw.len());
        let mut links = Links::default();
        // Emphasis goes from one link to another, or to the words around it.
        let (mut crossing, mut outside) = (0, false);
        // The brackets that are open: where the words of each end, and where
        // the text goes on.
        let mut open: Vec<(usize, usize, Bracket)> = vec![];
        let mut pos = 0;
        // Where the words of the last object or `:mark` end.
        let mut marked = None;
        while pos < raw.len() || !open.is_empty() {
            if self.fuel == 0 {
                return None;
            }
            if let Some((_, next, bracket)) = open.pop_if(|(end, ..)| *end <= pos) {
                out.push(if matches!(bracket, Bracket::Link) { CLOSE } else { READ });
                pos = next;
                continue;
            }
            let tail = &raw[pos..];
            let before = raw[..pos].chars().next_back();
            let c = tail.chars().next()?;
            // Nothing in brackets goes on after them.
            let room = open.last().map_or(raw.len(), |(end, ..)| *end) - pos;
            // Braces after those words are its attributes.
            let own = c == '{' && marked == Some(pos);
            if let Some(name) = [":mark", ":chip", ":conum", ":icon"].iter().find_map(|m| tail.strip_prefix(m))
                && name.starts_with('[')
            {
                marked = close(name, '[', ']', &mut self.fuel).map(|end| raw.len() - name.len() + end + 1);
            }
            if !own && let Some((from, end, next, reading)) = self.read_word(tail, room) {
                // The marks around the base are read before those in it.
                crossing += usize::from([&tail[from..end], &reading.rt].iter().any(|s| s.contains(MARKS)));
                links.readings.push(reading);
                open.push((pos + end, pos + next, Bracket::Base));
                out.push(BASE);
                pos += from;
                continue;
            }
            if let Some(take) = self.whole(tail, before) {
                let take = take.min(room);
                out.push_str(&tail[..take]);
                pos += take;
                continue;
            }
            let whole = match c {
                // The words of a directive are read.
                ':' => {
                    let name = tail[1..].bytes().take_while(u8::is_ascii_alphabetic).count();
                    tail[1 + name..].starts_with('[').then_some(name + 2)
                }
                '[' if !open.iter().any(|(.., b)| matches!(b, Bracket::Link)) => match self.link(tail, before) {
                    Some((end, url, stop)) if stop <= room => {
                        let words = &tail[1..end];
                        // An address can have marks that would close another.
                        crossing += usize::from(unpaired(words) || unpaired(&tail[end + 1..stop]));
                        links.all.push(Link { url, skipped: units(&tail[end..stop]) - 1 });
                        open.push((pos + end, pos + stop, Bracket::Link));
                        out.push(OPEN);
                        pos += 1;
                        continue;
                    }
                    _ => None,
                },
                _ => None,
            };
            outside |= !open.iter().any(|(.., b)| matches!(b, Bracket::Link)) && MARKS.contains(&c);
            let take = whole.unwrap_or(c.len_utf8()).min(room);
            out.push_str(&tail[..take]);
            pos += take;
        }
        (crossing > 0 && (outside || crossing > 1)).then_some((out, links))
    }

    /// The word with its reading that starts here: where its base starts and
    /// ends, and where the text goes on.
    fn read_word(&mut self, t: &str, room: usize) -> Option<(usize, usize, usize, Reading)> {
        if t.starts_with('{') {
            let (bar, end) = self.short_reading(t)?;
            let rt = t[bar + 1..end].to_owned();
            let sides = [1, units(&t[bar..=end])];
            return (end < room).then_some((1, bar, end + 1, Reading { rt, attrs: None, sides, short: true }));
        }
        let words = t.strip_prefix(":ruby")?;
        let end = 5 + close(words, '[', ']', &mut self.fuel)?;
        let suffix = &t[end + 1..];
        if end == 6 || !suffix.starts_with('{') || balloon::compact_ruby(suffix) {
            return None;
        }
        let blob = self.blob(suffix, "ruby")?;
        let attrs = attrs(blob);
        let rt = attrs.get("rt")?.clone();
        let next = end + 3 + blob.len();
        let sides = [6, units(&t[end..next])];
        (next <= room).then_some((6, end, next, Reading { rt, attrs: Some(attrs), sides, short: false }))
    }

    /// The length of a piece that is read before any emphasis, such as code or
    /// a formula, when one starts here.
    pub(super) fn whole(&mut self, tail: &str, before: Option<char>) -> Option<usize> {
        match tail.chars().next()? {
            '\\' => Some(1 + tail[1..].chars().next().map_or(0, char::len_utf8)),
            '\x60' => {
                let run = tail.bytes().take_while(|&b| b == b'\x60').count();
                if run > 2 {
                    Some(run / 3 * 3)
                } else {
                    self.find(&tail[1..], '\x60').filter(|&i| i > 0).map(|i| i + 2)
                }
            }
            '$' if tail.starts_with("$$") => Some(2),
            '$' => self.formula(tail).map(|end| end + 1),
            '!' if tail.starts_with("![") => self.picture(tail),
            '<' if self.opts.has(OPT_GFM) => gfm::autolink(tail).map(|found| found.2),
            // The attributes of the words before it.
            '{' if before == Some(']') => self.find(tail, '}').map(|end| end + 1),
            ':' => {
                let name = tail[1..].split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or_default();
                let (rest, from) = (&tail[1 + name.len()..], 1 + name.len());
                if matches!(name, "ref" | "swatch") && rest.starts_with('{') {
                    return self.find(rest, '}').map(|end| from + end + 1);
                }
                // Its words are an object.
                let object = matches!(name, "chip" | "conum" | "swatch" | "icon" | "ref");
                if matches!(name, "chip" | "conum") && rest.starts_with('[') {
                    return pairs::label(rest, &mut self.fuel).map(|end| from + end + 1);
                }
                if object { close(rest, '[', ']', &mut self.fuel).map(|end| from + end + 1) } else { None }
            }
            '[' if self.bracketed(tail) => close(tail, '[', ']', &mut self.fuel).map(|end| end + 1),
            // "[see *also* @key]" cites with its emphasis.
            '[' if self.cites() => {
                let end = close(tail, '[', ']', &mut self.fuel)?;
                self.cluster(&tail[1..end], &tail[end + 1..], before).then_some(end + 1)
            }
            '@' if !before.is_some_and(word) => self.narrative(tail, before),
            _ => None,
        }
    }

    /// The link that starts here: where its words end, its address and where
    /// it ends itself.
    fn link(&mut self, t: &str, before: Option<char>) -> Option<(usize, Option<String>, usize)> {
        if self.bracketed(t) {
            return None;
        }
        let end = close(t, '[', ']', &mut self.fuel)?;
        let (text, suffix) = (&t[1..end], &t[end + 1..]);
        if !self.leads(text, suffix, before) {
            return None;
        }
        let (url, stop) = self.address(text, suffix)?;
        Some((end, url.map(str::to_owned), end + 1 + stop))
    }

    /// Whether this bracket is a reference, a note or a citation.
    fn bracketed(&self, t: &str) -> bool {
        self.call(t).is_some() || t.starts_with("[[") || t.starts_with("[@") || t.starts_with("[-@")
    }

    /// Enter or leave a link or a base at one of its marks, in text of the
    /// format `f`. Returns the units of the source that the mark stands for.
    pub(super) fn edge(&mut self, c: char, at: usize, f: &Format) -> Option<usize> {
        self.links.as_ref()?;
        let base = (c == BASE).then(|| (self.within(f).unwrap_or_else(|| f.clone()), self.out.reading_start()));
        let links = self.links.as_mut()?;
        match c {
            BASE => {
                let (around, start) = base?;
                let (reading, linked) = (links.read, links.open.is_some());
                links.read += 1;
                links.skipped += links.readings[reading].sides[0] - 1;
                links.inside.push(Inside { reading, start, around, linked });
                Some(1)
            }
            READ => {
                let Inside { reading, start, around, .. } = links.inside.pop()?;
                let reading = &mut links.readings[reading];
                links.skipped += reading.sides[1] - 1;
                let (rt, own) = (std::mem::take(&mut reading.rt), reading.attrs.take());
                match own {
                    Some(mut attrs) => {
                        annotations::enclose("ruby", at, &around.attrs, &mut attrs);
                        super::address(&around, &mut attrs);
                        self.out.reading(start, &rt, &attrs, (&around.role, &around.attrs));
                    }
                    None => {
                        let rt = super::bars(&rt);
                        self.out.reading(start, &rt, &around.attrs, (&around.role, &around.attrs));
                    }
                }
                Some(1)
            }
            OPEN => {
                links.open = Some(links.next);
                links.next += 1;
                Some(1)
            }
            CLOSE => {
                let link = links.open.take()?;
                links.skipped += links.all[link].skipped;
                Some(1)
            }
            _ => None,
        }
    }

    /// Whether the words that are read are the base of `{base|reading}`.
    pub(super) fn in_short(&self) -> bool {
        let inside = self.links.as_ref().and_then(|links| Some((links, links.inside.last()?)));
        inside.map_or(self.short, |(links, inside)| links.readings[inside.reading].short)
    }

    /// Whether a run of plain words ends here.
    pub(super) fn at_edge(&self, c: char) -> bool {
        self.links.is_some() && EDGES.contains(&c)
    }

    pub(super) fn skipped(&self) -> usize {
        self.links.as_ref().map_or(0, |links| links.skipped)
    }

    /// This format with the link and the base that are open.
    pub(super) fn within(&self, f: &Format) -> Option<Format> {
        let links = self.links.as_ref()?;
        let Some(inside) = links.inside.last() else { return links.linked(f) };
        let around = if inside.linked { links.linked(f) } else { None };
        let mut base = around.as_ref().unwrap_or(f).base();
        // Words that are raised or lowered within the base stay so.
        let raised = matches!(&f.role, Inline::Mark(name) if matches!(&**name, "sup" | "sub"));
        if raised && f.role != inside.around.role {
            base.role = f.role.clone();
        }
        if inside.linked { Some(base) } else { links.linked(&base).or(Some(base)) }
    }

    /// Words without any marks but those of the links.
    pub(super) fn literal(&mut self, raw: &str, mut at: usize, f: &Format) {
        if self.links.is_none() {
            return self.emit(raw, at, f);
        }
        for piece in raw.split_inclusive(EDGES) {
            let words = piece.trim_end_matches(EDGES);
            let own = self.within(f);
            self.emit(words, at, own.as_ref().unwrap_or(f));
            at += units(words);
            if let Some(c) = piece[words.len()..].chars().next() {
                let from = self.skipped();
                at += self.edge(c, at, f).unwrap_or(1) + self.skipped() - from;
            }
        }
    }
}
