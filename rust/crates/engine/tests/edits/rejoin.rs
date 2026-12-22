use super::{CancellationToken, Chapter, Document, Edit, Engine, Error, Position, Reflow, Snapshot, Stage, compare};
use serde_json::{Value, json};
use std::sync::Arc;

const PORT: &str = "El barco baja por el río hasta las últimas casas del muelle.";
const SHORT: &str = "El café está listo.";
const LONG: &str = "Vuelve el último tren por la vía cercana.";
const SUN: &str = "Vuelve el sol.";
const DAWN: &str = "Por la mañana.";

pub(super) fn setup() -> (Engine, Value) {
    let mut engine = Engine::new();
    let font = include_bytes!("../../../../../apps/web/public/fonts/Lora-Regular.ttf");
    for name in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(name, &font[..]).unwrap();
    }
    let fixture: Value = serde_json::from_str(include_str!("../../../../migration/composed/reflow.json")).unwrap();
    (engine, fixture["config"].clone())
}

fn book(source: &str, config: &Value) -> Document {
    Document::book("Puerto", "es", vec![Chapter::new("one.md", "", source)], config.clone()).unwrap()
}

fn run(blocks: &[&str], n: usize) -> String {
    blocks.iter().copied().cycle().take(blocks.len() * n).collect::<Vec<_>>().join("\n\n")
}

fn shared(before: &Snapshot, after: &Snapshot, changed: &[usize]) {
    assert_eq!(before.page_count(), after.page_count());
    for (n, (p, q)) in before.pages().zip(after.pages()).enumerate() {
        assert_eq!(std::ptr::eq(p, q), !changed.contains(&n), "sharing page {n}");
        assert_eq!(p == q, !changed.contains(&n), "content of page {n}");
    }
}

#[test]
fn reverse_links_and_events_change_together_across_columns_and_sheets() {
    let (engine, mut config) = setup();
    let source = run(&[PORT, SHORT, DAWN, SUN, PORT, SHORT, DAWN], 8);
    let at = source.match_indices(SHORT).nth(8).unwrap().0;
    let goes = source.match_indices(SUN).nth(4).unwrap().0;
    for columns in [false, true] {
        let changed: &[usize] = if columns {
            config["layout"]["layoutType"] = json!("double");
            config["page"]["width"]["value"] = json!(332);
            &[4]
        } else {
            &[8, 9]
        };
        let mut session = engine.session(book(&source, &config)).unwrap();
        let initial = session.compose().unwrap();
        let moved = initial.block_at(Position::new(0, goes)).unwrap();
        let mut before = initial.clone();
        for (old, new) in [(SHORT, LONG), (LONG, SHORT)] {
            let from = before.source(before.block_at(Position::new(0, at)).unwrap()).unwrap();
            let edit =
                Edit::utf16(&before, 0, from.start.utf16..from.start.utf16 + old.encode_utf16().count(), new).unwrap();
            let preview = session.preview(edit.clone()).unwrap().unwrap();
            assert!(!preview.preserves_flow);
            assert_eq!(session.document().revision(), before.revision());
            let mut observed = Vec::new();
            let update = session
                .edit_with(edit, &CancellationToken::new(), |event| {
                    if let Some(page) = event.page {
                        observed.push(page.clone());
                    }
                })
                .unwrap();
            assert_eq!(update.reflow, Reflow::Region);
            assert!(update.damage.iter().map(|d| d.page).eq(changed.iter().copied()));
            assert!(observed.iter().map(|p| p.index).eq(changed.iter().copied()));
            let after = update.snapshot;
            assert!(observed.iter().all(|p| Some(p) == after.page(p.index)));
            let moved_here = after.locations(moved)[0];
            assert_eq!(moved_here.page, if columns { 4 } else { 8 + usize::from(new == LONG) });
            let piece = after.fragment(moved_here).unwrap();
            assert_eq!(piece.column, usize::from(columns && new == LONG));
            assert_eq!(piece.block, moved);
            assert_eq!(after.source(moved).unwrap().start.utf8, goes + new.len() - SHORT.len());
            assert_eq!(after.statistics().measured, 1);
            assert_eq!(after.statistics().parsed_blocks, 1);
            assert_eq!(after.statistics().reused_paragraphs, 7);
            assert!(
                after
                    .fragment(after.locations(preview.block)[0])
                    .unwrap()
                    .lines
                    .iter()
                    .map(|l| &l.line)
                    .eq(preview.paragraph.lines.iter())
            );
            shared(&before, &after, changed);
            compare(&engine, &after);
            before = after;
        }
        assert!(initial.pages().eq(before.pages()));
        assert_eq!(initial.source(moved), before.source(moved));
    }
}

#[test]
fn local_commit_can_be_cancelled_after_either_provisional_page() {
    let (engine, config) = setup();
    let source = run(&[PORT, SHORT, DAWN, SUN, PORT, SHORT, DAWN], 6);
    let mut session = engine.session(book(&source, &config)).unwrap();
    let before = session.compose().unwrap();
    let at = source.match_indices(SHORT).nth(6).unwrap().0;
    let edit = Edit::new(&before, 0, at..at + SHORT.len(), LONG);
    for stop in [Some(6), Some(7), None] {
        let token = CancellationToken::new();
        let result = session.edit_with(edit.clone(), &token, |progress| {
            if progress.page.is_some_and(|page| Some(page.index) == stop)
                || stop.is_none() && progress.stage == Stage::Complete
            {
                token.cancel();
            }
        });
        assert_eq!(result.unwrap_err(), Error::Cancelled);
        assert!(Arc::ptr_eq(&session.snapshot().unwrap().retain_page(6).unwrap(), &before.retain_page(6).unwrap()));
        assert_eq!(session.document().revision(), before.revision());
        compare(&engine, session.snapshot().unwrap());
    }
    let accepted = session.edit(edit.clone()).unwrap();
    assert_eq!(accepted.reflow, Reflow::Region);
    compare(&engine, &accepted.snapshot);
    assert_eq!(session.preview(edit).unwrap_err(), Error::StaleRevision);
}

#[test]
fn reserved_or_dependent_flow_restarts_but_plain_text_resumes_in_the_publication_driver() {
    let (engine, config) = setup();
    let unit = run(&[PORT, SHORT, DAWN], 12);
    for (source, first) in [
        (format!("{unit}\n\nFinal.[^n]\n\n[^n]: Al final."), 0),
        (format!("{unit}\n\n:::toc\n\n# Final"), 0),
        (run(&[PORT, SHORT, DAWN, SUN], 24), 3),
    ] {
        let mut session = engine.session(book(&source, &config)).unwrap();
        let before = session.compose().unwrap();
        let at = source.match_indices(SHORT).nth(3).unwrap().0;
        let mut seen = Vec::new();
        let update = session
            .edit_with(Edit::new(&before, 0, at..at + SHORT.len(), LONG), &CancellationToken::new(), |event| {
                if let Some(page) = event.page {
                    seen.push(page.index);
                }
            })
            .unwrap();
        assert_eq!(update.reflow, Reflow::Publication, "{:?}", source.lines().last());
        assert_eq!(seen.first(), Some(&first));
        assert_eq!(seen.len(), (update.snapshot.page_count() - first) * update.snapshot.statistics().passes);
        if first > 0 {
            assert!(seen.into_iter().eq(first..update.snapshot.page_count()));
            assert_eq!(update.snapshot.statistics().reused_paragraphs, 4 * (24 - first) - 1);
        }
        compare(&engine, &update.snapshot);
    }
}

#[test]
fn short_sequences_match_fresh_layout_in_both_edit_directions() {
    // Change the frame preceding the edit, widow policy, script direction
    // and grid independently. Include edits of the first row, inside
    // multi-page splits and on both sides of a column boundary.
    let (engine, base) = setup();
    let mut crossing = 0;
    let mut starts = 0;
    let mut totals = [0; 4];
    for (mode, &(writing, rtl)) in
        [("horizontal-tb", false), ("horizontal-tb", true), ("vertical-rl", false), ("vertical-lr", false)]
            .iter()
            .enumerate()
    {
        let mut config = base.clone();
        let vertical = mode >= 2;
        config["layout"]["writingMode"] = json!(writing);
        config["direction"] = json!(if rtl { "rtl" } else { "ltr" });
        config["page"]["margins"]["mirror"] = json!(true);
        config["page"]["margins"]["left"]["value"] = json!(13);
        config["page"]["margins"]["right"]["value"] = json!(19);
        for case in 0..3 {
            let columns = case == 1;
            let grid = case != 0;
            let measure = if columns { 332 } else { 176 };
            let depth = if case == 2 { 130 } else { 112 };
            config["bodyText"]["snapToGrid"] = json!(grid);
            config["bodyText"]["avoidOrphans"] = json!(case != 2);
            config["bodyText"]["avoidWidows"] = json!(case != 2);
            config["layout"]["layoutType"] = json!(if columns { "double" } else { "single" });
            config["page"]["width"]["value"] = json!(if vertical { depth } else { measure });
            config["page"]["height"]["value"] = json!(if vertical { measure } else { depth });
            let long = format!("{PORT} {LONG} {PORT} {DAWN} {PORT}");
            let part = [PORT, SHORT, DAWN, SUN, PORT, SHORT, DAWN, &long, SHORT, PORT, DAWN];
            let source = run(&part, 4);
            let mut session = engine.session(book(&source, &config)).unwrap();
            let original = session.compose().unwrap();
            let mut previous = original.clone();
            for index in [0, 1, 2, 3, 4, 5, 7, 8, 11, 12, 16, 19, 21] {
                let id = super::BlockId { chapter: 0, index };
                let old = part[index % part.len()];
                let replacement = if old == SHORT { LONG } else { SHORT };
                for value in [replacement, old] {
                    let edit = Edit::new(&previous, 0, previous.source(id).unwrap().bytes(), value);
                    let update = session.edit(edit).unwrap();
                    let next = update.snapshot;
                    compare(&engine, &next);
                    if update.reflow == Reflow::Region {
                        totals[mode] += 1;
                        let first = previous.locations(id)[0];
                        starts += usize::from(first.fragment == 0);
                        crossing += usize::from(update.damage.len() > 1);
                        shared(&previous, &next, &update.damage.iter().map(|d| d.page).collect::<Vec<_>>());
                    }
                    previous = next;
                }
                assert!(previous.pages().eq(original.pages()));
            }
        }
    }
    assert!(totals.iter().all(|n| *n > 0));
    assert!(crossing > 0 && starts > 0);
}

// A gap of two rows can remain before a three-row paragraph. It gives
// the previous two sheets room to change without moving the next one.
#[test]
fn the_edited_paragraph_itself_can_split_and_return_to_an_earlier_page() {
    let (engine, config) = setup();
    let three = format!("{PORT} {DAWN}");
    let four = format!("{PORT} {LONG}");
    let five = format!("{PORT} {PORT} {DAWN}");
    for (before, old, new, after, pull) in [
        (vec![PORT, SHORT, DAWN], LONG, SHORT, vec![three.as_str(), &three, PORT, SHORT, DAWN], true),
        (vec![PORT], four.as_str(), five.as_str(), vec![PORT, PORT, SHORT, DAWN], false),
    ] {
        let index = before.len();
        let id = super::BlockId { chapter: 0, index };
        let source = [before, vec![old], after].concat().join("\n\n");
        let mut session = engine.session(book(&source, &config)).unwrap();
        let view = session.compose().unwrap();
        let mut snapshot = view.clone();
        for change in [new, old] {
            let update = session.edit(Edit::new(&snapshot, 0, snapshot.source(id).unwrap().bytes(), change)).unwrap();
            let next = update.snapshot;
            compare(&engine, &next);
            assert_eq!(update.reflow, Reflow::Region);
            if pull {
                assert_ne!(snapshot.locations(id)[0].page, next.locations(id)[0].page);
            } else {
                assert_eq!(snapshot.locations(id).len(), 2);
                assert_eq!(next.locations(id).len(), 2);
                let on_second = |v: &Snapshot| v.fragment(v.locations(id)[1]).unwrap().first_line;
                assert_ne!(on_second(&snapshot), on_second(&next));
            }
            snapshot = next;
        }
        assert!(view.pages().eq(snapshot.pages()));
    }
}

#[test]
fn a_moving_destination_and_its_page_number_are_recomputed_together() {
    let (engine, config) = setup();
    let mut source = run(&[PORT, SHORT, DAWN, SUN], 8);
    source.truncate(source.len() - SUN.len());
    source.push_str("El [sol]{#luz}.\n\nVéase :ref{id=luz style=pageNumber}.");
    let mut session = engine.session(book(&source, &config)).unwrap();
    let initial = session.compose().unwrap();
    let at = source.match_indices(SHORT).nth(2).unwrap().0;
    let link = initial.anchor("luz").unwrap();
    let check = |v: &Snapshot, number: usize| {
        assert!(v.statistics().converged);
        assert!(v.statistics().passes > 1);
        assert_eq!(v.locations(link)[0].page, number - 1);
        let reference = v.pages().flat_map(postext_engine::Page::lines).last().unwrap().1.text();
        assert_eq!(reference, format!("Véase {number}."));
        compare(&engine, v);
    };
    check(&initial, 8);
    let mut current = initial.clone();
    for (from, to, number) in [(SHORT, LONG, 9), (LONG, SHORT, 8)] {
        let update = session.edit(Edit::new(&current, 0, at..at + from.len(), to)).unwrap();
        assert_eq!(update.reflow, Reflow::Publication);
        check(&update.snapshot, number);
        current = update.snapshot;
    }
    assert!(current.pages().eq(initial.pages()));
}

#[test]
fn float_reservations_and_loose_paragraphs_require_global_placement() {
    let (engine, mut config) = setup();
    let source = run(&[PORT, SHORT, DAWN], 7);
    let at = source.match_indices(SHORT).nth(3).unwrap().0;
    let mut manifest = json!({"name":"Puerto","version":1,"id":"puerto","configVersion":29,
        "locale":"es","markdown":"one.md","config":config,
        "resources":[{"id":"ship","kind":"svg","typeId":"figure","file":"ship.svg",
            "svg":{"fileId":"ship.svg","width":100,"height":14},"placement":{"position":"top"}}]});
    // Leave room for a top float, its grid gaps and a body line.
    manifest["config"]["page"]["height"]["value"] = json!(176);
    let map = std::collections::BTreeMap::from([
        ("preset.json".to_string(), Arc::<[u8]>::from(manifest.to_string().into_bytes())),
        ("ship.svg".into(), b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='14'/>".as_slice().into()),
        ("one.md".into(), format!("{source}\n\n::resource{{id=\"ship\"}}\n\n{DAWN}").into_bytes().into()),
    ]);
    let float = postext_engine::OpenOptions::default().from_provider(Arc::new(map)).unwrap();
    config["headings"]["balancing"] = json!({"enabled":true,"looseParagraphs":true,"fillShortColumns":true});
    for (floats, document) in [(true, float), (false, book(&source, &config))] {
        let mut session = engine.session(document).unwrap();
        let initial = session.compose().unwrap();
        assert!(initial.diagnostics().iter().all(|finding| finding.code != "float-convergence"));
        assert_eq!(initial.pages().any(|p| p.floats().count() > 0), floats);
        let edit = Edit::new(&initial, 0, at..at + SHORT.len(), LONG);
        let update = session.edit(edit).unwrap();
        assert_eq!(update.reflow, Reflow::Publication);
        compare(&engine, &update.snapshot);
    }
}

#[test]
fn ordinary_edits_preserve_running_page_numbers_and_later_named_destinations() {
    let (engine, mut config) = setup();
    config["footer"]["elements"] = json!([{"id":"folio","kind":"text","content":"{pageNumber}/{bookTotalPages}"}]);
    let source = format!("{}\n\n## Final {{#fin}}", run(&[PORT, SHORT, DAWN], 12));
    let at = source.match_indices(SHORT).nth(4).unwrap().0;
    let mut session = engine.session(book(&source, &config)).unwrap();
    let before = session.compose().unwrap();
    let anchor = before.anchor("fin").unwrap();
    let edit = Edit::new(&before, 0, at..at + SHORT.len(), LONG);
    let update = session.edit(edit).unwrap();
    assert_eq!(update.reflow, Reflow::Region);
    let after = update.snapshot;
    let page = after.page(4).unwrap();
    assert!(!page.running.is_empty());
    assert_eq!(page.running, before.page(4).unwrap().running);
    assert_eq!(after.anchor("fin"), Some(anchor));
    assert_eq!(after.locations(anchor), before.locations(anchor));
    assert_ne!(after.source(anchor).unwrap().start.utf8, before.source(anchor).unwrap().start.utf8);
    shared(&before, &after, &[4]);
    compare(&engine, &after);
}

#[path = "rejoin/resume.rs"]
mod resume;

#[path = "rejoin/running.rs"]
mod running;
