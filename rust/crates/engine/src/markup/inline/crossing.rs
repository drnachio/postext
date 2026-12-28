//! Emphasis that crosses the edge of a link. 1.x takes the links out of a
//! text and reads the emphasis of what is left. A text in which one crosses
//! the other is read here in the same way: the brackets of each link become
//! two marks, and the address leaves the text. Source positions stay exact.
use super::{Format, Inline, Reader, close, flanks, gfm, pairs, units, word};
use postext_parse::arena::OPT_GFM;

const OPEN: char = '\u{e1a3}';
const CLOSE: char = '\u{e1a4}';

struct Link {
    /// Null for an address that is not well formed.
    url: Option<String>,
    /// Units of the source from the closing bracket to the next word.
    skipped: usize,
}

/// The links of a text whose brackets are marks.
#[derive(Default)]
pub(super) struct Links {
    all: Vec<Link>,
    next: usize,
    open: Option<usize>,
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

impl Reader<'_, '_> {
    /// The same text with marks for its links, when emphasis can cross one.
    pub(super) fn crossed(&mut self, raw: &str) -> Option<(String, Links)> {
        let addresses = raw.contains("](") || self.opts.has(OPT_GFM) && !self.opts.links.is_empty();
        if self.opts.balloon
            || self.context == super::Context::Design
            || !addresses
            || !raw.contains(['*', '_', '~', '^', '+'])
            || raw.contains([OPEN, CLOSE])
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
        // The end of the label that is open, and the link it belongs to.
        let mut label: Option<(usize, usize, Link)> = None;
        let mut pos = 0;
        while pos < raw.len() {
            if self.fuel == 0 {
                return None;
            }
            if let Some((end, next, link)) = label.take_if(|(end, ..)| *end <= pos) {
                debug_assert_eq!(end, pos);
                out.push(CLOSE);
                links.all.push(link);
                pos = next;
                continue;
            }
            let tail = &raw[pos..];
            let before = raw[..pos].chars().next_back();
            let c = tail.chars().next()?;
            if let Some(take) = self.whole(tail, before) {
                // Nothing in a label goes on after it.
                let take = label.as_ref().map_or(take, |(end, ..)| take.min(end - pos));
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
                '[' if label.is_none() => match self.link(tail, before) {
                    Some((end, url, stop)) => {
                        let words = &tail[1..end];
                        // An address can have marks that would close another.
                        crossing += usize::from(unpaired(words) || unpaired(&tail[end + 1..stop]));
                        let link = Link { url, skipped: units(&tail[end..stop]) - 1 };
                        label = Some((pos + end, pos + stop, link));
                        out.push(OPEN);
                        pos += 1;
                        continue;
                    }
                    None => None,
                },
                _ => None,
            };
            outside |= label.is_none() && "*_~^+".contains(c);
            let mut take = whole.unwrap_or(c.len_utf8());
            if let Some((end, ..)) = &label {
                // Nothing in a label goes on after it.
                take = take.min(end - pos);
            }
            out.push_str(&tail[..take]);
            pos += take;
        }
        if let Some((.., link)) = label {
            out.push(CLOSE);
            links.all.push(link);
        }
        (crossing > 0 && (outside || crossing > 1)).then_some((out, links))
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

    /// Enter or leave a link at one of its marks. Returns the units of the
    /// source that the mark stands for.
    pub(super) fn edge(&mut self, c: char) -> Option<usize> {
        let links = self.links.as_mut()?;
        match c {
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

    /// Whether a run of plain words ends here.
    pub(super) fn at_edge(&self, c: char) -> bool {
        self.links.is_some() && matches!(c, OPEN | CLOSE)
    }

    pub(super) fn skipped(&self) -> usize {
        self.links.as_ref().map_or(0, |links| links.skipped)
    }

    /// This format with the link that is open.
    pub(super) fn within(&self, f: &Format) -> Option<Format> {
        let links = self.links.as_ref()?;
        let url = links.all[links.open?].url.as_deref()?;
        match &f.role {
            Inline::Text => (),
            Inline::Mark(name) if matches!(&**name, "sup" | "sub") => (),
            // A mark inside the link keeps its kind.
            Inline::Mark(_) if f.attrs.get("href").is_none_or(|own| own != url) => (),
            _ => return None,
        }
        Some(linked(f, url))
    }

    /// Words without any marks but those of the links.
    pub(super) fn literal(&mut self, raw: &str, mut at: usize, f: &Format) {
        if self.links.is_none() {
            return self.emit(raw, at, f);
        }
        for piece in raw.split_inclusive([OPEN, CLOSE]) {
            let words = piece.trim_end_matches([OPEN, CLOSE]);
            let own = self.within(f);
            self.emit(words, at, own.as_ref().unwrap_or(f));
            at += units(words);
            if let Some(c) = piece[words.len()..].chars().next() {
                let from = self.skipped();
                at += self.edge(c).unwrap_or(1) + self.skipped() - from;
            }
        }
    }
}
