//! Lines that end where the text asked them not to: words that repeat at an
//! edge, spaces that belong inside a line, and divided words in a row.
//! The composer avoids them. What stays on the pages is for the author.
use crate::{
    BlockId, CancellationToken, Inline, Result, Snapshot, SourceRange,
    paragraph::{
        spaces::{Costs, Hold},
        stacks,
    },
    vdt::{Fragment, LineRole, Object, Page, PlacedLine, Role},
};
use std::{collections::BTreeSet, sync::Arc};

/// A fault between the lines of one paragraph.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineFault {
    /// Two lines in a row end, or start, with the same words or letters.
    Stack {
        /// Whether they meet at the start of the lines.
        start: bool,
        /// What repeats, as the first line has it.
        text: String,
    },
    /// A line ends before or within a numbered citation.
    CitationBreak {
        /// The whole citation.
        text: String,
    },
    /// A line ends beside a sign between two terms.
    OperatorBreak {
        /// Whether the sign opens the second line.
        start: bool,
        /// The sign.
        text: String,
    },
    /// A line parts two words that the custom of the language joins.
    WordTie {
        /// Both words.
        text: String,
    },
    /// More lines in a row end on a hyphen than the text allows.
    HyphenLadder {
        /// The most it allows.
        most: usize,
    },
    /// The last line only has the end of a divided word.
    LastWordDivided {
        /// The word, with its hyphen.
        word: String,
    },
}

impl LineFault {
    /// Machine-readable content warning kind, as used by the 1.x builder.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Stack { .. } => "stack",
            Self::CitationBreak { .. } => "citationBreak",
            Self::OperatorBreak { .. } => "operatorBreak",
            Self::WordTie { .. } => "wordTie",
            Self::HyphenLadder { .. } => "hyphenLadder",
            Self::LastWordDivided { .. } => "lastWordDivided",
        }
    }
}

/// A fault with the lines that have it.
#[derive(Clone, Debug, PartialEq)]
pub struct LineNotice {
    /// What is wrong.
    pub fault: LineFault,
    /// The text of the lines, in order.
    pub lines: Vec<String>,
    /// From the first line to the last in the manuscript. The words of a
    /// figure or a table have the place of the object.
    pub source: Option<SourceRange>,
    /// Zero-based physical page. A break between pages has that of the
    /// line after it.
    pub page: usize,
    /// The figure or table and its caption, note or cell. Text in the
    /// columns has none.
    pub object: Option<(Arc<str>, LineRole)>,
}

/// What the text says about its lines.
struct Rules {
    /// Letters that two lines share to be reported.
    stacks: Option<usize>,
    spaces: Costs,
    soft_ties: bool,
    ladder: Option<usize>,
    last_word: bool,
}

impl Rules {
    fn of(book: &Snapshot) -> Self {
        let body = &book.styles().settings["bodyText"];
        let hyphens = &body["hyphenation"];
        let count = |v: &serde_json::Value, other: f64| v.as_f64().unwrap_or(other).round().max(1.) as usize;
        Self {
            stacks: (body["stacks"] != "allow").then(|| count(&body["stackMinCharacters"], 3.)),
            spaces: Costs::reported(body),
            soft_ties: body["wordTies"] == "warn",
            ladder: (hyphens["ladders"] != "allow").then(|| count(&hyphens["maxConsecutive"], 1.)),
            last_word: hyphens["lastWord"] != "allow",
        }
    }

    fn any(&self) -> bool {
        self.stacks.is_some() || self.spaces.any() || self.ladder.is_some() || self.last_word
    }

    /// The rule that a break between two lines goes against.
    fn space(&self, spaces: &Costs, before: &str, after: &str) -> Option<LineFault> {
        let (hold, start, text) = spaces.between(before, after)?;
        match hold {
            Hold::Citation => Some(LineFault::CitationBreak { text }),
            Hold::Operator => Some(LineFault::OperatorBreak { start, text }),
            Hold::Tie { strict } => (strict || self.soft_ties).then_some(LineFault::WordTie { text }),
        }
    }
}

/// A line of the text and where it stands.
#[derive(Clone, Copy)]
struct Row<'a> {
    page: &'a Page,
    f: &'a Fragment,
    line: &'a PlacedLine,
}

/// The paragraph that a run of blocks has open.
#[derive(Default)]
struct Story<'a> {
    open: Option<BlockId>,
    rows: Vec<Row<'a>>,
}

/// The words of a figure or table: whose, where, and each line.
type Words = (Arc<str>, (u8, usize, usize), Vec<Arc<str>>);

struct Review<'a> {
    book: &'a Snapshot,
    rules: Rules,
    out: Vec<LineNotice>,
}

impl<'a> Review<'a> {
    fn text(&self, f: &Fragment, line: &PlacedLine) -> String {
        self.book.exchange_line_text(f, line).into_owned()
    }

    /// The characters of a line as the eye compares them at its edges.
    fn letters(&self, f: &Fragment, placed: &PlacedLine) -> Vec<char> {
        let line = &placed.line;
        let spans = self.book.line_text(f, placed.role).map_or(&[][..], |t| &t.spans);
        let mut out: Vec<char> = line.text.chars().collect();
        for run in line.runs.iter() {
            let call =
                run.span.and_then(|i| spans.get(i as usize)).is_some_and(|s| matches!(s.role, Inline::Footnote(_)));
            let stand = match () {
                _ if run.chip.is_some() || run.equation.is_some() => stacks::OPAQUE,
                _ if call => stacks::SOFT,
                _ => continue,
            };
            let start = line.text[..run.text.start].chars().count();
            let count = line.text[run.text.clone()].chars().count();
            out[start..start + count].fill(stand);
        }
        out
    }

    /// The words that repeat at the edges of lines in a row. A line that
    /// closes a paragraph has none below it when `paragraphs` holds.
    fn stacks(&self, f: &Fragment, lines: &[&PlacedLine], paragraphs: bool) -> Vec<(usize, LineFault)> {
        let Some(characters) = self.rules.stacks.filter(|_| lines.len() > 1) else { return vec![] };
        let letters: Vec<_> = lines.iter().map(|l| self.letters(f, l)).collect();
        let mut out = vec![];
        for (i, pair) in letters.windows(2).enumerate() {
            if paragraphs && lines[i].line.last {
                continue;
            }
            for start in [false, true] {
                if let Some(text) = stacks::repeated(&pair[0], &pair[1], characters, start) {
                    out.push((i, LineFault::Stack { start, text }));
                }
            }
        }
        out
    }

    fn source(&self, first: Row<'_>, last: Row<'_>) -> Option<SourceRange> {
        let of = |r: Row<'_>| self.book.exchange_line_source(r.f, r.line);
        let (a, b) = (of(first)?, of(last)?);
        Some(SourceRange { end: b.end, ..a })
    }

    fn push(&mut self, fault: LineFault, rows: &[Row<'a>], page: usize) {
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else { return };
        self.out.push(LineNotice {
            fault,
            lines: rows.iter().map(|r| self.text(r.f, r.line)).collect(),
            source: self.source(*first, *last),
            page,
            object: None,
        });
    }

    /// The costs of the spaces after the last words of a line, which can be
    /// in another language than the text.
    fn spaces_after(&self, row: Row<'_>) -> Costs {
        let mut costs = self.rules.spaces;
        let spans = self.book.line_text(row.f, row.line.role).map_or(&[][..], |t| &t.spans);
        let words = row.line.line.runs.iter().filter(|r| !r.space && r.chip.is_none() && r.equation.is_none());
        let last = words.max_by_key(|r| r.text.end).and_then(|r| spans.get(r.span? as usize));
        if let Some(tag) = last.and_then(|s| s.attrs.get("lang")) {
            costs.passage(tag);
        }
        costs
    }

    /// The lines of one paragraph, in all its columns.
    fn paragraph(&mut self, rows: &[Row<'a>]) {
        if self.rules.spaces.any() {
            for pair in rows.windows(2) {
                if pair.iter().any(|r| r.page.writing.vertical()) {
                    continue;
                }
                let spaces = self.spaces_after(pair[0]);
                let [before, after] = [0, 1].map(|i| self.text(pair[i].f, pair[i].line));
                if let Some(fault) = self.rules.space(&spaces, &before, &after) {
                    self.push(fault, pair, pair[1].page.index);
                }
            }
        }
        let hyphen =
            |r: &Row<'_>| r.line.line.hyphenated && r.line.line.text.trim_end().ends_with(['-', '\u{2010}', '\u{ad}']);
        if let Some(most) = self.rules.ladder {
            for run in rows.chunk_by(|a, b| hyphen(a) && hyphen(b)).filter(|run| hyphen(&run[0]) && run.len() > most) {
                self.push(LineFault::HyphenLadder { most }, run, run[0].page.index);
            }
        }
        if self.rules.last_word
            && let [.., a, b] = rows
            && hyphen(a)
            && !b.line.line.text.trim().contains(char::is_whitespace)
        {
            let head = a.line.line.text.split_whitespace().next_back().unwrap_or_default();
            let word = format!("{head}{}", b.line.line.text.trim());
            self.push(LineFault::LastWordDivided { word }, &[*a, *b], a.page.index);
        }
    }

    fn fragment(&mut self, story: &mut Story<'a>, page: &'a Page, f: &'a Fragment) {
        let text = |l: &&PlacedLine| matches!(l.role, LineRole::Body | LineRole::Generated);
        let lines: Vec<_> = if prose(f) { f.lines.iter().filter(text).collect() } else { vec![] };
        // The rows of a generated list have the block of their directive.
        let block = (!lines.is_empty() && f.generated.is_none()).then_some(f.block);
        if block.is_none() || block != story.open {
            self.paragraph(&std::mem::take(&mut story.rows));
        }
        story.open = block;
        for (i, fault) in self.stacks(f, &lines, false) {
            let pair = [i, i + 1].map(|i| Row { page, f, line: lines[i] });
            self.push(fault, &pair, page.index);
        }
        story.rows.extend(lines.into_iter().map(|line| Row { page, f, line }));
    }

    /// The caption, the note and the cells of an object.
    fn object(&mut self, page: &Page, f: &Fragment, seen: &mut BTreeSet<Words>) {
        let Some(name) =
            f.anchor.clone().filter(|_| !matches!(f.object.as_deref(), Some(Object::Table(t)) if t.answer.is_some()))
        else {
            return;
        };
        for lines in f.lines.chunk_by(|a, b| a.role == b.role) {
            let role = lines[0].role;
            if lines.len() < 2 || !matches!(role, LineRole::Caption | LineRole::ResourceNote | LineRole::Cell(..)) {
                continue;
            }
            // The head of a table repeats on each page.
            let place = match role {
                LineRole::Cell(row, column) => (2, row, column),
                role => (u8::from(role == LineRole::Caption), 0, 0),
            };
            if !seen.insert((name.clone(), place, lines.iter().map(|l| l.line.text.clone()).collect())) {
                continue;
            }
            let lines: Vec<_> = lines.iter().collect();
            let mut found = self.stacks(f, &lines, true);
            if self.rules.spaces.any() && !page.writing.vertical() {
                for (i, pair) in lines.windows(2).enumerate().filter(|(_, pair)| !pair[0].line.last) {
                    let [before, after] = [0, 1].map(|i| self.text(f, pair[i]));
                    found.extend(self.rules.space(&self.rules.spaces, &before, &after).map(|fault| (i, fault)));
                }
            }
            for (i, fault) in found {
                self.out.push(LineNotice {
                    fault,
                    lines: [i, i + 1].map(|i| self.text(f, lines[i])).into(),
                    source: self.book.source(f.block),
                    page: page.index,
                    object: Some((name.clone(), role)),
                });
            }
        }
    }
}

/// Whether a fragment has the lines of a paragraph, an item or a quotation.
fn prose(f: &Fragment) -> bool {
    f.object.is_none()
        && f.callout.is_none()
        && !matches!(f.role, Role::Heading(_) | Role::Code | Role::Formula | Role::Score)
}

impl Snapshot {
    /// The lines that end against the rules of the text (`bodyText.stacks`,
    /// `citationBreaks`, `operatorBreaks`, `wordTies` and `hyphenation`),
    /// in the paragraphs, the notes and the words of the figures and tables. Only the
    /// rules that are not set to `allow` are read.
    pub fn line_notices(&self) -> Vec<LineNotice> {
        self.line_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::line_notices].
    pub fn line_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<LineNotice>> {
        let mut review = Review { book: self, rules: Rules::of(self), out: vec![] };
        if !review.rules.any() {
            return Ok(vec![]);
        }
        let mut seen = BTreeSet::new();
        // A paragraph goes on in the next column whatever stands between.
        let mut columns = Story::default();
        let mut others = Story::default();
        for page in self.pages() {
            cancel.check()?;
            let (mut flow, apart): (Vec<_>, Vec<_>) = (0..page.fragments.len()).partition(|&at| page.in_columns(at));
            flow.sort_by_key(|&at| page.fragments[at].column);
            for f in flow.into_iter().map(|at| &page.fragments[at]) {
                review.fragment(&mut columns, page, f);
            }
            for f in apart.into_iter().map(|at| &page.fragments[at]) {
                review.fragment(&mut others, page, f);
            }
            for f in page.fragments.iter().filter(|f| f.object.is_some() && !f.hidden) {
                review.object(page, f, &mut seen);
            }
        }
        review.paragraph(&columns.rows);
        review.paragraph(&others.rows);
        Ok(review.out)
    }
}
