//! Small, unescaped typographic runs. Markup is created only at an output
//! boundary. User text cannot become an HTML tag or an XML attribute.
use super::{Node, mark};
use std::fmt::Write;

/// Position relative to the surrounding baseline.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Vertical {
    /// Normal text.
    #[default]
    Baseline,
    /// A raised marker.
    Superscript,
    /// A lowered marker.
    Subscript,
}
/// Character formatting of a CSL run.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Formatting {
    /// Italic or oblique.
    pub italic: bool,
    /// Heavy weight.
    pub bold: bool,
    /// Use small capitals.
    pub small_caps: bool,
    /// Underline the contents.
    pub underline: bool,
    /// Position above or below the baseline.
    pub vertical: Vertical,
}
/// A sequence of characters sharing formatting and an optional link.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Run {
    /// Plain Unicode text.
    pub text: String,
    /// Character styling.
    pub format: Formatting,
    /// Explicit URL or expanded DOI link.
    pub href: Option<String>,
}
/// Presentation-independent citation text in reading order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Rich(pub(super) Vec<Run>);
fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out += "&#38;",
            '<' => out += "&#60;",
            '>' => out += "&#62;",
            '\x00'..='\x08' | '\x0b'..='\x0c' | '\x0e'..='\x1f' => (),
            _ => out.push(c),
        }
    }
    out
}
pub(super) fn safe_url(v: &str) -> bool {
    !v.chars().any(|c| c.is_control())
        && v.split_once(':').is_some_and(|(scheme, more)| {
            more.starts_with("//") && matches!(scheme.to_ascii_lowercase().as_str(), "https" | "http")
        })
}
impl Rich {
    /// Borrow the unescaped runs.
    pub fn runs(&self) -> &[Run] {
        &self.0
    }
    /// The reading string without markup.
    pub fn plain(&self) -> String {
        self.0.iter().map(|r| r.text.as_str()).collect()
    }
    /// Encode the supported emphasis and links for an HTML consumer.
    pub fn html(&self) -> String {
        let mut out = String::new();
        for (i, r) in self.0.iter().enumerate() {
            let f = r.format;
            let vert = match f.vertical {
                Vertical::Baseline => "",
                Vertical::Superscript => "sup",
                Vertical::Subscript => "sub",
            };
            let shared = |other: &Run| other.format.vertical == f.vertical && other.format != f;
            if !vert.is_empty() && (i == 0 || !shared(&self.0[i - 1])) {
                write!(out, "<{vert}>").unwrap();
            }
            let tags = [(f.italic, "i"), (f.bold, "b"), (f.underline, "u"), (f.small_caps, "span")];
            for (show, name) in tags {
                if !show {
                    continue;
                }
                if name == "span" {
                    out += "<span style=\"font-variant:small-caps;\">";
                } else {
                    write!(out, "<{name}>").unwrap();
                }
            }
            if let Some(href) = r.href.as_deref().filter(|v| safe_url(v)) {
                let attr = escaped(href).replace('"', "&quot;");
                write!(out, "<a href=\"{attr}\">{}</a>", escaped(&r.text)).unwrap();
            } else {
                out += &escaped(&r.text);
            }
            for (show, name) in tags.into_iter().rev() {
                if show {
                    write!(out, "</{name}>").unwrap();
                }
            }
            if !vert.is_empty() && !self.0.get(i + 1).is_some_and(shared) {
                write!(out, "</{vert}>").unwrap();
            }
        }
        out
    }
    /// Whether any characters were rendered.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(super) fn text(s: impl Into<String>) -> Self {
        let s = s.into();
        if s.is_empty() { Self::default() } else { Self(vec![Run { text: s, ..Default::default() }]) }
    }
    pub(super) fn bytes(&self) -> usize {
        self.0.iter().map(|r| r.text.len() + r.href.as_ref().map_or(0, String::len)).sum()
    }
    pub(super) fn first(&self) -> Option<char> {
        self.0.iter().flat_map(|r| r.text.chars()).find(|c| !mark::is(*c))
    }
    pub(super) fn last(&self) -> Option<char> {
        self.0.iter().rev().flat_map(|r| r.text.chars().rev()).find(|c| !mark::is(*c))
    }
    /// Remove the last character, wherever it stands.
    pub(super) fn pop(&mut self) -> Option<char> {
        let (i, at, c) =
            self.0.iter().enumerate().rev().find_map(|(i, r)| {
                r.text.char_indices().rev().find(|(_, c)| !mark::is(*c)).map(|(at, c)| (i, at, c))
            })?;
        self.0[i].text.remove(at);
        self.0.retain(|r| !r.text.is_empty());
        Some(c)
    }
    pub(super) fn trim_start(&mut self) {
        if let Some(f) = self.0.first_mut() {
            f.text = f.text.trim_start().to_owned();
        }
    }
    pub(super) fn trim(&mut self) {
        self.trim_start();
        if let Some(f) = self.0.last_mut() {
            f.text.truncate(f.text.trim_end().len());
        }
        self.0.retain(|v| !v.text.is_empty());
    }
    /// Add what follows. The sign that a style puts before it meets the end
    /// of what is written, as one after it does.
    pub(super) fn push(&mut self, mut other: Self) {
        if let Some(run) = other.0.first_mut()
            && let Some(c @ ('.' | ',' | ';' | ':')) = run.text.chars().next()
            && (run.text.len() == 1 || run.text[1..].starts_with(char::is_whitespace))
            && !self.is_empty()
            && !self.0.last().is_some_and(|run| run.text.ends_with(mark::SEALED))
        {
            run.text.remove(0);
            other.0.retain(|r| !r.text.is_empty());
            self.literal(c.encode_utf8(&mut [0; 4]));
        }
        self.join(other);
    }
    /// Add a text as it is.
    pub(super) fn join(&mut self, mut other: Self) {
        if let (Some(a), Some(b)) = (self.0.last_mut(), other.0.first_mut())
            && a.format == b.format
            && a.href == b.href
            && a.href.is_none()
            && a.format == Formatting::default()
        {
            a.text += &b.text;
            other.0.remove(0);
        }
        self.0.append(&mut other.0);
    }
    pub(super) fn wrap(&mut self, left: &str, right: &str) {
        if self.is_empty() {
            return;
        }
        if !left.is_empty() {
            let mut start = Self::text(left);
            start.push(std::mem::take(self));
            *self = start;
        }
        self.literal(right);
    }
    pub(super) fn append(&mut self, v: Self, delimiter: &str) {
        if v.is_empty() {
            return;
        }
        if !self.is_empty() && !(delimiter == " " && v.first().is_some_and(char::is_whitespace)) {
            self.literal(delimiter);
        }
        self.push(v);
    }
    pub(super) fn map(&mut self, mut f: impl FnMut(&str) -> String) {
        for r in &mut self.0 {
            r.text = f(&r.text);
        }
        self.0.retain(|r| !r.text.is_empty());
    }
    pub(super) fn format(&mut self, n: &Node) {
        const STYLED: [&str; 5] = ["font-style", "font-weight", "font-variant", "text-decoration", "vertical-align"];
        if !STYLED.iter().any(|key| n.has(key)) {
            return;
        }
        if let Some(last) = self.0.last_mut()
            && !last.text.ends_with(mark::EDGE)
        {
            last.text.push(mark::EDGE);
        }
        for run in &mut self.0 {
            let f = &mut run.format;
            match n.get("font-style") {
                "italic" | "oblique" => f.italic = true,
                _ => (),
            }
            if n.get("font-weight") == "bold" {
                f.bold = true;
            }
            if n.get("font-variant") == "small-caps" {
                f.small_caps = true;
            }
            if n.get("text-decoration") == "underline" {
                f.underline = true;
            }
            f.vertical = match n.get("vertical-align") {
                "sup" => Vertical::Superscript,
                "sub" => Vertical::Subscript,
                "baseline" => Vertical::Baseline,
                _ => f.vertical,
            };
        }
    }
    pub(super) fn words(raw: &str) -> Self {
        if raw.contains('<') || !raw.contains(['*', '_', '~', '^', ':']) {
            return Self::affix(raw);
        }
        let text = crate::markup::inline_affix(raw);
        let mut out = Self::default();
        for (span, v) in text.runs() {
            let mark = match &span.role {
                crate::Inline::Text => "",
                crate::Inline::Mark(s) => s.as_ref(),
                _ => return Self::text(raw),
            };
            let format = Formatting {
                italic: span.marks.italic,
                bold: span.marks.bold,
                underline: span.marks.underline,
                small_caps: mark == "smallcaps",
                vertical: match mark {
                    "sup" => Vertical::Superscript,
                    "sub" => Vertical::Subscript,
                    _ => Vertical::Baseline,
                },
            };
            out.0.push(Run { text: v.into(), format, href: None });
        }
        out
    }
    pub(super) fn affix(raw: &str) -> Self {
        if !raw.contains('<') {
            return Self::text(raw);
        }
        let mut out = Self::default();
        let mut format = Formatting::default();
        let mut last = 0;
        for (i, _) in raw.match_indices('<') {
            let Some(tag) = [
                "<i>",
                "</i>",
                "<b>",
                "</b>",
                "<sup>",
                "</sup>",
                "<sub>",
                "</sub>",
                "<u>",
                "</u>",
                "<span style=\"font-variant:small-caps;\">",
                "</span>",
            ]
            .into_iter()
            .find(|t| raw[i..].starts_with(t)) else {
                continue;
            };
            if last < i {
                out.0.push(Run { text: raw[last..i].into(), format, href: None });
            }
            let enabled = !tag.starts_with("</");
            match tag.trim_matches(['<', '/', '>']) {
                "span" | "span style=\"font-variant:small-caps;\"" => format.small_caps = enabled,
                "i" => format.italic = enabled,
                "b" => format.bold = enabled,
                "u" => format.underline = enabled,
                "sub" | "sup" => {
                    format.vertical = if !enabled {
                        Vertical::Baseline
                    } else if tag == "<sup>" {
                        Vertical::Superscript
                    } else {
                        Vertical::Subscript
                    }
                }
                _ => (),
            }
            last = i + tag.len();
        }
        if last < raw.len() {
            out.0.push(Run { text: raw[last..].into(), format, href: None });
        }
        out
    }
}
