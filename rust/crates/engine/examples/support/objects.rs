//! Inner geometry in physical page coordinates. This projection does not
//! consult the exchange line array or count a placeholder as a text line.
use postext_engine::{
    Point, Rect, Snapshot,
    vdt::{LineRole, Object},
};
use serde_json::{Value, json};

fn coords(r: Rect) -> [f64; 4] {
    [r.x, r.y, r.width, r.height]
}

pub(super) fn project(doc: &Snapshot) -> Value {
    let mut items = vec![];
    for page in doc.pages() {
        let Some(sheet) = &page.composed else { continue };
        for frame in sheet.frames.iter() {
            for f in &page.fragments[frame.fragments.clone()] {
                let Some(id) = f.anchor.as_deref() else { continue };
                if doc.document().resource(id).is_none() {
                    continue;
                }
                let transform = |b| coords(f.transform.bounds(b));
                let mut cells = vec![];
                let body = match f.object.as_deref() {
                    Some(Object::Image(i)) => i.bounds,
                    Some(Object::Vector { bounds, .. }) => *bounds,
                    Some(Object::Table(t)) => {
                        for c in t.cells.iter() {
                            cells.push(json!({"row":c.row,"col":c.column,"rows":c.row_span,
                                "cols":c.column_span,"header":c.header,"box":transform(c.bounds)}));
                        }
                        t.bounds
                    }
                    _ => f.bounds,
                };
                let mut fields = vec![];
                for l in f.exchange_resource_lines() {
                    let name = match l.role {
                        LineRole::Caption => "caption".to_string(),
                        LineRole::ResourceNote => "note".to_string(),
                        LineRole::Cell(r, c) => format!("cell:{r}:{c}"),
                        _ => continue,
                    };
                    let at = l.origin();
                    let base = f.transform.apply(Point::new(at.x, at.y + l.line.baseline));
                    fields.push(json!({"name":name,"text":l.text(),"box":transform(l.advance_bounds()),
                        "baseline":[base.x,base.y]}));
                }
                items.push(json!({"page":page.index,"frame":frame.id.as_ref(),"id":id,
                    "body":transform(body),"cells":cells,"fields":fields}));
            }
        }
    }
    Value::Array(items)
}
