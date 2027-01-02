use postext_engine::{
    BlockId, CancellationToken, Chapter, Document, Edit, Engine, Error, Position, Reflow, Snapshot, Stage,
};
use serde_json::json;
use std::sync::Arc;

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    e
}
fn book(s: &str) -> Document {
    Document::book(
        "Test",
        "en",
        vec![Chapter::new("x.md", "Chapter", s)],
        json!({"layout":{"layoutType":"single"},"bodyText":{"hyphenation":{"enabled":false}}}),
    )
    .unwrap()
}
fn compare(e: &Engine, view: &Snapshot) {
    let clean = e.compose(view.document()).unwrap();
    assert_eq!(view.page_count(), clean.page_count());
    for (p, q) in view.pages().zip(clean.pages()) {
        assert!(p == q, "page {} differs after edit {}", p.index, view.revision());
    }
    assert_eq!(view.diagnostics(), clean.diagnostics());
    assert!(view.anchors().eq(clean.anchors()));
    let told = |view: &Snapshot| view.findings().into_iter().map(|f| (f.chapter, f.details)).collect::<Vec<_>>();
    assert_eq!(told(view), told(&clean));
    for chapter in 0..view.document().chapter_count() {
        let c = view.chapter(chapter).unwrap();
        let other = clean.chapter(chapter).unwrap();
        assert_eq!(c.len(), other.len());
        for index in 0..c.len() {
            let id = BlockId { chapter, index };
            assert_eq!(c.block(index), other.block(index));
            assert_eq!(view.source(id), clean.source(id));
            assert_eq!(view.locations(id), clean.locations(id));
        }
    }
}

#[test]
fn inserting_a_gap_switches_from_cells_to_words_without_carrying_over_advances() {
    let mut e = Engine::new();
    let sc: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-vertical.ttf");
    e.register_font("Book", sc).unwrap();
    let px = |value| json!({"unit":"px","value":value});
    let config = json!({
        "page":{"sizePreset":"custom","width":px(224),"height":px(680),"dpi":150,
            "margins":{"left":px(40),"right":px(40),"top":px(40),"bottom":px(40)}},
        "layout":{"layoutType":"single"},
        "bodyText":{"fontFamily":"Book","fontSize":{"unit":"pt","value":12.5},
            "textAlign":"right","lineHeight":{"unit":"pt","value":20},"firstLineIndent":px(0)},
        "headings":{"fontFamily":"Book","balancing":{"enabled":false}},
        "cjk":{"hangingPunctuation":"allow","punctuationWidth":"lineEndHalf","compressAdjacent":false}
    });
    let text = "“AA”**ABCDAB** 甲";
    let doc = Document::book("Test", "zh-Hans", vec![Chapter::new("x.md", "Chapter", text)], config).unwrap();
    let mut session = e.session(doc).unwrap();
    let original = session.compose().unwrap();
    let at = text.find('”').unwrap();
    let spaced = session.edit(Edit::new(&original, 0, at..at, " ")).unwrap().snapshot;
    compare(&e, &spaced);
    let restored = session.edit(Edit::new(&spaced, 0, at..at + 1, "")).unwrap().snapshot;
    compare(&e, &restored);
    assert_eq!(restored.document_tree(), original.document_tree());
}

#[test]
fn edit_keeps_older_pages_and_offsets_alive_across_widths_and_scripts() {
    let input = (1..=12)
        .map(|p| {
            format!(
                "Page {p}. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here."
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n:::pagebreak\n\n");
    let e = engine();
    let mut session = e.session(book(&input)).unwrap();
    let base = session.compose().unwrap();
    assert_eq!(base.page_count(), 12);
    let at = input.match_indices("One word").nth(9).unwrap().0;
    let replacement = "Été";
    let next = base.block_at(Position::new(0, input.find("Page 11.").unwrap())).unwrap();
    let edit = Edit::new(&base, 0, at..at + 3, replacement);
    let preview = session.preview(edit.clone()).unwrap().expect("local preview");
    assert!(preview.preserves_flow);
    assert_eq!(session.document().revision(), 0);
    let updated = session.edit(edit).unwrap();
    assert_eq!(updated.reflow, Reflow::Paragraph);
    assert_eq!(updated.damage.len(), 1);
    assert_eq!(updated.damage[0].page, 9);
    assert_eq!(updated.damage[0].block, Some(preview.block));
    let now = updated.snapshot;
    assert_eq!(now.statistics().reused_pages, 11);
    assert_eq!(now.statistics().parsed_chapters, 0);
    assert_eq!(now.statistics().parsed_blocks, 1);
    assert_eq!(now.statistics().measured, 1);
    for p in 0..12 {
        let old = base.retain_page(p).unwrap();
        let fresh = now.retain_page(p).unwrap();
        assert_eq!(Arc::ptr_eq(&old, &fresh), p != 9);
    }
    assert_eq!(now.source(next).unwrap().start.utf8, base.source(next).unwrap().start.utf8 + 2);
    assert_eq!(now.source(next).unwrap().start.utf16, base.source(next).unwrap().start.utf16);
    assert_eq!(base.document().chapter(0).unwrap().source.text(), input);
    compare(&e, &now);
}

#[test]
fn invalid_stale_cancelled_and_identical_transactions_do_not_commit() {
    let e = engine();
    let mut session = e.session(book("One word.\n\nAnother page.")).unwrap();
    let base = session.compose().unwrap();
    let old = Edit::new(&base, 0, 0..3, "Two");
    let noop = session.edit(Edit::new(&base, 0, 0..3, "One")).unwrap();
    assert_eq!(noop.reflow, Reflow::Unchanged);
    assert_eq!(noop.snapshot.revision(), base.revision());
    assert!(noop.damage.is_empty());
    assert_eq!(session.edit(Edit::new(&base, 0, 0..999, "")).unwrap_err(), Error::InvalidPosition);
    for stop in [Stage::Parse, Stage::Measure, Stage::Page, Stage::Complete] {
        let cancel = CancellationToken::new();
        let result = session.edit_with(old.clone(), &cancel, |event| {
            if event.stage == stop {
                cancel.cancel()
            }
        });
        assert_eq!(result.unwrap_err(), Error::Cancelled);
        assert_eq!(session.document().revision(), 0);
        assert!(std::ptr::eq(session.snapshot().unwrap().page(0).unwrap(), base.page(0).unwrap()));
    }
    let fresh = session.edit(old.clone()).unwrap().snapshot;
    assert_eq!(session.edit(old.clone()).unwrap_err(), Error::StaleRevision);
    assert_eq!(session.preview(old).unwrap_err(), Error::StaleRevision);
    assert_eq!(session.document().revision(), 1);
    compare(&e, &fresh);
}

#[test]
fn structural_changes_invalidate_dependencies_and_return_removed_pages() {
    let e = engine();
    let input = "A simple heading.\n\nAfterward.\n\n:::pagebreak\n\nLast.";
    let mut session = e.session(book(input)).unwrap();
    let base = session.compose().unwrap();
    let at = input.find(":::").unwrap();
    let update = session.edit(Edit::new(&base, 0, at..at + ":::pagebreak\n\n".len(), "")).unwrap();
    assert_eq!(update.reflow, Reflow::Publication);
    assert_eq!(update.removed_pages, 1..2);
    // The paragraph after the break moves up one block and keeps its lines.
    assert_eq!(update.snapshot.statistics().reused_paragraphs, 3);
    compare(&e, &update.snapshot);
    let head = session.edit(Edit::new(&update.snapshot, 0, 0..0, "# ")).unwrap();
    assert_eq!(head.reflow, Reflow::Publication);
    compare(&e, &head.snapshot);
}

#[test]
fn unequal_line_counts_reuse_measurements_and_match_clean_pagination() {
    let e = engine();
    let input = "Hello.\n\nAnother paragraph.\n\nA third paragraph.";
    let mut session = e.session(book(input)).unwrap();
    let view = session.compose().unwrap();
    let long = "A more substantial paragraph that spans several lines. ".repeat(9);
    let edit = Edit::new(&view, 0, 0..5, long.trim_end());
    let preview = session.preview(edit.clone()).unwrap().unwrap();
    assert!(!preview.preserves_flow);
    let result = session.edit(edit).unwrap();
    assert_eq!(result.snapshot.statistics().measured, 1);
    assert_eq!(result.snapshot.statistics().parsed_blocks, 1);
    assert!(result.snapshot.statistics().reused_paragraphs >= 2 || result.reflow == Reflow::Region);
    compare(&e, &result.snapshot);
}

#[test]
fn surrogate_boundaries_and_errors_preserve_the_snapshot() {
    let e = engine();
    let mut session = e.session(book("a😀b")).unwrap();
    let view = session.compose().unwrap();
    assert_eq!(Edit::utf16(&view, 0, 2..3, "").unwrap_err(), Error::InvalidPosition);
    assert_eq!(session.edit(Edit::new(&view, 0, 1..2, "")).unwrap_err(), Error::InvalidPosition);
    let result = session.edit(Edit::utf16(&view, 0, 1..3, "é").unwrap()).unwrap();
    assert_eq!(result.after.bytes(), 1..3);
    assert_eq!(result.after.utf16(), 1..2);
    assert_eq!(session.document().chapter(0).unwrap().source.text(), "aéb");
    compare(&e, &result.snapshot);
}

#[test]
fn one_hard_bounded_page_can_reflow_without_visiting_the_rest() {
    let source = (0..7)
        .map(|p| format!("Page {p}.\n\nSome text.\n\nUnchanged."))
        .collect::<Vec<_>>()
        .join("\n\n:::pagebreak\n\n");
    let e = engine();
    let mut session = e.session(book(&source)).unwrap();
    let view = session.compose().unwrap();
    let at = source.match_indices("Some text").nth(4).unwrap().0;
    let replacement =
        "A paragraph on more than one line with enough content to change the baseline of the next paragraph.".repeat(3);
    let shifted = session.edit(Edit::new(&view, 0, at..at + 9, &replacement)).unwrap();
    assert_eq!(shifted.reflow, Reflow::Region);
    assert_eq!(shifted.damage.len(), 1);
    assert_eq!(shifted.damage[0].page, 4);
    assert_eq!(shifted.snapshot.statistics().reused_pages, 6);
    assert!(shifted.snapshot.page(4).unwrap().fragments[2].bounds.y > view.page(4).unwrap().fragments[2].bounds.y);
    compare(&e, &shifted.snapshot);
    let restored = session.edit(Edit::new(&shifted.snapshot, 0, at..at + replacement.len(), "Some text")).unwrap();
    assert!(restored.snapshot.pages().eq(view.pages()));
    compare(&e, &restored.snapshot);
}

#[test]
fn successive_splices_match_the_clean_engine_including_gaps_and_markdown() {
    let e = engine();
    let mut source =
        String::from("First sentence.\n\nOpen the gate.\n\nAnother paragraph.\n\n:::pagebreak\n\nLast part.");
    let mut session = e.session(book(&source)).unwrap();
    let mut view = session.compose().unwrap();
    let mut random = 0xfedcbau64;
    let mut choose = |n: usize| {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        (random >> 32) as usize % n
    };
    let insert =
        ["A", "é", "a\u{301}", "😀", "some ", ". ", "*a*", "\n\n", "\r\n", "", "...", "# ", ":", "中", "- ", "'"];
    for _ in 0..50 {
        let start = choose(source.chars().count() + 1);
        let end = start + choose(3);
        let at = |n| source.char_indices().nth(n).map_or(source.len(), |(i, _)| i);
        let span = at(start)..at(end);
        let text = insert[choose(insert.len())];
        let edit = Edit::new(&view, 0, span.clone(), text);
        let change = session.edit(edit).unwrap();
        source.replace_range(span, text);
        view = change.snapshot;
        assert_eq!(view.document().chapter(0).unwrap().source.text(), source);
        compare(&e, &view);
    }
}

#[test]
fn an_unrelated_missing_glyph_retains_both_offsets_after_an_earlier_edit() {
    let source = "One word here.\n\nA naïve example with 🦉.";
    let engine = engine();
    let mut session = engine.session(book(source)).unwrap();
    let old = session.compose().unwrap();
    let warning = old.diagnostics().iter().find(|d| d.code == "missing-glyphs").unwrap().source.unwrap();
    let update = session.edit(Edit::new(&old, 0, 0..3, "Café")).unwrap();
    assert_eq!(update.reflow, Reflow::Paragraph);
    let after = update.snapshot.diagnostics().iter().find(|d| d.code == "missing-glyphs").unwrap().source.unwrap();
    assert_eq!(after.start.utf8, warning.start.utf8 + 2);
    assert_eq!(after.end.utf16, warning.end.utf16 + 1);
    compare(&engine, &update.snapshot);
    compare(&engine, &old);
}

#[test]
fn isolated_inline_equations_replace_only_their_own_ink_and_source() {
    use postext_engine::{Point, Selection};
    let e = engine();
    let input = "Earlier.\n\n:::pagebreak\n\nÉté $x^2 + 1$ ici.\n\n:::pagebreak\n\nLater $y$ and $z$.";
    let at = input.find("$x").unwrap();
    let mut session = e.session(book(input)).unwrap();
    let original = session.compose().unwrap();
    let later = original.block_at(Position::new(0, input.find("Later").unwrap())).unwrap();
    let mut current = original.clone();
    let mut previous = "$x^2 + 1$";
    for replacement in ["$x^2 + 2$", r"$\frac{a}{b}$", "ici", "$α$", "$x^2 + 1$"] {
        let edit = Edit::new(&current, 0, at..at + previous.len(), replacement);
        let preview = session.preview(edit.clone()).unwrap().expect("local preview");
        assert!(preview.preserves_flow);
        assert_eq!(preview.revision, current.revision());
        assert_eq!(session.document().revision(), current.revision());
        let update = session.edit(edit).unwrap();
        assert_eq!(update.reflow, Reflow::Paragraph);
        let now = update.snapshot;
        assert_eq!(now.statistics().reused_pages, 2);
        assert_eq!(now.statistics().measured, 1);
        assert_eq!(now.statistics().parsed_blocks, 1);
        assert_eq!(update.damage.len(), 1);
        let area = &update.damage[0];
        assert_eq!(area.block, Some(preview.block));
        assert_eq!(area.page, 1);
        for p in [0, 2] {
            assert!(Arc::ptr_eq(&original.retain_page(p).unwrap(), &now.retain_page(p).unwrap()));
        }
        for view in [&current, &now] {
            let ink = view.page(1).unwrap().fragments[0].paint_bounds();
            assert!(area.bounds.contains(Point::new(ink.x, ink.y)));
            assert!(area.bounds.contains(Point::new(ink.x + ink.width, ink.y + ink.height)));
        }
        let line = now.page(1).unwrap().lines().next().unwrap().1;
        assert_eq!(&line.line, &preview.paragraph.lines[0]);
        let eq = line.line.runs.iter().find_map(|r| r.equation.as_ref());
        if let Some(tex) = replacement.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
            assert_eq!(eq.unwrap().formula.tex(), tex);
            let range = Selection::new(Position::new(0, at), Position::new(0, at + replacement.len()));
            let regions = now.highlights(&[range]).unwrap();
            assert_eq!(regions.len(), 1);
            assert_eq!(regions[0].source.bytes(), at..at + replacement.len());
            assert_eq!(regions[0].source.utf16().len(), replacement.encode_utf16().count());
        } else {
            assert!(eq.is_none());
        }
        let text = input.replacen("$x^2 + 1$", replacement, 1);
        let offset = now.source(later).unwrap().start;
        assert_eq!(offset.utf8, text.find("Later").unwrap());
        assert_eq!(offset.utf16, text[..offset.utf8].encode_utf16().count());
        assert_eq!(now.document().chapter(0).unwrap().source.text(), text);
        compare(&e, &now);
        previous = replacement;
        current = now;
    }
    assert!(current.pages().eq(original.pages()));
    assert_eq!(original.document().chapter(0).unwrap().source.text(), input);
}

#[test]
fn inline_equation_dependencies_and_diagnostics_use_the_publication() {
    let e = engine();
    let input = "Unrelated.\n\nSee here.\n\n$$x\\label{first}$$";
    let at = input.find("here").unwrap();
    for (replacement, expected) in [
        (r"$\eqref{first}$", None),
        (r"$\ref{first}$", None),
        (r"$\notDefined{x}$", Some("math-unknown-macro")),
        (r"$\frac{1}$", Some("math-error")),
    ] {
        let mut session = e.session(book(input)).unwrap();
        let base = session.compose().unwrap();
        let edit = Edit::new(&base, 0, at..at + 4, replacement);
        assert!(session.preview(edit.clone()).unwrap().is_none());
        let update = session.edit(edit).unwrap();
        assert_eq!(update.reflow, Reflow::Publication);
        let view = update.snapshot;
        if let Some(code) = expected {
            assert!(view.diagnostics().iter().any(|d| d.code == code));
        }
        compare(&e, &view);
        let edit = Edit::new(&view, 0, at..at + replacement.len(), "here");
        let restored = session.edit(edit).unwrap().snapshot;
        assert_eq!(restored.diagnostics(), base.diagnostics());
        assert!(restored.pages().eq(base.pages()));
        compare(&e, &restored);
    }
}

#[test]
fn enabled_inline_equations_respect_the_edition_and_the_page_boundary() {
    let e = engine();
    let input = "Previous.\n\n:::pagebreak\n\nSee here.\n\nShort line.\n\n:::pagebreak\n\nNext.";
    let start = input.find("here").unwrap();
    let replacement = r"$\R$";
    for enabled in [false, true] {
        let doc = Document::book(
            "Example",
            "en",
            vec![Chapter::new("one.md", "", input)],
            json!({"layout":{"layoutType":"single"},
                "math":{"enabled":enabled,"macros":{"R":"\\mathbb{R}"},"fontSizeScale":3}}),
        )
        .unwrap();
        let mut session = e.session(doc).unwrap();
        let original = session.compose().unwrap();
        let edit = Edit::new(&original, 0, start..start + 4, replacement);
        let preview = session.preview(edit.clone()).unwrap();
        assert_eq!(preview.as_ref().is_some_and(|p| p.preserves_flow), enabled);
        let updated = session.edit(edit).unwrap();
        let now = updated.snapshot;
        assert_eq!(updated.reflow, if enabled { Reflow::Paragraph } else { Reflow::Publication });
        compare(&e, &now);
        let line = now.page(1).unwrap().lines().next().unwrap().1;
        if !enabled {
            assert_eq!(line.text(), r"See $\R$.");
            continue;
        }
        let eq = line.line.runs.iter().find_map(|r| r.equation.as_ref()).unwrap();
        assert_eq!(eq.formula.tex(), r"{\mathbb{R}}");
        let text = "a change of width with $x^2$ and some words ".repeat(5);
        let edit = Edit::new(&now, 0, start..start + replacement.len(), text.trim_end());
        assert!(!session.preview(edit.clone()).unwrap().unwrap().preserves_flow);
        let update = session.edit(edit).unwrap();
        assert_eq!(update.reflow, Reflow::Region);
        assert_eq!(update.damage.len(), 1);
        assert_eq!(update.damage[0].page, 1);
        compare(&e, &update.snapshot);
    }
}

#[test]
fn an_inline_equation_can_begin_a_paragraph_without_accepting_display_fences() {
    let e = engine();
    let source = "$a$ and $b$.\r\n\r\nAfter.";
    let mut session = e.session(book(source)).unwrap();
    let original = session.compose().unwrap();
    let mut now = original.clone();
    let mut before = "a";
    for replacement in ["b", "15", r"\sqrt{2}", r"\beta", "a"] {
        let edit = Edit::utf16(&now, 0, 1..1 + before.len(), replacement).unwrap();
        assert!(session.preview(edit.clone()).unwrap().unwrap().preserves_flow);
        let update = session.edit(edit).unwrap();
        assert_eq!(update.reflow, Reflow::Paragraph);
        now = update.snapshot;
        compare(&e, &now);
        before = replacement;
    }
    assert!(now.pages().eq(original.pages()));
    let edit = Edit::new(&now, 0, 0..source.find('.').unwrap() + 1, "$$a$$");
    assert!(session.preview(edit.clone()).unwrap().is_none());
    let update = session.edit(edit).unwrap();
    assert_eq!(update.reflow, Reflow::Publication);
    compare(&e, &update.snapshot);
}

#[test]
fn individual_and_bulk_findings_resolve_from_interleaved_revisions_in_two_chapters() {
    let e = engine();
    let mut parts = ["West.\n\n🦉.\n\nEast.\n\n🐝.".to_owned(), "One.\n\n🐞.\n\nTwo.\n\n🦉.".to_owned()];
    let doc = Document::book(
        "Test",
        "en",
        vec![Chapter::new("x.md", "A", parts[0].clone()), Chapter::new("y.md", "B", parts[1].clone())],
        json!({}),
    )
    .unwrap();
    let mut session = e.session(doc).unwrap();
    let mut view = session.compose().unwrap();
    let mut old = vec![view.clone()];
    assert!(view.diagnostic_count() >= 4);
    for (chapter, a, b) in [
        (0, "West", "Ouest"),
        (1, "Two", "Deux"),
        (0, "East", "Été"),
        (0, "Ouest", "A"),
        (1, "One", "Six"),
        (0, "Été", "East"),
        (1, "Six", "I"),
    ] {
        let part = &mut parts[chapter];
        let at = part.find(a).unwrap();
        let range = at..at + a.len();
        let changed = session.edit(Edit::new(&view, chapter, range.clone(), b)).unwrap();
        part.replace_range(range, b);
        assert_eq!(changed.reflow, Reflow::Paragraph);
        view = changed.snapshot;
        let clean = e.compose(view.document()).unwrap();
        assert_eq!(view.diagnostic_count(), clean.diagnostics().len());
        for i in (0..=view.diagnostic_count()).rev() {
            assert_eq!(view.diagnostic(i).as_ref(), clean.diagnostics().get(i));
        }
        old.push(view.clone());
    }
    for revision in old.into_iter().rev() {
        compare(&e, &revision);
        for (i, d) in revision.diagnostics().iter().enumerate() {
            assert_eq!(revision.diagnostic(i).as_ref(), Some(d));
        }
    }
}

#[test]
fn configuration_warnings_survive_paragraph_edits_without_changing_flow() {
    let e = engine();
    let clean = book("Sample.");
    let mut config = clean.config().clone();
    config["layout"]["guterWidth"] = json!(7);
    let doc = clean.with_config(config).unwrap();
    let mut session = e.session(doc).unwrap();
    let original = session.compose().unwrap();
    let change = session.edit(Edit::new(&original, 0, 0..1, "s")).unwrap();
    assert_eq!(change.reflow, Reflow::Paragraph);
    let corrected = clean.replace(0, 0..1, "s").unwrap();
    for (view, control) in [(&original, &clean), (&change.snapshot, &corrected)] {
        let warnings = view.diagnostics().iter().filter(|d| d.code == "unknownConfigKey").collect::<Vec<_>>();
        let [issue] = warnings.as_slice() else { panic!("{warnings:?}") };
        assert_eq!(issue.severity, postext_engine::Severity::Warning);
        assert_eq!(issue.message, view.document().unknown_config_keys()[0].to_string());
        assert!(view.pages().eq(e.compose(control).unwrap().pages()));
        compare(&e, view);
    }
}

#[path = "edits/balanced.rs"]
mod balanced;
#[path = "edits/chapters.rs"]
mod chapters;
#[path = "edits/figures.rs"]
mod figures;
#[path = "edits/inline.rs"]
mod inline;
#[path = "edits/named.rs"]
mod named;
#[path = "edits/rejoin.rs"]
mod rejoin;
#[path = "edits/revision.rs"]
mod revision;
#[path = "edits/structured.rs"]
mod structured;

#[test]
fn fractional_placement_keeps_the_block_origin_through_edits_and_paint() {
    let e = engine();
    let mut witnesses = 0;
    for dpi in [96., 137., 150., 203.] {
        let start = "A winter voyage.\n\n";
        let text = start.to_string()
            + &"The page contains a note on the letters and maps of Portugal. ".repeat(5)
            + "\n\nAn island.";
        let cfg = json!({"page":{"dpi":dpi,"sizePreset":"17x24","margins":{
            "top":{"unit":"pt","value":18},"bottom":{"unit":"pt","value":18}}},
            "layout":{"layoutType":"single"},
            "header":{"elements":[]},"footer":{"elements":[]},
            "bodyText":{"textAlign":"left","fontSize":{"unit":"pt","value":11},
              "firstLineIndent":{"unit":"pt","value":0},"lineHeight":{"unit":"pt","value":14},
              "paragraphSpacing":false,"hyphenation":{"enabled":false}}});
        let mut session = e.session(book(&text).with_config(cfg).unwrap()).unwrap();
        let base = session.compose().unwrap();
        let at = start.len();
        let insert = "More from the logbook. ".repeat(9);
        let update = session.edit(Edit::new(&base, 0, at..at, &insert)).unwrap();
        assert_ne!(
            base.page(0).unwrap().fragments[1].lines.len(),
            update.snapshot.page(0).unwrap().fragments[1].lines.len()
        );
        let reverted = session.edit(Edit::new(&update.snapshot, 0, at..at + insert.len(), "")).unwrap();
        assert!(base.pages().eq(reverted.snapshot.pages()));
        for v in [&base, &update.snapshot, &reverted.snapshot] {
            compare(&e, v);
            let page = v.page(0).unwrap();
            let column = &page.columns[0];
            let mut remaining = column.bounds.height;
            let mut glyphs = Vec::new();
            for f in page.fragments.iter() {
                let top = column.bounds.y + (column.bounds.height - remaining);
                assert_eq!(f.bounds.y, top);
                let mut depth = 0.;
                for l in f.lines.iter() {
                    let at = top + (depth + l.line.baseline);
                    assert_eq!(l.bounds.y, top + depth);
                    assert_eq!(l.baseline(), at);
                    assert_eq!(l.bounds.y + l.exchange_baseline(v.fonts()), at);
                    if l.bounds.y + l.line.baseline != at {
                        witnesses += 1;
                    }
                    for (i, g) in l.line.glyphs.iter().enumerate() {
                        let p = l.glyph_origin(i).unwrap();
                        if g.origin.y == l.line.baseline {
                            assert_eq!(p.y, at);
                        }
                        glyphs.push(p);
                    }
                    depth += l.line.height;
                }
                remaining -= f.bounds.height;
            }
            assert_eq!(column.used, column.bounds.height - remaining);
            let mut drawn = vec![];
            v.paint(0, None, |cmd| {
                if let postext_engine::Command::Glyphs(g) = cmd {
                    drawn.extend(g.glyphs.iter().map(|glyph| g.origin + glyph.origin));
                }
                Ok(())
            })
            .unwrap();
            assert_eq!(drawn, glyphs);
        }
    }
    assert!(witnesses > 0);
}
#[test]
fn an_invalid_body_margin_warns_without_moving_the_next_row() {
    let e = engine();
    let clean = book("Harbour.\n\n:::space{lines=2}\n\nDawn.");
    let mut config = clean.config().clone();
    config["bodyText"]["marginTop"] = json!({"value":6,"unit":"pt"});
    let doc = clean.with_config(config).unwrap();
    let mut session = e.session(doc).unwrap();
    let v = session.compose().unwrap();
    let m = session.edit(Edit::new(&v, 0, 0..1, "h")).unwrap().snapshot;
    for (s, c) in [(&v, &clean), (&m, &clean.replace(0, 0..1, "h").unwrap())] {
        assert_eq!(s.diagnostics().iter().filter(|d| d.code == "unknownConfigKey").count(), 1);
        assert!(s.pages().eq(e.compose(c).unwrap().pages()));
        compare(&e, s);
    }
}
/// Take `old` out of a chapter, put `new` in its place and compare.
fn change(e: &Engine, doc: Document, chapter: usize, edits: &[(&str, &str)]) -> Snapshot {
    let mut session = e.session(doc).unwrap();
    let mut view = session.compose().unwrap();
    for (old, new) in edits {
        let at = view.document().chapter(chapter).unwrap().source.text().find(old).unwrap();
        view = session.edit(Edit::new(&view, chapter, at..at + old.len(), new)).unwrap().snapshot;
        compare(e, &view);
    }
    view
}
#[test]
fn the_title_of_the_book_changes_in_the_running_heads_of_every_chapter() {
    let texts = ["---\ntitle: Tides\n---\n\n# One\n\nWater.\n", "# Two\n\nSand.\n", "# Three\n\nRock.\n"];
    let chapters = texts.iter().enumerate().map(|(n, s)| Chapter::new(format!("{n}.md"), "Part", *s)).collect();
    let head = json!({"elements":[{"kind":"text","id":"t","content":"{title}","fontFamily":"EB Garamond"}]});
    let doc = Document::book("Test", "en", chapters, json!({"layout":{"layoutType":"single"},"header":head})).unwrap();
    let view = change(&engine(), doc, 0, &[("Tides", "Tides and moons"), ("title: ", "titles: ")]);
    assert!(view.page_count() > 2);
}
#[test]
fn a_finding_ends_with_the_text_of_its_panel_after_an_edit() {
    let lines: String = (0..60).map(|n| format!("Line {n} of a text far too long for its panel.\n\n")).collect();
    let page = format!(":::page{{spread split=\"10 / *\"}}\n::panel{{text}}\n{lines}::panel\n:::\n");
    let view = change(&engine(), book(&page), 0, &[("Line 41 of a", "Line 41 of one"), ("Line 7 of a", "Line 7")]);
    assert!(view.findings().iter().any(|f| f.details["kind"] == "comicPanelFrame"));
}
#[test]
fn a_finding_of_a_diagram_goes_away_with_its_cause() {
    let steps: String = (0..14).map(|n| format!("  N{n}[Step {n}] --> N{}[Step {}]\n", n + 1, n + 1)).collect();
    let fence = format!("```mermaid {{#fig:tall caption=\"Steps\" nudge=\"Gone:1,1\"}}\nflowchart TD\n{steps}```\n");
    // Too deep for the page, it is drawn again at another width.
    let page = json!({"width":{"value":120,"unit":"mm"},"height":{"value":150,"unit":"mm"}});
    let chapter = Chapter::new("x.md", "Chapter", format!("# Steps\n\nA river.\n\n{fence}\nAfter.\n"));
    let doc = Document::book("Test", "en", vec![chapter], json!({"page":page})).unwrap();
    let stale = |view: &Snapshot| view.findings().iter().any(|f| f.details["problem"] == "staleHint");
    assert!(stale(&engine().compose(&doc).unwrap()));
    change(&engine(), doc.clone(), 0, &[("[Step 7]\n", "[Ste\n\np 7]\n")]);
    assert!(!stale(&change(&engine(), doc, 0, &[(" nudge=\"Gone:1,1\"", "")])));
}
