//! Content-sensitive compatibility rules for older configuration stamps.
//! These are pre-parser predicates. A legacy pin can change the parser itself.
use super::Chapter;
use serde_json::Value;

#[derive(Default)]
pub(super) struct Signals {
    pub math: bool,
    pub embedded: bool,
    pub boxes: bool,
    pub boxed: bool,
    pub headings: bool,
    pub heading_marks: bool,
    pub colon: bool,
    pub dashes: bool,
    pub paragraphs: bool,
    pub compounds: bool,
    pub plain_verse: bool,
    pub line_verse: bool,
    pub forced: bool,
    pub code: bool,
    pub titles: bool,
    pub circled: bool,
    pub cjk: bool,
    pub columns: bool,
    pub floats: bool,
    pub off_grid: bool,
    pub index: bool,
    pub notes: bool,
    pub refs: bool,
    pub comics: bool,
    pub tasks: bool,
    pub marks: bool,
    pub scores: bool,
    pub gfm: bool,
    pub diagrams: bool,
    pub diagram_input: bool,
    pub fpage: bool,
    pub mathml: bool,
    pub spaces: bool,
}

pub(super) fn cjk(ch: char) -> bool {
    matches!(ch as u32, 0x3000..=0x30ff | 0x3400..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0x20000..=0x323af)
}

pub(super) fn has_string(value: &Value, test: fn(&str) -> bool) -> bool {
    match value {
        Value::Array(values) => values.iter().any(|v| has_string(v, test)),
        Value::Object(object) => object.values().any(|v| has_string(v, test)),
        Value::String(s) => test(s),
        _ => false,
    }
}

fn list_body(line: &str) -> Option<&str> {
    let n = line.bytes().take_while(u8::is_ascii_digit).count();
    let tail = if n > 0 { line[n..].strip_prefix(['.', ')'])? } else { line.strip_prefix(['*', '+', '-'])? };
    tail.strip_prefix(char::is_whitespace).map(str::trim_start)
}

fn gfm(line: &str) -> bool {
    if line.starts_with("![")
        || line.starts_with("[![")
        || (line.starts_with('[') && !line.starts_with("[^") && !line.starts_with("[@") && line.contains("]:"))
    {
        return true;
    }
    if let Some(first @ ('*' | '_' | '-')) = line.chars().next()
        && line.chars().filter(|c| !c.is_whitespace()).all(|c| c == first)
        && line.matches(first).count() >= 3
    {
        return true;
    }
    if line.contains('|')
        && line.contains('-')
        && line.trim_matches('|').split('|').all(|cell| {
            let span = cell.trim().trim_matches(':');
            !span.is_empty() && span.bytes().all(|c| c == b'-')
        })
    {
        return true;
    }
    line.split('<').skip(1).filter_map(|s| s.split_once('>')).any(|(s, _)| {
        !s.contains(char::is_whitespace)
            && (s.contains("://") || s.contains('@') && s.contains('.') || s.starts_with("mailto:"))
    })
}

fn strip_front_matter(s: &str) -> &str {
    let s = s.strip_prefix('\u{feff}').unwrap_or(s);
    if s.lines().next().is_some_and(|l| l.trim_end() == "---") {
        let mut lines = s.split_inclusive('\n');
        let mut bytes = lines.next().unwrap().len();
        for line in lines {
            bytes += line.len();
            if matches!(line.trim_end(), "---" | "...") {
                return &s[bytes..];
            }
        }
    }
    s
}

impl Signals {
    pub fn read(chapters: &[Chapter], version: u64) -> Self {
        let mut signals = Self::default();
        for ch in chapters {
            signals.chapter(&ch.source.text(), version);
        }
        signals
    }

    fn chapter(&mut self, text: &str, version: u64) {
        if version < 27 {
            self.mathml |= text.match_indices("math").any(|(i, _)| {
                let left = &text[..i];
                let right = &text[i + 4..];
                (left.ends_with('<')
                    || left.strip_suffix(':').is_some_and(|s| {
                        s.trim_end_matches(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '-')).ends_with('<')
                    }))
                    && (right.starts_with(['/', '>']) || right.starts_with(char::is_whitespace))
            });
        }
        if version < 23 && !self.gfm {
            self.gfm = strip_front_matter(text).lines().any(|line| {
                let t = line.trim_start();
                line.len() - t.len() <= 3 && gfm(t.trim_end())
            });
        }
        if version < 18 {
            self.marks |= text.contains(":mark[");
        }
        if version < 12 {
            self.math |= text.contains('$');
            self.notes |= text.contains(":warichu[");
            self.titles |= text.contains(['《', '〈', '︽', '︿']) || text.contains(":book[");
            self.circled |= text.chars().any(|c| matches!(c, '\u{2460}'..='\u{24ff}'|'\u{2776}'..='\u{2793}'));
            self.cjk |= text.chars().any(cjk);
            self.refs |= text.contains(":ref{")
                || text.contains("\\ref{")
                || text.contains("\\eqref{")
                || text.match_indices('@').any(|(i, _)| {
                    !text[..i].ends_with(char::is_alphanumeric)
                        && (text[i + 1..].starts_with('_') || text[i + 1..].starts_with(char::is_alphanumeric))
                });
            self.floats |= text.contains(":ref{")
                || text.contains(":ref[")
                || text.contains("\\ref{")
                || text.contains("\\eqref{")
                || text.contains("placement=");
            self.off_grid |= text.contains("[@");
            self.dashes |= text.match_indices(['–', '—']).any(|(i, c)| {
                let (l, r) = (&text[..i], &text[i + c.len()..]);
                !l.is_empty()
                    && !r.is_empty()
                    && !l.ends_with(char::is_whitespace)
                    && !r.starts_with(char::is_whitespace)
            });
            self.compounds |= text.match_indices('-').any(|(i, _)| {
                text[..i].ends_with(char::is_alphabetic) && text[i + 1..].starts_with(char::is_alphabetic)
            });
        }
        let mut lines = text.split('\n').peekable();
        let mut colon = false;
        let mut open_boxes = vec![];
        // A two-part verse anywhere in the fence makes the whole poem a
        // paired composition, even if a line of attribution has no divider.
        let mut verse = None::<(bool, bool, bool)>;
        let mut display = false;
        while let Some(raw) = lines.next() {
            let line = raw.trim();
            let next = lines.peek().map_or("", |v| v.trim());
            self.spaces |= raw.trim_end_matches('\r').ends_with("  ") && !next.is_empty();
            if line.starts_with("~~~") || line.starts_with("\x60\x60\x60") {
                self.code = true;
                if raw.len() - raw.trim_start().len() <= 3 {
                    let language = line
                        .trim_start_matches(['~', '\x60'])
                        .trim_start()
                        .split(|c: char| !c.is_alphanumeric())
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    self.scores |= matches!(language.as_str(), "abc" | "musicxml" | "mei" | "humdrum" | "kern");
                    self.diagrams |= language == "mermaid";
                    self.diagram_input |= matches!(language.as_str(), "dot" | "graphviz" | "d2" | "plantuml" | "puml");
                }
            }
            if version >= 26 {
                continue;
            }
            self.fpage |= line.strip_prefix("fpage").is_some_and(|s| s.trim_start().starts_with(':'));
            let fence = line.strip_prefix(":::").map(|s| s.trim_start().split(['{', ' ', '\t']).next().unwrap_or(""));
            self.boxes |= fence == Some("callout");
            if version >= 13 {
                continue;
            }
            let mut item = line;
            while let Some(body) = item.strip_prefix('>') {
                item = body.trim_start();
            }
            self.tasks |= list_body(item).is_some_and(|s| ["[ ] ", "[x] ", "[X] "].iter().any(|t| s.starts_with(t)));
            if version >= 12 {
                continue;
            }
            let list = list_body(line).is_some();
            self.colon |= colon && list;
            if !line.is_empty() {
                colon = line.trim_end_matches(['*', '_']).ends_with(':');
            }
            self.off_grid |= fence.is_some() || line.starts_with('>') || list || line.starts_with("$$") || self.code;
            self.comics |= matches!(fence, Some("page" | "strip"));
            self.columns |= fence == Some("columns");
            self.index |= fence == Some("index");
            if let Some(f) = fence {
                match f {
                    "" => {
                        open_boxes.pop();
                        if let Some((plain, content, paired)) = verse.take() {
                            self.plain_verse |= plain && content && !paired;
                        }
                    }
                    "verse" => {
                        self.line_verse |= line.contains("layout=\"lines\"") || line.contains("layout=lines");
                        verse = Some((!line.contains("layout"), false, false));
                        open_boxes.push(false);
                    }
                    "callout" | "columns" | "paragraphs" | "if" | "quote" | "statement" | "aside" => {
                        open_boxes.push(f == "callout")
                    }
                    _ => (),
                }
            }
            self.paragraphs |= fence == Some("paragraphs");
            if line.starts_with("::resource") && line.contains("{id=\"") && line.ends_with("\"}") {
                self.embedded = true;
                self.floats = true;
                self.boxed |= open_boxes.contains(&true);
            }
            if let Some((_, content, paired)) = verse.as_mut() {
                *content |= !line.is_empty() && !line.starts_with(":::");
                *paired |= raw.contains("||") || raw.contains(" \\\\ ");
                if lines.peek().is_none() {
                    let (plain, content, paired) = verse.unwrap();
                    self.plain_verse |= plain && content && !paired;
                }
                continue;
            }
            if display {
                display = !line.ends_with("$$");
                continue;
            }
            if line.starts_with("$$") {
                display = line.len() == 2 || !line.ends_with("$$");
                continue;
            }
            let label = line.trim_start_matches('#');
            if (1..=6).contains(&(line.len() - label.len())) && label.starts_with(char::is_whitespace) {
                self.headings = true;
                let label = label.rsplit_once('{').filter(|_| label.ends_with('}')).map_or(label, |(s, _)| s);
                self.heading_marks |=
                    label.contains(['*', '_', '^', '~']) || label.contains(":smallcaps[") || label.contains("](");
            } else if line.contains('\\') {
                self.forced |= line.contains("\\\\ ")
                    || (line.ends_with('\\')
                        && !list
                        && !next.is_empty()
                        && !next.starts_with(['#', ':', '$'])
                        && list_body(next).is_none()
                        && line.starts_with('>') == next.starts_with('>'));
            }
        }
    }
}
