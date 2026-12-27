//! The formulas written in MathML, as those of TeX that the reader knows. A
//! formula that cannot be read stays as text. Code is left alone.
use super::{Projection, Writer, units};
use crate::markup::{edges, mathml};
use crate::{Diagnostic, Result, Source, SourceRange};
use std::collections::HashMap;
use std::ops::Range;

/// What a formula could not give whole.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Problem {
    pub code: &'static str,
    /// Why, or the name of the element.
    pub name: String,
    /// The TeX made of the formula, if any.
    pub tex: Option<String>,
    /// Bytes of the text that was read.
    pub place: Range<usize>,
}

/// Replacements in order, by the bytes they take the place of.
#[derive(Default)]
struct Found {
    formulas: Vec<(Range<usize>, String)>,
    problems: Vec<Problem>,
}

/// Where the elements end. Every closing tag is found at once, so that a text
/// with many tags that nothing closes is not read again for each.
struct Closings<'a> {
    text: &'a str,
    /// The end of the last tag that was read. Before it there is no other.
    tag: usize,
    ends: Option<HashMap<&'a str, Vec<(usize, usize)>>>,
}

impl<'a> Closings<'a> {
    fn of(text: &'a str) -> HashMap<&'a str, Vec<(usize, usize)>> {
        let mut ends = HashMap::<_, Vec<_>>::new();
        for (at, _) in text.match_indices("</") {
            let rest = &text[at + 2..];
            let name = rest.find(|c| edges::space(c) || matches!(c, '<' | '>')).map_or("", |n| &rest[..n]);
            let tail = edges::trim_start(&rest[name.len()..]);
            if name.ends_with("math") && tail.starts_with('>') {
                ends.entry(name).or_default().push((at, text.len() - tail.len() + 1));
            }
        }
        ends
    }

    /// The end of the element `name` that opens at `start`.
    fn after(&mut self, start: usize, name: &str) -> Option<usize> {
        if self.tag <= start {
            self.tag = self.text[start..].find('>').map_or(usize::MAX, |n| start + n);
        }
        let open = Some(self.tag).filter(|n| *n < self.text.len())?;
        if self.text[..open].ends_with('/') {
            return Some(open + 1);
        }
        let ends = self.ends.get_or_insert_with(|| Self::of(self.text)).get(name)?;
        ends.get(ends.partition_point(|(at, _)| *at < open)).map(|(_, end)| *end)
    }
}

fn scan(text: &str) -> Found {
    let mut found = Found::default();
    let mut closings = Closings { text, tag: 0, ends: None };
    let mut fence: Option<&str> = None;
    let mut at = 0;
    while at < text.len() {
        let end_of = |at: usize| text[at..].find('\n').map_or(text.len(), |n| at + n);
        let mut end = end_of(at);
        let t = edges::trim_start(&text[at..end]);
        if let Some(marker) = fence {
            if t.starts_with(marker) {
                fence = None;
            }
            at = end + 1;
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(&t[..t.len() - t.trim_start_matches(&t[..1]).len()]);
            at = end + 1;
            continue;
        }
        while let Some(i) = text.get(at..end).and_then(|line| line.find(['\\', '`', '<'])) {
            at += i;
            let rest = &text[at..end];
            if let Some(escaped) = rest.strip_prefix('\\') {
                at += 1 + escaped.chars().next().map_or(1, char::len_utf8);
                continue;
            }
            if rest.starts_with('`') {
                let ticks = rest.len() - rest.trim_start_matches('`').len();
                at += ticks + rest[ticks..].find(&rest[..ticks]).map_or(0, |n| n + ticks);
                continue;
            }
            let Some(name) = mathml::opens(&text[at..]) else {
                at += 1;
                continue;
            };
            let start = at;
            let Some(stop) = closings.after(start, name) else {
                at += 1 + name.len();
                found.problems.push(Problem {
                    code: "mathmlInvalid",
                    name: format!("<{name}> is never closed"),
                    tex: None,
                    place: start..at,
                });
                continue;
            };
            at = stop;
            if at > end {
                end = end_of(at);
            }
            match mathml::formula(&text[start..stop]) {
                Ok(formula) => {
                    for note in &formula.notes {
                        found.problems.push(Problem {
                            code: if note.content { "mathmlContentOnly" } else { "mathmlElement" },
                            name: note.name.clone(),
                            tex: Some(formula.tex.clone()),
                            place: start..stop,
                        });
                    }
                    found.formulas.push((start..stop, markdown(text, start..stop, formula)));
                }
                Err(name) => {
                    found.problems.push(Problem { code: "mathmlInvalid", name, tex: None, place: start..stop })
                }
            }
        }
        at = end + 1;
    }
    found
}

/// The formula as Markdown. A displayed one alone in its lines can have a
/// number. In a line of text it only keeps the style.
fn markdown(text: &str, place: Range<usize>, formula: mathml::Formula) -> String {
    let mut tex = formula.tex;
    if tex.is_empty() {
        return tex;
    }
    let blank = |c: char| c != '\n' && edges::space(c);
    let before = text[..place.start].trim_end_matches(blank);
    let after = text[place.end..].trim_start_matches(blank);
    let alone = (before.is_empty() || before.ends_with('\n')) && (after.is_empty() || after.starts_with('\n'));
    if formula.display && alone {
        if let Some(id) = formula.id
            && !["\\label{", "\\begin{align}", "\\begin{align*}"].iter().any(|s| tex.contains(s))
        {
            tex += &format!(" \\label{{{id}}}");
        }
        return format!("$${tex}$$");
    }
    for edge in ["begin", "end"] {
        for name in ["align", "align*"] {
            tex = tex.replace(&format!("\\{edge}{{{name}}}"), &format!("\\{edge}{{aligned}}"));
        }
    }
    let tex = unnumbered(&tex);
    if formula.display { format!("$\\displaystyle {tex}$") } else { format!("${tex}$") }
}

/// TeX without its labels and tags, and without the space before them.
fn unnumbered(tex: &str) -> String {
    let mut out = String::with_capacity(tex.len());
    let (mut from, mut at) = (0, 0);
    while let Some(i) = tex[at..].find('\\') {
        let start = at + i;
        let rest = &tex[start..];
        at = start + 1;
        let argument = rest.strip_prefix("\\label{").or_else(|| rest.strip_prefix("\\tag{"));
        if let Some(argument) = argument
            && let Some(n) = argument.find(['{', '}'])
            && argument[n..].starts_with('}')
        {
            out += edges::trim_end(&tex[from..start]);
            from = tex.len() - argument.len() + n + 1;
            at = from;
        }
    }
    out + &tex[from..]
}

pub(super) fn expand(p: &mut Projection<'_>) {
    let formulas = scan(&p.text).formulas;
    if formulas.is_empty() {
        return;
    }
    let text = std::mem::take(&mut p.text);
    let mut out = Writer::default();
    let (mut from, mut at) = (0, 0);
    for (range, tex) in formulas {
        let before = &text[from..range.start];
        out.push(before, at, false);
        at += units(before);
        out.push(&tex, at, true);
        at += units(&text[range.clone()]);
        from = range.end;
    }
    out.push(&text[from..], at, false);
    p.text = text;
    p.install(out);
}

/// What is wrong with the formulas of a chapter, whatever its version, as
/// 1.x tells it.
pub(crate) fn problems(body: &str) -> Vec<Problem> {
    scan(body).problems
}

impl Problem {
    pub fn diagnostic(self, chapter: usize, source: &Source, body: usize) -> Result<Diagnostic> {
        let place = SourceRange {
            chapter,
            start: source.at_byte(body + self.place.start)?,
            end: source.at_byte(body + self.place.end)?,
        };
        let message = match self.code {
            "mathmlInvalid" => format!("a formula in MathML cannot be read: {}", self.name),
            "mathmlContentOnly" => format!("a formula has <{}> of content MathML and no form to draw", self.name),
            _ => format!("a formula has an element <{}> that is not read", self.name),
        };
        let told = Diagnostic::warning("math", message).at(place).with("problem", self.code).with("name", self.name);
        Ok(match self.tex {
            Some(tex) => told.with("text", tex),
            None => told,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colours of 1.x in a model that a reader of TeX knows. One that the
    /// end of the text cuts stays.
    fn readable_colors(tex: &str) -> String {
        let mut parts = tex.split("[HTML]{");
        let mut out = parts.next().unwrap().to_owned();
        for part in parts {
            let Some(hex) = part.split_once('}').and_then(|(hex, _)| u32::from_str_radix(hex, 16).ok()) else {
                out += &format!("[HTML]{{{part}");
                continue;
            };
            out += &format!("[RGB]{{{},{},{}{}", hex >> 16, hex >> 8 & 255, hex & 255, &part[6..]);
        }
        out
    }

    /// Texts, places and problems written by 1.x, see
    /// `migration/mathml/cases.ts`.
    #[test]
    fn formulas_are_the_same_tex_as_in_1_x() {
        let stored = include_str!("../../../../../migration/mathml/cases.json");
        let stored: serde_json::Value = serde_json::from_str(stored).unwrap();
        let (mut wrong, mut count) = (vec![], 0);
        for case in stored.as_array().unwrap() {
            count += 1;
            let text = case["text"].as_str().unwrap();
            let mut made = Projection::unchanged(text);
            expand(&mut made);
            let unit = |byte: usize| units(&text[..byte]);
            let told = problems(text).into_iter();
            let told = told.map(|p| serde_json::json!([p.code, p.name, p.tex, unit(p.place.start), unit(p.place.end)]));
            let told = serde_json::Value::Array(told.collect());
            let expected = case["made"].as_str().unwrap_or(text);
            let wide: Vec<u16> = expected.encode_utf16().collect();
            let at = |unit: usize| units(&readable_colors(&String::from_utf16_lossy(&wide[..unit])));
            let expected = readable_colors(expected);
            let places = case["units"].as_array().into_iter().flatten();
            let moved = places.filter(|p| made.original(at(p[0].as_u64().unwrap() as usize)) as u64 != p[1]).count();
            let issues = case.get("issues").cloned().unwrap_or(serde_json::json!([]));
            let issues: serde_json::Value = serde_json::from_str(&readable_colors(&issues.to_string())).unwrap();
            if made.text != expected || moved > 0 || told != issues {
                wrong.push(format!(
                    "{text}\n 1.x: {expected}\n now: {}\n {moved} moved\n 1.x: {issues}\n now: {told}",
                    made.text
                ));
            }
        }
        assert!(count > 250);
        wrong.sort_by_key(String::len);
        wrong.truncate(12);
        assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    }

    /// A reader that goes back over the text would need hours for these.
    #[test]
    fn endless_markup_is_read_in_one_pass() {
        for text in [
            "<math>".repeat(100_000),
            "<math".repeat(100_000),
            "<math ".to_owned() + &"a=\"1\" ".repeat(100_000),
            "<math>".to_owned() + &"<mrow>".repeat(50_000) + &"</mrow>".repeat(50_000) + "</math>",
            "<math><mi>".to_owned() + &"&#x110000;&bad;&".repeat(50_000) + "</mi></math>",
            "<math><!-- ".to_owned() + &"-".repeat(500_000),
            "<math><mrow>".to_owned() + &"<mo>(</mo><mi>x</mi>".repeat(30_000) + "</mrow></math>",
            "<math/>`$".repeat(50_000),
        ] {
            let start = std::time::Instant::now();
            expand(&mut Projection::unchanged(&text));
            problems(&text);
            assert!(start.elapsed().as_secs() < 30, "{} {:?}", &text[..20], start.elapsed());
        }
    }
}
