//! Backslashes that keep a sign as text, and those that divide a line.
use super::{Attributes, Context, Format, Inline, Reader, edges, units};
use postext_parse::edges::is_ruby_base_char;

impl Reader<'_, '_> {
    /// Whether two backslashes divide a line here.
    pub(super) fn breaks(&self) -> bool {
        match self.context {
            Context::Words | Context::Term => false,
            Context::Heading => true,
            _ => self.opts.config["bodyText"]["hardLineBreaks"] != false,
        }
    }

    /// The number of an item written as text at the start of a line: `1\.` or
    /// `1\)`. The last backslash is not printed.
    pub(super) fn numbered(&mut self, t: &str, at: usize, f: &Format) -> Option<usize> {
        let digits = [('0', '9'), ('\u{660}', '\u{669}'), ('\u{6f0}', '\u{6f9}')]
            .iter()
            .map(|&(a, z)| t.len() - t.trim_start_matches(|c| (a..=z).contains(&c)).len())
            .max()?;
        let rest = t[digits..].trim_start_matches('\\');
        let run = t.len() - rest.len() - digits;
        // In a heading two of them are a break before they are an escape.
        let broken = run > 1 && self.context == Context::Heading;
        if digits == 0 || run == 0 || broken || !rest.starts_with(['.', ')']) {
            return None;
        }
        let end = digits + run;
        self.emit(&t[..end - 1], at, f);
        self.emit(&rest[..1], at + units(&t[..end]), f);
        Some(end + 1)
    }

    /// What a run of backslashes stands for, and the length read.
    pub(super) fn backslash(&mut self, t: &str, at: usize, f: &Format, leading: bool, depth: u8) -> Option<usize> {
        let body = matches!(self.context, Context::Body | Context::Words);
        let run = t.len() - t.trim_start_matches('\\').len();
        let mut chars = t[run..].chars();
        let (next, after) = (chars.next(), chars.next());
        // The last backslash before the marker of a block keeps the marker as
        // text. The ones before it are printed.
        if leading && matches!(self.context, Context::Body | Context::Heading) && (run == 1 || body) {
            let marker = match next {
                Some('-' | '#' | '>') => 1,
                Some(':') if after == Some(':') => t[run..].len() - t[run..].trim_start_matches(':').len(),
                _ => 0,
            };
            if marker > 0 {
                self.emit(&t[..run - 1], at, f);
                self.emit(&t[run..run + marker], at + run, f);
                return Some(run + marker);
            }
        }
        if body && run > 1 {
            let mark = match next {
                Some('!') => after == Some('['),
                Some(':') => after.is_some_and(|c| c.is_ascii_alphabetic()),
                // The words of a mark or a link end before a sign of its own.
                None => depth > 0,
                _ => next.is_some_and(|c| "[]*_^~+\x60@$".contains(c)),
            };
            let end = matches!(next, None | Some(' ' | '\t'));
            // Before a break or the end, the last one or two are not a pair.
            let pairs = if mark {
                run / 2
            } else if end {
                (run - 1) / 2
            } else {
                0
            };
            if pairs > 0 {
                for i in 0..pairs {
                    self.emit("\\", at + 2 * i, f);
                }
                // The third of three that end the text says that the pair is
                // no break.
                let read = if next.is_none() && run % 2 == 1 { run } else { 2 * pairs };
                self.paired = Some(at + read);
                return Some(read);
            }
            if mark || !end || run > 2 {
                self.emit(&t[..run], at, f);
                return Some(run);
            }
        }
        if let Some(rest) = t.strip_prefix("\\\\")
            && self.breaks()
            && (self.context != Context::Body
                || rest.starts_with([' ', '\t']) && !self.out.is_empty() && !edges::trim(rest).is_empty())
        {
            // Two in a row in the body are one.
            if self.context != Context::Body || !self.out.ends_with('\u{2028}') {
                self.emit("\u{2028}", at, f);
            }
            return Some(t.len() - rest.trim_start_matches([' ', '\t']).len());
        }
        if body && run == 2 {
            self.emit(&t[..run], at, f);
            return Some(run);
        }
        if self.context == Context::Term && t[1..].starts_with(['r', 'e', '$']) {
            return None;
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
        // A bar in the base of `{base|reading}` parts nothing.
        if next == '|' && self.in_short() {
            self.emit("|", at + 1, f);
            return Some(2);
        }
        // A brace is escaped only where a word with its reading would start.
        let word = |t: &str| {
            let base = t.split_once('}').and_then(|(group, _)| group.split_once('|'));
            base.is_some_and(|(base, rt)| base.chars().any(is_ruby_base_char) && !rt.is_empty())
        };
        if "*_^~+\x60@$[]".contains(next) || next == '{' && word(&t[2..]) {
            self.emit(&t[1..1 + next.len_utf8()], at + 1, f);
            return Some(1 + next.len_utf8());
        }
        None
    }
}
