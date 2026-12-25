//! The MathML of the formulas of a PDF.
#![cfg(feature = "pdf")]
#[path = "common/pages.rs"]
mod pages;

use postext_engine::{Format, Publication};
use serde_json::{Value, json};

const TEXT: &str =
    "# Energy\n\nA root $\\sqrt{x_1 + \\text{área}}$ and a broken $\\frac{1$.\n\n$$\\int_0^1 \\frac{x^2}{1+x}\\,dx$$\n";

fn write(targets: Value, mode: &str) -> Publication {
    let mut own = json!({"pdfGeneration": {"conformance": targets}});
    if !mode.is_empty() {
        own["pdfGeneration"]["formulaMathML"] = mode.into();
    }
    pages::view(TEXT, own, &[]).export(Format::Pdf).unwrap()
}
fn count(pdf: &Publication, what: &str) -> usize {
    pdf.bytes.windows(what.len()).filter(|part| *part == what.as_bytes()).count()
}

#[test]
fn each_target_carries_the_formulas_where_it_can() {
    // Files, structure trees, entries in the list of the file, conflicts.
    let cases = [
        (json!([]), "", (0, 0, 0, 0)),
        (json!(["pdfua-1"]), "auto", (0, 0, 0, 0)),
        (json!(["pdfua-1"]), "structure", (0, 0, 0, 1)),
        (json!(["pdfua-2"]), "", (2, 0, 0, 0)),
        (json!(["pdfua-2"]), "structure", (0, 2, 0, 0)),
        (json!(["pdfua-2"]), "none", (0, 0, 0, 0)),
        (json!(["pdfua-2", "pdfa-4"]), "auto", (0, 0, 0, 0)),
        (json!(["pdfua-2", "pdfa-4"]), "associated", (0, 2, 0, 1)),
        (json!(["pdfua-2", "pdfa-4f"]), "associated", (2, 0, 1, 0)),
        // The list is there even when it is empty.
        (json!(["pdfua-2", "pdfa-4f"]), "none", (0, 0, 1, 0)),
    ];
    for (targets, mode, expected) in cases {
        let pdf = write(targets.clone(), mode);
        let conflicts = pdf.diagnostics.iter().filter(|d| d.code == "pdfConformanceConflict").count();
        let found = (
            count(&pdf, "/AFRelationship /Supplement"),
            count(&pdf, "/S /math "),
            count(&pdf, "/EmbeddedFiles"),
            conflicts,
        );
        assert_eq!(found, expected, "{targets} {mode}");
        assert_eq!(count(&pdf, "/AF ["), expected.0, "{targets} {mode}");
        // The one that cannot be read keeps its description only.
        assert_eq!(count(&pdf, "/S /Formula"), 3);
    }
}

#[test]
fn elements_have_the_text_and_the_attributes_of_the_formula() {
    let pdf = write(json!(["pdfua-2"]), "structure");
    assert_eq!((count(&pdf, "/S /msqrt"), count(&pdf, "/S /mfrac"), count(&pdf, "/S /msubsup")), (1, 1, 1));
    // The display one, and the word with an accent in the root.
    assert_eq!(count(&pdf, "/display (block)"), 1);
    assert_eq!(count(&pdf, "/S /mtext"), 1);
    assert_eq!(count(&pdf, "/ActualText <FEFF00E1007200650061>"), 1);
    assert_eq!(count(&pdf, "http://www.w3.org/1998/Math/MathML"), 1);
}
