use super::{cfg, engine};
use postext_engine::{Chapter, Document, Edit, Severity, Snapshot, WordDivision};
use serde_json::json;

fn book(text: &str, width: usize) -> Document {
    let mut config = cfg(width);
    let b = &mut config["bodyText"];
    b["textAlign"] = json!("left");
    b["fontFamily"] = json!("EB Garamond");
    b["optimalLineBreaking"] = json!(false);
    Document::book("Words", "en", vec![Chapter::new("one.md", "", text)], config).unwrap()
}

fn words(view: &Snapshot) -> Vec<usize> {
    (0..view.diagnostic_count())
        .filter(|&i| {
            matches!(
                view.diagnostic(i).unwrap().code,
                "wordDividedBySyllable" | "wordDividedByCharacter" | "unbreakableWordOverflow" | "numberOverflow"
            )
        })
        .collect()
}

#[test]
fn one_word_split_uses_the_flag_but_only_the_character_cut_needs_review() {
    let v = engine().compose(&book("echo **PDF/UA** end.", 25)).unwrap();
    let [i] = words(&v)[..] else { panic!("{:?}", v.diagnostics()) };
    let d = v.diagnostic(i).unwrap();
    assert_eq!(d.code, "wordDividedByCharacter");
    assert_eq!(d.severity, Severity::Warning);
    assert_eq!(d.source.unwrap().utf16(), 7..9);
    let id = v.diagnostic_line(i).unwrap();
    assert_eq!(v.line(id).unwrap().line.word_divided, Some(WordDivision::Character));
    let slash = v.page(0).unwrap().lines().map(|(_, l)| l).find(|l| l.text() == "F/").unwrap();
    assert!(slash.line.hyphenated && !slash.line.hard_hyphen);
    assert_eq!(slash.line.word_divided, None);
    assert_eq!(v.diagnostics()[i], d);
    assert!(v.diagnostic(v.diagnostic_count()).is_none());
}

#[test]
fn a_new_page_and_a_multibyte_edit_move_findings_in_both_source_encodings() {
    let e = engine();
    let source = "a\n\n:::pagebreak\n\necho **internationalization** end.";
    let mut s = e.session(book(source, 25)).unwrap();
    let before = s.compose().unwrap();
    let at = source.find("internationalization").unwrap();
    let prefix = "é\n\n:::pagebreak\n\nb";
    let next = s.edit(Edit::new(&before, 0, 0..1, prefix)).unwrap().snapshot;
    for (view, bytes, units, page) in
        [(&before, at, at, 1), (&next, at + prefix.len() - 1, at + prefix.encode_utf16().count() - 1, 2)]
    {
        let i = words(view)[0];
        let id = view.diagnostic_line(i).unwrap();
        let d = view.diagnostic(i).unwrap();
        assert_eq!(d.code, "wordDividedBySyllable");
        assert_eq!(d.severity, Severity::Info);
        assert_eq!(d.page, Some(page));
        assert_eq!(id.location.page, page);
        assert_eq!(d.source.unwrap().bytes(), bytes..bytes + 2);
        assert_eq!(d.source.unwrap().utf16(), units..units + 2);
        assert_eq!(view.line_range(id), d.source);
        assert_eq!(view.line(id).unwrap().line.word_divided, Some(WordDivision::Syllable));
        assert_eq!(view.diagnostics(), e.compose(view.document()).unwrap().diagnostics());
    }
    let from = at + prefix.len() - 1;
    let cleared = s.edit(Edit::new(&next, 0, from..from + "internationalization".len(), "cat")).unwrap().snapshot;
    assert!(words(&cleared).is_empty());
    assert_eq!(cleared.diagnostics(), e.compose(cleared.document()).unwrap().diagnostics());
    assert_eq!(before.diagnostic(words(&before)[0]).unwrap().page, Some(1));
}

#[test]
fn a_nonbreaking_hyphen_does_not_create_an_ordinary_opportunity() {
    let e = engine();
    let v = e.compose(&book("echo **non\u{2011}breaking** end.", 25)).unwrap();
    let lines = v.page(0).unwrap().lines().map(|(_, l)| (l.text(), l.line.word_divided)).collect::<Vec<_>>();
    assert_eq!(
        lines[1..4],
        [
            ("non-", Some(WordDivision::Character)),
            ("\u{2011}bre-", Some(WordDivision::Character)),
            ("ak-", Some(WordDivision::Syllable))
        ]
    );
    assert_eq!(words(&v).len(), 3);
}

#[test]
fn a_joining_word_is_kept_intact_and_has_its_own_code() {
    let mut e = engine();
    e.register_font(
        "Plex Arabic",
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf")
            .as_slice(),
    )
    .unwrap();
    let mut config = cfg(40);
    config["bodyText"]["fontFamily"] = json!("Plex Arabic");
    config["bodyText"]["textAlign"] = json!("left");
    let text = "فلسطينية";
    let doc = Document::book("Wide", "ar", vec![Chapter::new("one.md", "", text)], config).unwrap();
    let r = e.compose(&doc).unwrap();
    let [i] = words(&r)[..] else { panic!("{:?}", r.diagnostics()) };
    assert_eq!(r.diagnostic(i).unwrap().code, "unbreakableWordOverflow");
    let l = r.line(r.diagnostic_line(i).unwrap()).unwrap();
    assert!(l.line.word_overflow && l.line.overfull && !l.line.number_overflow);
    assert_eq!(l.line.word_divided, None);
    assert_eq!(l.text(), text);
}

#[test]
fn a_free_slash_creates_no_review_item() {
    let v = engine().compose(&book("echo **PDF/UA** end.", 40)).unwrap();
    let slash = v.page(0).unwrap().lines().map(|(_, l)| l).find(|l| l.text() == "PDF/").unwrap();
    assert!(slash.line.hyphenated && !slash.line.hard_hyphen);
    assert!(words(&v).is_empty());
    assert!(!v.diagnostics().iter().any(|d| d.code == "emergency-break"));
}

#[test]
fn a_word_cut_replaces_the_page_index_without_losing_a_later_finding() {
    use postext_engine::Reflow::{Paragraph, Publication, Region};
    let e = engine();
    let text = "echo **PDF/UA** end.\n\n:::pagebreak\n\necho **PDF/X** end.";
    let mut s = e.session(book(text, 25)).unwrap();
    let first = s.compose().unwrap();
    assert_eq!(words(&first).len(), 2);
    let initial = first.diagnostics().to_vec();
    let mut view = first.clone();
    let mut old = "PDF/UA";
    let spill = "internationalization".repeat(12);
    for (new, reflow) in [
        ("CLIMATE", Paragraph),
        ("PDF/UA", Paragraph),
        ("PDF/X", Region),
        ("PDF/UA", Region),
        (spill.as_str(), Publication),
    ] {
        let edit = || Edit::new(&view, 0, 7..7 + old.len(), new);
        let prediction = s.preview(edit()).unwrap().unwrap();
        assert_eq!(prediction.preserves_flow, reflow == Paragraph);
        let update = s.edit(edit()).unwrap();
        assert_eq!(update.reflow, reflow);
        if reflow != Publication {
            assert_eq!(update.damage.len(), 1);
            assert_eq!(update.damage[0].page, 0);
        }
        view = update.snapshot;
        let reference = e.compose(view.document()).unwrap();
        assert!(view.pages().eq(reference.pages()));
        assert_eq!(view.diagnostics(), reference.diagnostics());
        assert!(!view.diagnostics().iter().any(|d| d.code == "emergency-break"));
        for i in words(&reference) {
            let at = view.diagnostic_line(i).unwrap();
            assert_eq!(view.diagnostic(i), reference.diagnostic(i));
            assert_eq!(view.line_range(at), reference.diagnostics()[i].source);
        }
        assert_eq!(first.diagnostics(), initial);
        old = new;
    }
    assert!(view.page_count() > first.page_count());
}

#[test]
fn an_oversize_colour_sample_keeps_its_physical_overflow_without_a_word_warning() {
    let v = engine().compose(&book(":swatch{color=#c13 size=70px} a", 55)).unwrap();
    let line = v.page(0).unwrap().lines().next().unwrap().1;
    assert_eq!(line.line.advance, 70.);
    assert!(line.line.overfull);
    assert!(!line.line.word_overflow);
    assert!(line.line.word_divided.is_none());
    assert!(words(&v).is_empty());
    assert!(!v.diagnostics().iter().any(|d| d.code == "emergency-break"));
}
