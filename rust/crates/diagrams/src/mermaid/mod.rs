//! Reads a Mermaid source. Its syntax is Mermaid's, its drawing is not.
mod charts;
mod class;
pub(crate) mod common;
mod dates;
mod draft;
mod er;
mod flowchart;
mod gantt;
mod gitgraph;
mod mindmap;
mod plans;
mod sequence;
mod state;

use crate::model::{Failure, Kind, Model, Reading};
use common::{diagram_header, read_prelude};

/// Known types that are not drawn, reported by name.
const OTHERS: [&str; 19] = [
    "sankey-beta",
    "sankey",
    "requirementDiagram",
    "C4Context",
    "C4Container",
    "C4Component",
    "C4Dynamic",
    "C4Deployment",
    "block-beta",
    "block",
    "packet-beta",
    "packet",
    "kanban",
    "architecture-beta",
    "architecture",
    "radar-beta",
    "radar",
    "treemap-beta",
    "zenuml",
];

fn kind(word: &str) -> Option<Kind> {
    Some(match word {
        "flowchart" | "graph" | "flowchart-elk" => Kind::Flowchart,
        "sequenceDiagram" => Kind::Sequence,
        "stateDiagram" | "stateDiagram-v2" => Kind::State,
        "classDiagram" | "classDiagram-v2" => Kind::Class,
        "erDiagram" => Kind::Er,
        "pie" => Kind::Pie,
        "xychart-beta" | "xychart" => Kind::XyChart,
        "quadrantChart" => Kind::Quadrant,
        "gantt" => Kind::Gantt,
        "timeline" => Kind::Timeline,
        "mindmap" => Kind::Mindmap,
        "gitGraph" => Kind::GitGraph,
        "journey" => Kind::Journey,
        _ => return None,
    })
}

pub(crate) fn parse(source: &str) -> Reading {
    let prelude = read_prelude(source);
    let Some((first, lines)) = prelude.lines.split_first() else {
        return Err(Failure { unsupported: false, name: None, line: None });
    };
    let head = diagram_header(&first.text);
    let Some((kind, rest)) = head.as_ref().and_then(|(word, rest)| Some((kind(word)?, rest.as_str()))) else {
        let name = head.map(|(word, _)| word);
        let unsupported = name.as_deref().is_some_and(|n| OTHERS.contains(&n));
        return Err(Failure { unsupported, name, line: Some(first.line) });
    };
    let mut out = match kind {
        Kind::Flowchart => flowchart::parse(lines, rest),
        Kind::Sequence => sequence::parse(lines),
        Kind::State => state::parse(lines),
        Kind::Class => class::parse(lines),
        Kind::Er => er::parse(lines),
        Kind::Pie => charts::pie(lines, rest),
        Kind::XyChart => charts::xy(lines, rest),
        Kind::Quadrant => charts::quadrant(lines),
        Kind::Gantt => gantt::parse(lines),
        Kind::Timeline => plans::timeline(lines),
        Kind::Journey => plans::journey(lines),
        Kind::Mindmap => mindmap::parse(lines, source),
        Kind::GitGraph => gitgraph::parse(lines, rest),
    };
    debug_assert!(matches!(out.model, Model::Graph(_)) || out.model.kind() == kind);
    let said = |s: Option<String>| s.filter(|s| !s.is_empty());
    out.acc_title = said(prelude.acc_title);
    out.acc_descr = said(prelude.acc_descr);
    out.init = prelude.init;
    out.title = out.title.or(prelude.title);
    Ok(out)
}
