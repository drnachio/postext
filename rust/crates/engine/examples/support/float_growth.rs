//! Expose unrounded VDT geometry for the safe-area float controls.
//! No resize decision or comparison tolerance belongs to this adapter.
use super::{balloons::rect, dialogue::Timer};
use postext_engine::{
    Document, Edit, Engine, Result, Snapshot,
    vdt::{Object, Role},
};
use serde_json::{Value, json};

pub(super) fn project<const ORDINARY: bool>(snapshot: &Snapshot) -> Value {
    let mut figures = vec![];
    let mut body = vec![];
    let mut strips = vec![];
    let mut pages = vec![];
    for p in snapshot.pages() {
        pages.push(p.columns.iter().map(|c| json!({"frame":rect(c.flow_bounds),"used":c.used})).collect::<Vec<_>>());
        for (index, f) in p.fragments.iter().enumerate() {
            if let Some(Object::Image(pic)) = f.object.as_deref() {
                let lines = f.lines.iter().map(|l| json!([l.text(), rect(l.bounds), l.baseline()])).collect::<Vec<_>>();
                figures.push(json!({"id":pic.id.as_ref(),"page":p.index,"column":f.column,
                    "frame":rect(f.bounds),"picture":rect(pic.bounds),"source":pic.crop.map(rect),"lines":lines}));
            } else if f.comic().is_some() {
                strips.push(json!([p.index, f.column, rect(f.bounds)]));
            } else if matches!(f.role, Role::Paragraph | Role::Heading(_)) && !f.hidden {
                // The ordinary block and the separately drawn title slot
                // have different line breaks. Compare the same block as
                // the 1.x column walk, including its hidden opener flag.
                let band = if ORDINARY { p.heading_band(index) } else { None };
                if band.is_some_and(|b| b.opener) {
                    continue;
                }
                let lines = band.map_or(f.lines.as_ref(), |b| b.ordinary.as_ref());
                let rows = lines.iter().map(|l| snapshot.exchange_line_text(f, l)).collect::<Vec<_>>();
                body.push(json!([p.index, f.column, f.bounds.y, f.bounds.height, rows]));
            }
        }
    }
    let converged = !snapshot.diagnostics().iter().any(|d| d.code == "float-convergence");
    json!({"figures":figures,"body":body,"strips":strips,"pages":pages,"converged":converged})
}

// A resource and its catalogue caption need not own the same source
// span. Ask the public VDT for the range of the placed fragment.
pub(super) fn cited(snapshot: &Snapshot) -> Value {
    let mut value = project::<true>(snapshot);
    let mut anchors = vec![];
    for page in snapshot.pages() {
        for f in page.fragments.iter() {
            if let Some(Object::Image(pic)) = f.object.as_deref() {
                let r = snapshot.fragment_source(f);
                anchors.push(json!([pic.id.as_ref(), r.map(|r| r.start.utf16), r.map(|r| r.end.utf16)]));
            }
        }
    }
    value["anchors"] = Value::Array(anchors);
    value["warnings"] = Value::Array(
        snapshot
            .diagnostics()
            .iter()
            .map(|d| json!([d.code, d.source.map(|r| r.start.utf16), d.source.map(|r| r.end.utf16)]))
            .collect(),
    );
    value
}

/// Compare the ordinal exposed by the consumer API with the authored
/// owner left untouched. Include the following text to catch a double
/// advance on a declaration that no longer places anything.
pub(super) fn ordered(snapshot: &Snapshot) -> Value {
    let mut value = cited(snapshot);
    let mut order = vec![];
    for item in snapshot.reading_order() {
        let f = item.first;
        if let Some(Object::Image(pic)) = f.object.as_deref() {
            order.push(json!([pic.id.as_ref(), snapshot.interchange_index(f)]));
        } else if f.lines.iter().any(|line| line.text() == "After the picture.") {
            order.push(json!(["after", snapshot.interchange_index(f)]));
        }
    }
    value["order"] = Value::Array(order);
    value
}

struct Probe {
    engine: Engine,
    book: Document,
    session: postext_engine::Session,
    current: Snapshot,
    start: usize,
    insert: String,
}

impl Probe {
    fn fresh(&self) -> Result<usize> {
        Ok(std::hint::black_box(self.engine.compose(&self.book)?).page_count())
    }

    fn change(&mut self, apply: bool) -> Result<usize> {
        let (n, s) = if apply { (0, self.insert.as_str()) } else { (self.insert.len(), "") };
        self.current = self.session.edit(Edit::new(&self.current, 0, self.start..self.start + n, s))?.snapshot;
        Ok(self.current.page_count())
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static LAST: std::cell::RefCell<Option<Probe>> = const { std::cell::RefCell::new(None) };
}

// Unique example-only export. The fixture owns all snapshots and inputs.
// Zero denotes an absent fixture, unknown operation or composition error.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn fixture_growth(op: u32) -> usize {
    LAST.with_borrow_mut(|s| {
        let Some(p) = s.as_mut() else { return 0 };
        match op {
            0 => p.fresh(),
            1 => p.change(false),
            2 => p.change(true),
            _ => return 0,
        }
        .unwrap_or(0)
    })
}

pub(super) fn measure(
    engine: &Engine,
    doc: Document,
    edit: &Value,
    rec: &mut impl Timer,
    project: fn(&Snapshot) -> Value,
) -> Result<Value> {
    let start = edit["start"].as_u64().unwrap() as usize;
    let insert = edit["insert"].as_str().unwrap();
    // The driver supplies the insertion offset in UTF-8 bytes.
    let mut session = engine.session(doc.clone())?;
    let original = session.compose()?;
    let current = session.edit(Edit::new(&original, 0, start..start, insert))?.snapshot;
    let changed = engine.compose(current.document())?;
    assert!(changed.pages().eq(current.pages()));
    assert_eq!(changed.diagnostics(), current.diagnostics());
    if edit["inspectContent"] == true {
        assert_eq!(project(&current), project(&changed));
    }
    let mut probe = Probe { engine: engine.clone(), book: doc, session, current, start, insert: insert.into() };
    rec.sample("compose", || probe.fresh())?;
    rec.transition("edit", |measure| probe.change(measure))?;
    assert!(probe.current.pages().eq(changed.pages()));
    assert_eq!(probe.current.diagnostics(), changed.diagnostics());
    if edit["inspectContent"] == true {
        assert_eq!(project(&probe.current), project(&changed));
    }
    #[cfg(target_arch = "wasm32")]
    LAST.with_borrow_mut(|s| *s = Some(probe));
    Ok(json!([project(&original), project(&changed)]))
}
