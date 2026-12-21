//! Controlled single-paragraph edits. Validate the entire revision
//! against an independently composed reference outside the timer.
use super::{Edit, Engine, Result, Value, json, open, timings::Recorder};

pub(super) fn edits(engine: &Engine, req: &Value, samples: usize) -> Result<Value> {
    let source = req["markdown"].as_str().unwrap();
    let mut replies = Vec::new();
    let aligned = req["key"] == "decimal-comma";
    let readings = req["key"] == "ruby";
    let divisions = req["key"] == "division";
    let wrap = req["wrapPrice"] == true;
    let changes: &[(&str, &str)] = if divisions {
        &[("PDF/UA", "CLIMATE"), ("PDF/UA", "PDF/X")]
    } else if wrap {
        &[("Café", "Café con leche, zumo de naranja y una tostada de pan de centeno")]
    } else if aligned {
        &[("12", "711"), ("50", "390")]
    } else if readings {
        &[("先生", "先人"), ("せん", "せ")]
    } else {
        &[("H", "W"), ("sky", "horizon")]
    };
    for &(old, new) in changes {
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
            if readings {
                let sheet = after.page_count() / 2;
                let page = after.page(sheet).unwrap();
                let (f, l) = page.lines().next().unwrap();
                assert_eq!(l.line.missing_glyphs(), 0);
                assert_eq!(l.line.readings().len(), 3);
                let changed = i % 2 == 0;
                let base = after.reading_source(f, l, 1).unwrap();
                let raw = &after.document().chapter(0).unwrap().source;
                assert_eq!(raw.slice(base.bytes())?.as_ref(), if old == "先生" && changed { "人" } else { "生" });
                let rt = &l.line.readings()[0];
                assert_eq!(&*rt.text, if old == "せん" && changed { "せ" } else { "せん" });
                assert!(rt.runs.iter().all(|r| r.line.missing_glyphs() == 0));
                let mark = f.transform.bounds(l.reading_bounds(0).unwrap());
                let hit = after.caret_at(sheet, mark.center()).unwrap();
                let target = expected.caret_at(sheet, mark.center()).unwrap();
                assert_eq!((hit.line, hit.offset, hit.start), (target.line, target.offset, target.start));
                assert!(update.damage.iter().any(|d| d.page == sheet && d.bounds.contains(mark.center())));
            }
            if aligned {
                let p = after.page(after.page_count() / 2).unwrap();
                let (fragment, line) = p.lines().next().unwrap();
                let range = after.line_source(fragment, line).unwrap();
                assert!(range.bytes().contains(&start));
                if wrap {
                    assert_eq!(update.reflow, postext_engine::Reflow::Region);
                    assert_eq!(p.lines().count() > 1, i % 2 == 0);
                    assert!(p.lines().any(|(_, l)| l.line.tabs().iter().any(|t| t.at == 359.)));
                    assert!(preview.is_some());
                } else {
                    assert_eq!(
                        line.text(),
                        if i % 2 == 1 {
                            "Café\t12,50"
                        } else if old == "12" {
                            "Café\t711,50"
                        } else {
                            "Café\t12,390"
                        }
                    );
                    assert_eq!(line.line.tabs()[0].at, 359.);
                }
                let caret = after.caret_at(p.index, line.advance_bounds().center()).unwrap();
                let target = expected.caret_at(p.index, line.advance_bounds().center()).unwrap();
                assert_eq!((caret.line, caret.offset, caret.start), (target.line, target.offset, target.start));
            }
            if divisions {
                let sheet = after.page_count() / 2;
                let page = after.page(sheet).unwrap();
                assert_eq!(page.lines().count(), if new == "PDF/X" && i % 2 == 0 { 4 } else { 5 });
                let mut n = 0;
                for (idx, d) in expected.diagnostics().iter().enumerate() {
                    if d.code.starts_with("wordDivided") {
                        n += 1;
                        let id = after.diagnostic_line(idx).unwrap();
                        assert_eq!(after.line_range(id), d.source);
                        assert_eq!(Some(id.location.page), d.page);
                        assert_eq!(after.diagnostic(idx).as_ref(), Some(d));
                    }
                }
                // A fixed last-page warning must follow every byte change.
                assert_eq!(n, if new == "CLIMATE" && i % 2 == 0 { 3 } else { 2 });
                assert!(update.damage.iter().any(|d| d.page == sheet));
            }
            let stable = preview.as_ref().is_some_and(|p| p.preserves_flow);
            let accepted = update.reflow == postext_engine::Reflow::Paragraph;
            assert_eq!(stable, accepted, "inconsistent preview at {} {i}", req["key"]);
            if let Some(prediction) = &preview {
                if aligned {
                    let tabs = prediction.paragraph.lines.iter().find(|line| !line.tabs().is_empty()).unwrap().tabs();
                    if wrap {
                        assert_eq!(prediction.paragraph.lines.len() > 1, i % 2 == 0);
                        assert!(!prediction.preserves_flow);
                    }
                    assert_eq!(tabs.len(), 1);
                    assert_eq!(tabs[0].at, 359.);
                    assert_eq!(tabs[0].align, postext_engine::TabAlign::Decimal);
                } else if readings {
                    let predicted = &prediction.paragraph.lines[0];
                    let placed = after.page(after.page_count() / 2).unwrap().lines().next().unwrap().1;
                    assert_eq!(predicted.readings(), placed.line.readings());
                } else if divisions {
                    assert!(prediction.paragraph.lines.iter().any(|l| l.word_divided.is_some()));
                    if new == "PDF/X" {
                        assert!(!accepted);
                    }
                } else {
                    assert!(prediction.paragraph.initial().is_some());
                }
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
