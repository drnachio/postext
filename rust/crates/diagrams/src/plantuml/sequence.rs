//! Sequence diagrams: participants, messages with their arrows and
//! activations, `return`, notes, fragments, boxes and `autonumber`.
use crate::{
    mermaid::common::{SourceLine, label_text, unquote},
    model::{Branch, Event, Fragment, Frame, Head, Line, Model, Parsed, Participant, Sequence, Side, Skipped},
    pattern::{Pattern, re},
    text::trim,
};
use std::collections::HashMap;

/// `A -> B ++ : text`, its arrow in parts: left end, line, second line
/// after a colour, right end.
pub(super) fn message() -> &'static Pattern {
    re!(
        r#"^("[^"]+"|[^\s"<>\-\\/:]+)\s*([<ox\\/]{0,2})(-{1,2}|\.{1,2})(?:\[[^\]]*\])?(-?)([>ox\\/]{0,2})\s*("[^"]+"|[^\s"<>\-\\/:]+)\s*(\+\+|--|\*\*|!!)?\s*(?::\s?(.*))?$"#
    )
}

fn words(raw: &str) -> String {
    label_text(&raw.replace("\\n", "\n"))
}

/// The name and the label of `"Long name" as L`, `L as "Long name"` or `L`.
fn declared(rest: &str) -> (String, String) {
    let rest = re!(r"\s+order\s+-?\d+").replace_first(rest, "");
    let rest = re!(r"\s*<<[^>]*>>").replace_first(&rest, "");
    let rest = re!(r"\s+#\S+$").replace_first(&rest, "");
    let rest = trim(&rest);
    let Some(m) = re!(r#"^("[^"]+"|\S+)\s+as\s+("[^"]+"|\S+)$"#).find(rest) else {
        let id = unquote(rest);
        return (id.into(), words(id));
    };
    let (a, b) = (unquote(m.at(1)), unquote(m.at(2)));
    if m.at(1).starts_with('"') { (b.into(), words(a)) } else { (a.into(), words(b)) }
}

fn side(word: &str) -> Side {
    match word.to_ascii_lowercase() {
        w if w.starts_with("left") => Side::Left,
        w if w.starts_with("right") => Side::Right,
        _ => Side::Over,
    }
}

/// The head that the signs at the end of an arrow draw.
fn head(end: &str) -> Head {
    if end.contains('x') {
        Head::Cross
    } else if end.contains(['\\', '/']) {
        Head::Async
    } else if matches!(end, ">>" | "<<") {
        Head::Open
    } else if end.contains(['<', '>']) {
        Head::Arrow
    } else {
        Head::None
    }
}

struct OpenNote {
    side: Side,
    over: Vec<String>,
    lines: Vec<String>,
}

struct Reader {
    model: Sequence,
    index: HashMap<String, usize>,
    title: Option<String>,
    /// The box that new participants stand in.
    frame: Option<usize>,
    /// Number of the last message, and of the open fragments.
    number: f64,
    fragments: usize,
    note: Option<OpenNote>,
    /// Calls that wait for their `return`, from and to.
    calls: Vec<(String, String)>,
}

pub(super) fn parse(lines: &[SourceLine]) -> Parsed {
    let mut reader = Reader {
        model: Sequence { participants: vec![], events: vec![], boxes: vec![], autonumber: false },
        index: HashMap::new(),
        title: None,
        frame: None,
        number: 0.,
        fragments: 0,
        note: None,
        calls: vec![],
    };
    let mut skipped = Vec::new();
    for SourceLine { line, text } in lines {
        if !reader.line(text) {
            skipped.push(Skipped { line: *line, text: text.clone() });
        }
    }
    let title = reader.title.filter(|t| !t.is_empty());
    Parsed { title, skipped, ..Parsed::new(Model::Sequence(reader.model)) }
}

impl Reader {
    /// The participant of this name, made when new.
    fn participant(&mut self, raw: &str) -> String {
        let id = unquote(raw);
        if !self.index.contains_key(id) {
            self.declare(id, words(id), false);
        }
        id.into()
    }

    fn declare(&mut self, id: &str, label: String, actor: bool) {
        if let Some(&index) = self.index.get(id) {
            let known = &mut self.model.participants[index];
            known.label = label;
            known.actor |= actor;
            return;
        }
        self.index.insert(id.into(), self.model.participants.len());
        self.model.participants.push(Participant { id: id.into(), label, actor, frame: self.frame, classes: vec![] });
    }

    fn number(&mut self) -> Option<f64> {
        self.model.autonumber.then(|| {
            self.number += 1.;
            self.number
        })
    }

    /// Read a line. False when it says nothing that is known: sections,
    /// delays, spaces and arrows from the edge among others.
    fn line(&mut self, text: &str) -> bool {
        if let Some(mut note) = self.note.take() {
            if re!(r"^end\s*[hr]?note$", "i").test(text) {
                let text = label_text(&note.lines.join("\n"));
                self.model.events.push(Event::Note { over: note.over, side: note.side, text });
            } else {
                note.lines.push(text.into());
                self.note = Some(note);
            }
            return true;
        }
        if let Some(m) = re!(r"^title\s+(.+)$").find(text) {
            self.title = Some(label_text(m.at(1)));
        } else if let Some(m) =
            re!(r"^(participant|actor|boundary|control|entity|database|collections|queue)\s+(.+)$").find(text)
        {
            let (id, label) = declared(m.at(2));
            self.declare(unquote(&id), label, m.at(1) == "actor");
        } else if let Some(m) = re!(r#"^box\b\s*("[^"]*")?\s*(#\S+)?\s*$"#).find(text) {
            self.frame = Some(self.model.boxes.len());
            let color = m.get(2).map(Into::into);
            self.model.boxes.push(Frame { label: label_text(unquote(m.at(1))), color });
        } else if re!(r"^end\s+box$").test(text) {
            self.frame = None;
        } else if re!(r"^autonumber\b").test(text) {
            self.model.autonumber = !re!(r"\b(stop|off)\b").test(text);
        } else if let Some(m) = re!(r"^(activate|deactivate)\s+(\S+)(?:\s+#\S+)?$").find(text) {
            let id = self.participant(m.at(2));
            let on = m.at(1) == "activate";
            self.model.events.push(if on { Event::Activate { id } } else { Event::Deactivate { id } });
        } else if let Some(m) =
            re!(r"^[hr]?note\s+(left of|right of|over|left|right)\s+([^:]+?)\s*(?::\s?(.*))?$", "i").find(text)
        {
            let names = re!(r"\s+#\S+$").replace_first(m.at(2), "");
            let over = names.split(',').map(|name| self.participant(name)).collect();
            let side = side(m.at(1));
            match m.get(3) {
                Some(text) => self.model.events.push(Event::Note { over, side, text: words(text) }),
                None => self.note = Some(OpenNote { side, over, lines: vec![] }),
            }
        } else if let Some(m) = re!(r"^(alt|loop|opt|par|critical|break|group)\b\s*(.*)$").find(text) {
            let kind = match m.at(1) {
                "alt" => Fragment::Alt,
                "loop" => Fragment::Loop,
                "opt" => Fragment::Opt,
                "par" => Fragment::Par,
                "critical" => Fragment::Critical,
                "break" => Fragment::Break,
                _ => Fragment::Group,
            };
            self.model.events.push(Event::Open { kind, text: label_text(m.at(2)), color: None });
            self.fragments += 1;
        } else if let Some(m) = re!(r"^else\b\s*(.*)$").find(text) {
            self.model.events.push(Event::Else { kind: Branch::Else, text: label_text(m.at(1)) });
        } else if text == "end" {
            if self.fragments == 0 {
                return false;
            }
            self.fragments -= 1;
            self.model.events.push(Event::Close);
        } else if let Some(m) = re!(r"^return\b\s*(.*)$").find(text) {
            let Some((from, to)) = self.calls.pop() else { return false };
            let event = Event::Message {
                from: to,
                to: from,
                text: label_text(m.at(1)),
                line: Line::Dotted,
                head: Head::Arrow,
                activate: false,
                deactivate: true,
                number: self.number(),
            };
            self.model.events.push(event);
        } else {
            return self.message(text) || re!(
                r"^(hide|show|scale|mainframe|newpage|footer|header|legend|endlegend|caption|left to right|top to bottom|destroy|create)\b"
            )
            .test(text);
        }
        true
    }

    fn message(&mut self, text: &str) -> bool {
        let Some(m) = message().find(text) else { return false };
        let (left, right) = (m.at(2), m.at(5));
        let reversed = left.contains('<') && !right.contains('>');
        let (from, to, end) = if reversed { (6, 1, left) } else { (1, 6, right) };
        let (from, to) = (self.participant(m.at(from)), self.participant(m.at(to)));
        let dotted = m.at(3).len() > 1 || m.at(4) == "-" || m.at(3) == ".";
        let activate = m.at(7) == "++";
        let event = Event::Message {
            from: from.clone(),
            to: to.clone(),
            text: words(m.at(8)),
            line: if dotted { Line::Dotted } else { Line::Solid },
            head: head(end),
            activate,
            deactivate: m.at(7) == "--",
            number: self.number(),
        };
        self.model.events.push(event);
        if activate || !dotted {
            self.calls.push((from, to));
        }
        true
    }
}
