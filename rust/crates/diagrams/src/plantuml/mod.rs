//! Reads a PlantUML source as a sequence or as a class diagram, told apart
//! by what it declares. The other diagrams of the language are reported by
//! name.
mod class;
mod sequence;

use crate::{
    mermaid::common::SourceLine,
    model::{Failure, Reading},
    pattern::{Pattern, re},
    text::{is_space, trim},
};

/// Diagrams with a `@start…` of their own that are not drawn.
const OTHERS: [&str; 18] = [
    "mindmap",
    "gantt",
    "wbs",
    "json",
    "yaml",
    "salt",
    "dot",
    "ditaa",
    "ebnf",
    "regex",
    "math",
    "latex",
    "chen",
    "chronology",
    "board",
    "creole",
    "files",
    "nwdiag",
];

#[derive(Default)]
struct Source {
    lines: Vec<SourceLine>,
    /// What follows `@start`, and its line.
    start: Option<(String, usize)>,
    /// Looks that the style of the book sets instead.
    looks: Vec<String>,
}

/// The lines without comments, `@start`, `@end` and looks.
fn read_lines(source: &str) -> Source {
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = Source::default();
    let mut comment = false;
    let mut look = 0usize;
    for (i, raw) in source.split('\n').enumerate() {
        let mut text = raw;
        if comment {
            let Some(end) = text.find("'/") else { continue };
            text = &text[end + 2..];
        }
        let text = re!(r"\/'.*?'\/").replace(text, |_| String::new());
        let open = text.find("/'");
        comment = open.is_some();
        let text = trim(&text[..open.unwrap_or(text.len())]);
        if text.is_empty() || text.starts_with('\'') {
            continue;
        }
        if let Some(m) = re!(r"^@(?:start(\w+)|end\w+)").find(text) {
            if let Some(name) = m.get(1)
                && out.start.is_none()
            {
                out.start = Some((name.into(), i + 1));
            }
        } else if look > 0 {
            look += usize::from(text.contains('{'));
            look -= usize::from(text.contains('}'));
        } else if let Some(m) = re!(r"^skinparam\s+(\w+)").find(text) {
            let name = format!("skinparam {}", m.at(1));
            if !out.looks.contains(&name) {
                out.looks.push(name);
            }
            look = usize::from(text.ends_with('{'));
        } else if re!(r"^!(theme|include|define|pragma|function|procedure|\$)").test(text) {
            out.looks.push(text.split(is_space).next().unwrap_or_default().into());
        } else {
            out.lines.push(SourceLine { line: i + 1, text: text.into() });
        }
    }
    out
}

/// The diagram that a line belongs to when it is not one that is drawn.
fn other(text: &str) -> Option<&'static str> {
    let signs: [(&Pattern, &str); 10] = [
        (re!(r"^(start|stop|end)$"), "activity"),
        (re!(r"^:[^;]*;$"), "activity"),
        (re!(r"^(if|while|repeat|fork)\s*\("), "activity"),
        (re!(r"^\(.+\)|^usecase\s|^:[\w\s]+:\s*-"), "usecase"),
        (re!(r"^\[\*\]"), "state"),
        (re!(r"^state\s+"), "state"),
        (re!(r"^(component|node|artifact|cloud|frame|folder|rectangle)\s+"), "component"),
        (re!(r"^\[[^\]]+\]\s*(-|$)"), "component"),
        (re!(r"^object\s+"), "object"),
        (re!(r"^(usecase|actor\/)\s+"), "usecase"),
    ];
    signs.into_iter().find(|(sign, _)| sign.test(text)).map(|(_, name)| name)
}

pub(crate) fn parse(source: &str) -> Reading {
    let Source { lines, start, looks } = read_lines(source);
    if let Some((name, line)) = start.filter(|(name, _)| name != "uml") {
        let unsupported = OTHERS.contains(&name.as_str());
        return Err(Failure { unsupported, name: Some(name), line: Some(line) });
    }
    if lines.is_empty() {
        return Err(Failure { unsupported: false, name: None, line: None });
    }
    let frame = re!(r"^(title|caption|header|footer|legend|hide|show|left to right|top to bottom|scale|note|end)\b");
    let body: Vec<&SourceLine> = lines.iter().filter(|l| !frame.test(&l.text)).collect();
    let any = |sign: &Pattern| body.iter().any(|l| sign.test(&l.text));
    let declared = re!(r"^(participant|actor|boundary|control|entity|database|collections|queue)\s+");
    let table = re!(r"^entity\s+\S+\s*\{");
    let sequence = body.iter().any(|l| declared.test(&l.text) && !table.test(&l.text))
        || any(re!(r"^(alt|loop|opt|par|critical|break|group|activate|deactivate|autonumber|return)\b"));
    let class = any(re!(
        r#"^(?:abstract\s+class|abstract|class|interface|enum|annotation|entity|struct|record|exception|metaclass|protocol)\s+["\w]"#
    )) || any(re!(r"(<\|--|--\|>|<\|\.\.|\.\.\|>|\*--|--\*|o--|--o|<\|-|-\|>)"));
    let mut out = if class && !sequence {
        class::parse(&lines)
    } else {
        if !sequence
            && !any(sequence::message())
            && let Some((name, line)) = body.iter().find_map(|l| Some((other(&l.text)?, l.line)))
        {
            return Err(Failure { unsupported: true, name: Some(name.into()), line: Some(line) });
        }
        sequence::parse(&lines)
    };
    out.ignored_styles = (!looks.is_empty()).then_some(looks);
    Ok(out)
}
