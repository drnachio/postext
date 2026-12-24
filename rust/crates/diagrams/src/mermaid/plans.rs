//! Timelines and user journeys.
use super::common::{SourceLine, label_text};
use crate::{
    model::{Journey, Model, Parsed, Period, Skipped, Step, Timeline},
    pattern::re,
    text::{number, round, trim},
};

/// The words between colons, without the empty ones.
fn events(text: &str) -> impl Iterator<Item = String> {
    text.split(':').map(trim).filter(|p| !p.is_empty()).map(label_text)
}

pub(super) fn timeline(lines: &[SourceLine]) -> Parsed {
    let mut model = Timeline { title: None, sections: vec![], periods: vec![] };
    let mut skipped = Vec::new();
    for SourceLine { line, text } in lines {
        if let Some(m) = re!(r"^title\s+(.+)$").find(text) {
            model.title = Some(label_text(m.at(1)));
        } else if let Some(m) = re!(r"^section\s+(.+)$").find(text) {
            model.sections.push(label_text(m.at(1)));
        } else if re!(r"^direction\s+").test(text) {
            // A timeline runs one way.
        } else if let Some(more) = text.strip_prefix(':') {
            // More events of the period above.
            match model.periods.last_mut() {
                Some(period) => period.events.extend(events(more)),
                None => skipped.push(Skipped { line: *line, text: text.clone() }),
            }
        } else {
            let (label, rest) = text.split_once(':').unwrap_or((text, ""));
            model.periods.push(Period {
                label: label_text(label),
                section: model.sections.len().checked_sub(1),
                events: events(rest).collect(),
            });
        }
    }
    let title = model.title.clone().filter(|t| !t.is_empty());
    Parsed { title, skipped, ..Parsed::new(Model::Timeline(model)) }
}

pub(super) fn journey(lines: &[SourceLine]) -> Parsed {
    let mut model = Journey { title: None, sections: vec![], actors: vec![], tasks: vec![] };
    let mut skipped = Vec::new();
    for SourceLine { line, text } in lines {
        if let Some(m) = re!(r"^title\s+(.+)$").find(text) {
            model.title = Some(label_text(m.at(1)));
        } else if let Some(m) = re!(r"^section\s+(.+)$").find(text) {
            model.sections.push(label_text(m.at(1)));
        } else if let Some(m) = re!(r"^(.+?)\s*:\s*(\d+(?:\.\d+)?)\s*(?::\s*(.*))?$").find(text) {
            let actors: Vec<String> = m.at(3).split(',').map(trim).filter(|a| !a.is_empty()).map(Into::into).collect();
            for actor in &actors {
                if !model.actors.contains(actor) {
                    model.actors.push(actor.clone());
                }
            }
            model.tasks.push(Step {
                label: label_text(m.at(1)),
                score: round(number(m.at(2)).unwrap_or_default()).clamp(1., 5.),
                actors,
                section: model.sections.len().checked_sub(1),
            });
        } else {
            skipped.push(Skipped { line: *line, text: text.clone() });
        }
    }
    let title = model.title.clone().filter(|t| !t.is_empty());
    Parsed { title, skipped, ..Parsed::new(Model::Journey(model)) }
}
