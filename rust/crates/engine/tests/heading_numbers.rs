#[path = "common/pages.rs"]
mod pages;
use serde_json::json;

/// Plain text joins the spaces of a number and its separator. The words of
/// Amiri go another way, because it draws a stop otherwise in Arabic text.
#[test]
fn a_face_that_reads_the_script_keeps_both_spaces_of_a_number() {
    let mut engine = pages::engine();
    let face = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-latin-slice.ttf");
    engine.register_font("Amiri", face.as_slice()).unwrap();
    for (family, title) in [("Amiri", "1.  Alpha"), ("EB Garamond", "1. Alpha")] {
        let own = json!({"headings":{"fontFamily":family,"levels":[{"level":1,"numberingTemplate":"{1}. "}]}});
        let view = engine.compose(&pages::document("# Alpha\n\nWords.\n", own, &[])).unwrap();
        assert_eq!(pages::lines(view.page(0).unwrap())[0].2, title, "{family}");
    }
}
