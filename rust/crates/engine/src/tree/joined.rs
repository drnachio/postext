//! A word of joined letters set in several styles is one segment, with the
//! style of each of its runs. Read apart, its letters would lose the forms
//! that they have in the word. The width is that of the letters as they are
//! painted. 1.x measures them all in the face of the longest run.
use super::{
    Record,
    segment::passages,
    value::{Map, Value},
};
use crate::{ParagraphStyle, markup::Text, utf16::Utf16 as _};
use postext_measure::rich::tokenize::inside_joining_word;
use std::ops::Range;
use unicode_normalization::char::is_combining_mark;
use unicode_segmentation::UnicodeSegmentation as _;

/// What two parts of a word that look the same can have of their own.
const OWN: &[&str] = &["text", "width", "kashida", "mark", "strike", "underline"];

/// Whether two segments look the same.
fn alike(a: &Map, b: &Map) -> bool {
    let within = |a: &Map, b: &Map| a.fields().iter().all(|(k, v)| OWN.contains(&&**k) || b.get(k) == Some(v));
    within(a, b) && within(b, a)
}

/// Add the rest of a word that a font keeps in another of its files. The place
/// is that of the rest in the text, which was written up to `written`. Gives
/// the place of the whole.
pub(super) fn resumed(
    first: &mut Record,
    rest: &Record,
    (at, written): (Range<usize>, usize),
    text: Option<&Text>,
    style: &ParagraphStyle,
) -> Option<Range<usize>> {
    let apart = |s: &Record| ["kashida", "ruby", "gloss", "rtl"].iter().any(|key| s.0.contains_key(key));
    let word = |s: &Record| s.0.get("kind").and_then(Value::as_str) == Some("text");
    if !word(first) || !word(rest) || apart(first) || apart(rest) || !alike(&first.0, &rest.0) {
        return None;
    }
    let words = |s: &Record| s.0.get("text").and_then(Value::as_str).unwrap_or_default().to_owned();
    let width = |s: &Record| s.0.get("width").and_then(Value::as_f64).unwrap_or_default();
    let (before, whole) = (words(first), width(first) + width(rest));
    let range = at.start.checked_sub(before.utf16_len())?..at.end;
    first.set("text", before + &words(rest)).set("width", whole);
    if let Some(text) = text {
        ["mark", "strike", "underline"].iter().for_each(|key| _ = first.0.shift_remove(key));
        passages(first, text, (range.clone(), written), true, style);
    }
    Some(range)
}

/// What is set as a whole is no run of a word.
const WHOLE: &[&str] = &[
    "refResourceId",
    "footnoteId",
    "labelTab",
    "script",
    "stacked",
    "smallCaps",
    "tcy",
    "orientation",
    "charStyle",
    "inserted",
    "ruby",
];

struct Run {
    text: String,
    bold: bool,
    italic: bool,
}

fn write_runs(out: &mut Record, parts: &[Run]) {
    let run = |r: &Run| {
        let mut run = Record::default();
        run.set("text", r.text.as_str()).flag("bold", r.bold).flag("italic", r.italic);
        Value::from(run)
    };
    let runs: Vec<_> = parts.iter().map(run).collect();
    out.some("runs", (runs.len() > 1).then_some(runs));
}

/// The shaper keeps a base and its combining marks in the same cluster.
/// A colour on a vowel still belongs to the vowel. Keep the one measured
/// word and give its painter the individual marks without splitting ink.
pub(super) fn marked(out: &mut Record, text: &Text, word: &str, from: usize) {
    if let Some(runs) = marked_runs(text, word, from) {
        write_runs(out, &runs);
    }
}

fn marked_runs(text: &Text, word: &str, from: usize) -> Option<Vec<Run>> {
    if !word.chars().any(is_combining_mark) {
        return None;
    }
    let mut at = from;
    let mut span_id = text.spans.partition_point(|s| s.range.end <= from);
    let mut runs: Vec<Run> = Vec::new();
    let mut crossed = false;
    for c in word.chars() {
        let span = text.spans.get(span_id)?;
        if !span.range.contains(&at) {
            return None;
        }
        let (bold, italic) = (span.marks.bold, span.marks.italic);
        if let Some(last) = runs.last_mut().filter(|r| (r.bold, r.italic) == (bold, italic)) {
            last.text.push(c);
        } else {
            crossed |= at != from && is_combining_mark(c);
            runs.push(Run { text: c.into(), bold, italic });
        }
        at += c.len_utf16();
        if at == span.range.end {
            span_id += 1;
        }
    }
    crossed.then_some(runs)
}

/// The word that ends the line so far.
pub(super) struct Word {
    /// Its place among the segments and in the text.
    at: usize,
    range: Range<usize>,
    units: Vec<u16>,
    runs: Vec<Run>,
    width: f64,
    kashida: Vec<Value>,
    /// The letters of its longest run, whose style it has.
    most: usize,
    /// How its last run looks, and the letters of that run.
    look: Map,
    tail: usize,
}

/// Whether no letter of a text joins another one and no mark goes with the
/// letter before it, as in most of the runs of a line.
fn plain(text: &str) -> bool {
    text.chars().all(|c| match c {
        '\u{ad}' | '\u{302a}'..='\u{302f}' | '\u{3099}' | '\u{309a}' => false,
        '\0'..='\u{2ff}' | '\u{2e80}'..='\u{a4cf}' | '\u{ff00}'..='\u{ffef}' => true,
        _ => false,
    })
}

impl Word {
    /// The start of a word, if the segment can be a run of one.
    pub fn new(at: usize, range: Range<usize>, segment: &Record) -> Option<Self> {
        let field = |key: &str| segment.0.get(key).and_then(Value::as_str).unwrap_or_default();
        let words = field("text");
        if field("kind") != "text" || words.is_empty() || WHOLE.iter().any(|k| segment.0.contains_key(k)) {
            return None;
        }
        if !segment.0.contains_key("rtl") && plain(words) {
            return None;
        }
        let count = words.graphemes(true).count();
        Some(Self {
            at,
            range,
            units: words.encode_utf16().collect(),
            runs: vec![Run {
                text: words.into(),
                bold: segment.0.contains_key("bold"),
                italic: segment.0.contains_key("italic"),
            }],
            width: segment.0.get("width").and_then(Value::as_f64).unwrap_or_default(),
            kashida: segment.0.get("kashida").and_then(Value::as_array).cloned().unwrap_or_default(),
            most: count,
            tail: count,
            look: segment.0.clone(),
        })
    }

    /// Take the next run of the word. The segment that has it so far is the
    /// last one of `out`.
    pub fn join(&mut self, next: &Self, segment: &Record, out: &mut [Record]) -> bool {
        let (before, count) = (self.units.len(), out.len());
        let Some(first) = out.last_mut().filter(|_| self.at + 1 == count && self.range.end == next.range.start) else {
            return false;
        };
        let mut units = self.units.clone();
        units.extend(&next.units);
        // A sign after a marked word is a part of it, as in other scripts.
        let blank = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(char::is_whitespace);
        let glued = next.look.contains_key("rtl") && alike(&self.look, &next.look);
        let glued = glued && !units[before - 1..=before].iter().any(blank);
        if !glued && !inside_joining_word(&units, before) {
            return false;
        }
        self.look.clone_from(&next.look);
        self.units = units;
        self.range.end = next.range.end;
        self.width += next.width;
        let signs = next.kashida.iter().filter_map(Value::as_u64);
        self.kashida.extend(signs.map(|n| Value::from(n + before as u64)));
        for &Run { ref text, bold, italic } in &next.runs {
            match self.runs.last_mut().filter(|r| (r.bold, r.italic) == (bold, italic)) {
                Some(last) => last.text += text,
                None => self.runs.push(Run { text: text.clone(), bold, italic }),
            }
        }
        self.tail = if glued { self.tail + next.most } else { next.most };
        if self.tail > self.most {
            self.most = self.tail;
            let link = first.0.shift_remove("href");
            *first = segment.to_owned();
            if !first.0.contains_key("href") {
                first.some("href", link);
            }
        }
        true
    }

    /// The segment of the whole word.
    pub fn write(&self, out: &mut Record, text: Option<&Text>, style: &ParagraphStyle) {
        let word = String::from_utf16_lossy(&self.units);
        let marked = text
            .filter(|_| self.units.len() == self.range.len())
            .and_then(|text| marked_runs(text, &word, self.range.start));
        out.set("text", word).set("width", self.width);
        ["mark", "strike", "underline", "kashida"].iter().for_each(|key| _ = out.0.shift_remove(key));
        out.some("kashida", (!self.kashida.is_empty()).then(|| self.kashida.clone()));
        if let Some(text) = text {
            passages(out, text, (self.range.clone(), self.range.end), true, style);
            // The places are those of the word with its long strokes.
            for key in ["mark", "strike", "underline"] {
                let Some(part) = out.0.get_mut(key) else { continue };
                for (key, end) in [("from", 0), ("to", 1)] {
                    if let Some(at) = part.get(key).and_then(Value::as_u64) {
                        let signs = self.kashida.iter().filter_map(Value::as_u64).enumerate();
                        let before = signs.filter(|&(n, sign)| sign + end <= at + n as u64).count();
                        part[key] = (at + before as u64).into();
                    }
                }
            }
        }
        write_runs(out, marked.as_deref().unwrap_or(&self.runs));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_letter_of_a_plain_text_joins_another() {
        use postext_measure::rich::tokenize::inside_joining_word;
        const BEH: u16 = 0x628;
        for c in
            (0..0xffff).filter(|&c| char::from_u32(c.into()).is_some_and(|c| super::plain(c.encode_utf8(&mut [0; 4]))))
        {
            assert!(!inside_joining_word(&[BEH, c], 1) && !inside_joining_word(&[c, BEH], 1), "{c:x}");
        }
        assert!(super::plain("春、a") && !super::plain("كتاب") && !super::plain("か\u{3099}"));
    }
}
