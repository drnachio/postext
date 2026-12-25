//! The words of the findings about formulas, their MathML and their speech.

use serde_json::Value;

use super::{has, s};

/// The message of a `math` finding.
pub(super) fn text(w: &Value) -> Option<String> {
    let what = formula(w);
    let name = s(w, "name");
    Some(match w["problem"].as_str()? {
        "macroUnknown" => format!(
            "{what} uses {name}, which is neither a TeX command MathJax knows nor one of math.macros — it prints in \
             red; define it in math.macros or correct its name"
        ),
        "mathmlUnsupported" => format!(
            "{what} writes MathML outside MathML Core ({name}), which browsers and EPUB reading systems may not read \
             — its drawing is unaffected; rewrite it, or set math.output to 'svg' for that output"
        ),
        "speechUnavailable" => format!(
            "Formulas are to be named by speech (math.altText: 'speech'), but the speech engine does not speak \
             \"{name}\" — they are named by their TeX; set math.speech.locale to one of en, es, ca, fr, de, it, da, \
             nb, nn, sv, af, hi, ko"
        ),
        "mathmlInvalid" => format!(
            "A MathML formula cannot be read ({name}) — it prints as text; close every element it opens, in order"
        ),
        "mathmlContentOnly" => format!(
            "A MathML formula is written in Content MathML (<{name}>) with no presentation form and no TeX \
             annotation — it prints in red; write it in presentation MathML or TeX, or add an <annotation \
             encoding=\"application/x-tex\">"
        ),
        "mathmlElement" => format!(
            "{what} comes from MathML with <{name}>, an element Postext does not read — its content is set without \
             it; check the formula"
        ),
        "speechFallback" => format!(
            "Formulas are to be named by speech (math.altText: 'speech'), but the speech engine could not start here \
             ({name}) — they are named by their TeX; let it fetch its rules (from esm.sh, or the address \
             SREfeature.json gives)"
        ),
        _ => return None,
    })
}

/// The formula by its source, cut to 57 UTF-16 units when it is longer than 60.
fn formula(w: &Value) -> String {
    if !has(w, "text") {
        return "A formula".to_owned();
    }
    let text = s(w, "text");
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() > 60 {
        format!("The formula \"{}…\"", String::from_utf16_lossy(&units[..57]))
    } else {
        format!("The formula \"{text}\"")
    }
}
