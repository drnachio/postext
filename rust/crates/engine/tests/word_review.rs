#![cfg(feature = "publication")]
#[path = "word_review/callouts.rs"]
mod callouts;
#[path = "word_review/emphasis.rs"]
mod emphasis;
#[path = "word_review/figures.rs"]
mod figures;
#[path = "word_review/statements.rs"]
mod statements;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use postext_compress::{ZipEntryInput, deflate_raw, inflate_raw, unzip, zip};
use postext_engine::{
    CancellationToken, Chapter, Document, Error, Format, Offset,
    publication::word::{ChangeKind, ChangeStatus, ImportOptions, WordDocument, WordVariant},
};
use serde_json::{Value, json};
const ORIGINAL: &str = "# Dusk\n\nA 🦉 **small** light in *the* garden. [Visit](https://example.net).";
fn book(source: &str) -> Document {
    Document::book(
        "Notebook",
        "en",
        vec![Chapter::new("one.md", "First", source), Chapter::new("two.md", "Last", "Other pages.")],
        json!({}),
    )
    .unwrap()
}
fn text(book: &Document) -> String {
    book.chapter(0).unwrap().source.text().into_owned()
}
fn export(source: &Document) -> Vec<u8> {
    source.manuscript().unwrap().export(Format::DocxSemantic).unwrap().bytes
}
fn modify(bytes: &[u8], name: &str, f: impl FnOnce(&str) -> String) -> Vec<u8> {
    let mut entries = unzip(bytes, 16 << 20).unwrap();
    let data = &mut entries.iter_mut().find(|e| e.name == name.as_bytes()).unwrap().data;
    let changed = f(std::str::from_utf8(data).unwrap());
    assert!(changed.as_bytes() != data, "unmodified test part {name}");
    *data = changed.into_bytes();
    zip(&entries
        .iter()
        .map(|e| ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect::<Vec<_>>())
}
fn visible(bytes: &[u8], f: impl FnOnce(&str) -> String) -> WordDocument {
    WordDocument::open(modify(bytes, "word/document.xml", f)).unwrap()
}
fn alter(bytes: &[u8], f: impl FnOnce(&mut Value)) -> Vec<u8> {
    modify(bytes, "customXml/item1.xml", |xml| {
        let doc = roxmltree::Document::parse(xml).unwrap();
        let data = doc.root_element().text().unwrap();
        let raw = inflate_raw(&STANDARD.decode(data).unwrap(), 1 << 20).unwrap();
        let mut map: Value = serde_json::from_slice(&raw).unwrap();
        f(&mut map);
        xml.replace(data, &STANDARD.encode(deflate_raw(&serde_json::to_vec(&map).unwrap(), 6)))
    })
}

#[test]
fn source_preserving_edits_include_paired_coordinates_and_reapply_cleanly() {
    let original = book(ORIGINAL);
    let bytes = export(&original);
    let doc = visible(&bytes, |xml| xml.replace(">small<", ">silver<").replace(">Visit<", ">Explore<"));
    let prefix = "Preface 🦊.\n\n";
    let local = original.replace(0, 0..0, prefix).unwrap();
    let revision = doc.apply(&local).unwrap();
    assert!(revision.changed());
    assert!(revision.diagnostics.is_empty());
    assert_eq!(revision.variant, WordVariant::Semantic);
    assert_eq!(revision.changes.len(), 2);
    let first = &revision.changes[0];
    assert_eq!(first.status, ChangeStatus::Applied);
    assert_eq!(first.kind, ChangeKind::Text);
    assert_eq!(first.start, Offset::len_of("Preface 🦊.\n\n# Dusk\n\nA 🦉 **"));
    assert_eq!(first.end, first.start + Offset::len_of("small"));
    assert_eq!(&*local.chapter(0).unwrap().source.slice(first.start.utf8..first.end.utf8).unwrap(), "small");
    let ours = format!("{prefix}{ORIGINAL}");
    assert_eq!(text(&revision.document), ours.replace("small", "silver").replace("Visit", "Explore"));
    assert_eq!(text(&original), ORIGINAL);
    assert_eq!(text(&local), ours);
    let again = doc.apply(&revision.document).unwrap();
    assert!(!again.changed());
    assert!(again.changes.is_empty());
}
#[test]
fn revisions_preserve_competing_edits_and_bind_by_file_not_order() {
    let original = book(ORIGINAL);
    let doc = visible(&export(&original), |xml| xml.replace("small", "bright").replace("Other pages.", "Final pages."));
    let local = Document::book(
        "New",
        "fr",
        vec![
            Chapter::new("two.md", "Second", "Other pages."),
            Chapter::new("one.md", "Moved", ORIGINAL.replace("small", "dim")),
        ],
        json!({}),
    )
    .unwrap();
    let rev = doc.apply(&local).unwrap();
    assert_eq!(rev.changes[0].reason, Some("changed-since-export"));
    assert_eq!(rev.changes[0].status, ChangeStatus::Conflict);
    assert_eq!(text(&rev.document), "Final pages.");
    assert_eq!(rev.document.chapter(1).unwrap().source.text(), ORIGINAL.replace("small", "dim"));
    let missing = Document::book("New", "fr", vec![Chapter::new("one.md", "First", ORIGINAL)], json!({})).unwrap();
    let rev = doc.apply(&missing).unwrap();
    assert_eq!(rev.changes[1].reason, Some("target-missing"));
    assert_eq!(rev.document.chapter_count(), 1);
    assert!(text(&rev.document).contains("**bright**"));
}
#[test]
fn tracked_runs_and_mark_boundaries_remain_distinct() {
    let original = book("One word.\n\nAgain.");
    let doc = visible(&export(&original), |xml| {
        xml.replace(r#"<w:r><w:t xml:space="preserve">One word.</w:t></w:r>"#,
        r#"<w:del w:id="11"><w:r><w:delText>One</w:delText></w:r></w:del><w:ins w:id="12"><w:r><w:t>Two</w:t></w:r></w:ins><w:r><w:t> word.</w:t></w:r>"#)
        .replace(r#"<w:r><w:t xml:space="preserve">Again.</w:t></w:r>"#,r#"<w:r><w:rPr><w:i/></w:rPr><w:t>Again</w:t></w:r><w:r><w:t>.</w:t></w:r>"#)
    });
    let rev = doc.apply(&original).unwrap();
    assert_eq!(rev.changes.iter().map(|c| c.kind).collect::<Vec<_>>(), [ChangeKind::Tracked, ChangeKind::Format]);
    assert_eq!(text(&rev.document), "Two word.\n\n*Again*.");
}
#[test]
fn generated_cross_reference_and_missing_anchor_do_not_overwrite_source() {
    let original = book("# Start {#start}\n\nRead [again](#start) or see :ref{id=\"start\"}.");
    let bytes = export(&original);
    let doc = visible(&bytes, |xml| xml.replace("chapter\u{a0}1", "chapter\u{a0}7"));
    let rev = doc.apply(&original).unwrap();
    assert_eq!(rev.changes[0].status, ChangeStatus::Rejected);
    assert_eq!(rev.changes[0].reason, Some("generated"));
    assert!(!rev.changed());
    assert_eq!(text(&rev.document), text(&original));
    // A heading without its bookmark is known by its place.
    let renamed = visible(&bytes, |xml| xml.replace("_ptx_0", "_no_0"));
    let rev = renamed.apply(&original).unwrap();
    assert!(!rev.changed() && rev.diagnostics.is_empty());
    let lost = visible(&bytes, |xml| xml.replace("_ptx_0", "_no_0").replace(">Start<", "><"));
    let rev = lost.apply(&original).unwrap();
    assert_eq!(text(&rev.document), "Read [again](#start) or see :ref{id=\"start\"}.");
    assert!(rev.diagnostics.is_empty(), "{:?}", rev.diagnostics);
}
#[test]
fn malformed_review_map_is_never_an_edit_instruction() {
    let original = book("🦉 Secret.");
    let bytes = export(&original);
    let corruptions: [fn(&mut Value); 7] = [
        |v| v["chapters"][0]["hash"] = json!("0"),
        |v| v["fragments"][0]["range"] = json!([1, 4]),
        |v| v["fragments"][0]["m"] = json!([0, 18446744073709551615u64]),
        |v| v["fragments"][0]["m"] = json!([0, 1, 1]),
        |v| v["fragments"][0]["target"]["chapter"] = json!(99),
        |v| v["fragments"][0]["text"] = json!("🦉 Hidden."),
        |v| v["fragments"][1]["id"] = json!("0"),
    ];
    for f in corruptions {
        let damaged = WordDocument::open(alter(&bytes, f)).unwrap();
        assert!(damaged.apply(&original).is_err());
    }
    let partial = visible(&bytes, |xml| xml.replace(r#"<w:bookmarkEnd w:id="2"/>"#, ""));
    assert!(partial.apply(&original).is_err());
    assert_eq!(text(&original), "🦉 Secret.");
}
#[test]
fn equation_properties_keep_source_and_real_changes_return_tex() {
    let source = book("At $x^2 + 1$.\n\nText.");
    let bytes = export(&source);
    let props =
        visible(&bytes, |s| s.replace("<m:sSup><m:e><m:r>", "<m:sSup><m:e><m:r><m:rPr><m:sty m:val=\"i\"/></m:rPr>"));
    assert!(!props.apply(&source).unwrap().changed());
    let edit = visible(&bytes, |s| s.replace(">2</m:t>", ">3</m:t>"));
    let rev = edit.apply(&source).unwrap();
    assert_eq!(text(&rev.document), "At $x^{3}+1$.\n\nText.");
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(edit.apply_with(&source, &cancel), Err(Error::Cancelled)));
}
#[test]
fn plain_import_cannot_be_substituted_for_a_review() {
    let old: &[u8] = include_bytes!("../../../../packages/postext/src/word/__fixtures__/old-lantern.docx");
    let doc = WordDocument::open(old).unwrap();
    assert!(doc.import(&ImportOptions::default()).is_ok());
    assert!(doc.apply(&book(ORIGINAL)).is_err());
}

#[test]
fn explicit_word_soft_hyphen_and_renamed_note_survive_editor_saves() {
    let original = book("An **authored\u{ad}hyphen**.[^a]\n\n[^a]: A footnote.");
    let bytes = export(&original);
    let saved = modify(&bytes, "word/document.xml", |s| s.replace('\u{ad}', "</w:t><w:softHyphen/><w:t>"));
    let note = modify(&saved, "word/footnotes.xml", |s| s.replace("_ptx_0\"", "_ptx_0_Copy_1\""));
    let result = WordDocument::open(&note[..]).unwrap().apply(&original).unwrap();
    assert!(result.changes.is_empty());
    assert!(result.diagnostics.is_empty());
    let corrected = modify(&note, "word/footnotes.xml", |s| s.replace("A footnote.", "A revised footnote."));
    let doc = visible(&corrected, |s| s.replace(">hyphen<", ">break<"));
    let result = doc.apply(&original).unwrap();
    assert_eq!(text(&result.document), "An **authored\u{ad}break**.[^a]\n\n[^a]: A revised footnote.");
    assert_eq!(result.changes.len(), 2);
}
#[test]
fn copied_bookmarks_cannot_override_a_surviving_original() {
    let source = book("The first.");
    let bytes = export(&source);
    let fake = r#"<w:p><w:bookmarkStart w:id="9001" w:name="_ptx_0_Copy_1"/><w:r><w:t>Unexpected copy.</w:t></w:r><w:bookmarkEnd w:id="9001"/></w:p>"#;
    let copy = visible(&bytes, |xml| xml.replace("<w:sectPr>", &format!("{fake}<w:sectPr>")));
    let rev = copy.apply(&source).unwrap();
    assert!(!rev.changed());
    assert_eq!(text(&rev.document), "The first.");
    assert!(rev.diagnostics.iter().any(|d| d.code == "docxExtraBookmarks"));
}

#[test]
fn older_listings_require_one_exact_complete_line_to_recover_offsets() {
    let source = "Introduction paragraph.\n\n```rust\nlet value = 2;\n```";
    let original = book(source);
    let bytes = export(&original);
    let old = alter(&bytes, |v| {
        let code = &mut v["fragments"][1];
        assert_eq!(code["role"], "code:rust");
        assert_eq!(code["text"], "let value = 2;");
        code["range"] = json!([8, 22]);
    });
    let inc = visible(&old, |s| s.replace("let value = 2;", "let value = 3;"));
    let rev = inc.apply(&original).unwrap();
    assert_eq!(rev.recovered_code_ranges, 1);
    assert_eq!(rev.changes.len(), 1);
    assert_eq!(text(&rev.document), source.replace("2;", "3;"));
    let wrong = alter(&old, |v| v["fragments"][1]["role"] = json!("body"));
    assert!(WordDocument::open(wrong).unwrap().apply(&original).is_err());
    let partial = alter(&old, |v| v["fragments"][1]["range"] = json!([8, 21]));
    assert!(WordDocument::open(partial).unwrap().apply(&original).is_err());
    let moved = alter(&old, |v| v["fragments"][1]["m"][0] = json!(10));
    assert!(WordDocument::open(moved).unwrap().apply(&original).is_err());
}

#[test]
fn facsimile_repeated_paint_addresses_never_replace_a_source_character() {
    let original = book("See [citation] after.");
    let bytes = export(&original);
    let painted = alter(&bytes, |v| {
        v["variant"] = json!("formatted");
        let frag = &mut v["fragments"][0];
        frag["text"] = json!("See [1] after.");
        frag["m"] = json!([0, 5, 4, 1, 4, 1, 14, 7]);
    });
    let painted =
        modify(&painted, "customXml/item1.xml", |s| s.replace("variant=\"semantic\"", "variant=\"formatted\""));
    let doc = visible(&painted, |s| s.replace("See [citation] after.", "See [2] later."));
    let rev = doc.apply(&original).unwrap();
    assert_eq!(rev.variant, WordVariant::Facsimile);
    assert_eq!(text(&rev.document), "See [citation] later.");
    assert_eq!(rev.changes.len(), 2);
    assert_eq!(rev.changes.iter().filter(|v| v.status == ChangeStatus::Rejected).count(), 1);
    let bad = alter(&painted, |v| v["fragments"][0]["m"][0] = json!(999));
    assert!(WordDocument::open(bad).unwrap().apply(&original).is_err());
}

#[test]
fn dynamic_page_fields_follow_word_layout_without_proposing_page_numbers() {
    let source = book(
        "# Start {#start}\n\nRead :ref{id=\"start\" style=pageNumber} and :ref{id=\"start\" style=page}. See :ref{id=\"start\" text=\"Why?\"}.",
    );
    let bytes = export(&source);
    let initial = WordDocument::open(&bytes[..]).unwrap().apply(&source).unwrap();
    assert!(initial.changes.is_empty());
    let saved = visible(&bytes, |xml| {
        assert_eq!(xml.matches(" PAGEREF start \\h ").count(), 2, "{xml}");
        assert_eq!(xml.matches(r#"w:fldCharType="begin" w:dirty="true""#).count(), 2);
        assert!(xml.contains("p.\u{a0}</w:t>"));
        assert!(xml.contains(">Why?</w:t>"));
        xml.replace(
            r#"w:fldCharType="separate"/></w:r>"#,
            r#"w:fldCharType="separate"/></w:r><w:r><w:t>xxxiv</w:t></w:r>"#,
        )
    });
    let updated = saved.apply(&source).unwrap();
    assert!(updated.changes.is_empty(), "{:?}", updated.changes);
    assert_eq!(text(&updated.document), text(&source));
}

#[test]
fn facsimile_alignment_breaks_do_not_swallow_edits_or_real_paragraphs() {
    let source = book("One street after.");
    let bytes = export(&source);
    let painted = alter(&bytes, |v| {
        v["variant"] = json!("formatted");
        let frag = &mut v["fragments"][0];
        frag["text"] = json!("One\nstreet after.");
        frag["m"] = json!([0, 3, -1, 1, 4, 13]);
    });
    let painted =
        modify(&painted, "customXml/item1.xml", |s| s.replace("variant=\"semantic\"", "variant=\"formatted\""));
    let revise = |new: &str| {
        let doc = visible(&painted, |s| s.replace("One street after.", new));
        doc.apply(&source).unwrap()
    };
    let a = revise("One</w:t></w:r></w:p><w:p><w:r><w:t>street after.");
    assert!(a.changes.is_empty());
    let b = revise("One</w:t></w:r></w:p><w:p><w:r><w:t>avenue after.");
    assert_eq!(text(&b.document), "One avenue after.");
    assert_eq!(b.changes.len(), 1);
    assert_eq!(b.changes[0].before, "street");
    let c = revise("One street</w:t></w:r></w:p><w:p><w:r><w:t> after.");
    assert_eq!(c.changes.iter().filter(|v| v.kind == ChangeKind::Paragraph).count(), 1);
    assert_eq!(text(&c.document), "One street\n\nafter.");
    let d = revise("Onestreet after.");
    assert_eq!(text(&d.document), "Onestreet after.");
}

#[test]
fn batched_bookmarks_and_cached_fields_can_span_body_children() {
    use postext_engine::publication::word::{BookReview, ReadOptions, ReviewStatus};
    let original = book("# Start {#start}\n\nPage :ref{id=\"start\" style=pageNumber} for details.");
    let raw = export(&original);
    // The field's cached result and its ending bookmark are in later
    // body children. Each complete child forces a batch boundary.
    let pad = format!("<!--{}-->", "f".repeat(9300));
    let bytes = modify(&raw, "word/document.xml", |xml| {
        let start = r#"w:fldCharType="separate"/></w:r>"#;
        let dirty = format!(r#"{start}{pad}</w:p><w:p><w:r><w:t>42</w:t></w:r>{pad}</w:p><w:p>"#);
        // A hyperlink cannot cross a paragraph boundary. Keep the
        // field intact while removing its link wrapper for this test.
        let left = xml.find(r#"<w:hyperlink w:anchor="start""#).unwrap();
        let right = xml[left..].find('>').unwrap() + left + 1;
        format!("{}{}", &xml[..left], xml[right..].replacen("</w:hyperlink>", "", 1))
            .replace(start, &dirty)
            .replace("for details.", "for notes.")
    });
    let single = WordDocument::open(&bytes[..]).unwrap().apply(&original).unwrap();
    let policy = ReadOptions { xml_batch_bytes: 16384, ..Default::default() };
    let batch =
        WordDocument::open_with(&bytes[..], &policy, &CancellationToken::new()).unwrap().apply(&original).unwrap();
    assert_eq!(single.changes, batch.changes);
    assert_eq!(batch.changes.len(), 1);
    assert_eq!(text(&batch.document), text(&original).replace("for details.", "for notes."));
    assert!(batch.diagnostics.is_empty());

    // Cross the normal batch boundary in the editor as well. Releasing
    // body blocks must not discard the open field or its bookmark.
    let wide = format!("<!--{}-->", "f".repeat(530_000));
    let large = modify(&bytes, "word/document.xml", |xml| xml.replace(&pad, &wide));
    let cancel = CancellationToken::new();
    assert_eq!(BookReview::status(&large[..], &cancel).unwrap(), ReviewStatus::Embedded);
    let review = BookReview::open(large, &cancel).unwrap();
    let compact = review.apply(&original, &cancel).unwrap();
    assert_eq!(compact.changes, single.changes);
    assert_eq!(text(&compact.document), text(&single.document));
    assert!(compact.diagnostics.is_empty());
}

#[test]
fn truncated_field_cannot_hide_following_manuscript_text() {
    let source = book("# Start {#start}\n\nPage :ref{id=\"start\" style=pageNumber} for details.");
    let raw = export(&source);
    let broken = visible(&raw, |part| part.replace(r#"<w:fldChar w:fldCharType="end"/>"#, ""));
    assert!(broken.apply(&source).is_err(), "an open field hides the end of the paragraph");
    assert!(broken.import(&ImportOptions::default()).is_ok());
}

#[test]
fn mapped_resource_fields_merge_independently_and_survive_a_save() {
    use postext_engine::{ResourceField as F, ResourceTarget as T};
    let original =
        Document::from_bundle(include_bytes!("../../../../docs/examples/open-bundle/lantern.postext")).unwrap();
    let season = T::new("hours", F::Cell { row: 1, column: 0 });
    let hour = T::new("hours", F::Cell { row: 1, column: 1 });
    let caption = T::new("lantern", F::Caption);
    let word = visible(&export(&original), |s| {
        s.replace("Winter", "Autumn").replace("17:00", "18:15").replace("door.", "steps.")
    });
    let r = word.apply(&original).unwrap();
    assert_eq!(r.changes.len(), 4);
    assert!(
        r.changes.iter().all(|e| e.chapter.is_empty() && e.resource.is_some() && e.status == ChangeStatus::Applied)
    );
    assert_eq!(r.changes[0].resource.as_ref(), Some(&caption));
    assert_eq!(r.changes[0].start, Offset::len_of("The lantern by the "));
    assert_eq!(r.changes[1].resource.as_ref(), Some(&season));
    assert_eq!(season.text(&original), Some("Winter"));
    assert_eq!(season.text(&r.document), Some("Autumn"));
    assert_eq!(hour.text(&r.document), Some("18:15"));
    assert_eq!(caption.text(&r.document), Some("The lantern by the steps."));
    let reopened = Document::from_bundle(&r.document.to_bundle().unwrap()).unwrap();
    assert_eq!(reopened.manifest(), r.document.manifest());
    assert!(!word.apply(&reopened).unwrap().changed());
    let competing =
        original.with_resource_texts([(&season, "Cold"), (&caption, "🐦 The lantern by the door.")]).unwrap();
    let r = word.apply(&competing).unwrap();
    assert_eq!(r.changes[0].start, Offset::len_of("🐦 The lantern by the "));
    assert_eq!(r.changes[1].status, ChangeStatus::Conflict);
    assert_eq!(r.changes[1].reason, Some("changed-since-export"));
    assert_eq!(season.text(&r.document), Some("Cold"));
    assert_eq!(caption.text(&r.document), Some("🐦 The lantern by the steps."));
    assert_eq!(hour.text(&r.document), Some("18:15"));
}
#[test]
fn a_malformed_field_cannot_redirect_a_word_correction() {
    let source =
        Document::from_bundle(include_bytes!("../../../../docs/examples/open-bundle/lantern.postext")).unwrap();
    let bytes = export(&source);
    for f in [
        |m: &mut Value| m["snapshot"]["resources"]["hours"]["id"] = json!("lantern"),
        |m: &mut Value| {
            let f = m["fragments"].as_array_mut().unwrap().iter_mut().find(|f| f["target"]["field"] == "cell").unwrap();
            f["target"]["row"] = json!(-1);
        },
        |m: &mut Value| {
            let f = m["fragments"].as_array_mut().unwrap().iter_mut().find(|f| f["target"]["field"] == "cell").unwrap();
            f["target"]["field"] = json!("file");
        },
    ] {
        let damaged = WordDocument::open(alter(&bytes, f)).unwrap();
        assert!(damaged.apply(&source).is_err());
    }
}

#[test]
fn edits_to_a_numbered_operator_preserve_the_label_and_exclude_the_word_tabs() {
    let source = book("Proof.\n\n$$\\sum_{k=1}^n v_k\\label{energy}$$\n\nSee $\\eqref{energy}$.");
    let bytes = export(&source);
    let unchanged = WordDocument::open(&bytes[..]).unwrap().apply(&source).unwrap();
    assert!(!unchanged.changed());
    let saved = visible(&bytes, |xml| xml.replace(">v</m:t>", ">w</m:t>"));
    let revision = saved.apply(&source).unwrap();
    assert_eq!(revision.changes.len(), 1);
    assert_eq!(revision.changes[0].status, ChangeStatus::Applied);
    assert_eq!(
        text(&revision.document),
        "Proof.\n\n$$\\sum_{k=1}^{n} w_{k} \\label{energy}$$\n\nSee $\\eqref{energy}$."
    );
}

#[test]
fn the_preview_title_map_cannot_redirect_a_design_edit_to_the_title() {
    let archive = include_bytes!("../../../migration/openers/preview/facsimile.docx");
    let fixture: Value = serde_json::from_str(include_str!("../../../migration/openers/publication.json")).unwrap();
    let source = fixture["markdown"].as_str().unwrap();
    let doc = Document::book("Review", "en", vec![Chapter::new("body.md", "", source)], json!({})).unwrap();
    let same = WordDocument::open(archive.as_slice()).unwrap().apply(&doc).unwrap();
    assert!(!same.changed() && same.changes.is_empty());
    for (old, new) in [("Navigation", "Orienteering"), ("Cape Verde", "São Vicente"), ("First light", "New light")] {
        let revised = visible(archive, |xml| xml.replacen(old, new, 1).replace("Study the diagram.", "Study the map."));
        let review = revised.apply(&doc).unwrap();
        assert_eq!(text(&review.document), source.replace("Study the diagram.", "Study the map."));
        assert!(review.diagnostics.iter().any(|d| d.code == "docxAmbiguousHeading"));
        assert!(
            review
                .changes
                .iter()
                .any(|edit| edit.status == ChangeStatus::Rejected && edit.reason == Some("ambiguous-heading-map"))
        );
    }
    // A surviving second label is still protected if its sibling was deleted.
    let revised = visible(archive, |xml| xml.replace("_ptx_0", "_gone_0").replace("Navigation", "Orienteering"));
    let review = revised.apply(&doc).unwrap();
    assert_eq!(text(&review.document), source);
    assert!(review.changes.iter().any(|edit| edit.reason == Some("ambiguous-heading-map")));
}

#[test]
fn preview_protection_does_not_hide_a_structurally_invalid_map() {
    let archive = include_bytes!("../../../migration/openers/preview/facsimile.docx");
    let fixture: Value = serde_json::from_str(include_str!("../../../migration/openers/publication.json")).unwrap();
    let source = fixture["markdown"].as_str().unwrap();
    let doc = Document::book("Review", "en", vec![Chapter::new("body.md", "", source)], json!({})).unwrap();
    let invalid = alter(archive, |m| m["fragments"][1]["m"] = json!([42, 170]));
    assert!(WordDocument::open(invalid).and_then(|w| w.apply(&doc)).is_err());
}
#[test]
fn separate_the_title_and_the_lead_before_calculating_insertions_and_deletions() {
    let archive = include_bytes!("../../../migration/openers/preview/original.docx");
    let fixture: Value = serde_json::from_str(include_str!("../../../migration/openers/publication.json")).unwrap();
    let source = fixture["markdown"].as_str().unwrap();
    let doc = Document::book("Review", "en", vec![Chapter::new("body.md", "", source)], json!({})).unwrap();
    for (returned, expected) in [
        ("A Cape Verde", "A Cape Verde"),
        ("🌊 Cape Verde", "🌊 Cape Verde"),
        ("Cape \"Verde\"", "Cape “Verde”"),
        ("\"Cape Verde\"", "“Cape Verde”"),
        ("First light", "First light"),
        ("", ""),
    ] {
        let revised =
            visible(archive, |xml| xml.replacen("First light", "Nightfall", 1).replace("Cape Verde", returned));
        let out = revised.apply(&doc).unwrap();
        assert_eq!(text(&out.document), source.replacen("First light", "Nightfall", 1).replace("Cape Verde", expected));
        assert!(out.changes.iter().all(|edit| edit.status == ChangeStatus::Applied));
    }
    let revised = visible(archive, |xml| xml.replacen("First light", "", 1));
    assert_eq!(text(&revised.apply(&doc).unwrap().document), source.replacen("First light", "", 1));
    for returned in ["Cape }", "Cape</w:t><w:br/><w:t>Verde"] {
        let revised =
            visible(archive, |xml| xml.replace("Cape Verde", returned).replace("Study the diagram.", "Study the map."));
        let review = revised.apply(&doc).unwrap();
        assert_eq!(text(&review.document), source.replace("Study the diagram.", "Study the map."));
        assert!(review.changes.iter().any(|edit| edit.reason == Some("heading-attribute")));
    }
}
#[test]
fn heading_revisions_require_the_same_property_and_quoting_in_the_live_chapter() {
    let archive = include_bytes!("../../../migration/openers/preview/original.docx");
    let fixture: Value = serde_json::from_str(include_str!("../../../migration/openers/publication.json")).unwrap();
    let source = fixture["markdown"].as_str().unwrap();
    let updated = visible(archive, |xml| xml.replace("Cape Verde", "Cape d'Verde"));
    for line in ["lead='Cape Verde'", "credit=\"Cape Verde\"", "Cape Verde"] {
        let local = source.replace("lead=\"Cape Verde\"", line);
        let doc = Document::book("Review", "en", vec![Chapter::new("body.md", "", local.as_str())], json!({})).unwrap();
        let review = updated.apply(&doc).unwrap();
        assert_eq!(text(&review.document), local);
        assert!(review.changes.iter().any(|e| e.status == ChangeStatus::Conflict));
    }
    let local = source.replace("First light", "Another 🌊");
    let doc = Document::book("Review", "en", vec![Chapter::new("body.md", "", local.as_str())], json!({})).unwrap();
    let review = updated.apply(&doc).unwrap();
    assert_eq!(text(&review.document), local.replace("Cape Verde", "Cape d'Verde"));
}

#[test]
fn arbitrate_repeated_heading_values_before_merging_word_and_local_changes() {
    let archive = include_bytes!("../../../migration/openers/preview/repeated.docx");
    let fixture: Value = serde_json::from_str(include_str!("../../../migration/openers/publication.json")).unwrap();
    let source = fixture["markdown"].as_str().unwrap();
    let revise = |a: &str, b: &str, current: &str| {
        let doc = Document::book("Review", "en", vec![Chapter::new("body.md", "", current)], json!({})).unwrap();
        visible(archive, |xml| {
            xml.replacen("Cape Verde", "reserved text", 1)
                .replacen("Cape Verde", b, 1)
                .replace("reserved text", a)
                .replace("Study the diagram.", "Study the map.")
        })
        .apply(&doc)
        .unwrap()
    };
    for (a, b) in [
        ("Cabo Verde", "Cape Verde"),
        ("Cape Verde", "Cabo Verde"),
        ("Cabo Verde", "Cabo Verde"),
        ("🌊 Cape Verde", "🌊 Cape Verde"),
        ("", ""),
    ] {
        let review = revise(a, b, source);
        let value = if a == "Cape Verde" { b } else { a };
        assert_eq!(text(&review.document), source.replace("diagram", "map").replace("Cape Verde", value));
        assert_eq!(review.changes.len(), 2);
        assert!(review.changes.iter().all(|e| e.status == ChangeStatus::Applied));
    }
    let changed = source.replace("Cape Verde", "Santiago");
    for (a, b) in [
        ("A Cape Verde", "B Cape Verde"),
        ("B Cape Verde", "A Cape Verde"),
        ("Cabo Verde", "Cape Cod"),
        ("", "New"),
        ("Cape }", "Cabo Verde"),
    ] {
        for current in [source, &changed] {
            let review = revise(a, b, current);
            assert_eq!(text(&review.document), current.replace("diagram", "map"));
            assert_eq!(review.changes.len(), 3);
            for (edit, proposed) in review.changes.iter().zip([a, b]) {
                assert_eq!(edit.status, ChangeStatus::Conflict);
                assert_eq!(edit.reason, Some("heading-copies"));
                assert_eq!(edit.before, "Cape Verde");
                assert_eq!(edit.after, proposed);
            }
        }
    }
    let renamed = source.replace("lead=", "region=");
    let review = revise("Cabo Verde", "Cabo Verde", &renamed);
    assert_eq!(text(&review.document), renamed.replace("diagram", "map"));
    assert_eq!(review.changes.len(), 2);
    assert_eq!(review.changes[0].reason, Some("changed-since-export"));
}

const HIDDEN: &[u8] = include_bytes!("../../../migration/openers/preview/hidden.docx");
const AFTER_NUMBER: &str = r#"<w:bookmarkEnd w:id="3"/>"#;
const BEFORE_TITLE: &str = r#"<w:bookmarkStart w:id="4" w:name="_ptx_1"/>"#;

fn hidden_document() -> Document {
    let fixture: Value = serde_json::from_str(include_str!("../../../migration/openers/publication.json")).unwrap();
    let source = fixture["markdown"].as_str().unwrap().replace("lantern\"}", "lantern\" hidden=\"true\"}");
    Document::book("Review", "en", vec![Chapter::new("body.md", "", source)], json!({})).unwrap()
}

#[test]
fn hidden_text_is_reviewable_and_stays_out_of_visible_imports() {
    let original = hidden_document();
    let doc = WordDocument::open(HIDDEN).unwrap();
    let unchanged = doc.apply(&original).unwrap();
    assert!(!unchanged.changed());
    assert!(unchanged.changes.is_empty() && unchanged.diagnostics.is_empty());
    let imports = doc.import(&ImportOptions::default()).unwrap();
    assert!(imports.chapters.iter().all(|chapter| !chapter.source.text().contains("# First light")));
    for word in ["🌊 Dawn", "", "Dusk"] {
        let revised = visible(HIDDEN, |xml| xml.replacen("First light", word, 1));
        let result = revised.apply(&original).unwrap();
        assert_eq!(text(&result.document), text(&original).replacen("First light", word, 1));
        assert_eq!(result.changes.len(), if word == "🌊 Dawn" { 2 } else { 1 });
        assert!(result.changes.iter().all(|edit| edit.status == ChangeStatus::Applied));
        assert!(result.diagnostics.is_empty());
    }
    let missing = visible(HIDDEN, |xml| {
        let (head, rest) = xml.split_once(BEFORE_TITLE).unwrap();
        let (_, tail) = rest.split_once(r#"<w:bookmarkEnd w:id="4"/>"#).unwrap();
        format!("{head}{tail}").replace("Study the diagram.", "Study the map.")
    });
    let changes = missing.apply(&original).unwrap();
    assert_eq!(text(&changes.document), text(&original).replace("diagram", "map"));
    assert_eq!(changes.diagnostics[0].code, "docxLostBookmarks");
}

#[test]
fn only_empty_office_bookmark_intersections_are_unambiguous() {
    let original = hidden_document();
    let cross = |middle: &str| {
        visible(HIDDEN, |xml| {
            xml.replace(&format!("{AFTER_NUMBER}{BEFORE_TITLE}"), &format!("{BEFORE_TITLE}{middle}{AFTER_NUMBER}"))
                .replacen("First light", "Dusk", 1)
        })
    };
    let result = cross("\n  ").apply(&original).unwrap();
    assert_eq!(text(&result.document), text(&original).replacen("First light", "Dusk", 1));
    for content in ["<w:r><w:t>bad</w:t></w:r>", "<w:r/>", BEFORE_TITLE] {
        assert!(cross(content).apply(&original).is_err());
    }
    for bad in [BEFORE_TITLE.replace("_ptx_1", "_ptx_0"), BEFORE_TITLE.replace("\"4\"", "\"3\"")] {
        let doc = visible(HIDDEN, |xml| {
            xml.replace(&format!("{AFTER_NUMBER}{BEFORE_TITLE}"), &format!("{bad}{AFTER_NUMBER}"))
        });
        assert!(doc.apply(&original).is_err());
    }
}
