//! Gantt charts.
use super::{
    common::{SourceLine, label_text},
    dates::{DateFormat, end_after, has_time, read_excludes},
};
use crate::{
    model::{Excludes, Gantt, Model, Parsed, Skipped, Task},
    pattern::re,
    text::{is_space, trim},
};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waiting,
    Placed,
    Failed,
}

/// A task whose dates are still words.
struct Draft<'a> {
    task: Task,
    source: &'a SourceLine,
    /// None starts it at the end of the task before it.
    start: Option<&'a str>,
    end: &'a str,
    state: State,
}

pub(super) fn parse(lines: &[SourceLine]) -> Parsed {
    let mut model = Gantt {
        title: None,
        sections: vec![],
        tasks: vec![],
        axis_format: None,
        tick_interval: None,
        excludes: Excludes::default(),
        has_time: false,
    };
    let mut skipped = Vec::new();
    let mut written = "YYYY-MM-DD";
    let mut format = DateFormat::new(written);
    let mut from_friday = false;
    let mut excludes = Vec::new();
    let mut drafts: Vec<Draft> = Vec::new();
    for source in lines {
        let text = source.text.as_str();
        if let Some(m) = re!(r"^title\s+(.+)$").find(text) {
            model.title = Some(label_text(m.at(1)));
        } else if let Some(m) = re!(r"^dateFormat\s+(.+)$").find(text) {
            written = trim(m.at(1));
            format = DateFormat::new(written);
        } else if let Some(m) = re!(r"^axisFormat\s+(.+)$").find(text) {
            model.axis_format = Some(trim(m.at(1)).into());
        } else if let Some(m) = re!(r"^tickInterval\s+(.+)$").find(text) {
            model.tick_interval = Some(trim(m.at(1)).into());
        } else if let Some(m) = re!(r"^excludes\s+(.+)$").find(text) {
            excludes.push((source.line, m.at(1)));
        } else if let Some(m) = re!(r"^weekend\s+(friday|saturday)$", "i").find(text) {
            from_friday = m.at(1).eq_ignore_ascii_case("friday");
        } else if let Some(m) = re!(r"^section\s+(.+)$").find(text) {
            model.sections.push(label_text(m.at(1)));
        } else if re!(r"^(todayMarker|inclusiveEndDates|topAxis|displayMode|click|weekday|includes)\b").test(text) {
            // These change nothing in the drawing.
        } else if let Some(draft) = read_task(source, &format, model.sections.len().checked_sub(1)) {
            drafts.push(draft);
        } else {
            skipped.push(Skipped { line: source.line, text: text.into() });
        }
    }
    for (line, list) in excludes {
        let unread = read_excludes(list, &format, from_friday, &mut model.excludes);
        if !unread.is_empty() {
            skipped.push(Skipped { line, text: format!("excludes {}", unread.join(", ")) });
        }
    }
    model.has_time = has_time(written);
    place_all(&mut drafts, &format, &model.excludes);
    for d in drafts {
        if d.state == State::Placed {
            model.tasks.push(d.task);
        } else {
            skipped.push(Skipped { line: d.source.line, text: d.source.text.clone() });
        }
    }
    let title = model.title.clone().filter(|t| !t.is_empty());
    Parsed { title, skipped, ..Parsed::new(Model::Gantt(model)) }
}

/// `label : tags, id, start, end`, where only the end is needed.
fn read_task<'a>(source: &'a SourceLine, format: &DateFormat, section: Option<usize>) -> Option<Draft<'a>> {
    let m = re!(r"^(.+?)\s*:\s*(.*)$").find(&source.text)?;
    let mut task = Task { label: label_text(m.at(1)), section, ..Task::default() };
    let mut items = m.at(2).split(',').map(trim).filter(|s| !s.is_empty()).peekable();
    while let Some(item) = items.peek() {
        match *item {
            "done" => task.done = true,
            "active" => task.active = true,
            "crit" => task.crit = true,
            "milestone" => task.milestone = true,
            _ => break,
        }
        items.next();
    }
    let is_start = |s: &str| re!(r"^after\s").test(s) || format.read(s).is_some();
    let (id, start, end) = match (items.next()?, items.next(), items.next()) {
        (end, None, _) => (None, None, end),
        (start, Some(end), None) if is_start(start) => (None, Some(start), end),
        (id, Some(end), None) => (Some(id), None, end),
        (id, start, Some(end)) => (Some(id), start, end),
    };
    task.id = id.map(Into::into);
    Some(Draft { task, source, start, end, state: State::Waiting })
}

/// Place every task. One that names a later task waits for the next pass.
fn place_all(drafts: &mut [Draft], format: &DateFormat, excludes: &Excludes) {
    let by_id: HashMap<String, usize> =
        drafts.iter().enumerate().filter_map(|(i, d)| Some((d.task.id.clone()?, i))).collect();
    loop {
        let mut progress = false;
        for i in 0..drafts.len() {
            if drafts[i].state != State::Waiting {
                continue;
            }
            match place(drafts, i, &by_id, format, excludes) {
                Ok(Some((start, end))) => {
                    let draft = &mut drafts[i];
                    draft.task.start = start;
                    draft.task.end = if draft.task.milestone { start } else { start.max(end) };
                    draft.state = State::Placed;
                    progress = true;
                }
                Ok(None) => {}
                Err(Unplaced) => drafts[i].state = State::Failed,
            }
        }
        if !progress {
            break;
        }
    }
}

/// The dates of a task are no dates or name tasks that do not exist.
struct Unplaced;

/// The start and the end of a task, none while it waits for another one.
fn place(
    drafts: &[Draft],
    i: usize,
    by_id: &HashMap<String, usize>,
    format: &DateFormat,
    excludes: &Excludes,
) -> Result<Option<(f64, f64)>, Unplaced> {
    // The tasks that a list of ids names, none while one is not placed.
    let named = |ids: &str| -> Result<Option<Vec<&Task>>, Unplaced> {
        let ids = ids.split(is_space).filter(|id| !id.is_empty());
        let all = ids.map(|id| by_id.get(id).map(|&i| &drafts[i]).ok_or(Unplaced)).collect::<Result<Vec<_>, _>>()?;
        Ok(all.into_iter().map(|d| (d.state == State::Placed).then_some(&d.task)).collect())
    };
    let draft = &drafts[i];
    let start = match draft.start {
        Some(words) => match re!(r"^after\s+(.+)$").find(words) {
            Some(m) => match named(m.at(1))? {
                Some(tasks) => tasks.iter().map(|t| t.end).fold(f64::NEG_INFINITY, f64::max),
                None => return Ok(None),
            },
            None => format.read(words).ok_or(Unplaced)?,
        },
        None => {
            let before = i.checked_sub(1).map(|b| &drafts[b]).ok_or(Unplaced)?;
            match before.state {
                State::Placed => before.task.end,
                State::Waiting => return Ok(None),
                State::Failed => return Err(Unplaced),
            }
        }
    };
    let end = match re!(r"^until\s+(.+)$").find(draft.end) {
        Some(m) => match named(m.at(1))? {
            Some(tasks) => tasks.iter().map(|t| t.start).fold(f64::INFINITY, f64::min),
            None => return Ok(None),
        },
        None => format.read(draft.end).or_else(|| end_after(start, draft.end, excludes)).ok_or(Unplaced)?,
    };
    Ok(Some((start, end)))
}
