//! Optional run and object details. Retain the native composition's
//! geometry and only generate MathML for an individual requested run.
use super::{color, line_id, rect, source};
use crate::commands::index;
use postext_engine::{
    Alignment, Equation, Error, Fragment, GlyphRun, Line, Result, Snapshot, Transform,
    vdt::{Image, LineRole, Object, TableRules},
};
use serde_json::{Value, json};

pub(super) fn equation(
    view: &Snapshot,
    owner: Option<(&Fragment, LineRole)>,
    line: &Line,
    placement: Transform,
    run: &GlyphRun,
    eq: &Equation,
) -> Value {
    let area = &eq.layout;
    let transform = eq.placement(run.start, line.baseline, line.writing.vertical()).then(placement);
    // A caption or table cell has its own field-relative offsets. Never
    // use them as offsets into the Markdown of the enclosing paragraph.
    let range = owner.filter(|(f, role)| f.generated.is_none() && *role == LineRole::Body).and_then(|(f, _)| {
        let g = line.run_glyphs(run)?.first()?;
        view.source_units(f.block, g.source())
    });
    json!({
        "tex":eq.formula.tex(),"display":eq.formula.display(),"labels":eq.formula.labels(),
        "error":eq.error.as_deref(),"unknownMacros":eq.formula.unknown_macros(),
        "source":range.map(source),"width":area.width,"height":area.height(),
        "ascent":area.ascent,"depth":area.depth,"scale":area.scale,
        "viewBox":rect(area.view_box),"transform":transform.0,"bounds":rect(transform.bounds(area.view_box))
    })
}

pub(super) fn semantic(view: &Snapshot, v: &Value) -> Result<Value> {
    let id = line_id(v)?;
    let line = view.line(id).ok_or(Error::InvalidPosition)?;
    let run = line.line.runs.get(index(v, "run")?).ok_or(Error::InvalidPosition)?;
    let eq = run.equation.as_deref().ok_or(Error::InvalidPosition)?;
    let mut value = equation(
        view,
        view.fragment(id.location).map(|f| (f, line.role)),
        &line.line,
        Transform::translation(line.origin()),
        run,
        eq,
    );
    value["mathml"] = Value::String(eq.formula.mathml());
    Ok(value)
}

pub(super) fn image(i: &Image) -> Value {
    let mut value = json!({"kind":"image","id":i.id.as_ref(),"file":i.file.as_deref(),"alt":i.alt.as_ref(),
        "decorative":i.decorative,"bounds":rect(i.bounds),"crop":i.crop.map(rect),"intrinsic":i.intrinsic});
    if let Some(slices) = &i.slices {
        let at = i.bounds.origin();
        let piece = |p: &Image| json!({"bounds":rect(p.bounds.translate(at)),"crop":p.crop.map(rect)});
        value["slices"] = slices.pieces.iter().map(piece).collect();
    }
    value
}

fn alignment(value: Alignment) -> &'static str {
    match value {
        Alignment::Left => "left",
        Alignment::Right => "right",
        Alignment::Start => "start",
        Alignment::End => "end",
        Alignment::Center => "center",
        Alignment::Justify => "justify",
    }
}

fn rules(value: &TableRules) -> Value {
    match value {
        TableRules::None => json!({"kind":"none"}),
        TableRules::Grid => json!({"kind":"grid"}),
        TableRules::Horizontal => json!({"kind":"horizontal"}),
        TableRules::Outer => json!({"kind":"outer"}),
        TableRules::Booktabs(items) => {
            json!({"kind":"booktabs","rects":items.iter().copied().map(rect).collect::<Vec<_>>()})
        }
        _ => json!({"kind":"other"}),
    }
}

pub(super) fn object(o: &Object) -> Value {
    match o {
        Object::Image(i) => image(i),
        Object::Vector { bounds, alt, .. } => json!({"kind":"vector","bounds":rect(*bounds),"alt":alt.as_ref()}),
        Object::Table(t) => {
            json!({"kind":"table","bounds":rect(t.bounds),"rows":t.rows,"columns":t.columns,"headerRows":t.header_rows,
            "rules":rules(&t.rules),"stroke":color(t.stroke),"strokeWidth":t.stroke_width,
            "cells":t.cells.iter().map(|c|json!({"row":c.row,"column":c.column,"rowSpan":c.row_span,
            "columnSpan":c.column_span,"bounds":rect(c.bounds),"text":c.content.as_ref(),"header":c.header,
            "sourceColumn":c.source_column,"alignment":alignment(c.alignment),"image":c.image.as_deref().map(image),
            "lines":[c.lines.start,c.lines.end],"fill":color(c.fill)})).collect::<Vec<_>>()})
        }
        _ => Value::Null,
    }
}
