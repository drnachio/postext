//! Running fields on a first appearance, changed parity and a removed sheet.
use super::{DAWN, LONG, PORT, SHORT, SUN, book, compare, run, setup};
use postext_engine::{
    CancellationToken, Chapter, Command, Document, Edit, Error, Position, Snapshot, Stage,
    vdt::{Decoration, DecorationSource},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn text(view: &Snapshot, i: usize) -> Vec<&str> {
    view.page(i)
        .unwrap()
        .decorations
        .iter()
        .filter_map(|d| match d {
            Decoration::Text(t) => Some(t.line.text.as_ref()),
            _ => None,
        })
        .collect()
}

fn ink(v: &Snapshot, i: usize) -> Vec<(&str, postext_engine::Transform)> {
    let mut placed = Vec::new();
    for cmd in v.display_list(i).unwrap().commands {
        if let Command::Glyphs(g) = cmd {
            placed.extend(g.glyphs.iter().map(|glyph| (g.text, g.placement(glyph))));
        }
    }
    placed
}

#[test]
fn the_new_sheet_uses_the_retained_title_side_and_folio_series() {
    let (engine, mut config) = setup();
    let design: Value =
        serde_json::from_str(include_str!("../../../../../migration/composed/reflow-folios.json")).unwrap();
    config["header"] = design["header"].clone();
    config["header"]["elements"][0]["content"] = json!("{chapterTitle} · {title}");
    config["header"]["elements"][1]["content"] = json!("Par · {chapterTitle}");
    config["footer"] = design["footer"].clone();
    config["layout"]["columnRule"] = design["columnRule"].clone();
    config["page"]["margins"]["mirror"] = true.into();
    config["page"]["margins"]["left"]["value"] = 12.into();
    config["page"]["margins"]["right"]["value"] = 20.into();
    for columns in [1, 2] {
        config["layout"]["layoutType"] = json!(if columns == 1 { "single" } else { "double" });
        config["page"]["width"]["value"] = json!(if columns == 1 { 176 } else { 332 });
        for count in [26, 27] {
            let source = run(&[PORT, SHORT, DAWN, SUN], count * columns);
            let at = source.match_indices(SHORT).nth(10 * columns).unwrap().0;
            let lead = "---\ntitle: Mar\n---\n\n# Muelle\n\n:::pagebreak\n\n:::numbering{format=i startAt=8}";
            let doc = Document::book(
                "Puerto",
                "es",
                vec![Chapter::new("one.md", "", lead), Chapter::new("two.md", "", source)],
                config.clone(),
            )
            .unwrap();
            let mut session = engine.session(doc).unwrap();
            let original = session.compose().unwrap();
            let mut prev = original.clone();
            for (from, to) in [(SHORT, LONG), (LONG, SHORT)] {
                let id = prev.block_at(Position::new(1, at)).unwrap();
                let start = prev.locations(id)[0].page;
                let mut events = vec![];
                let edit = Edit::new(&prev, 1, at..at + from.len(), to);
                let update = session
                    .edit_with(edit, &CancellationToken::new(), |e| {
                        if let Some(page) = e.page {
                            events.push(page.clone());
                        }
                    })
                    .unwrap();
                let now = update.snapshot;
                assert_eq!(now.page_count(), original.page_count() + usize::from(to == LONG));
                compare(&engine, &now);
                let last = now.page_count() - 1;
                let end = now.page(last).unwrap();
                assert_ne!(end.number_format.as_ref(), "decimal");
                assert_eq!(
                    text(&now, last),
                    [if last % 2 == 0 { "Muelle · Mar" } else { "Par · Muelle" }, end.label.as_ref()]
                );
                assert_eq!(
                    end.decoration_sources.iter().filter(|s| matches!(s, DecorationSource::ColumnRule)).count(),
                    columns - 1
                );
                assert!(end.running.iter().all(|e| e.content.is_none()));
                let fresh = engine.compose(now.document()).unwrap();
                assert!(!ink(&now, last).is_empty());
                assert_eq!(ink(&now, last), ink(&fresh, last));
                assert!(events.iter().eq(now.pages().skip(start)));
                assert!(now.statistics().reused_paragraphs < (count - 8) * 4 * columns);
                prev = now;
            }
            assert!(original.pages().eq(prev.pages()));
        }
    }
}

#[test]
fn cancellation_while_the_new_folio_is_visible_leaves_the_old_sheet_in_place() {
    let (engine, mut config) = setup();
    config["footer"]["elements"] = json!([{"id":"leaf","kind":"text","content":"No. {pageNumber}"}]);
    let raw = run(&[PORT, SHORT, DAWN, SUN], 50);
    let at = raw.match_indices(SHORT).nth(49).unwrap().0;
    let mut session = engine.session(book(&raw, &config)).unwrap();
    let before = session.compose().unwrap();
    let change = Edit::new(&before, 0, at..at + SHORT.len(), LONG);
    let cancel = CancellationToken::new();
    let error = session
        .edit_with(change.clone(), &cancel, |progress| {
            if progress.stage == Stage::Page && progress.page.is_some_and(|p| p.index == 50) {
                assert_eq!(progress.page.unwrap().running.len(), 1);
                cancel.cancel();
            }
        })
        .unwrap_err();
    assert_eq!(error, Error::Cancelled);
    assert_eq!(session.document().revision(), before.revision());
    assert!(Arc::ptr_eq(&before.retain_page(49).unwrap(), &session.snapshot().unwrap().retain_page(49).unwrap()));
    let result = session.edit(change).unwrap().snapshot;
    compare(&engine, &result);
    assert_eq!(text(&result, 50), ["No. 51"]);
    assert_eq!(result.statistics().reused_paragraphs, 3);
}

#[test]
fn the_first_even_page_can_introduce_a_missing_glyph_or_fail_strict_composition() {
    for strict in [false, true] {
        let (mut engine, mut config) = setup();
        engine.options_mut().strict_fonts = strict;
        config["header"]["elements"] = json!([{"id":"alternate","kind":"text","parity":"even",
            "content":"家","fontFamily":"Lora"}]);
        let raw = run(&[PORT, SHORT, DAWN, SUN], 1);
        let at = raw.find(SHORT).unwrap();
        let mut session = engine.session(book(&raw, &config)).unwrap();
        let old = session.compose().unwrap();
        assert_eq!(old.page_count(), 1);
        assert!(old.diagnostics().is_empty());
        let next = session.edit(Edit::new(&old, 0, at..at + SHORT.len(), LONG));
        if strict {
            assert!(matches!(next, Err(Error::MissingFont(_))));
            assert_eq!(session.snapshot().unwrap().revision(), old.revision());
            let update = session.edit(Edit::new(&old, 0, at..at + SHORT.len(), SUN)).unwrap();
            compare(&engine, &update.snapshot);
        } else {
            let view = next.unwrap().snapshot;
            assert_eq!(view.statistics().reused_paragraphs, 3);
            assert!(view.diagnostics().iter().any(|d| d.code == "missing-glyphs" && d.page == Some(1)));
            assert!(old.diagnostics().is_empty());
            compare(&engine, &view);
            let back = session.edit(Edit::new(&view, 0, at..at + LONG.len(), SHORT)).unwrap();
            compare(&engine, &back.snapshot);
            assert!(back.snapshot.diagnostics().is_empty());
        }
    }
}

fn seals(source: &str, mut config: Value, key: &str) -> Document {
    use postext_engine::{CONFIG_VERSION, OpenOptions};
    config["header"]["elements"] = json!([{"id":"seal","kind":"image","resourceId":format!("seal{{{key}}}"),
        "parity":"odd","placement":{"size":{"width":12,"height":10}}}]);
    let art = |n| {
        json!({"id":format!("seal{n}"),"kind":"bitmap","typeId":"figure","altText":format!("Marca {n}"),
        "bitmap":{"fileId":format!("art{n}.png"),"width":120,"height":60,"resolution":150,"format":"png"}})
    };
    let manifest = json!({"id":"test","name":"Puerto","version":2,"locale":"es","configVersion":CONFIG_VERSION,
        "config":config,"chapters":[{"file":"0.md","title":""}],"resources":[art(1),art(16),art(17)]});
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("0.md", "", source)], Default::default()).unwrap()
}

fn image_id(v: &Snapshot, index: usize) -> &str {
    v.page(index)
        .unwrap()
        .decorations
        .iter()
        .find_map(|d| match d {
            Decoration::Image(image) => Some(image.id.as_ref()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_unseen_side_resolves_the_correct_file_and_a_total_invalidates_earlier_seals() {
    let (engine, config) = setup();
    let raw = run(&[PORT, SHORT, DAWN, SUN], 16);
    let at = raw.rfind(SHORT).unwrap();
    for field in ["pageNumber", "totalPages", "bookTotalPages", "pageCount"] {
        let local = field == "pageNumber";
        let mut s = engine.session(seals(&raw, config.clone(), field)).unwrap();
        let base = s.compose().unwrap();
        assert_eq!(image_id(&base, 0), if local { "seal1" } else { "seal16" });
        let mut current = base.clone();
        for (from, to) in [(SHORT, LONG), (LONG, SHORT)] {
            let change = Edit::new(&current, 0, at..at + from.len(), to);
            let mut shown = vec![];
            let update = s
                .edit_with(change, &CancellationToken::new(), |event| {
                    if let Some(page) = event.page {
                        shown.push(page.clone());
                    }
                })
                .unwrap();
            let next = update.snapshot;
            let first = if local { 15 } else { 0 };
            compare(&engine, &next);
            assert_eq!(shown.first().unwrap().index, first);
            assert_eq!(update.damage[0].page, first);
            for p in &shown {
                assert_eq!(next.page(p.index), Some(p))
            }
            if to == LONG {
                assert_eq!(image_id(&next, 16), "seal17");
                assert_eq!(image_id(&next, 0), if local { "seal1" } else { "seal17" });
                assert!(
                    next.display_list(16)
                        .unwrap()
                        .commands
                        .iter()
                        .any(|c| matches!(c,Command::Image(i) if &*i.id=="seal17"))
                );
            }
            assert_eq!(std::ptr::eq(next.page(0).unwrap(), base.page(0).unwrap()), local);
            current = next;
        }
        assert!(current.pages().eq(base.pages()));
    }
}

#[test]
fn the_same_missing_character_does_not_repeat_a_warning_after_the_prefix() {
    let (engine, mut config) = setup();
    config["footer"]["elements"] = json!([{"kind":"text","content":"家 {pageNumber}","fontFamily":"Lora"}]);
    let raw = run(&[PORT, SHORT, DAWN, SUN], 20);
    let at = raw.rfind(SHORT).unwrap();
    let mut s = engine.session(book(&raw, &config)).unwrap();
    let base = s.compose().unwrap();
    let warnings = base.diagnostics().to_vec();
    assert_eq!(warnings.iter().filter(|d| d.code == "missing-glyphs").count(), 1);
    let mut current = base.clone();
    for (from, to) in [(SHORT, LONG), (LONG, SHORT)] {
        let next = s.edit(Edit::new(&current, 0, at..at + from.len(), to)).unwrap().snapshot;
        assert_eq!(next.statistics().reused_paragraphs, 3);
        assert_eq!(next.diagnostics(), warnings);
        assert!(next.pages().all(|p| !p.running_font_issues.is_empty()));
        compare(&engine, &next);
        current = next;
    }
    assert_eq!(base.diagnostics(), warnings);
}

#[test]
fn the_growing_body_ignores_opener_and_blank_slots_even_in_strict_mode() {
    let (mut engine, mut config) = setup();
    engine.options_mut().strict_fonts = true;
    config["header"]["elements"] = json!([
        {"id":"opening","kind":"text","pages":"opener","content":"家","fontFamily":"Lora"},
        {"id":"pad","kind":"text","pages":"blank","parity":"even","content":"森","fontFamily":"Lora"},
        {"id":"recto","kind":"text","pages":"body","parity":"odd","content":"A {pageNumber}","fontFamily":"Lora"},
        {"id":"verso","kind":"text","pages":"body","parity":"even","content":"B {pageNumber}","fontFamily":"Lora"}
    ]);
    let raw = run(&[PORT, SHORT, DAWN, SUN], 1);
    let at = raw.find(SHORT).unwrap();
    let mut session = engine.session(book(&raw, &config)).unwrap();
    let old = session.compose().unwrap();
    assert_eq!(text(&old, 0), ["A 1"]);
    for _ in 0..3 {
        let v = session.snapshot().unwrap();
        let change = Edit::new(v, 0, at..at + SHORT.len(), LONG);
        let next = session.edit(change).unwrap().snapshot;
        assert_eq!(next.statistics().reused_paragraphs, 3);
        assert!(next.diagnostics().is_empty());
        assert_eq!(next.design_role(1), Some(postext_engine::DesignRole::Body));
        assert_eq!(text(&next, 1), ["B 2"]);
        assert_eq!(next.page(1).unwrap().running[0].ordinal, 3);
        compare(&engine, &next);
        let back = session.edit(Edit::new(&next, 0, at..at + LONG.len(), SHORT)).unwrap();
        compare(&engine, &back.snapshot);
        assert!(old.pages().eq(back.snapshot.pages()));
    }
}
