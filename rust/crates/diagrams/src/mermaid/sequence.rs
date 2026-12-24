//! Sequence diagrams.
use super::common::{SourceLine, label_text};
use crate::{
    model::{Branch, Event, Fragment, Frame, Head, Line, Model, Parsed, Participant, Sequence, Side, Skipped},
    pattern::re,
    text::trim,
};
use std::collections::HashMap;

/// The line and the head of an arrow. One with two heads keeps the right one.
fn arrow(token: &str) -> (Line, Head) {
    let token = token.strip_prefix("<<").unwrap_or(token);
    let line = if token.starts_with("--") { Line::Dotted } else { Line::Solid };
    let head = match token.trim_start_matches('-') {
        ">>" => Head::Arrow,
        "x" => Head::Cross,
        ")" => Head::Async,
        _ => Head::None,
    };
    (line, head)
}

/// Read what follows `box`: a colour, a label or both.
fn frame(text: &str) -> Frame {
    const COLORS: &str = r"^(rgb|#|aqua|blue|red|green|yellow|purple|grey|gray|orange|pink|white|black|lightblue|lightgreen|lightyellow)";
    let color = re!(r"^(rgba?\([^)]*\)|#[0-9a-f]{3,8}|[a-z]+(?=\s|$))", "i").find(text);
    let color = color.map(|m| m.at(1)).filter(|c| re!(COLORS, "i").test(c));
    let label = &text[color.map_or(0, str::len)..];
    Frame { label: label_text(label), color: color.map(Into::into) }
}

struct Reader {
    model: Sequence,
    places: HashMap<String, usize>,
    /// The box that takes new participants.
    frame: Option<usize>,
    /// Fragments that wait for their `end`.
    open: usize,
    /// Messages numbered so far.
    numbered: f64,
}

impl Reader {
    fn participant(&mut self, id: &str) -> &mut Participant {
        let all = &mut self.model.participants;
        let place = *self.places.entry(id.into()).or_insert_with(|| {
            let id = id.to_owned();
            all.push(Participant { label: id.clone(), id, frame: self.frame, ..Participant::default() });
            all.len() - 1
        });
        &mut all[place]
    }

    /// Name a participant for the first time or once more.
    fn declare(&mut self, id: &str, label: Option<&str>, actor: bool) {
        let new = !self.places.contains_key(id);
        let p = self.participant(id);
        if let Some(label) = label {
            p.label = label_text(label);
        }
        // Without a label a second line changes nothing.
        if new || label.is_some() {
            p.actor |= actor;
        }
    }

    /// False when the line is no statement.
    fn read(&mut self, text: &str) -> bool {
        if let Some(m) = re!(r"^(participant|actor)\s+(.+?)(?:\s+as\s+(.+))?$").find(text) {
            // `A@{ "type": "database" }` is A.
            let id = re!(r"@\{.*\}$").replace_first(m.at(2), "");
            self.declare(trim(&id), m.get(3), m.at(1) == "actor");
        } else if let Some(m) = re!(r"^create\s+(participant|actor)\s+(.+?)(?:\s+as\s+(.+))?$").find(text) {
            self.declare(trim(m.at(2)), m.get(3), m.at(1) == "actor");
        } else if re!(r"^destroy\s+").test(text) {
            // The life of a participant runs to the foot.
        } else if let Some(m) = re!(r"^box\b\s*(.*)$").find(text) {
            self.frame = Some(self.model.boxes.len());
            self.model.boxes.push(frame(trim(m.at(1))));
        } else if re!(r"^autonumber\b").test(text) {
            self.model.autonumber = !re!(r"\boff\b").test(text);
        } else if let Some(m) = re!(r"^(activate|deactivate)\s+(.+)$").find(text) {
            let id = trim(m.at(2)).to_owned();
            self.participant(&id);
            let event = if m.at(1) == "activate" { Event::Activate { id } } else { Event::Deactivate { id } };
            self.model.events.push(event);
        } else if let Some(m) = re!(r"^note\s+(left of|right of|over)\s+([^:]+?)\s*:\s?(.*)$", "i").find(text) {
            let over: Vec<String> = m.at(2).split(',').map(trim).filter(|s| !s.is_empty()).map(Into::into).collect();
            for id in &over {
                self.participant(id);
            }
            let side = match m.at(1).to_ascii_lowercase().as_str() {
                "left of" => Side::Left,
                "right of" => Side::Right,
                _ => Side::Over,
            };
            self.model.events.push(Event::Note { over, side, text: label_text(m.at(3)) });
        } else if let Some(m) = re!(r"^(loop|alt|opt|par|critical|break|rect)\b\s*(.*)$").find(text) {
            let kind = match m.at(1) {
                "loop" => Fragment::Loop,
                "alt" => Fragment::Alt,
                "opt" => Fragment::Opt,
                "par" => Fragment::Par,
                "critical" => Fragment::Critical,
                "break" => Fragment::Break,
                _ => Fragment::Rect,
            };
            self.open += 1;
            self.model.events.push(match kind {
                Fragment::Rect => Event::Open { kind, text: String::new(), color: Some(trim(m.at(2)).into()) },
                _ => Event::Open { kind, text: label_text(m.at(2)), color: None },
            });
        } else if let Some(m) = re!(r"^(else|and|option)\b\s*(.*)$").find(text) {
            let kind = match m.at(1) {
                "else" => Branch::Else,
                "and" => Branch::And,
                _ => Branch::Option,
            };
            self.model.events.push(Event::Else { kind, text: label_text(m.at(2)) });
        } else if text == "end" {
            // Of the innermost fragment, else of the box.
            if self.open > 0 {
                self.open -= 1;
                self.model.events.push(Event::Close);
            } else {
                self.frame = None;
            }
        } else if let Some(m) =
            re!(r"^([^\s:+-][^:]*?)\s*(<<-->>|<<->>|-->>|->>|--x|-x|--\)|-\)|-->|->)\s*([+-])?\s*([^:]+?)\s*:\s?(.*)$")
                .find(text)
        {
            let (from, to) = (trim(m.at(1)), trim(m.at(4)));
            self.participant(from);
            self.participant(to);
            let (line, head) = arrow(m.at(2));
            let number = self.model.autonumber.then(|| {
                self.numbered += 1.;
                self.numbered
            });
            self.model.events.push(Event::Message {
                from: from.into(),
                to: to.into(),
                text: label_text(m.at(5)),
                line,
                head,
                activate: m.at(3) == "+",
                deactivate: m.at(3) == "-",
                number,
            });
        } else {
            return re!(r"^(title|links?|properties|details)\b").test(text);
        }
        true
    }
}

pub(super) fn parse(lines: &[SourceLine]) -> Parsed {
    let model = Sequence { participants: vec![], events: vec![], boxes: vec![], autonumber: false };
    let mut reader = Reader { model, places: HashMap::new(), frame: None, open: 0, numbered: 0. };
    let skipped = lines
        .iter()
        .filter(|l| !reader.read(&l.text))
        .map(|l| Skipped { line: l.line, text: l.text.clone() })
        .collect();
    Parsed { skipped, ..Parsed::new(Model::Sequence(reader.model)) }
}
