//! Inline reader for runs the compact arena leaves to its caller. Every
//! transformation emits its source position at the same time as the text.
mod balloon;
mod crossing;
mod escapes;
mod pairs;
mod whole;
use super::{
    Annotation, Attributes, Block, BlockKind, Inline, Marks, Options, edges, extended::attrs, gfm, text::Builder,
};
use crate::style::annotations;
use postext_parse::arena::{OPT_FENCES, OPT_PLUS_UNDERLINE};
use postext_parse::edges::{is_ruby_base_char, trim_line};
use postext_parse::utf16::utf16_len;
use std::ops::Range;
use whole::Within;

pub(super) fn units(s: &str) -> usize {
    utf16_len(s.as_bytes()) as usize
}

/// A short reading whose bars with a backslash part nothing.
fn bars(rt: &str) -> std::borrow::Cow<'_, str> {
    if rt.contains("\\|") { rt.replace("\\|", super::text::BAR).into() } else { rt.into() }
}

/// Words without the backslashes that keep punctuation literal.
fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' || !chars.peek().is_some_and(char::is_ascii_punctuation) {
            out.push(c);
        } else if let Some(c) = chars.next() {
            out.push(c);
        }
    }
    out
}

#[derive(Clone)]
struct Format {
    marks: Marks,
    role: Inline,
    attrs: Attributes,
}

impl Format {
    /// The base of a reading, which never joins the text before it.
    fn base(&self) -> Self {
        Self {
            marks: self.marks.clone(),
            role: Inline::Ruby("".into(), true),
            attrs: annotations::inherited(&self.attrs),
        }
    }
}

impl Default for Format {
    fn default() -> Self {
        Self { marks: Marks::default(), role: Inline::Text, attrs: Attributes::new() }
    }
}

fn east(c: char) -> bool {
    matches!(c as u32,0x3000..=0x30ff|0x3400..=0x9fff|0xf900..=0xfaff|0xff01..=0xff60|0x20000..=0x323af)
}

/// Whether an `@` after this letter is that of an address.
fn word(c: char) -> bool {
    (c.is_alphanumeric() && !crate::citations::east(c)) || matches!(c, '_' | '\\')
}
/// Letters that emphasis can touch as if a space stood between them. Korean
/// ones count too: its particles follow a word without a space.
fn unspaced(c: char) -> bool {
    east(c) || crate::citations::east(c)
}

pub(super) fn read(item: &mut Block, raw: &str, offset: usize, opts: &Options<'_>) {
    let title = matches!(item.kind, BlockKind::Heading(_));
    let (raw, offset) = if title { super::part::trimmed(raw, offset) } else { (raw, offset) };
    read_lines(item, raw, offset, opts, title, None)
}

pub(super) fn read_snippet(item: &mut Block, raw: &str, opts: &Options<'_>) {
    read_lines(item, raw, 0, opts, true, None)
}

pub(super) fn read_lines(
    item: &mut Block,
    raw: &str,
    offset: usize,
    opts: &Options<'_>,
    snippet: bool,
    mut isolates: Option<&mut Vec<super::Isolate>>,
) {
    let context = match item.kind {
        BlockKind::Heading(_) => Context::Heading,
        _ if snippet => Context::Snippet,
        _ => Context::Body,
    };
    let quote = matches!(item.kind, BlockKind::Quote);
    let list = matches!(item.kind, BlockKind::ListItem(..));
    let mut raw = raw;
    let mut given = None;
    if item.kind == BlockKind::Paragraph
        && !(item.verse || snippet || opts.balloon)
        && let Some((words, value, lines)) = super::given::split(raw, offset)
    {
        item.attrs.insert("breaks".to_owned(), value.to_owned());
        raw = words;
        given = Some(lines);
    }
    let kept = opts.config["bodyText"]["hardLineBreaks"] != false;
    let mut builder = Builder::new(raw.len());
    let mut annotations = vec![];
    let mut start = offset;
    let mut previous = None;
    // The lines of a paragraph are one text, so that a mark may close on
    // another line. The words of a balloon are read line by line.
    let mut joined = (!opts.balloon && raw.trim_end().contains(['\n', '\r'])).then(Joined::default);
    for source in raw.split_inclusive('\n').flat_map(returns) {
        let line = source.trim_end_matches(['\n', '\r']);
        // The list scanner has already removed the marker and leading
        // indentation. Keep an authored final tab and character spaces
        // even when an inline construct takes the extended reader.
        let mut t = if list { line.trim_end_matches(' ') } else { trim_line(line) };
        if opts.balloon && t.is_empty() {
            // A run of soft breaks keeps its first source offset. A hard
            // break absorbs the whole following indentation run.
            start += units(source);
            continue;
        }
        if quote && let Some(s) = t.strip_prefix('>') {
            t = s.strip_prefix([' ', '\t', '\u{3000}']).unwrap_or(s);
        }
        // An empty line of a quotation leaves the break where the words end.
        if quote && t.is_empty() {
            start += units(source);
            continue;
        }
        let lead = line.find(t).unwrap_or_default();
        let begin = start + units(&line[..lead]);
        let mut hard = opts.space_breaks && line.ends_with("  ") && !t.is_empty();
        let mut break_at = None;
        if source.ends_with('\n')
            && t.ends_with('\\')
            && (!opts.balloon && kept || opts.balloon && (line.ends_with('\\') || t.ends_with("\\\\")))
        {
            // The last one or two divide the line. Those before them are read
            // in pairs.
            let run = t.len() - t.trim_end_matches('\\').len();
            let (last, rest) = match run {
                1 | 2 => (run, 0),
                _ if opts.balloon => (2, run - 2),
                _ => (2 - run % 2, (run - 1) / 2),
            };
            let place = begin + units(t) - last;
            let words = t[..t.len() - run + rest].trim_end();
            // One with nothing before it is a sign, and two in a row are one.
            let first = joined.as_ref().is_some_and(|j| j.text.is_empty());
            if !words.is_empty() || opts.balloon || !first {
                (break_at, hard, t) = (Some(place), true, words);
            }
            if t.is_empty() && !opts.balloon && matches!(previous, Some((_, true, _))) {
                start += units(source);
                continue;
            }
        }
        if let Some((at, hard, glue)) = previous {
            let (empty, spaced) = match &joined {
                Some(j) => (j.text.is_empty(), j.text.ends_with(' ')),
                None => (builder.is_empty(), builder.ends_with(' ')),
            };
            let between = if hard {
                if kept { "\u{2028}" } else { " " }
            } else if joined.is_none() && glue && t.starts_with(east) || t.is_empty() || empty || spaced {
                ""
            } else {
                " "
            };
            match &mut joined {
                Some(j) => {
                    if between == " " {
                        j.joints.push(j.units);
                    }
                    j.push(between, at)
                }
                None => builder.plain(between, at),
            }
        }
        if let Some(j) = &mut joined {
            j.lines.push(j.units);
            j.push(t, begin);
        } else {
            append_line(&mut builder, &mut annotations, t, begin, opts, context, &[], isolates.as_deref_mut());
        }
        // The space between two lines is the first plain one after the words.
        let odd = &source[lead + t.len()..];
        let odd = odd.find([' ', '\t', '\u{a0}', if opts.balloon { '\r' } else { '\n' }]).map_or("", |i| &odd[..i]);
        let end = begin + units(t) + units(odd);
        previous = Some((break_at.unwrap_or(end), hard, t.trim_end_matches(['*', '_']).ends_with(east)));
        start += units(source);
    }
    if let Some(j) = joined {
        append_line(&mut builder, &mut annotations, &j.text, 0, opts, context, &j.lines, isolates.as_deref_mut());
        let drop = builder.join_lines(&j.joints);
        for s in isolates.into_iter().flatten().filter(|_| !drop.is_empty()) {
            let kept = |at: usize| at - drop.partition_point(|&d| d < at);
            s.range = kept(s.range.start)..kept(s.range.end);
        }
        builder.relocate(&j.pieces);
        opts.dollar.set(opts.dollar.get().map(|at| j.original(at as i64) as usize));
        for mark in &mut annotations {
            let length = mark.range.end - mark.range.start;
            mark.range.start = j.original(mark.range.start);
            mark.range.end = if length > 0 { j.original(mark.range.end - 1) + 1 } else { mark.range.start };
            mark.anchor = j.original(mark.anchor);
        }
    }
    item.text = builder.finish_inline();
    item.text.given = given.map(Into::into);
    item.annotations = annotations.into();
}

/// A carriage return with no line feed after it also ends a line.
fn returns(line: &str) -> impl Iterator<Item = &str> {
    let end = line.trim_end_matches(['\n', '\r']).len();
    let cut = line[..end].rfind('\r').map_or(0, |i| i + 1);
    line[..cut].split_inclusive('\r').chain(std::iter::once(&line[cut..]))
}

/// The lines of a block as one text.
#[derive(Default)]
struct Joined {
    text: String,
    units: usize,
    /// Where each piece starts in the text, and in the source.
    pieces: Vec<(usize, usize)>,
    /// Where each line starts in the text.
    lines: Vec<usize>,
    /// The spaces of the text that stand for a line end.
    joints: Vec<usize>,
}

impl Joined {
    fn push(&mut self, piece: &str, at: usize) {
        if !piece.is_empty() {
            self.pieces.push((self.units, at));
            self.text.push_str(piece);
            self.units += units(piece);
        }
    }

    fn original(&self, at: i64) -> i64 {
        let i = self.pieces.partition_point(|p| p.0 as i64 <= at).saturating_sub(1);
        self.pieces.get(i).map_or(at, |p| at - p.0 as i64 + p.1 as i64)
    }
}

/// Keep all authored spaces in a design label. Only its marking
/// syntax is active. Neither a URL nor arbitrary attribute content
/// can turn this into another document block.
pub(super) fn design(raw: &str) -> super::Text {
    let mut out = Builder::new(raw.len());
    append_line(&mut out, &mut vec![], raw, 0, &Options::new(&serde_json::Value::Null), Context::Design, &[], None);
    out.finish()
}

pub(super) fn append(out: &mut Builder, annotations: &mut Vec<Annotation>, raw: &str, at: usize, opts: &Options<'_>) {
    append_line(out, annotations, raw, at, opts, Context::Snippet, &[], None);
}

/// One line of a poem or of a label. It is body text that two backslashes do
/// not divide.
pub(super) fn append_words(out: &mut Builder, raw: &str, at: usize, opts: &Options<'_>) {
    append_line(out, &mut vec![], raw, at, opts, Context::Words, &[], None);
}

pub(super) fn append_term(out: &mut Builder, raw: &str, opts: &Options<'_>) {
    append_line(out, &mut vec![], raw, 0, opts, Context::Term, &[], None);
}

#[derive(Clone, Copy, PartialEq)]
enum Context {
    Design,
    Body,
    Heading,
    Snippet,
    Words,
    /// A term of the index: only the marks on its words are read.
    Term,
}

#[allow(clippy::too_many_arguments)]
fn append_line(
    out: &mut Builder,
    annotations: &mut Vec<Annotation>,
    raw: &str,
    at: usize,
    opts: &Options<'_>,
    context: Context,
    starts: &[usize],
    isolates: Option<&mut Vec<super::Isolate>>,
) {
    let fuel = raw.len().saturating_mul(48).saturating_add(1024);
    let mut reader = Reader {
        out,
        annotations,
        isolates,
        opts,
        context,
        starts,
        wrapped: super::rewrite::wrapped(raw, starts),
        fuel,
        links: None,
        pieces: Default::default(),
        unclosed: false,
        paired: None,
        short: false,
    };
    if let Some((text, links)) = reader.crossed(raw) {
        reader.links = Some(links);
        reader.pieces = reader.pieces(&text);
        reader.scan(&text, at, &Format::default(), 0);
    } else {
        reader.pieces = reader.pieces(raw);
        reader.scan(raw, at, &Format::default(), 0);
    }
}

struct Reader<'a, 'b> {
    out: &'a mut Builder,
    annotations: &'a mut Vec<Annotation>,
    isolates: Option<&'a mut Vec<super::Isolate>>,
    opts: &'a Options<'b>,
    // Titles and resource fields permit a break immediately before a word.
    context: Context,
    /// Where the lines of a joined text start.
    starts: &'a [usize],
    /// In reverse order, for taking the next wrapped anchor during the scan.
    wrapped: Vec<(usize, Annotation)>,
    fuel: usize,
    /// The links of a text whose emphasis crosses them.
    links: Option<crossing::Links>,
    pieces: whole::Pieces,
    /// Whether a formula did not end.
    unclosed: bool,
    /// Where backslashes read in pairs end. What follows them is not escaped.
    paired: Option<usize>,
    /// Whether the words are the base of `{base|reading}`.
    short: bool,
}

/// Find the end of one bracketed expression, respecting quoted delimiters,
/// escapes and nested link text. Work is charged to the current source line.
pub(super) fn close(s: &str, open: char, end: char, fuel: &mut usize) -> Option<usize> {
    if !s.starts_with(open) {
        return None;
    }
    let mut depth = 1;
    let mut escaped = false;
    for (i, c) in s.char_indices().skip(1) {
        *fuel = fuel.checked_sub(1)?;
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if c == end {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        } else if c == open {
            depth += 1;
        }
    }
    None
}

/// Where a formula ends in a text that can also hold prices.
fn formula(s: &str, fuel: &mut usize) -> Option<usize> {
    let mut chars = s.char_indices().skip(1).peekable();
    if chars.peek().is_none_or(|(_, c)| c.is_whitespace()) {
        return None;
    }
    let (mut before, mut escaped) = ('$', false);
    while let Some((i, c)) = chars.next() {
        *fuel = fuel.checked_sub(1)?;
        let digit = chars.peek().is_some_and(|(_, c)| c.is_ascii_digit());
        if c == '$' && !escaped && !before.is_whitespace() && !digit {
            return Some(i);
        }
        (before, escaped) = (c, c == '\\' && !escaped);
    }
    None
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_alphanumeric() || "_.:-".contains(c))
}

/// A Pandoc reference as `:ref` spells it. A capital prefix asks for a
/// capital label and names the same target. A minus leaves the number.
fn cross_reference(text: &str) -> Option<(Inline, Attributes)> {
    let number = text.strip_prefix('-');
    let name = number.unwrap_or(text).strip_prefix('@')?;
    let (prefix, suffix) = name.split_once(':')?;
    let key = match prefix {
        "fig" | "sec" | "tbl" | "eq" | "lst" => name.into(),
        "Fig" | "Sec" | "Tbl" | "Eq" | "Lst" => format!("{}:{suffix}", prefix.to_ascii_lowercase()).into(),
        _ => return None,
    };
    if !valid_id(suffix) {
        return None;
    }
    let mut attrs = Attributes::new();
    if number.is_some() {
        attrs.insert("style".into(), "number".into());
    }
    if prefix.starts_with(|c: char| c.is_ascii_uppercase()) {
        attrs.insert("case".into(), "capitalize".into());
    }
    Some((Inline::Reference(key), attrs))
}

/// Whether asterisks between these characters open emphasis towards `inner`
/// (or, read backwards, close it). Beside punctuation they do so only when
/// the text outside is a space, punctuation or a letter written without
/// spaces.
fn flanks(outer: Option<char>, inner: Option<char>) -> bool {
    use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};
    let mark = |c: char| {
        if c.is_ascii() {
            return c.is_ascii_punctuation();
        }
        matches!(c.general_category_group(), GeneralCategoryGroup::Punctuation | GeneralCategoryGroup::Symbol)
            || c.general_category() == GeneralCategory::PrivateUse
    };
    inner.is_some_and(|c| !mark(c) || matches!(c, '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ff60}'))
        || outer.is_none_or(|c| c.is_whitespace() || mark(c) || unspaced(c))
}

fn delimiter<'a>(
    s: &'a str,
    before: Option<char>,
    plus: bool,
    pieces: Within<'_>,
    budget: &mut usize,
) -> Option<(&'a str, &'a str, usize, usize)> {
    let first = s.chars().next()?;
    let count = s.bytes().take_while(|&b| b == first as u8).take(4).count();
    if matches!(first, '~' | '+' | '^') {
        if count == 2
            && before != Some(first)
            && (first == '~' || first == '+' && plus)
            && let Some(end) = pairs::struck(&s[2..], first, pieces.after(2), budget)
        {
            return Some((&s[..2], &s[2..2 + end], end + 4, 0));
        }
        let end = Some(first).filter(|c| *c != '+').and_then(|_| pairs::raised(s, before, pieces, budget))?;
        if parted(&s[1..], end, pieces.after(1), budget) {
            return None;
        }
        let body = &s[1..1 + end];
        // A sign like it at the start of the words is text.
        let signs = body.len() - body.trim_start_matches(first).len();
        return Some((&s[..1], body, end + 2, signs));
    }
    if !matches!(first, '*' | '_') || count > 3 || s.len() <= count || before == Some(first) {
        return None;
    }
    let rest = &s[count..];
    if rest.starts_with(char::is_whitespace) {
        return None;
    }
    if first == '*' && !flanks(before, rest.chars().next()) {
        return None;
    }
    if first == '_' && before.is_some_and(|c| c.is_alphanumeric() && !unspaced(c)) {
        return None;
    }
    if first == '*'
        && count != 2
        && let Some((outer, end)) = nested_stars(s, count, pieces, budget)
    {
        return Some((&s[..outer], &s[outer..end - outer], end, 0));
    }
    if count == 3
        && !rest.contains(&s[..count])
        && let Some(k) = rest.find(&s[..2])
        && k > 1
        && rest[..k].contains(first)
    {
        return Some((&s[..2], &s[2..3 + k], 5 + k, 0));
    }
    let end = closing(rest, &s[..count], pieces.after(count), budget)?;
    Some((&s[..count], &rest[..end], 2 * count + end, 0))
}

/// An inner pair of asterisks can share an edge with a surrounding
/// single one. In a triple opener the first *closing* run decides
/// which level is outside. Return the width of the outer delimiter and
/// the end of the whole span. Leave incomplete pairs to the usual rules.
fn nested_stars(s: &str, open: usize, pieces: Within<'_>, budget: &mut usize) -> Option<(usize, usize)> {
    let mut at = open;
    let mut outer = if open == 3 { 0 } else { 1 };
    let mut inner = false;
    let mut nested = open == 3;
    while let Some(next) = s[at..].find('*') {
        let start = at + next;
        let width = s[start..].bytes().take_while(|&b| b == b'*').count();
        at = start + width;
        *budget = budget.checked_sub(next + width)?;
        let left = s[..start].chars().next_back();
        if left == Some('\\') || pieces.holds(start) {
            continue;
        }
        let right = s[at..].chars().next();
        let closes = left.is_some_and(|c| !c.is_whitespace()) && flanks(right, left);
        match (outer, inner, width) {
            (0, _, 1 | 2) if closes => outer = 3 - width,
            (1, false, 2) if right.is_some_and(|c| !c.is_whitespace()) && flanks(left, right) => {
                inner = true;
                nested = true;
            }
            (1, true, 2) if closes => inner = false,
            (1, true, 3) if closes => return Some((1, at)),
            (_, false, n) if n == outer && nested && closes => return Some((outer, at)),
            _ => return None,
        }
    }
    *budget = budget.saturating_sub(s.len() - at);
    None
}

/// Emphasis that a run of asterisks opens with only some of them. The rest are
/// text at its start, and the last number says how many: `***a**` is a star and
/// a bold a.
fn uneven<'a>(
    s: &'a str,
    before: Option<char>,
    pieces: Within<'_>,
    budget: &mut usize,
) -> Option<(&'a str, &'a str, usize, usize)> {
    if before == Some('*') {
        return None;
    }
    let run = s.bytes().take_while(|&b| b == b'*').count();
    let rest = &s[run..];
    let inner = rest.chars().next().filter(|c| !c.is_whitespace())?;
    if run < 2 || !flanks(before, Some(inner)) {
        return None;
    }
    (1..=(run - 1).min(3)).rev().find_map(|count| {
        let end = closing(rest, &s[..count], pieces.after(run), budget)?;
        Some((&s[..count], &s[count..run + end], run + end + count, run - count))
    })
}

/// Whether an emphasis opens before `end`. It is read before a raised or
/// lowered text, and parts the one around it.
fn parted(rest: &str, end: usize, pieces: Within<'_>, budget: &mut usize) -> bool {
    let mut at = 0;
    while let Some(next) = rest[at..end].find(['*', '_']) {
        let i = at + next;
        let before = rest[..i].chars().next_back();
        at = i + 1;
        if !pieces.holds(i)
            && before != Some('\\')
            && delimiter(&rest[i..], before, false, pieces.after(i), budget).is_some()
        {
            return true;
        }
    }
    false
}

/// Whether strong words open before `end`. They are read first, and part the
/// emphasis around them.
fn strong(rest: &str, end: usize, pieces: Within<'_>, budget: &mut usize) -> bool {
    ["**", "__"].iter().any(|marks| {
        rest[..end].match_indices(marks).filter(|(i, _)| !pieces.holds(*i)).any(|(i, _)| {
            let before = rest[..i].chars().next_back();
            before != Some('\\') && delimiter(&rest[i..], before, false, pieces.after(i), budget).is_some()
        })
    })
}

/// Where the text of an emphasis opened by `marker` ends in `rest`.
fn closing(rest: &str, marker: &str, pieces: Within<'_>, budget: &mut usize) -> Option<usize> {
    let (first, count) = (marker.chars().next()?, marker.len());
    let (mut last, mut past) = (0, 0);
    for (end, _) in rest.match_indices(marker) {
        *budget = budget.checked_sub(end - last + 1)?;
        last = end;
        if end < past || pieces.holds(end) {
            continue;
        }
        let words = &rest[..end];
        // Only the first mark of a run is looked at.
        if words.ends_with(first) {
            continue;
        }
        // The last asterisks of a run close it. The ones before them are
        // text, or close an emphasis inside.
        let more = if first == '*' { rest[end + count..].bytes().take_while(|&b| b == b'*').count() } else { 0 };
        // An escaped asterisk is text and the run starts after it.
        let escaped = first == '*' && more > 0 && words.ends_with('\\');
        let end = end + more;
        let body = &rest[..end];
        let tail = &rest[end + count..];
        if words.is_empty()
            || !escaped && words.ends_with('\\')
            || words.ends_with(char::is_whitespace)
            || tail.starts_with(first)
        {
            continue;
        }
        if first == '_' && tail.starts_with(|c: char| c.is_alphanumeric() && !unspaced(c)) {
            continue;
        }
        let inner = if escaped { Some(first) } else { words.chars().next_back() };
        if first == '*' && !flanks(tail.chars().next(), inner) {
            continue;
        }
        if count == 1 && matches!(first, '_' | '*') && strong(rest, body.len(), pieces, budget) {
            return None;
        }
        // A pair that opens strong words closes nothing.
        if first == '*'
            && (count, more) == (1, 1)
            && flanks(inner, tail.chars().next())
            && !tail.starts_with(char::is_whitespace)
            && closing(tail, "**", pieces.after(end + count), budget).is_some()
        {
            past = end + count;
            continue;
        }
        return Some(end);
    }
    *budget = budget.saturating_sub(rest.len() - last);
    None
}

impl Reader<'_, '_> {
    /// Where the formula that starts here ends. The address of a link or a
    /// picture has none, and none goes over it.
    fn formula(&mut self, tail: &str) -> Option<usize> {
        let end = if self.opts.prices { formula(tail, &mut self.fuel) } else { close(tail, '$', '$', &mut self.fuel) };
        end.filter(|&end| end > 1 && !tail[..end].contains(['\n', '\u{2028}']))
            .filter(|&end| !gfm::addressed(tail, end, &mut self.fuel))
    }

    fn object(&mut self, mark: &str, range: Range<usize>, role: Inline, format: &Format, mut attrs: Attributes) {
        attrs.extend(annotations::inherited(&format.attrs));
        self.out.push(mark, range.start, &format.marks, role, &attrs, Some(range));
    }

    fn emit(&mut self, s: &str, at: usize, f: &Format) {
        self.out.push(s, at, &f.marks, f.role.clone(), &f.attrs, None);
    }

    fn scan(&mut self, raw: &str, mut at: usize, base: &Format, depth: u8) {
        if depth >= 24 || self.fuel == 0 {
            self.literal(raw, at, base);
            return;
        }
        let mut pos = 0;
        while pos < raw.len() {
            let tail = &raw[pos..];
            // A pair of backslashes is a sign that no mark reads.
            let before = if self.paired == Some(at) { Some('\u{e25c}') } else { raw[..pos].chars().next_back() };
            let c = tail.chars().next().unwrap();
            let skipped = self.skipped();
            if let Some(mark) = self.edge(c, at, base) {
                at += mark + self.skipped() - skipped;
                pos += c.len_utf8();
                continue;
            }
            let own = self.within(base);
            let f = own.as_ref().unwrap_or(base);
            let leading = matches!(self.context, Context::Body | Context::Heading)
                && (depth == 0 && pos == 0 || self.starts.binary_search(&at).is_ok());
            let mut size = if leading { self.numbered(tail, at, f) } else { None };
            if !self.wrapped.is_empty() && matches!(c, '[' | ':') && size.is_none() {
                // A surrounding code span, formula or escaped marker can
                // already have consumed the opening of a candidate.
                while self.wrapped.last().is_some_and(|(_, m)| m.range.start < at as i64) {
                    self.wrapped.pop();
                }
                if let Some((n, mark)) = self.wrapped.last()
                    && mark.range.start == at as i64
                    && tail.get(..*n).is_some()
                {
                    let (n, mark) = self.wrapped.pop().unwrap();
                    let label = mark.label.clone();
                    let inner = mark.anchor;
                    self.annotations.push(mark);
                    if !label.is_empty() {
                        self.scan(&label, inner as usize, f, depth + 1);
                    }
                    size = Some(n);
                }
            }
            if self.fuel > 0 && size.is_none() {
                match c {
                    '\\' if self.context == Context::Design => {
                        if let Some(next) = tail[1..].chars().next()
                            && "*_^~+`@".contains(next)
                        {
                            self.emit(&tail[1..2], at + 1, f);
                            size = Some(2);
                        }
                    }
                    '$' | '@' if self.context == Context::Term => {}
                    _ if self.context == Context::Design
                        && !"*_~^".contains(c)
                        && ![":tcy[", ":upright[", ":sideways["].iter().any(|m| tail.starts_with(m)) => {}
                    // The spaces of a title are one, and a tab is a space there.
                    ' ' | '\t' | '\u{c}' if c != '\t' || self.context == Context::Heading => {
                        let title = self.context == Context::Heading;
                        let after = tail.trim_start_matches(|c| matches!(c, ' ' | '\u{c}') || title && c == '\t');
                        size = Some(tail.len() - after.len());
                        if !self.out.is_empty()
                            && !(self.opts.balloon && (self.out.ends_with('\u{2028}') || after.starts_with('\u{2028}')))
                            && !self.out.ends_with(' ')
                            && !self.out.ends_with('\t')
                            && !after.starts_with('\t')
                            && (!after.starts_with(":tab") || self.context == Context::Term)
                            && !(after.starts_with("\\\\ ")
                                && self.breaks()
                                && (self.context != Context::Body || !edges::trim(&after[2..]).is_empty()))
                            && !(self.context == Context::Heading && after.starts_with("\\\\"))
                        {
                            self.emit(" ", at, f);
                        }
                    }
                    '\t' => {
                        let mut n = 1;
                        let mut count = 1;
                        for (i, c) in tail.bytes().enumerate().skip(1) {
                            match c {
                                b'\t' => {
                                    n = i + 1;
                                    count += 1;
                                }
                                b' ' => (),
                                _ => break,
                            }
                        }
                        self.object("\t", at..at + n, Inline::Tabs(count), f, Attributes::new());
                        size = Some(n);
                    }
                    // A project saved before block listings can explicitly
                    // pin 1.22 fence handling. Each triple prints a single
                    // backtick and the enclosed lines remain Markdown.
                    '\x60' if self.opts.flags & OPT_FENCES == 0 && tail.starts_with("\x60\x60\x60") => {
                        let triples = tail.bytes().take_while(|&b| b == b'\x60').count() / 3;
                        self.emit(&tail[..triples], at, f);
                        size = Some(3 * triples);
                    }
                    '\x60' => {
                        let (width, bytes) = super::code::ticks(tail, &mut self.fuel);
                        size = Some(bytes);
                        if width == bytes {
                            // A fence after non-ASCII indentation can end up
                            // here without its closing line. Retain the 1.x
                            // punctuation for unmatched triples only.
                            let shown = width / 3 + width % 3;
                            self.emit(&tail[..shown], at, f);
                        } else {
                            let content = &tail[width..bytes - width];
                            // A space at each end lets the author quote
                            // a backtick at the edge of a code span. Keep
                            // the source spaces in ordinary single-tick
                            // boxes, including those wrapped across lines.
                            let pad = usize::from(
                                (width > 1 || content.contains('`'))
                                    && content.starts_with(' ')
                                    && content.ends_with(' ')
                                    && !content.bytes().all(|b| b == b' '),
                            );
                            let inner = &content[pad..content.len() - pad];
                            let start = at + width + pad;
                            let mut attributes = f.attrs.clone();
                            if let Inline::Link(url) = &f.role {
                                attributes.insert("href".into(), url.to_string());
                            }
                            let role = if self.opts.balloon { Inline::Text } else { Inline::Code };
                            // A cell or a caption keeps the spaces of its code.
                            if self.context == Context::Snippet && inner.trim().is_empty() {
                                self.out.push(inner, start, &f.marks, role, &attributes, None);
                            } else {
                                self.out.code(inner, start, &f.marks, &attributes, role);
                            }
                        }
                    }
                    // A pair at the start of a token is literal here. The
                    // same two characters between $x$ and $y$ are a close
                    // and a fresh open and belong to separate objects.
                    '$' if tail.starts_with("$$") => {
                        self.emit("$$", at, f);
                        size = Some(2);
                    }
                    // One that nothing closes ends the formulas of the text.
                    '$' if !self.unclosed => {
                        if let Some(end) = self.formula(tail) {
                            let tex = &tail[1..end];
                            // Only the readers link a formula. In print it
                            // has no address, as in 1.x.
                            let mut attrs = Attributes::new();
                            address(f, &mut attrs);
                            let role = Inline::Math(tex.into());
                            self.object("\u{fffc}", at..at + units(&tail[..=end]), role, f, attrs);
                            size = Some(end + 1);
                        } else if !self.opts.prices && matches!(self.context, Context::Body | Context::Heading) {
                            let first = self.opts.dollar.get().unwrap_or(at);
                            self.opts.dollar.set(Some(first.min(at)));
                            self.unclosed = true;
                        }
                    }
                    '\\' => {
                        size = self.backslash(tail, at, f, leading, depth);
                    }
                    '!' if tail.starts_with("![") => {
                        size = self.picture(tail);
                        // The space before a mark is not the mark's to take.
                        if depth == 0 && size.is_some() && tail.trim_end().len() == size.unwrap_or(0) {
                            self.out.trim_space();
                        }
                    }
                    '[' => size = self.bracket(tail, before, at, f, depth),
                    ':' => size = self.mark(tail, at, f, depth),
                    '{' => size = self.ruby(tail, at, f, depth),
                    '@' if self.opts.balloon
                        && !before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '\\')) =>
                    {
                        if let Some((role, attrs, len)) = balloon::reference(tail) {
                            self.object("\u{2063}", at..at + units(&tail[..len]), role, f, attrs);
                            size = Some(len);
                        }
                    }
                    '@' if !self.opts.balloon && !before.is_some_and(word) => {
                        let token = tail
                            .split(|ch: char| !(ch.is_alphanumeric() || "@_.:-".contains(ch)))
                            .next()
                            .unwrap_or("")
                            .trim_end_matches(['.', ':', '-']);
                        if let Some((role, attrs)) = cross_reference(token) {
                            self.object("\u{2063}", at..at + units(token), role, f, attrs);
                            size = Some(token.len());
                        } else if self.cites()
                            // The words of a link stay the link's.
                            && !matches!(f.role, Inline::Link(_))
                            && !f.attrs.contains_key("href")
                            && let Some(end) = self.narrative(tail, before)
                        {
                            let source = &tail[..end];
                            self.object(
                                "\u{e1a9}",
                                at..at + units(source),
                                Inline::Citation(source.into()),
                                f,
                                Attributes::new(),
                            );
                            size = Some(end);
                        }
                    }
                    '<' if self.opts.has(postext_parse::arena::OPT_GFM) => {
                        if let Some((url, target, len)) = gfm::autolink(tail) {
                            self.out.push(url, at + 1, &f.marks, Inline::Link(target.into()), &f.attrs, None);
                            size = Some(len);
                        }
                    }
                    // Only a strong pair can open inside italics. In
                    // particular, underscores in an address stay literal.
                    '*' | '_'
                        if base.marks.italic && !self.opts.balloon && (base.marks.bold || !tail.starts_with("**")) => {}
                    '*' | '_' | '~' | '^' | '+' => {
                        // Each group of four script delimiters emits two
                        // marked literals. A final triple emits one. The
                        // mapper consumes the first visible positions.
                        if self.opts.balloon
                            && matches!(c, '~' | '^')
                            && tail.as_bytes().get(1) == Some(&(c as u8))
                            && tail.as_bytes().get(2) == Some(&(c as u8))
                        {
                            let count = tail.bytes().take_while(|&b| b == c as u8).count();
                            let body = 2 * (count / 4) + usize::from(count % 4 == 3);
                            let literal = (count % 4) % 3;
                            let role = Inline::Mark(if c == '~' { "sub" } else { "sup" }.into());
                            self.out.push(&tail[..body], at, &f.marks, role, &f.attrs, None);
                            if literal > 0 {
                                self.emit(&tail[..literal], at + body, f);
                            }
                            size = Some(count);
                        } else if c == '~' && (tail.starts_with("~\\eqref{") || tail.starts_with("~\\ref{")) {
                            self.emit("\u{a0}", at, f);
                            size = Some(1);
                        } else if let Some((marker, body, len, literals)) = {
                            // An escaped mark is a sign beside the run, not part of it.
                            let escaped = before == Some(c) && raw[..pos - 1].ends_with('\\');
                            let plus = self.opts.has(OPT_PLUS_UNDERLINE);
                            if self.opts.balloon {
                                let before = before.filter(|_| !escaped);
                                balloon::delimiter(tail, before, plus, &mut self.fuel).map(|(marker, body, len)| {
                                    (marker, body, len, body.bytes().take_while(|&b| b == c as u8).count())
                                })
                            } else {
                                let before = if escaped { Some('\u{e100}') } else { before };
                                let pieces = self.pieces.within(tail);
                                delimiter(tail, before, plus, pieces, &mut self.fuel)
                                    .or_else(|| uneven(tail, before, pieces, &mut self.fuel).filter(|_| c == '*'))
                                    .filter(|d| !base.marks.bold || d.0.len() < 2 || !matches!(c, '*' | '_'))
                            }
                        } {
                            let mut inner = base.clone();
                            match marker {
                                "**" | "__" => inner.marks.bold = true,
                                "*" | "_" => inner.marks.italic = true,
                                "***" | "___" => {
                                    inner.marks.bold = true;
                                    inner.marks.italic = true;
                                }
                                "~~" => inner.marks.strike = true,
                                "++" => inner.marks.underline = true,
                                "^" | "~" => {
                                    address(base, &mut inner.attrs);
                                    inner.role = Inline::Mark(if c == '^' { "sup" } else { "sub" }.into());
                                }
                                _ => (),
                            }
                            if literals > 0 {
                                self.literal(&body[..literals], at, &inner);
                            }
                            self.scan(&body[literals..], at + marker.len() + literals, &inner, depth + 1);
                            size = Some(len);
                        }
                    }
                    _ => (),
                }
            }
            let take = if let Some(n) = size {
                n
            } else {
                let mut end = c.len_utf8();
                for (i, ch) in tail.char_indices().skip(1) {
                    if " \t\u{c}\x60$\\[:{@<*_~^+".contains(ch) || tail[i..].starts_with("![") || self.at_edge(ch) {
                        break;
                    }
                    end = i + ch.len_utf8();
                }
                self.emit(&tail[..end], at, f);
                end
            };
            at += units(&tail[..take]) + self.skipped() - skipped;
            pos += take;
        }
    }

    fn find(&mut self, s: &str, c: char) -> Option<usize> {
        let i = s.find(c);
        self.fuel = self.fuel.saturating_sub(i.unwrap_or(s.len()));
        i
    }

    /// The end of a picture written inside a sentence, which 1.x leaves out.
    /// Only a picture alone on its line is set.
    fn picture(&mut self, t: &str) -> Option<usize> {
        let end = 1 + close(&t[1..], '[', ']', &mut self.fuel)?;
        let suffix = &t[end + 1..];
        let stop = match gfm::target(suffix.strip_prefix('(').map(|_| suffix)?) {
            Some((_, stop)) => stop,
            None => self.find(suffix, ')')? + 1,
        };
        Some(end + 1 + stop)
    }

    /// Whether `[words](url)`, `[words][id]`, `[id][]` or `[id]` starts here.
    fn leads(&self, text: &str, suffix: &str, before: Option<char>) -> bool {
        suffix.starts_with('(') && !text.is_empty()
            || self.opts.has(postext_parse::arena::OPT_GFM)
                && !matches!(before, Some(':' | '!' | ']'))
                && !suffix.starts_with('{')
                && !self.opts.links.is_empty()
                && !text.starts_with('[')
                && !text.trim().is_empty()
                && (suffix.starts_with('[') || self.opts.links.contains_key(&gfm::key(text)))
    }

    /// The address of a link and its length. One that is not well formed ends
    /// at the first `)` and leads nowhere.
    fn address<'s>(&mut self, text: &str, suffix: &'s str) -> Option<(Option<&'s str>, usize)>
    where
        Self: 's,
    {
        if suffix.starts_with('(') {
            return Some(match gfm::target(suffix) {
                Some((url, stop)) if !url.is_empty() => (Some(url), stop),
                _ => (None, self.find(suffix, ')').filter(|&i| i > 1)? + 1),
            });
        }
        let (raw, stop) = if suffix.starts_with('[') {
            let stop = close(suffix, '[', ']', &mut self.fuel)?;
            (&suffix[1..stop], stop + 1)
        } else {
            ("", 0)
        };
        Some((Some(self.opts.links.get(&gfm::key(if raw.is_empty() { text } else { raw }))?.as_str()), stop))
    }

    /// Whether `[@key]` and `@key` cite here. A heading and the words of a
    /// design print them as they are written.
    fn cites(&self) -> bool {
        self.opts.cites && !matches!(self.context, Context::Heading | Context::Design)
    }

    /// Whether these brackets cite.
    fn cluster(&self, text: &str, suffix: &str, before: Option<char>) -> bool {
        self.cites()
            && !self.opts.balloon
            && text.contains('@')
            // Brackets side by side hold a name and not a note of their own.
            && !matches!(before, Some(']' | '!'))
            && !suffix.starts_with(['[', '{', '('])
            && !suffix.strip_prefix(':').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()))
            && text.split(';').all(|part| crate::citations::cluster_item(part.trim()).is_some())
    }

    /// The length of a citation in the sentence, `@key` or `@key [p. 3]`.
    fn narrative(&mut self, tail: &str, before: Option<char>) -> Option<usize> {
        if !self.cites() || matches!(before, Some('@' | ']' | '-')) {
            return None;
        }
        let end = crate::citations::key(&tail[1..])?.len() + 1;
        let rest = &tail[end..];
        if let Some(after) = rest.strip_prefix(char::is_whitespace).unwrap_or(rest).strip_prefix('[')
            && let Some(n) = self.find(after, ']')
            && !after[..n].contains('@')
            && !after[..n].trim().is_empty()
            // A note called after the key is no locator.
            && self.call(&rest[rest.len() - after.len() - 1..]).is_none()
            && !after[n + 1..].starts_with(['(', '{', '['])
        {
            return Some(end + rest.len() - after.len() + n + 1);
        }
        Some(end)
    }

    /// The note that `[^id]` calls here, where calls are read.
    fn call<'s>(&self, t: &'s str) -> Option<&'s str> {
        let read = self.opts.calls && self.context != Context::Heading && self.context != Context::Design;
        t.strip_prefix("[^").filter(|_| read)?.split_once(']').map(|(id, _)| id).filter(|id| valid_id(id))
    }

    fn bracket(&mut self, t: &str, before: Option<char>, at: usize, f: &Format, depth: u8) -> Option<usize> {
        let end = close(t, '[', ']', &mut self.fuel)?;
        let text = &t[1..end];
        let suffix = &t[end + 1..];
        if self.context == Context::Term && !suffix.starts_with('(') {
            return None;
        }
        if self.opts.exercise.get()
            && let Some(inner) = text.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
        {
            let mut used = end + 1;
            let mut props = Attributes::new();
            if suffix.starts_with('{')
                && let Some(close) = self.find(suffix, '}')
            {
                used += close + 1;
                props = attrs(&suffix[1..close]);
            }
            self.object("\u{e1a0}", at..at + units(&t[..used]), Inline::Object("gap".into(), inner.into()), f, props);
            return Some(used);
        }
        if let Some(id) = self.call(t) {
            self.object("\u{e1a6}", at..at + units(&t[..=end]), Inline::Footnote(id.into()), f, Attributes::new());
        } else if let Some((role, attrs)) = cross_reference(text) {
            self.object("\u{2063}", at..at + units(&t[..=end]), role, f, attrs);
        } else if self.leads(text, suffix, before) {
            let (url, stop) = self.address(text, suffix)?;
            let Some(url) = url else {
                self.scan(text, at + 1, f, depth + 1);
                return Some(end + 1 + stop);
            };
            self.scan(text, at + 1, &crossing::linked(f, url), depth + 1);
            return Some(end + 1 + stop);
        } else if self.cluster(text, suffix, before) {
            let source = &t[..=end];
            self.object("\u{e1a9}", at..at + units(source), Inline::Citation(source.into()), f, Attributes::new());
        } else {
            return None;
        }
        Some(end + 1)
    }

    /// `{base|reading}`. The words of the base are read like any others.
    fn ruby(&mut self, t: &str, at: usize, f: &Format, depth: u8) -> Option<usize> {
        let Some((bar, end)) = self.short_reading(t) else { return self.barred(t, at, f) };
        let (base, rt) = (&t[1..bar], &t[bar + 1..end]);
        let start = self.out.reading_start();
        let outer = std::mem::replace(&mut self.short, true);
        self.scan(base, at + 1, &f.base(), depth + 1);
        self.short = outer;
        self.out.reading(start, &bars(rt), &f.attrs, (&f.role, &f.attrs));
        Some(end + 1)
    }

    /// `{base\|words}`. The bar is text, and its backslash is not printed.
    fn barred(&mut self, t: &str, at: usize, f: &Format) -> Option<usize> {
        let end = self.find(t, '}')?;
        let (base, _) = t[1..end].split_once('|').filter(|(base, rest)| base.ends_with('\\') && !rest.is_empty())?;
        if base.contains('{') || !base.chars().any(is_ruby_base_char) {
            return None;
        }
        let from = base.len();
        self.emit("{", at, f);
        self.scan(&base[..from - 1], at + 1, f, 1);
        self.emit("|", at + 1 + units(base), f);
        Some(from + 2)
    }

    /// The attributes in the braces after the words of a mark. Braces that
    /// never close are text.
    fn blob<'s>(&mut self, t: &'s str, name: &str) -> Option<&'s str> {
        let end = self.find(t, '}')?;
        let blob = &t[1..end];
        (!blob.contains(['\n', '\u{2028}']) && !(annotated(name) && blob.contains('{'))).then_some(blob)
    }

    fn mark(&mut self, t: &str, at: usize, f: &Format, depth: u8) -> Option<usize> {
        let rest = t[1..].trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let name = &t[1..t.len() - rest.len()];
        if self.context == Context::Term && matches!(name, "ref" | "chip" | "conum" | "swatch" | "tab" | "icon") {
            return None;
        }
        if name == "tab" && !rest.starts_with('{') {
            // `:tab` before a letter is text.
            if rest.starts_with(char::is_alphabetic) {
                return None;
            }
            self.object("\t", at..at + 4, Inline::Mark(name.into()), f, Attributes::new());
            return Some(4);
        }
        if !matches!(
            name,
            "ref"
                | "chip"
                | "conum"
                | "swatch"
                | "ruby"
                | "mark"
                | "tab"
                | "tcy"
                | "upright"
                | "sideways"
                | "name"
                | "span"
                | "book"
                | "kunten"
                | "warichu"
                | "ltr"
                | "rtl"
                | "dots"
                | "smallcaps"
                | "underline"
                | "sideline"
                | "icon"
        ) {
            return None;
        }
        let mut n = name.len() + 1;
        let text = if rest.starts_with('[') {
            let end = if matches!(name, "chip" | "conum") {
                pairs::label(rest, &mut self.fuel)?
            } else {
                close(rest, '[', ']', &mut self.fuel)?
            };
            n += end + 1;
            Some(&rest[1..end])
        } else {
            None
        };
        // Some marks take no attributes, and a word with its reading after the
        // words of a mark is text.
        let has_attrs = t[n..].starts_with('{')
            && !matches!(name, "tcy" | "upright" | "sideways" | "smallcaps" | "underline")
            && !((self.opts.balloon && !matches!(name, "chip" | "conum") || annotated(name))
                && balloon::compact_ruby(&t[n..]));
        let blob = if has_attrs { self.blob(&t[n..], name) } else { None };
        if has_attrs && blob.is_none() && text.is_none() {
            return None;
        }
        n += blob.map_or(0, |blob| blob.len() + 2);
        let mut props = blob.map(attrs).unwrap_or_default();
        if matches!(name, "chip" | "swatch" | "conum" | "icon") {
            // Reserve href for an enclosing Markdown link. The object
            // itself owns the one-unit replacement and its attributes.
            address(f, &mut props);
        }
        let range = at..at + units(&t[..n]);
        let inner_at = at + name.len() + 2;
        match name {
            "ref" if text.is_none() => {
                let id = props.get("id").filter(|s| !s.is_empty())?.as_str().into();
                self.object("\u{2063}", range, Inline::Reference(id), f, props);
            }
            "tab" => self.object("\t", range, Inline::Mark(name.into()), f, props),
            "swatch" if text.is_none() && props.get("color").is_some_and(|s| !s.trim().is_empty()) => {
                self.object("\u{2064}", range, Inline::Object(name.into(), "".into()), f, props)
            }
            // An unfilled box still needs at least one authored space.
            // Keep the entire empty spelling literal, including attributes.
            "chip" if text == Some("") => self.emit(&t[..n], at, f),
            // The number of a callout has one to four digits.
            "conum"
                if text.is_some_and(|s| {
                    let s = s.trim();
                    !(1..=4).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_digit())
                }) =>
            {
                self.emit(&t[..n], at, f)
            }
            "chip" | "conum" => self.object("\u{e1a0}", range, Inline::Object(name.into(), text?.into()), f, props),
            "icon"
                if self.opts.icons
                    && text.is_some()
                    && (["resource", "glyph"].iter().any(|k| props.get(*k).is_some_and(|v| !v.trim().is_empty()))
                        || props.contains_key("line")) =>
            {
                let alt = unescaped(text?).split_whitespace().collect::<Vec<_>>().join(" ");
                self.object("\u{2064}", range, Inline::Object(name.into(), alt.into()), f, props);
            }
            "icon" if text.is_some() && blob.is_some() => {
                self.annotations.push(Annotation {
                    name: name.into(),
                    label: text?.into(),
                    attrs: props,
                    range: range.start as i64..range.end as i64,
                    anchor: inner_at as i64,
                });
                // One with nothing to draw stands as written. Its words are
                // read like any others.
                let (open, close) = (name.len() + 2, name.len() + 2 + text?.len());
                self.emit(&t[..open], at, f);
                self.scan(text?, inner_at, f, depth + 1);
                self.emit(&t[close..n], at + units(&t[..close]), f);
            }
            _ => {
                let body = text.filter(|s| !s.is_empty())?;
                let mut inner = f.clone();
                inner.attrs = props;
                annotations::enclose(name, inner_at, &f.attrs, &mut inner.attrs);
                address(f, &mut inner.attrs);
                match name {
                    "underline" => inner.marks.underline = true,
                    "ruby" => {
                        let Some(rt) = inner.attrs.get("rt") else {
                            self.scan(body, inner_at, f, depth + 1);
                            return Some(n);
                        };
                        let start = self.out.reading_start();
                        // Prevent the base from merging with preceding text.
                        let outer = std::mem::replace(&mut self.short, false);
                        self.scan(body, inner_at, &f.base(), depth + 1);
                        self.short = outer;
                        self.out.reading(start, rt, &inner.attrs, (&f.role, &f.attrs));
                        return Some(n);
                    }
                    "ref" | "swatch" | "icon" => return None,
                    _ => {
                        // A nested reference or link has its own role. Keep
                        // the surrounding small capitals on its marks too.
                        if name == "smallcaps" {
                            inner.marks.small_caps = true;
                        }
                        if name == "span" {
                            let id = inner.attrs.get("style").map_or("", |s| s.trim());
                            inner.marks.character = Some(id.into());
                        }
                        inner.role = Inline::Mark(name.into())
                    }
                }
                let mark = if matches!(name, "rtl" | "ltr")
                    && let Some(spans) = self.isolates.as_deref_mut()
                {
                    let i = spans.len();
                    spans.push(super::Isolate { rtl: name == "rtl", range: self.out.position()..self.out.position() });
                    Some(i)
                } else {
                    None
                };
                self.scan(body, inner_at, &inner, depth + 1);
                if let Some(i) = mark
                    && let Some(spans) = self.isolates.as_deref_mut()
                {
                    spans[i].range.end = self.out.position();
                }
            }
        }
        Some(n)
    }
}

/// A mark on words that can have a reading of their own after it.
fn annotated(name: &str) -> bool {
    matches!(name, "dots" | "name" | "book" | "ruby" | "warichu" | "ltr" | "rtl" | "sideline" | "kunten" | "span")
}

/// Words and objects in a mark keep the address of the link around it. One that
/// an author writes in the attributes is none.
fn address(f: &Format, attrs: &mut Attributes) {
    let url = match &f.role {
        Inline::Link(url) => Some(url.to_string()),
        Inline::Mark(_) => f.attrs.get("href").cloned(),
        _ => None,
    };
    match url {
        Some(url) => _ = attrs.insert("href".into(), url),
        None => _ = attrs.remove("href"),
    }
}

#[cfg(test)]
mod tests {
    use super::{super::Parser, flanks};
    use serde_json::Value;

    #[test]
    fn prices_in_a_cell_are_text_and_formulas_are_not() {
        let read = |raw: &str| Parser::snippet(raw, &Value::Null).value.to_string();
        for text in ["Free on orders of $40 or more, otherwise $4.50", "$5 to $10", "a $ b $", "only $x"] {
            assert_eq!(read(text), text);
        }
        assert_eq!(read("$x$ and $y$, or $5"), "\u{fffc} and \u{fffc}, or $5");
        assert_eq!(Parser::cell("$4 or $5: $a$", &Value::Null).value.to_string(), "\u{fffc}");
    }

    #[test]
    fn the_last_asterisks_of_a_run_close_it() {
        let read = |raw: &str| Parser::snippet(raw, &Value::Null).value.to_string();
        assert_eq!(read("the star **Sagittarius A*** and"), "the star Sagittarius A* and");
        assert_eq!(read("*a** b"), "a* b");
        assert_eq!(read("**a *b*** c"), "a b c");
        assert_eq!(read("***a*** b"), "a b");
        assert_eq!(read("**a** b **c**"), "a b c");
    }

    #[test]
    fn asterisks_left_over_are_text_of_the_emphasis() {
        let read = |raw: &str| {
            let text = Parser::snippet(raw, &Value::Null);
            let marks = text.spans.iter().map(|s| (s.range.end, s.marks.bold, s.marks.italic)).collect::<Vec<_>>();
            (text.value.to_string(), marks)
        };
        assert_eq!(read("***a**"), ("*a".into(), vec![(2, true, false)]));
        assert_eq!(read("**a*"), ("*a".into(), vec![(2, false, true)]));
        assert_eq!(read("****a****"), ("*a*".into(), vec![(3, true, true)]));
        assert_eq!(read(r"\***a**"), ("*a".into(), vec![(1, false, false), (2, true, false)]));
        assert_eq!(read("** a**").0, "** a**");
    }

    #[test]
    fn an_asterisk_that_is_a_letter_stays_beside_the_marks() {
        let read = |raw: &str| Parser::snippet(raw, &Value::Null);
        let text = read(r"the **pOH\*** of");
        assert_eq!(&*text.value, "the pOH* of");
        assert!(text.spans.iter().any(|s| s.marks.bold && s.range == (4..8)));
        // The complete outer pair distinguishes this from `***a**`
        // above. The former 1.x reading ("*x y*") left two markers.
        let text = read("***x** y*");
        assert_eq!(&*text.value, "x y");
        assert!(text.spans.iter().all(|s| s.marks.italic));
        assert!(text.spans.iter().any(|s| s.marks.bold && s.range == (0..1)));
    }

    #[test]
    fn asterisks_beside_punctuation_need_an_open_side() {
        assert!(flanks(Some('a'), Some('b')) && flanks(Some(' '), Some('«')) && flanks(None, Some('(')));
        assert!(!flanks(Some('a'), Some('(')) && !flanks(Some('1'), Some('»')));
        assert!(flanks(Some('漢'), Some('（')) && flanks(Some('a'), Some('、')));
        assert!(flanks(Some('다'), Some('?')) && flanks(Some('ｶ'), Some('(')));
    }
}
