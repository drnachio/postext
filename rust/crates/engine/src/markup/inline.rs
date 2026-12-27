//! Inline reader for runs the compact arena leaves to its caller. Every
//! transformation emits its source position at the same time as the text.
mod balloon;
use super::{Annotation, Attributes, Block, BlockKind, Inline, Marks, Options, extended::attrs, gfm, text::Builder};
use crate::style::annotations;
use postext_parse::arena::OPT_PLUS_UNDERLINE;
use postext_parse::edges::{is_ruby_base_char, trim_line};
use postext_parse::utf16::utf16_len;
use std::ops::Range;

fn units(s: &str) -> usize {
    utf16_len(s.as_bytes()) as usize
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

impl Default for Format {
    fn default() -> Self {
        Self { marks: Marks::default(), role: Inline::Text, attrs: Attributes::new() }
    }
}

fn east(c: char) -> bool {
    matches!(c as u32,0x3000..=0x30ff|0x3400..=0x9fff|0xf900..=0xfaff|0xff01..=0xff60|0x20000..=0x323af)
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
        let lead = line.find(t).unwrap_or_default();
        let begin = start + units(&line[..lead]);
        if let Some((at, hard, glue)) = previous {
            let (empty, spaced) = match &joined {
                Some(j) => (j.text.is_empty(), j.text.ends_with(' ')),
                None => (builder.is_empty(), builder.ends_with(' ')),
            };
            let kept = opts.config["bodyText"]["hardLineBreaks"] != false;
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
        let mut hard = opts.space_breaks && line.ends_with("  ") && !t.is_empty();
        let mut break_at = None;
        if source.ends_with('\n') && t.ends_with('\\') && (!opts.balloon || line.ends_with('\\') || t.ends_with("\\\\"))
        {
            break_at = Some(begin + units(t) - if t.ends_with("\\\\") { 2 } else { 1 });
            hard = true;
            t = t.strip_suffix("\\\\").or_else(|| t.strip_suffix('\\')).unwrap().trim_end();
        }
        if t.ends_with('}')
            && let Some((words, blob)) = t[..t.len() - 1].rsplit_once(" {")
            && blob.contains("breaks")
            && let Some(value) = attrs(blob).remove("breaks")
        {
            item.attrs.insert("breaks".to_owned(), value);
            t = words.trim_end();
        }
        if let Some(j) = &mut joined {
            j.lines.push(j.units);
            j.push(t, begin);
        } else {
            append_line(&mut builder, &mut annotations, t, begin, opts, context, &[], isolates.as_deref_mut());
        }
        previous = Some((break_at.unwrap_or(begin + units(t)), hard, t.trim_end_matches(['*', '_']).ends_with(east)));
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

#[derive(Clone, Copy, PartialEq)]
enum Context {
    Design,
    Body,
    Heading,
    Snippet,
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
    let mut reader = Reader { out, annotations, isolates, opts, context, starts, fuel };
    reader.scan(raw, at, &Format::default(), 0);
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
    fuel: usize,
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
        || outer.is_none_or(|c| c.is_whitespace() || mark(c) || east(c))
}

/// The first asterisk from `from` on that stands alone and can close an
/// emphasis.
fn lone_star(s: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(found) = s[at..].find('*') {
        let star = at + found;
        let run = s[star..].bytes().take_while(|&b| b == b'*').count();
        let inner = s[..star].chars().next_back();
        if run == 1
            && inner.is_some_and(|c| c != '\\' && !c.is_whitespace())
            && flanks(s[star + 1..].chars().next(), inner)
        {
            return Some(star);
        }
        at = star + run;
    }
    None
}

fn delimiter<'a>(
    s: &'a str,
    before: Option<char>,
    plus: bool,
    budget: &mut usize,
) -> Option<(&'a str, &'a str, usize)> {
    let first = s.chars().next()?;
    let count = s.bytes().take_while(|&b| b == first as u8).take(4).count();
    let valid = match first {
        '*' | '_' => count <= 3,
        '~' => count <= 2,
        '^' => count == 1,
        '+' => plus && count == 2,
        _ => false,
    };
    if !valid || s.len() <= count || before == Some(first) {
        return None;
    }
    let rest = &s[count..];
    if rest.starts_with(char::is_whitespace) {
        return None;
    }
    if first == '*' && !flanks(before, rest.chars().next()) {
        return None;
    }
    if first == '_' && before.is_some_and(|c| c.is_alphanumeric() && !east(c)) {
        return None;
    }
    if first == '~'
        && count == 1
        && before.is_some_and(|c| {
            c.is_ascii_digit() && rest.starts_with(|n: char| n.is_ascii_digit()) || east(c) && rest.starts_with(east)
        })
    {
        return None;
    }
    if count == 3
        && !rest.contains(&s[..count])
        && let Some(k) = rest.find(&s[..2])
        && k > 1
        && rest[..k].contains(first)
    {
        return Some((&s[..2], &s[2..3 + k], 5 + k));
    }
    if first == '*'
        && count == 3
        && !rest.contains("***")
        && let Some(k) = rest.find("**").filter(|&k| k > 0 && !rest[..k].contains('*'))
        && let Some(end) = lone_star(rest, k + 2)
    {
        return Some((&s[..1], &s[1..3 + end], 4 + end));
    }
    let end = closing(rest, &s[..count], budget)?;
    Some((&s[..count], &rest[..end], 2 * count + end))
}

/// Emphasis that a run of asterisks opens with only some of them. The rest are
/// text at its start, and the last number says how many: `***a**` is a star and
/// a bold a.
fn uneven<'a>(s: &'a str, before: Option<char>, budget: &mut usize) -> Option<(&'a str, &'a str, usize, usize)> {
    let run = s.bytes().take_while(|&b| b == b'*').count();
    let rest = &s[run..];
    let inner = rest.chars().next().filter(|c| !c.is_whitespace())?;
    if run < 2 || before == Some('*') || !flanks(before, Some(inner)) {
        return None;
    }
    (1..=(run - 1).min(3)).rev().find_map(|count| {
        let end = closing(rest, &s[..count], budget)?;
        Some((&s[..count], &s[count..run + end], run + end + count, run - count))
    })
}

/// Where the text of an emphasis opened by `marker` ends in `rest`.
fn closing(rest: &str, marker: &str, budget: &mut usize) -> Option<usize> {
    let (first, count) = (marker.chars().next()?, marker.len());
    let mut last = 0;
    for (end, _) in rest.match_indices(marker) {
        *budget = budget.checked_sub(end - last + 1)?;
        last = end;
        let words = &rest[..end];
        // The last asterisks of a run close it. The ones before them are
        // text, or close an emphasis inside.
        let more = if first == '*' { rest[end + count..].bytes().take_while(|&b| b == b'*').count() } else { 0 };
        // An escaped asterisk is text and the run starts after it.
        let escaped = first == '*' && more > 0 && words.ends_with('\\');
        let end = end + more;
        let body = &rest[..end];
        let tail = &rest[end + count..];
        if words.is_empty()
            || !escaped && words.ends_with(['\\', first])
            || words.ends_with(char::is_whitespace)
            || tail.starts_with(first)
        {
            continue;
        }
        if first == '_' && tail.starts_with(|c: char| c.is_alphanumeric() && !east(c)) {
            continue;
        }
        let inner = if escaped { Some(first) } else { words.chars().next_back() };
        if first == '*' && !flanks(tail.chars().next(), inner) {
            continue;
        }
        if first == '^' && matches!(body, "_" | "o" | "O") {
            return None;
        }
        if count == 1 && matches!(first, '_' | '*') && (body.contains("**") || body.contains("__")) {
            return None;
        }
        return Some(end);
    }
    *budget = budget.saturating_sub(rest.len() - last);
    None
}

impl Reader<'_, '_> {
    fn object(&mut self, mark: &str, range: Range<usize>, role: Inline, format: &Format, mut attrs: Attributes) {
        attrs.extend(annotations::inherited(&format.attrs));
        self.out.push(mark, range.start, &format.marks, role, &attrs, Some(range));
    }

    fn emit(&mut self, s: &str, at: usize, f: &Format) {
        self.out.push(s, at, &f.marks, f.role.clone(), &f.attrs, None);
    }

    fn scan(&mut self, raw: &str, mut at: usize, f: &Format, depth: u8) {
        if depth >= 24 || self.fuel == 0 {
            self.emit(raw, at, f);
            return;
        }
        let mut pos = 0;
        while pos < raw.len() {
            let tail = &raw[pos..];
            let before = raw[..pos].chars().next_back();
            let c = tail.chars().next().unwrap();
            let mut size = None;
            if self.fuel > 0 {
                match c {
                    '\\' if self.context == Context::Design => {
                        if let Some(next) = tail[1..].chars().next()
                            && "*_^~+`@".contains(next)
                        {
                            self.emit(&tail[1..2], at + 1, f);
                            size = Some(2);
                        }
                    }
                    _ if self.context == Context::Design && !"*_~^".contains(c) => (),
                    ' ' => {
                        let after = tail.trim_start_matches(' ');
                        size = Some(tail.len() - after.len());
                        if !self.out.is_empty()
                            && !(self.opts.balloon && (self.out.ends_with('\u{2028}') || after.starts_with('\u{2028}')))
                            && !self.out.ends_with(' ')
                            && !self.out.ends_with('\t')
                            && !after.starts_with('\t')
                            && !after.starts_with(":tab")
                            && !after.starts_with("\\\\ ")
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
                    '\x60' => {
                        // When block fences are disabled the inline reader
                        // consumes each triple as a literal backtick enclosed
                        // by two delimiters. Keep the first source positions,
                        // as in the 1.x map for repeated punctuation.
                        let triples = tail.bytes().take_while(|&b| b == b'\x60').count() / 3;
                        if triples > 0 {
                            self.emit(&tail[..triples], at, f);
                            size = Some(3 * triples);
                        } else if let Some(i) = self.find(&tail[1..], '\x60')
                            && i > 0
                        {
                            let inner = &tail[1..1 + i];
                            let mut attributes = f.attrs.clone();
                            if let Inline::Link(url) = &f.role {
                                attributes.insert("href".into(), url.to_string());
                            }
                            let role = if self.opts.balloon { Inline::Text } else { Inline::Code };
                            self.out.code(inner, at + 1, &f.marks, &attributes, role);
                            size = Some(i + 2);
                        }
                    }
                    // A pair at the start of a token is literal here. The
                    // same two characters between $x$ and $y$ are a close
                    // and a fresh open and belong to separate objects.
                    '$' if tail.starts_with("$$") => {
                        self.emit("$$", at, f);
                        size = Some(2);
                    }
                    '$' => {
                        let end = if self.opts.prices {
                            formula(tail, &mut self.fuel)
                        } else {
                            close(tail, '$', '$', &mut self.fuel)
                        };
                        if let Some(end) = end
                            && end > 1
                            && !tail[..end].contains(['\n', '\u{2028}'])
                        {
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
                        }
                    }
                    '\\' => size = self.backslash(tail, at, f, pos == 0 || self.starts.binary_search(&at).is_ok()),
                    '!' if tail.starts_with("![") => {
                        size = self.picture(tail);
                        if size.is_some() && tail.trim_end().len() == size.unwrap_or(0) {
                            self.out.trim_space();
                        }
                    }
                    '[' => size = self.bracket(tail, before, at, f, depth),
                    ':' if before != Some(':') => size = self.mark(tail, at, f, depth),
                    '{' => size = self.ruby(tail, at, f),
                    '@' if self.opts.balloon
                        && !before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '\\')) =>
                    {
                        if let Some((role, attrs, len)) = balloon::reference(tail) {
                            self.object("\u{2063}", at..at + units(&tail[..len]), role, f, attrs);
                            size = Some(len);
                        }
                    }
                    '@' if !self.opts.balloon
                        && !before.is_some_and(|v| {
                            (v.is_alphanumeric() && !crate::citations::east(v))
                                || matches!(v, '_' | '\\' | '@' | ']' | '-')
                        }) =>
                    {
                        let token = tail
                            .split(|ch: char| !(ch.is_alphanumeric() || "@_.:-".contains(ch)))
                            .next()
                            .unwrap_or("")
                            .trim_end_matches(['.', ':', '-']);
                        if let Some((role, attrs)) = cross_reference(token) {
                            self.object("\u{2063}", at..at + units(token), role, f, attrs);
                            size = Some(token.len());
                        } else if let Some(key) = crate::citations::key(&tail[1..]) {
                            let mut end = key.len() + 1;
                            let rest = &tail[end..];
                            if let Some(after) =
                                rest.strip_prefix(char::is_whitespace).unwrap_or(rest).strip_prefix('[')
                                && let Some(n) = self.find(after, ']')
                                && !after[..n].contains('@')
                                && !after[n + 1..].starts_with(['(', '{', '['])
                            {
                                end += rest.len() - after.len() + n + 1;
                            }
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
                                delimiter(tail, before, plus, &mut self.fuel)
                                    .map(|(marker, body, len)| (marker, body, len, 0))
                                    .or_else(|| uneven(tail, before, &mut self.fuel).filter(|_| c == '*'))
                            }
                        } {
                            let mut inner = f.clone();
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
                                    address(f, &mut inner.attrs);
                                    inner.role = Inline::Mark(if c == '^' { "sup" } else { "sub" }.into());
                                }
                                _ => (),
                            }
                            if literals > 0 {
                                self.emit(&body[..literals], at, &inner);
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
                    if " \t\x60$\\[:{@<*_~^+".contains(ch) || tail[i..].starts_with("![") {
                        break;
                    }
                    end = i + ch.len_utf8();
                }
                self.emit(&tail[..end], at, f);
                end
            };
            at += units(&tail[..take]);
            pos += take;
        }
    }

    fn find(&mut self, s: &str, c: char) -> Option<usize> {
        let i = s.find(c);
        self.fuel = self.fuel.saturating_sub(i.unwrap_or(s.len()));
        i
    }

    fn backslash(&mut self, t: &str, at: usize, f: &Format, leading: bool) -> Option<usize> {
        if let Some(rest) = t.strip_prefix("\\\\")
            && (self.context != Context::Body || rest.starts_with([' ', '\t']))
            && (self.context == Context::Heading || self.opts.config["bodyText"]["hardLineBreaks"] != false)
        {
            self.emit("\u{2028}", at, f);
            return Some(t.len() - rest.trim_start_matches([' ', '\t']).len());
        }
        if let Some(rest) = t.strip_prefix("\\ref{").or_else(|| t.strip_prefix("\\eqref{")) {
            let end = self.find(rest, '}')?;
            let n = t.len() - rest.len() + end + 1;
            let id = &rest[..end];
            let mut attrs = Attributes::new();
            if !t.starts_with("\\eqref{") {
                attrs.insert("style".into(), "number".into());
            }
            self.object("\u{2063}", at..at + units(&t[..n]), Inline::Reference(id.into()), f, attrs);
            return Some(n);
        }
        let next = t[1..].chars().next()?;
        // The mark of a picture written as text.
        if t.starts_with("\\![") {
            self.emit("!", at + 1, f);
            return Some(2);
        }
        // The colon of a directive written as text.
        if next == ':' && t[2..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            self.emit(":", at + 1, f);
            return Some(2);
        }
        if "*_^~+\x60@$[]{}".contains(next) || leading && "-#>:".contains(next) {
            self.emit(&t[1..1 + next.len_utf8()], at + 1, f);
            return Some(1 + next.len_utf8());
        }
        None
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

    fn bracket(&mut self, t: &str, before: Option<char>, at: usize, f: &Format, depth: u8) -> Option<usize> {
        let end = close(t, '[', ']', &mut self.fuel)?;
        let text = &t[1..end];
        let suffix = &t[end + 1..];
        if self.opts.exercise > 0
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
        if !self.opts.balloon
            && let Some(id) = text.strip_prefix('^').filter(|s| valid_id(s))
        {
            self.object("\u{e1a6}", at..at + units(&t[..=end]), Inline::Footnote(id.into()), f, Attributes::new());
        } else if let Some((role, attrs)) = cross_reference(text) {
            self.object("\u{2063}", at..at + units(&t[..=end]), role, f, attrs);
        } else if suffix.starts_with('(') && !text.is_empty()
            || self.opts.has(postext_parse::arena::OPT_GFM)
                && !matches!(before, Some(':' | '!' | ']'))
                && !suffix.starts_with('{')
                && !self.opts.links.is_empty()
                && !text.starts_with('[')
                && !text.trim().is_empty()
                && (suffix.starts_with('[') || self.opts.links.contains_key(&gfm::key(text)))
        {
            // `[words](url)`, `[words][id]`, `[id][]` or `[id]`. An address
            // that is not well formed ends at the first `)` and leads nowhere.
            let (url, stop) = if suffix.starts_with('(') {
                match gfm::target(suffix) {
                    Some((url, stop)) if !url.is_empty() => (Some(url), stop),
                    _ => (None, self.find(suffix, ')').filter(|&i| i > 1)? + 1),
                }
            } else {
                let (raw, stop) = if suffix.starts_with('[') {
                    let stop = close(suffix, '[', ']', &mut self.fuel)?;
                    (&suffix[1..stop], stop + 1)
                } else {
                    ("", 0)
                };
                (Some(self.opts.links.get(&gfm::key(if raw.is_empty() { text } else { raw }))?.as_str()), stop)
            };
            let Some(url) = url else {
                self.scan(text, at + 1, f, depth + 1);
                return Some(end + 1 + stop);
            };
            let mut inner = f.clone();
            // Raised words stay raised in a link.
            match &f.role {
                Inline::Mark(name) if matches!(&**name, "sup" | "sub") => {
                    inner.attrs.insert("href".into(), url.into());
                }
                _ => inner.role = Inline::Link(url.into()),
            }
            self.scan(text, at + 1, &inner, depth + 1);
            return Some(end + 1 + stop);
        } else if suffix.starts_with("{#")
            && let Some(stop) = self.find(suffix, '}')
        {
            let n = end + stop + 2;
            self.annotations.push(Annotation {
                name: "anchor".into(),
                label: text.into(),
                attrs: attrs(&suffix[1..stop]),
                range: at as i64..(at + units(&t[..n])) as i64,
                anchor: at as i64 + 1,
            });
            self.scan(text, at + 1, f, depth + 1);
            return Some(n);
        } else if !self.opts.balloon
            && text.contains('@')
            && text.split(';').all(|part| crate::citations::cluster_item(part.trim()).is_some())
        {
            let source = &t[..=end];
            self.object("\u{e1a9}", at..at + units(source), Inline::Citation(source.into()), f, Attributes::new());
        } else {
            return None;
        }
        Some(end + 1)
    }

    fn ruby(&mut self, t: &str, at: usize, f: &Format) -> Option<usize> {
        let end = self.find(t, '}')?;
        let (base, rt) = t[1..end].split_once('|')?;
        if base.is_empty() || !base.chars().all(is_ruby_base_char) || rt.trim().is_empty() || rt.contains('{') {
            return None;
        }
        let start = self.out.reading_start();
        self.out.push(base, at + 1, &f.marks, Inline::Ruby("".into(), true), &f.attrs, None);
        self.out.reading(start, rt, &f.attrs, &f.role);
        Some(end + 1)
    }

    fn mark(&mut self, t: &str, at: usize, f: &Format, depth: u8) -> Option<usize> {
        let rest = t[1..].trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let name = &t[1..t.len() - rest.len()];
        if name == "tab" && !rest.starts_with('{') {
            self.object("\t", at..at + 4, Inline::Mark(name.into()), f, Attributes::new());
            return Some(4);
        }
        if !matches!(
            name,
            "index"
                | "anchor"
                | "ref"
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
            let end = close(rest, '[', ']', &mut self.fuel)?;
            n += end + 1;
            Some(&rest[1..end])
        } else {
            None
        };
        let has_attrs = t[n..].starts_with('{')
            && (!self.opts.balloon
                || matches!(name, "chip" | "conum")
                || !matches!(name, "tcy" | "upright" | "sideways") && !balloon::compact_ruby(&t[n..]));
        let blob = if has_attrs {
            match close(&t[n..], '{', '}', &mut self.fuel) {
                Some(end) => {
                    let blob = &t[n + 1..n + end];
                    n += end + 1;
                    Some(blob)
                }
                // A brace that never closes is text after the words.
                None if text.is_some() => {
                    let end = self.find(&t[n..], '}');
                    let from = n;
                    n += end.map_or(0, |end| end + 1);
                    end.map(|end| &t[from + 1..from + end])
                }
                None => return None,
            }
        } else {
            None
        };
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
            "anchor" | "index" if blob.is_some() || text.is_some() => {
                let label = text.unwrap_or_default();
                self.annotations.push(Annotation {
                    name: name.into(),
                    label: label.into(),
                    attrs: props,
                    range: range.start as i64..range.end as i64,
                    anchor: inner_at as i64,
                });
                self.scan(label, inner_at, f, depth + 1);
            }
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
                self.emit(&t[..n], at, f);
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
                        let rt = inner.attrs.get("rt")?;
                        let start = self.out.reading_start();
                        // Prevent the base from merging with preceding text.
                        let base = Format {
                            marks: f.marks.clone(),
                            role: Inline::Ruby("".into(), true),
                            attrs: annotations::inherited(&f.attrs),
                        };
                        self.scan(body, inner_at, &base, depth + 1);
                        self.out.reading(start, rt, &inner.attrs, &f.role);
                        return Some(n);
                    }
                    "ref" | "anchor" | "index" | "swatch" | "icon" => return None,
                    _ => {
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
        assert_eq!(&*read("***x** y*").value, "x y");
    }

    #[test]
    fn asterisks_beside_punctuation_need_an_open_side() {
        assert!(flanks(Some('a'), Some('b')) && flanks(Some(' '), Some('«')) && flanks(None, Some('(')));
        assert!(!flanks(Some('a'), Some('(')) && !flanks(Some('1'), Some('»')));
        assert!(flanks(Some('漢'), Some('（')) && flanks(Some('a'), Some('、')));
    }
}
