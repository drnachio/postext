//! The words that a figure sets on its picture, one `::label` line or one
//! `:::label` fence each. The points they stand at belong to the resource.
use super::{At, BlockKind, Options, Text, edges, extended, inline, text::Builder};
use crate::Point;
use postext_parse::utf16::LineSpan;
use std::{collections::BTreeMap, ops::Range, sync::Arc};

/// Where a label stands on its picture.
#[derive(Clone, Debug, PartialEq)]
pub enum LabelSite {
    /// A named anchor of the resource.
    Anchor(Arc<str>),
    /// A point in fractions of the whole picture.
    Point(Point),
}

/// An SVG baseline relative to the label's point on its picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelPath {
    /// Path coordinates in document pixels.
    pub data: Arc<str>,
    /// Start, center or end, along the directed path.
    pub align: Arc<str>,
    /// None, tracking or shrink.
    pub fit: Arc<str>,
}

/// Words set on the picture of a figure, before they are measured. Every
/// offset counts from the start of the figure, in UTF-16 units.
#[derive(Clone, Debug, PartialEq)]
pub struct FigureLabel {
    /// Its place.
    pub site: LabelSite,
    /// Optional baseline. Only the displayed picture supplies its origin.
    pub path: Option<Arc<LabelPath>>,
    /// Label style asked for here, over the one of the anchor.
    pub style: Option<Arc<str>>,
    /// Whether a line joins it to its point, when the figure says so.
    pub leader: Option<bool>,
    /// Inline Markdown. A label of several lines has a line break after each.
    pub text: Text,
    /// The words in the source, without the brackets or the fences.
    pub words: Range<usize>,
    /// The whole line, or all of them from one fence to the other.
    pub source: Range<usize>,
}

impl Eq for FigureLabel {}

impl FigureLabel {
    pub(super) fn restore(&mut self, original: impl Fn(usize) -> usize) {
        self.words = original(self.words.start)..original(self.words.end);
        self.source = original(self.source.start)..original(self.source.end);
        let text = self.text.clone();
        self.text.set_map((0..text.units()).map(|i| original(text.original(i).unwrap())));
    }

    /// The words as read aloud, without line breaks.
    pub fn plain(&self) -> String {
        self.text.value.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// `at="x% y%"`, or the name of an anchor.
fn site(raw: &str) -> LabelSite {
    let number = |s: &str| {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
        let s = edges::trim(s);
        let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
        let plain = digits(whole.strip_prefix('-').unwrap_or(whole)) && digits(part);
        s.parse::<f64>().ok().filter(|_| plain).map(|n| n / 100.)
    };
    let point = || {
        let (x, y) = edges::trim(raw).strip_suffix('%')?.split_once('%')?;
        y.starts_with(edges::space).then_some(())?;
        Some(Point::new(number(x)?, number(y)?))
    };
    point().map_or_else(|| LabelSite::Anchor(edges::trim(raw).into()), LabelSite::Point)
}

/// The attributes of the line `:::label{…}`, already trimmed.
pub(super) fn fence(t: &str) -> Option<&str> {
    match t.strip_prefix(":::label")? {
        "" => Some(""),
        rest => rest.strip_prefix('{')?.strip_suffix('}').filter(|s| !s.contains('}')),
    }
}

/// The words of one line of a label, without the mark of a hard break. It
/// says no more than the end of the line does.
fn words(raw: &str) -> Range<usize> {
    let lead = raw.len() - edges::trim_start(raw).len();
    let mut body = edges::trim_end(raw);
    if body.ends_with('\\') && !body.ends_with("\\\\") {
        body = edges::trim_end(&body[..body.len() - 1]);
    }
    lead..body.len().max(lead)
}

/// The line that closes the label opened at line `k`, if it has any words.
pub(super) fn end(src: &str, lines: &[LineSpan], k: usize) -> Option<usize> {
    let n = lines[k + 1..].iter().position(|l| edges::closes(l.slice(src)))?;
    let own = &lines[k + 1..k + 1 + n];
    own.iter().any(|l| !words(l.slice(src)).is_empty()).then_some(k + 1 + n)
}

/// `::label[TEXT]{…}` alone on its line: the bytes of its words and its
/// attributes.
pub(super) fn parts(line: &str) -> Option<(Range<usize>, &str)> {
    let t = edges::trim_start(line);
    t.strip_prefix("::label[")?;
    let open = line.len() - t.len() + "::label".len();
    let line = edges::trim_end(line);
    let mut fuel = line.len();
    let end = open + inline::close(&line[open..], '[', ']', &mut fuel)?;
    Some((open + 1..end, edges::braces(&line[end + 1..])?.unwrap_or_default()))
}

struct Reader<'a, 'b> {
    src: &'a str,
    base: u32,
    options: Options<'b>,
}

impl Reader<'_, '_> {
    fn at(&self, line: LineSpan, byte: usize) -> usize {
        (line.u16_at(self.src, byte) - self.base) as usize
    }

    fn append(&self, out: &mut Builder, line: LineSpan, bytes: Range<usize>) {
        let raw = &line.slice(self.src)[bytes.clone()];
        inline::append_words(out, raw, self.at(line, bytes.start), &self.options);
    }

    fn finish(&self, out: Builder, blob: &str, words: Range<usize>, source: Range<usize>) -> FigureLabel {
        let attrs = extended::attrs(blob);
        let leader = |s: &String| !matches!(edges::trim(s).to_lowercase().as_str(), "none" | "false" | "off");
        let path = attrs.get("path").map(|data| {
            Arc::new(LabelPath {
                data: data.as_str().into(),
                align: attrs.get("pathAlign").map_or("start", String::as_str).into(),
                fit: attrs.get("pathFit").map_or("none", String::as_str).into(),
            })
        });
        FigureLabel {
            site: site(attrs.get("at").map_or(if path.is_some() { "0% 0%" } else { "" }, String::as_str)),
            path,
            style: attrs.get("style").map(|s| edges::trim(s)).filter(|s| !s.is_empty()).map(Arc::from),
            leader: attrs.get("leader").map(leader),
            text: out.finish(),
            words,
            source,
        }
    }

    /// `::label[TEXT]{…}` alone on its line.
    fn line(&self, line: LineSpan) -> Option<FigureLabel> {
        let raw = line.slice(self.src);
        let (own, blob) = parts(raw)?;
        let mut out = Builder::new(own.len());
        self.append(&mut out, line, own.clone());
        let words = self.at(line, own.start)..self.at(line, own.end);
        let lead = raw.len() - edges::trim_start(raw).len();
        Some(self.finish(out, blob, words, self.at(line, lead)..self.at(line, edges::trim_end(raw).len())))
    }

    /// The lines between `:::label{…}` and its `:::`.
    fn lines(&self, fence: LineSpan, blob: &str, lines: &[LineSpan], end: LineSpan) -> Option<FigureLabel> {
        let mut out = Builder::new(64);
        let mut words: Option<Range<usize>> = None;
        for &line in lines {
            let own = self::words(line.slice(self.src));
            if own.is_empty() {
                continue;
            }
            if let Some(words) = &words {
                out.plain("\n", words.end);
            }
            let (from, to) = (self.at(line, own.start), self.at(line, own.end));
            self.append(&mut out, line, own);
            words = Some(words.map_or(from, |w| w.start)..to);
        }
        let raw = fence.slice(self.src);
        let from = self.at(fence, raw.len() - edges::trim_start(raw).len());
        let to = self.at(end, end.slice(self.src).len());
        Some(self.finish(out, blob, words?, from..to))
    }
}

/// The labels of a figure whose first line is its fence, up to the first
/// line that a figure cannot hold.
pub(super) fn read(src: &str, lines: &[LineSpan], options: &Options<'_>) -> Vec<FigureLabel> {
    let mut found = vec![];
    if !lines.iter().any(|l| l.slice(src).contains("::label")) {
        return found;
    }
    let options = Options::snippet(options.config);
    let reader = Reader { src, base: lines[0].u16_start, options };
    let mut k = 1;
    while let Some(&line) = lines.get(k) {
        let blob = fence(edges::trim(line.slice(src)));
        if let Some((blob, end)) = blob.zip(blob.and_then(|_| end(src, lines, k))) {
            found.extend(reader.lines(line, blob, &lines[k + 1..end], lines[end]));
            k = end;
        } else {
            found.extend(reader.line(line));
        }
        k += 1;
    }
    found
}

/// For each picture, the number of the first block that sets words on it.
pub(super) type Index = Option<Arc<BTreeMap<Arc<str>, usize>>>;

pub(super) fn index(blocks: &[At]) -> Index {
    let mut first = BTreeMap::new();
    for (index, (_, b)) in blocks.iter().enumerate() {
        if let BlockKind::Resource(key) = &b.kind
            && b.figure.as_ref().is_some_and(|f| !f.labels.is_empty())
        {
            first.entry(key.clone()).or_insert(index);
        }
    }
    (!first.is_empty()).then(|| Arc::new(first))
}
