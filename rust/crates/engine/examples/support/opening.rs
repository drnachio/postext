//! Controlled single-paragraph edits. Validate the entire revision
//! against an independently composed reference outside the timer.
use super::{Edit, Engine, Result, Value, json, open, timings::Recorder};

pub(super) fn edits(engine: &Engine, req: &Value, samples: usize) -> Result<Value> {
    let source = req["markdown"].as_str().unwrap();
    let mut replies = Vec::new();
    for (old, new) in [("H", "W"), ("sky", "horizon")] {
        let start = source.find(if old == "H" { "Half past" } else { old }).unwrap();
        let initial = open(req, source)?;
        let mut changed = source.to_string();
        changed.replace_range(start..start + old.len(), new);
        let reference = [engine.compose(&open(req, &changed)?)?, engine.compose(&initial)?];
        let mut session = engine.session(initial)?;
        let mut view = session.compose()?;
        let mut time = Recorder::default();
        let mut previewed = 0;
        let mut preserved = 0;
        let mut local = 0;
        let mut work = vec![];
        for i in 0..samples + 5 {
            if i == 5 {
                time = Recorder::default();
            }
            let (from, to) = if i % 2 == 0 { (old, new) } else { (new, old) };
            let edit = || Edit::new(&view, 0, start..start + from.len(), to);
            let preview = time.time("preview", || session.preview(edit()))?;
            let update = time.time("edit", || session.edit(edit()))?;
            let expected = &reference[i % 2];
            let after = update.snapshot;
            assert!(after.pages().eq(expected.pages()), "stale page at {} {i}", req["key"]);
            assert_eq!(after.diagnostics(), expected.diagnostics());
            let stable = preview.as_ref().is_some_and(|p| p.preserves_flow);
            let accepted = update.reflow == postext_engine::Reflow::Paragraph;
            assert_eq!(stable, accepted, "inconsistent preview at {} {i}", req["key"]);
            if let Some(prediction) = &preview {
                assert!(prediction.paragraph.initial().is_some());
                if accepted {
                    let mut placed = after
                        .pages()
                        .flat_map(|p| p.fragments.iter())
                        .filter(|f| f.block == prediction.block)
                        .peekable();
                    assert_eq!(placed.peek().unwrap().opening, prediction.paragraph.opening);
                    assert!(
                        placed
                            .flat_map(|f| f.lines.iter())
                            .filter(|l| l.role == postext_engine::vdt::LineRole::Body)
                            .map(|l| &l.line)
                            .eq(prediction.paragraph.lines.iter())
                    );
                }
            }
            if i >= 5 {
                previewed += usize::from(preview.is_some());
                preserved += usize::from(stable);
                local += usize::from(accepted);
                let stats = after.statistics();
                work.push([stats.measured, stats.composed_pages, stats.reused_pages, update.damage.len()]);
            }
            view = after;
        }
        replies.push(json!({"from":old,"to":new,"times":time.samples,"bytes":time.bytes,
            "allocations":time.requests,"previews":previewed,"preserved":preserved,"local":local,"work":work}));
    }
    Ok(json!({"key":req["key"],"edits":replies}))
}

// The exchange reader records the initial separately from the strip
// of body lines alongside it, even when both belong to one paragraph.
pub(super) fn attach(doc: &super::Snapshot, record: &mut Value) {
    use postext_engine::{InitialNotice, vdt::LineRole};
    let mut notes = Vec::new();
    for (p, page) in doc.pages().zip(record["pages"].as_array_mut().unwrap()) {
        let mut result = Vec::new();
        for (i, f) in p.fragments.iter().enumerate() {
            let Some(opening) = &f.opening else { continue };
            let axes = p.frame_of(i).map_or_else(
                || doc.styles().page.page_to_flow(p.trim),
                |frame| frame.exchange_content_on(&doc.styles().page, p.trim),
            );
            if let Some(reason) = opening.notice {
                let lines = if let InitialNotice::Shrink(n) = reason { Some(n) } else { None };
                let source = doc.source(f.block).unwrap();
                let span = doc
                    .diagnostics()
                    .iter()
                    .find(|d| {
                        d.code == "dropCap"
                            && d.page == Some(p.index)
                            && d.source.is_some_and(|s| {
                                s.chapter == source.chapter
                                    && s.start.utf8 >= source.start.utf8
                                    && s.end.utf8 <= source.end.utf8
                            })
                    })
                    .expect("an opening notice must have a public diagnostic")
                    .source
                    .unwrap();
                notes.push(json!([
                    reason.reason(),
                    reason.handling(),
                    lines,
                    p.index,
                    span.start.utf16,
                    span.end.utf16
                ]));
            }
            let Some(cap) = &opening.initial else { continue };
            let find = |role| f.lines.iter().find(|l| l.role == role);
            let line = find(LineRole::Initial).unwrap();
            let b = axes.bounds(line.advance_bounds());
            let start = doc.source_units(f.block, cap.exchange_source.clone()).unwrap();
            let hanging = find(LineRole::Hanging).map(|h| {
                let b = axes.bounds(h.advance_bounds());
                json!([h.text(), b.x, b.y + h.line.baseline, h.line.advance])
            });
            let body = f
                .lines
                .iter()
                .filter(|l| l.role == LineRole::Body)
                .map(|l| {
                    let source = doc.line_source(f, l).unwrap();
                    let b = l.exchange_bounds(axes);
                    json!([
                        doc.exchange_line_text(f, l),
                        source.start.utf16,
                        source.end.utf16,
                        super::rect(b),
                        b.y + l.exchange_baseline(doc.fonts())
                    ])
                })
                .collect::<Vec<_>>();
            result.push(json!({"text":line.text(),"size":line.line.runs[0].size,"width":line.line.advance,
                "x":b.x,"baseline":b.y+line.line.baseline,"lines":cap.lines,"sink":cap.sink,
                "start":start.start.utf16,"end":start.end.utf16,"plain":[cap.exchange_plain.start,cap.exchange_plain.end],
                "word":cap.word.as_ref(),"rest":cap.word_rest,"hanging":hanging,"first":body}));
        }
        if p.composed.is_none() {
            let axes = doc.styles().page.page_to_flow(p.trim);
            let ink = p
                .lines()
                .filter(|(f, l)| {
                    l.role == LineRole::Body
                        && doc.block(f.block).is_some_and(|b| matches!(b.kind, postext_engine::BlockKind::Paragraph))
                })
                .map(|(f, l)| {
                    let r = doc.line_source(f, l).unwrap();
                    let b = l.exchange_bounds(axes);
                    json!([
                        doc.exchange_line_text(f, l),
                        r.start.utf16,
                        r.end.utf16,
                        super::rect(b),
                        b.y + l.exchange_baseline(doc.fonts())
                    ])
                })
                .collect::<Vec<_>>();
            page["flowInk"] = ink.into();
        }
        page["initials"] = result.into();
    }
    record["initialNotes"] = notes.into();
}
