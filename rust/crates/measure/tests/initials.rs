//! Joining across a potential initial boundary uses full scalar values.
use postext_measure::rich::tokenize::joins_next;

#[test]
fn respect_transparent_marks_blocking_controls_and_right_joiners() {
    for s in ["سلام", "س\u{064e}ل", "ب\u{0651}\u{064e}ا", "ب\u{200d}", "ـا", "𞤀𞤄"] {
        assert!(joins_next(s), "{s:?}");
    }
    for s in ["", "ب", "ب\u{064e}", "اَب", "ب ب", "س\u{200c}م", "ــ", "שלום", "Árbol", "1."] {
        assert!(!joins_next(s), "{s:?}");
    }
}
