//! The browser player uses this representation. Keep it at the boundary.
use super::{AnswerPolicy, Exercise, Grid, Slot, SlotKind};
use crate::{Rect, Transform, quality::PlacedOverlay};
use serde_json::{Value, json};
fn rectangle(r: Rect, map: Option<Transform>) -> Value {
    let mut out = json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height});
    if let Some(Transform(map)) = map {
        out["matrix"] = json!(map);
    }
    out
}

/// Adds to a record where the exercise and its responses are on the page.
pub(crate) fn located(record: &mut Value, o: &PlacedOverlay<'_>, dpi: f64) {
    record["overlay"] = json!({"pageIndex":o.page,"bbox":rectangle(o.flow, None)});
    for (n, slot) in o.exercise.slots.iter().enumerate() {
        let several = !matches!(slot.kind, SlotKind::Gap | SlotKind::Mark | SlotKind::Rank | SlotKind::Text);
        for r in o.regions.iter().filter(|r| r.slot == n) {
            let place = rectangle(r.flow, r.turn);
            if several && r.key != slot.key {
                record["slots"][n]["regions"][&r.key] = place;
                continue;
            }
            record["slots"][n]["region"] = place;
            if let Some(lines) = r.lines.filter(|_| slot.kind == SlotKind::Text) {
                record["slots"][n]["linePt"] = json!(r.flow.height / lines * 72. / dpi);
            }
        }
    }
}

impl Slot {
    fn wire(&self, include: bool) -> Value {
        let mut v = json!({"key":self.key,"kind":self.kind.name()});
        if include {
            if !self.correct.is_empty()
                || matches!(self.kind, SlotKind::Choice | SlotKind::TrueFalse | SlotKind::Mark | SlotKind::Pair)
            {
                v["correct"] = json!(self.correct)
            }
            if !self.accept.is_empty()
                || !matches!(self.kind, SlotKind::Choice | SlotKind::TrueFalse | SlotKind::Mark | SlotKind::Pair)
            {
                v["accept"] = json!(self.accept)
            }
        }
        if self.kind == SlotKind::Choice {
            v["options"] = json!(self.options);
            v["multiple"] = json!(self.multiple);
        }
        if let Some(b) = self.area {
            v["box"] = json!(b);
        }
        if let Some(n) = self.line_pt {
            v["linePt"] = json!(n);
        }
        if let Some(cell) = self.cell {
            v["cell"] = json!(cell);
        }
        if self.bare {
            v["bare"] = json!(true);
        }
        v
    }
}
impl Grid {
    fn wire(&self) -> Value {
        let mut v = json!({"kind":self.kind.name(),"box":self.area,"rows":self.rows,"cols":self.columns,
            "cellPt":self.cell_pt,"xPt":self.origin_pt[0],"yPt":self.origin_pt[1]});
        if self.rtl {
            v["rtl"] = json!(true);
        }
        if !self.rows_pt.is_empty() {
            v["rowsPt"] = json!(self.rows_pt);
        }
        if let Some(dots) = self.dots_pt {
            v["dotsPt"] = json!(dots);
        }
        v
    }
}
impl crate::Snapshot {
    /// The record of an exercise as the book prints it. The rows to join are
    /// where the page has them: their heights are only known once their
    /// words are set.
    pub(crate) fn exercise_record(&self, e: &Exercise, answers: AnswerPolicy, source: Option<usize>) -> Value {
        let mut out = e.interchange(answers, source);
        for (n, grid) in e.grids.iter().enumerate().filter(|g| !g.1.rows_pt.is_empty()) {
            let mut places = (e.start.index..e.end)
                .flat_map(|index| self.locations(crate::BlockId { index, ..e.start }))
                .filter_map(|l| self.fragment(*l)?.object.as_deref());
            let table = places.find_map(|o| match o {
                crate::vdt::Object::Table(t) if t.answer.as_ref().is_some_and(|a| a.id == grid.area) => {
                    Some(t.entire())
                }
                _ => None,
            });
            let Some(table) = table else { continue };
            let points = 72. / self.styles().page.dpi;
            // The rows of vertical text stand one at the left of the other.
            let turned = self.styles().page.writing.vertical();
            let middle = |c: &crate::vdt::Cell| {
                let at = c.bounds.center();
                points * if turned { table.bounds.right() - at.x } else { at.y - table.bounds.y }
            };
            let rows: Vec<_> = table.cells.iter().filter(|c| c.column == 0).map(middle).collect();
            if rows.len() == grid.rows {
                out["grids"][n]["rowsPt"] = json!(rows);
            }
        }
        out
    }

    /// The answers of all the exercises, to correct them outside the book.
    /// They are here whether or not the publications carry them
    /// (`exercises.digital.keys`), in the format of the 1.x command.
    pub fn answer_key(&self) -> Value {
        let digital = &self.exercises().digital;
        let settings = digital.interchange();
        let entry = |e: &Exercise| {
            let mut own = e.interchange(AnswerPolicy::Include, None);
            let mut v = json!({"chapter":e.start.chapter});
            for k in ["id", "ordinal", "number", "kind", "style", "anchor", "title", "key", "solution", "categories"] {
                if let Some(value) = own.get_mut(k) {
                    v[k] = value.take();
                }
            }
            if let Some(labels) = settings["styles"][&e.style].get("trueFalse") {
                v["trueFalse"] = labels.clone();
            }
            v["slots"] = own["slots"].take();
            v
        };
        let mut v = json!({"version":1});
        if digital.passing_score > 0. {
            let score = digital.passing_score;
            v["passingScore"] = if score.fract() == 0. { json!(score as u64) } else { json!(score) };
        }
        v["exercises"] = self.exercises().all().iter().map(entry).collect();
        v
    }
}
impl Exercise {
    /// Export one record in the 1.x exercise runtime format. Pass the
    /// fence's UTF-16 position in the chapter body for sourceStart.
    pub fn interchange(&self, policy: AnswerPolicy, source_start: Option<usize>) -> Value {
        let include = policy == AnswerPolicy::Include;
        let mut slots: Vec<_> = self.slots.iter().map(|s| s.wire(include)).collect();
        for &(slot, area) in &self.legacy_areas {
            let mut item = slots[slot].clone();
            item["box"] = json!(area);
            slots.push(item);
        }
        let mut v = json!({"id":self.id,"ordinal":self.ordinal,"number":self.number,"kind":self.kind.name(),
            "style":self.style,"slots":slots,"key":if include {&*self.key}else{""}});
        if include && !self.solution.is_empty() {
            v["solution"] = json!(self.solution);
        }
        if !self.hints.is_empty() {
            v["hints"] = json!(self.hints);
        }
        for (k, val) in
            [("anchor", &self.anchor), ("title", &self.title), ("anchorText", &self.anchor_text), ("mark", &self.mark)]
        {
            if let Some(s) = val {
                v[k] = json!(s);
            }
        }
        if !self.categories.is_empty() {
            v["categories"] = json!(self.categories);
        }
        if !self.grids.is_empty() {
            v["grids"] = Value::Array(self.grids.iter().map(Grid::wire).collect());
        }
        if let Some(n) = source_start {
            v["sourceStart"] = json!(n);
        }
        v
    }
}
