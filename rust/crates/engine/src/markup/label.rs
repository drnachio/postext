//! The words that a figure sets on its picture, one `::label` line or one
//! `:::label` fence each. The points they stand at belong to the resource.
use super::{At, BlockKind, Options, Text, extended, inline, text::Builder};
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

/// Words set on the picture of a figure, before they are measured. Every
/// offset counts from the start of the figure, in UTF-16 units.
#[derive(Clone, Debug, PartialEq)]
pub struct FigureLabel {
    /// Its place.
    pub site: LabelSite,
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
        let s = s.trim();
        let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
        let plain = digits(whole.strip_prefix('-').unwrap_or(whole)) && digits(part);
        s.parse::<f64>().ok().filter(|_| plain).map(|n| n / 100.)
    };
    let point = || {
        let (x, y) = raw.trim().strip_suffix('%')?.split_once('%')?;
        y.starts_with(char::is_whitespace).then_some(())?;
        Some(Point::new(number(x)?, number(y)?))
    };
    point().map_or_else(|| LabelSite::Anchor(raw.trim().into()), LabelSite::Point)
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
        inline::append(out, &mut vec![], raw, self.at(line, bytes.start), &self.options);
    }

    fn finish(&self, out: Builder, blob: &str, words: Range<usize>, source: Range<usize>) -> FigureLabel {
        let attrs = extended::attrs(blob);
        let leader = |s: &String| !matches!(s.trim().to_lowercase().as_str(), "none" | "false" | "off");
        FigureLabel {
            site: site(attrs.get("at").map_or("", String::as_str)),
            style: attrs.get("style").map(|s| s.trim()).filter(|s| !s.is_empty()).map(Arc::from),
            leader: attrs.get("leader").map(leader),
            text: out.finish(),
            words,
            source,
        }
    }

    /// `::label[TEXT]{…}` alone on its line.
    fn line(&self, line: LineSpan) -> Option<FigureLabel> {
        let raw = line.slice(self.src);
        let lead = raw.len() - raw.trim_start().len();
        let body = raw.trim_end();
        let open = lead + "::label".len();
        let mut fuel = body.len();
        let close = open + inline::close(body.get(open..)?, '[', ']', &mut fuel)?;
        let rest = body[close + 1..].trim();
        let blob = match rest {
            "" => "",
            _ => rest.strip_prefix('{')?.strip_suffix('}').filter(|s| !s.contains('}'))?,
        };
        let mut out = Builder::new(close - open);
        self.append(&mut out, line, open + 1..close);
        let words = self.at(line, open + 1)..self.at(line, close);
        Some(self.finish(out, blob, words, self.at(line, lead)..self.at(line, body.len())))
    }

    /// The lines between `:::label{…}` and its `:::`. A mark of a hard break
    /// at the end of a line says no more than the end of the line does.
    fn lines(&self, fence: LineSpan, lines: &[LineSpan], end: LineSpan) -> Option<FigureLabel> {
        let mut out = Builder::new(64);
        let mut words: Option<Range<usize>> = None;
        for &line in lines {
            let raw = line.slice(self.src);
            let lead = raw.len() - raw.trim_start().len();
            let mut body = raw.trim_end();
            if body.ends_with('\\') && !body.ends_with("\\\\") {
                body = body[..body.len() - 1].trim_end();
            }
            if body.len() <= lead {
                continue;
            }
            if let Some(words) = &words {
                out.plain("\n", words.end);
            }
            self.append(&mut out, line, lead..body.len());
            let start = words.map_or(self.at(line, lead), |w| w.start);
            words = Some(start..self.at(line, body.len()));
        }
        let raw = fence.slice(self.src);
        let from = self.at(fence, raw.len() - raw.trim_start().len());
        let to = self.at(end, end.slice(self.src).trim_end().len());
        let blob = raw.trim().strip_prefix(":::label")?.trim().trim_start_matches('{').trim_end_matches('}');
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
    let options = Options { icons: true, prices: true, ..Options::new(options.config) };
    let reader = Reader { src, base: lines[0].u16_start, options };
    let mut at = 1;
    while let Some(&line) = lines.get(at) {
        let t = line.slice(src).trim();
        at += 1;
        if t == ":::label" || t.starts_with(":::label{") {
            let closes = |l: &LineSpan| l.slice(src).trim() == ":::";
            let Some(n) = lines[at..].iter().position(closes) else { break };
            found.extend(reader.lines(line, &lines[at..at + n], lines[at + n]));
            at += n + 1;
        } else if t.starts_with("::label[") {
            found.extend(reader.line(line));
        }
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
