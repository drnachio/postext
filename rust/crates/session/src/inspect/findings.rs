//! Cheap projections for a status bar, a focused item and the full report.
use super::source;
use postext_engine::{Diagnostic, Line, Result, Severity, Snapshot, WordDivision};
use serde_json::{Value, json};

fn diagnostic(d: &Diagnostic) -> Value {
    let severity = match d.severity {
        Severity::Info => "info",
        Severity::Warning => "warning",
        Severity::Error => "error",
    };
    json!({"code":d.code,"severity":severity,"message":d.message,"source":d.source.map(source),"page":d.page})
}

pub(crate) fn diagnostics(items: &[Diagnostic]) -> Value {
    Value::Array(items.iter().map(diagnostic).collect())
}

pub(super) fn indexed(view: &Snapshot, index: usize) -> Value {
    let Some(item) = view.diagnostic(index) else { return Value::Null };
    let mut value = diagnostic(&item);
    value["line"] = view
        .diagnostic_line(index)
        .map_or(Value::Null, |id| json!({"page":id.location.page,"fragment":id.location.fragment,"line":id.line}));
    value
}

pub(super) fn word_fields(value: &mut Value, line: &Line) {
    if let Some(kind) = line.word_divided {
        value["wordDivided"] = json!(match kind {
            WordDivision::Character => "character",
            WordDivision::Syllable => "syllable",
        });
    }
    for (key, present) in [
        ("hardHyphen", line.hard_hyphen),
        ("wordOverflow", line.word_overflow),
        ("numberOverflow", line.number_overflow),
    ] {
        if present {
            value[key] = Value::Bool(true);
        }
    }
}

pub(super) fn preflight(view: &Snapshot, content: bool) -> Result<Value> {
    let r = view.preflight()?;
    let mut report = json!({
        "critical":r.has_critical(),
        "issues":r.issues.iter().map(|i|i.to_value()).collect::<Vec<_>>(),
        "images":r.images.iter().map(|i|i.to_value()).collect::<Vec<_>>(),
        "diagnostics":diagnostics(&r.diagnostics)
    });
    if content {
        report["content"] = diagnostics(view.diagnostics());
    }
    Ok(report)
}
