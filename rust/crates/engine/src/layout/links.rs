//! What a printed page shows of a web address (`links.print`): the address
//! in parentheses after the words that link to it, or a call whose note
//! prints the address, a code that opens it, or both. The notes are
//! numbered and placed with the footnotes.
use crate::{
    Block, BlockId, BlockKind, Color, Styles,
    markup::{Marks, Text},
    media::qr::{Correction, Symbol},
    style::dim,
    vdt::{Generated, GeneratedKind, NoteCode},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

/// Generated paragraphs of one block are told apart by their ordinal.
/// Citations and statements count from zero.
const ORDINAL: usize = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Show {
    Address,
    Code,
    Both,
}

enum Mention {
    Address(Text),
    Call(Arc<str>),
}

struct Note {
    record: Arc<Generated>,
    code: Option<Arc<str>>,
}

/// Mentions by the block and the last run of the link.
#[derive(Default)]
pub(super) struct Links {
    mentions: BTreeMap<BlockId, BTreeMap<usize, Mention>>,
    notes: BTreeMap<(usize, Arc<str>), Note>,
    /// Note of each address in the running chapter, for `repeat: first`.
    noted: HashMap<(Show, Arc<str>), Arc<str>>,
}

fn external(href: &str) -> bool {
    bare_scheme(href).is_some_and(|rest| rest.starts_with(|c: char| c != '/' && !c.is_whitespace()))
}
fn bare_scheme(href: &str) -> Option<&str> {
    ["http://", "https://"]
        .iter()
        .find_map(|p| href.get(..p.len()).filter(|s| s.eq_ignore_ascii_case(p)).map(|_| &href[p.len()..]))
}
/// An address without its scheme, a leading `www.` and a final slash.
fn short(href: &str) -> &str {
    let rest = bare_scheme(href).unwrap_or(href);
    let rest = if rest.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("www.")) { &rest[4..] } else { rest };
    rest.strip_suffix('/').unwrap_or(rest)
}

/// Whether the outline adds something to a text for the links it has.
pub(super) fn printed(text: &Text, styles: &Styles) -> bool {
    matches!(styles.settings["links"]["print"].as_str(), Some("inline" | "notes"))
        && text.spans.iter().any(|span| span.hyperlink().is_some_and(external))
}

impl Links {
    /// Read the links of a block in document order. Headings keep theirs:
    /// their words also stand in the contents and the running heads.
    pub fn read(&mut self, id: BlockId, b: &Block, styles: &Styles) {
        let cfg = &styles.settings["links"];
        let inline = match cfg["print"].as_str() {
            Some("inline") => true,
            Some("notes") => b.footnote.is_some(),
            _ => return,
        };
        match b.kind {
            BlockKind::Heading(1) => return self.noted.clear(),
            BlockKind::Paragraph | BlockKind::Quote | BlockKind::ListItem(..) => (),
            _ => return,
        }
        let mut runs = b.text.runs().enumerate().peekable();
        while let Some((mut last, (span, text))) = runs.next() {
            let Some(href) = span.hyperlink().filter(|href| external(href)) else { continue };
            // A link that crosses emphasis is one link.
            let mut words = std::borrow::Cow::Borrowed(text);
            while let Some((i, (_, more))) = runs.next_if(|(_, (next, _))| next.hyperlink() == Some(href)) {
                words.to_mut().push_str(more);
                last = i;
            }
            let printed = if cfg["urlDisplay"] == "short" { short(href) } else { href };
            let printed = if printed.is_empty() { href } else { printed };
            let visible =
                cfg["visibleUrls"] != "note" && short(words.trim()).to_lowercase() == short(href.trim()).to_lowercase();
            let mention = if inline {
                if visible {
                    continue;
                }
                let marks = &b.text.spans[last].marks;
                let marks = Marks { bold: marks.bold, italic: marks.italic, ..Marks::default() };
                Mention::Address(Text::address(printed, href, &marks, true, 0))
            } else {
                // Vertical text sets no code.
                let show = match cfg["show"].as_str() {
                    Some("qr") if !styles.page.writing.vertical() => Show::Code,
                    Some("both") if !styles.page.writing.vertical() => Show::Both,
                    _ => Show::Address,
                };
                let show = match show {
                    Show::Address if visible => continue,
                    _ if visible => Show::Code,
                    _ => show,
                };
                let href: Arc<str> = href.into();
                let place = (show, href.clone());
                let noted = self.noted.get(&place).filter(|_| cfg["repeat"] == "first").cloned();
                let key = noted.unwrap_or_else(|| {
                    let n = self.notes.len() + 1;
                    let key: Arc<str> = format!("__postext-link:{n}").into();
                    let text = if show == Show::Code { "" } else { printed };
                    let at = b.text.original(0).unwrap_or_default();
                    let record = Arc::new(Generated {
                        ordinal: ORDINAL + n,
                        kind: GeneratedKind::CitationNote(key.clone()),
                        design: None,
                        text: Text::address(text, &href, &Marks::default(), false, at),
                        code: None,
                        before: false,
                        source: 0..b.length.utf16,
                    });
                    let code = (show != Show::Address).then_some(href);
                    self.notes.insert((id.chapter, key.clone()), Note { record, code });
                    self.noted.insert(place, key.clone());
                    key
                });
                Mention::Call(key)
            };
            self.mentions.entry(id).or_default().insert(last, mention);
        }
    }

    /// Whether links have notes, which count through the book.
    pub fn noted(&self) -> bool {
        !self.notes.is_empty()
    }

    /// The note called after a run of a block.
    pub fn call(&self, id: BlockId, span: usize) -> Option<&Arc<str>> {
        match self.mentions.get(&id)?.get(&span)? {
            Mention::Call(key) => Some(key),
            Mention::Address(_) => None,
        }
    }

    /// Text to set after the runs of a block, with the calls as numbered.
    pub fn after(&self, id: BlockId, numbers: &BTreeMap<(usize, Arc<str>), String>) -> Option<BTreeMap<usize, Text>> {
        let mentions = self.mentions.get(&id)?;
        Some(
            mentions
                .iter()
                .map(|(&i, mention)| {
                    let text = match mention {
                        Mention::Address(text) => text.clone(),
                        Mention::Call(key) => {
                            let label = numbers.get(&(id.chapter, key.clone())).map_or("?", String::as_str);
                            Text::called(key.clone(), label)
                        }
                    };
                    (i, text)
                })
                .collect(),
        )
    }

    pub fn note(&self, chapter: usize, key: &Arc<str>) -> Option<Arc<Generated>> {
        self.notes.get(&(chapter, key.clone())).map(|n| n.record.clone())
    }

    /// The empty note of a call that nothing defines, the `rank`th note of the
    /// book. It shows the number, so that the reader sees what is missing.
    pub fn missing(&self, key: &Arc<str>, rank: usize, b: &Block) -> Arc<Generated> {
        Arc::new(Generated {
            ordinal: ORDINAL + self.notes.len() + 1 + rank,
            kind: GeneratedKind::CitationNote(key.clone()),
            design: None,
            text: Text::plain("", 0),
            code: None,
            before: false,
            source: 0..b.length.utf16,
        })
    }

    /// The code beside a note `width` wide, unless the address exceeds the
    /// capacity of a symbol.
    pub fn code(
        &self,
        chapter: usize,
        key: &Arc<str>,
        width: f64,
        face: &crate::TextStyle,
        styles: &Styles,
    ) -> Option<Beside> {
        let text = self.notes.get(&(chapter, key.clone()))?.code.clone()?;
        let cfg = &styles.settings["links"]["qr"];
        let value = |v: &Value| v["value"].as_f64().unwrap_or(-1.);
        let dpi = styles.page.dpi;
        let size = face.size;
        let level = cfg["errorCorrection"].as_str().and_then(Correction::parse).unwrap_or_default();
        let symbol = Arc::new(Symbol::encode(&text, level)?);
        let side = if value(&cfg["size"]) > 0. { dim(&cfg["size"], dpi, size, 0.) } else { dpi * 15. / 25.4 };
        let side = side.min(width * 0.4);
        let quiet_zone = cfg["quietZone"].as_f64().unwrap_or(1.).round().clamp(0., 8.) as u8;
        // The sides of a page that runs right to left are the other way round.
        let left = (cfg["side"] == "start") != styles.body.rtl;
        let module_size = side / (symbol.size() + 2 * usize::from(quiet_zone)) as f64;
        let gap = if value(&cfg["gap"]) >= 0. { dim(&cfg["gap"], dpi, size, size) } else { size };
        Some(Beside {
            // However wide the gap, some of the measure is left to the text.
            room: side + gap.min(width * 0.5),
            left,
            code: Arc::new(NoteCode {
                symbol,
                text,
                offset: if left { 0. } else { width - side },
                side,
                quiet_zone,
                module_size,
                color: Color::read(&cfg["color"], face.color),
            }),
        })
    }
}

/// A code and the inline space the note's lines leave to it.
pub(super) struct Beside {
    pub code: Arc<NoteCode>,
    pub room: f64,
    pub left: bool,
}

impl Beside {
    /// Pad a note to the height of its code, in whole lines.
    pub fn hang(&self, p: &mut crate::Paragraph, leading: f64) {
        let mut lines = p.lines.to_vec();
        if self.left {
            for line in &mut lines {
                Arc::make_mut(line).offset += self.room;
            }
        }
        let rows = (self.code.side / leading - 1e-6).ceil().min(10_000.) as usize;
        // A break through the symbol would leave its lower modules in
        // the margin. Further rows of a long address may still turn.
        for line in lines.iter_mut().take(rows).skip(1) {
            Arc::make_mut(line).joined = true;
        }
        if let Some(mut blank) = lines.last().filter(|_| lines.len() < rows).map(|l| l.blank()) {
            blank.joined = true;
            p.depth += (rows - lines.len()) as f64 * leading;
            lines.resize(rows, Arc::new(blank));
        }
        p.lines = lines.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printed_addresses() {
        assert_eq!(short("https://www.example.org/a/"), "example.org/a");
        assert_eq!(short("HTTP://example.org"), "example.org");
        for (href, printed) in
            [("https://a.org", true), ("https:///a", false), ("#ref-a", false), ("mailto:a@b.c", false)]
        {
            assert_eq!(external(href), printed, "{href}");
        }
    }
}
