//! Public page identities, section boundaries and running matter.
use postext_engine::{
    DigitSystem, Document, Edit, Engine, Snapshot, format_numeral, parse_number_format, vdt::Decoration,
};
use serde_json::{Value, json};
use std::sync::Arc;

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    engine
}
fn settings() -> Value {
    json!({"locale":"ar","layout":{"layoutType":"single"},
    "pageTemplates":[{"id":"p","frames":[{"name":"body","width":{"value":480,"unit":"px"},"height":{"value":250,"unit":"px"}}]}],
    "bodyText":{"hyphenation":{"enabled":false}},
    "header":{"elements":[]},"footer":{"elements":[{"kind":"text","id":"n","content":"{pageNumber}/{bookTotalPages}"}]}})
}
fn book(text: &str) -> Document {
    Document::markdown(text).with_config(settings()).unwrap()
}
fn sheet(attrs: &str, text: &str) -> String {
    format!("::::page{{template=p {attrs}}}\n:::frame{{slot=body}}\n{text}\n:::\n::::")
}
fn labels(view: &Snapshot) -> Vec<&str> {
    view.pages().map(|p| p.label.as_ref()).collect()
}
fn assert_fresh(engine: &Engine, v: &Snapshot) {
    let cold = engine.compose(v.document()).unwrap();
    assert_eq!(cold.page_number_restarts(), v.page_number_restarts());
    assert_eq!(cold.diagnostics(), v.diagnostics());
    assert!(cold.pages().eq(v.pages()));
}

#[test]
fn digits_are_resolved_without_changing_named_series_or_literal_text() {
    use DigitSystem::*;
    for (locale, digits) in [
        ("ar", ArabicIndic),
        ("ar_DZ", Latin),
        ("ar_Arab_EH", Latin),
        ("ur-IN", ExtendedArabicIndic),
        ("ur-PK", Latin),
        ("ps", ExtendedArabicIndic),
        ("AR-ma-U-NU-Arab", ArabicIndic),
        ("fa-u-nu-latn", Latin),
        ("en-u-ca-gregory-nu-arabext", ExtendedArabicIndic),
        ("en-x-u-nu-arab", Latin),
        ("ar-u-nu-thai", ArabicIndic),
        ("en-u-nu-arab-extra", Latin),
    ] {
        for choice in [None, Some("auto"), Some("unknown")] {
            assert_eq!(DigitSystem::resolve(choice, locale), digits, "{locale}")
        }
        for override_value in [Latin, ArabicIndic, ExtendedArabicIndic] {
            assert_eq!(DigitSystem::resolve(Some(override_value.name()), locale), override_value);
        }
    }
    for (d, alphabet) in [(Latin, "0123456789"), (ArabicIndic, "٠١٢٣٤٥٦٧٨٩"), (ExtendedArabicIndic, "۰۱۲۳۴۵۶۷۸۹")]
    {
        for n in 1..=1000 {
            for s in ["decimal", "decimal-02"] {
                let converted: String =
                    format_numeral(n, s).bytes().map(|c| alphabet.chars().nth((c - b'0') as usize).unwrap()).collect();
                assert_eq!(d.format(n, s), converted);
            }
            assert_eq!(d.format(n, "upper-roman"), format_numeral(n, "upper-roman"));
        }
        assert!(d.format(0, "decimal").is_empty());
        assert_eq!(d.format(0, "persian"), "۰");
        assert_eq!(d.format(17, "arabic-indic"), "١٧");
    }
    assert_eq!(parse_number_format(" I ", "ar"), Some("upper-roman"));
    assert_eq!(parse_number_format("а", "uk"), Some("lower-ukrainian"));
    assert_eq!(parse_number_format("一", "zh-HK"), Some("trad-chinese-informal"));
    assert_eq!(parse_number_format("一", "ja"), Some("japanese-informal"));
    assert_eq!(parse_number_format("decimal-02", "en"), None);
}

#[test]
fn a_restart_waits_for_content_and_later_edits_update_the_real_extent() {
    let engine = engine();
    let text = "One.\n\n:::numbering{format=i startAt=٨}\n\nStill here.\n\n:::pagebreak{parity=odd}\n\nTwo.\n\n:::pagebreak\n\n:::numbering{format=decimal}\n\nThree.\n\n:::pagebreak\n\n:::numbering{startAt=6}\n\nFour.";
    let mut session = engine.session(book(text)).unwrap();
    let initial = session.compose().unwrap();
    assert_eq!(labels(&initial), ["١", "٢", "viii", "٩", "٦"]);
    assert_eq!(initial.page_number_restarts(), [2, 4]);
    let at = text.find('٨').unwrap();
    let change = session.edit(Edit::new(&initial, 0, at..at + 2, "۱۱")).unwrap();
    assert_eq!(labels(&change.snapshot), ["١", "٢", "xi", "١٢", "٦"]);
    assert_eq!(labels(&initial), ["١", "٢", "viii", "٩", "٦"]);
    assert_fresh(&engine, &change.snapshot);
    for page in [2, 3] {
        assert!(change.damage.iter().any(|d| d.page == page))
    }
    assert!(Arc::ptr_eq(&initial.retain_page(4).unwrap(), &change.snapshot.retain_page(4).unwrap()));
    let old = &change.snapshot;
    let here = text.find("Three").unwrap() + 2;
    let edit = session.edit(Edit::new(old, 0, here..here + 5, "Place")).unwrap();
    assert_eq!(labels(&edit.snapshot), labels(old));
    assert_eq!(edit.snapshot.page_number_restarts(), [2, 4]);
    assert_fresh(&engine, &edit.snapshot);
}

#[test]
fn literal_folios_reach_anchored_references_and_retain_the_underlying_counter() {
    let engine = engine();
    for (label, printed) in [("Front", "Front"), ("XX", "XX"), ("13", "13"), ("", "?"), ("۴", "۴")] {
        let text = format!(
            "See :ref{{id=map style=pageNumber}} now.\n\n{}\n\nAfter.",
            sheet(&format!("id=leaf label=\"{label}\""), "Use [this]{#map}.")
        );
        let doc = engine.compose(&book(&text)).unwrap();
        assert_eq!(labels(&doc), ["١", label, "٣"]);
        assert!(doc.statistics().converged);
        assert_eq!(doc.page(0).unwrap().lines().next().unwrap().1.text(), format!("See {printed} now."));
        let page = doc.page(1).unwrap();
        assert!(page.has_explicit_label());
        assert_eq!(page.stable_id(), Some("leaf"));
        let footer = page.decorations.iter().find_map(|d| match d {
            Decoration::Text(l) => Some(l.text()),
            _ => None,
        });
        assert_eq!(footer.unwrap(), format!("{label}/٣"));
    }
}

#[test]
fn page_warnings_track_the_authored_source_across_an_edit() {
    let engine = engine();
    let text = format!("{}\n\n{}", sheet("id=x label=\"7\"", "🦊 One."), sheet("id=x label=\"7\"", "Two."));
    let mut session = engine.session(book(&text)).unwrap();
    let old = session.compose().unwrap();
    let check = |doc: &Snapshot, expected: &str| {
        let warnings: Vec<_> = doc
            .diagnostics()
            .iter()
            .filter(|d| matches!(d.code, "duplicatePageId" | "duplicatePageLabel" | "pageLabelOutOfSequence"))
            .collect();
        assert_eq!(warnings.len(), 3);
        for d in warnings {
            assert_eq!(d.page, Some(1));
            let key = if d.code == "duplicatePageId" { "id" } else { "label" };
            let pos = d.source.unwrap();
            assert_eq!(pos, doc.page_attribute(1, key).unwrap());
            assert_eq!(&expected[pos.bytes()], if key == "id" { "x" } else { "7" });
            assert_eq!(expected[..pos.start.utf8].encode_utf16().count(), pos.start.utf16);
        }
    };
    check(&old, &text);
    let at = text.find("One").unwrap();
    let changed = session.edit(Edit::new(&old, 0, at..at + 3, "Earlier")).unwrap().snapshot;
    check(&changed, &text.replace("One", "Earlier"));
    assert_fresh(&engine, &changed);
    let label = changed.page_attribute(1, "label").unwrap();
    let updated = session.edit(Edit::new(&changed, 0, label.bytes(), "8")).unwrap().snapshot;
    assert!(updated.diagnostics().iter().all(|d| !matches!(d.code, "duplicatePageLabel" | "pageLabelOutOfSequence")));
    assert_fresh(&engine, &updated);
    check(&old, &text);
}

#[test]
fn only_the_first_half_owns_the_id_and_a_custom_word_is_never_incremented() {
    let mut cfg = settings();
    cfg["pageTemplates"][0]["spread"] = true.into();
    for (label, next) in
        [("", ""), ("Front", "٣"), ("ix", "x"), ("VIIII", "٣"), ("00", "٣"), ("10", "11"), ("MMMCMXCIX", "MMMM")]
    {
        let text = sheet(&format!("spread id=left label=\"{label}\""), "Here.");
        let doc = engine().compose(&Document::markdown(text).with_config(cfg.clone()).unwrap()).unwrap();
        assert_eq!(labels(&doc), ["١", label, next]);
        assert_eq!(doc.page(1).unwrap().stable_id(), Some("left"));
        assert_eq!(doc.page(2).unwrap().stable_id(), None);
        assert_eq!(doc.page(2).unwrap().has_explicit_label(), next != "٣");
    }
}
