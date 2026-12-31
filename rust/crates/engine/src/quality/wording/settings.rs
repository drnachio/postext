//! Findings about the settings. Each line starts with the path of its setting.
use super::{around, has, hint, js, num, s, trim};
use serde_json::Value;

/// The line of a finding about a setting, or `None` for another kind.
pub(super) fn text(w: &Value) -> Option<String> {
    let (path, value, used) = (s(w, "path"), s(w, "value"), s(w, "used"));
    let rest = match w["kind"].as_str()? {
        "unknownNumerals" => format!(r#"unknown numeral system "{value}" — using {used}"#),
        "lineNumbersUnsupported" => "vertical text does not support line numbers — numbering is disabled".into(),
        "unknownNumberFormat" => format!(r#"unknown number format "{value}" — numbered as {used}"#),
        "fontFamilyStack" => format!(r#"font stack "{value}" — set in "{used}""#),
        "configTypeMismatch" => {
            let wanted =
                if used == "array" { "an array (a list of { id, … } objects for styles and classes)" } else { &used };
            format!("must be {wanted}, not {} — ignored", if value == "object" { "an object" } else { &value })
        }
        "unknownConfigKey" => format!(r#"unknown setting "{value}" — ignored{}"#, hint(w)),
        "sideColumnPercentClamped" if numeric(&value) => {
            format!("a side column of {value}% leaves a column with no width — cut at {used}%")
        }
        "sideColumnPercentClamped" => format!(r#""{value}" is not a percentage — the side column is cut at {used}%"#),
        "columnCountClamped" => {
            format!("{value} is not a column count from 3 to 8 — the page is cut into {used} columns")
        }
        "unknownConfigValue" => unused(w, &path, &value, &used),
        "pdfConformanceConflict" => conflict(&s(w, "suggestion"), &value, &used).unwrap_or_else(|| {
            let action = if used.is_empty() { "left out".to_string() } else { format!("using {used}") };
            format!(r#"incompatible PDF setting "{value}" — {action}"#)
        }),
        "wrapUnsupported" => format!(
            "text wraps in horizontal text only — in this vertical document \"{value}\" is ignored and the \
             figures keep their bands whole"
        ),
        "contentInConfig" => return Some(content(w)),
        "cjkGridClamped" => {
            let what = if path.ends_with("charsPerLine") { "characters per line" } else { "lines" };
            format!("{value} {what} do not fit inside the margins — the grid is set with {used}")
        }
        "calloutStyleExtendsUnknown" => {
            format!(r#"no box style has the id "{value}"{} — the style stands alone"#, hint(w))
        }
        "chapterStyleBookSetting" => {
            format!("a chapter style cannot change {value}, which the whole book shares — its chapters keep the book's")
        }
        "calloutStyleExtendsCycle" => {
            format!("the box styles extend each other in a loop ({value}) — the style stands alone")
        }
        "templateDuplicate" => format!(r#"another template already has the id "{value}" — this one is ignored"#),
        "templateExtendsCycle" => {
            format!("the templates extend each other in a loop ({value}) — the template is dropped")
        }
        "templateExtendsUnknown" => {
            format!(r#"no template has the id "{value}"{} — the template stands alone"#, hint(w))
        }
        "frameDuplicate" => {
            format!("the name \"{value}\" is already taken by a frame or group of this template — this one is ignored")
        }
        "frameStyleUnknown" => {
            format!(r#"no callout style has the id "{value}"{} — the frame is drawn without a box"#, hint(w))
        }
        "frameAnchorUnknown" if value.contains(" → ") => {
            format!("the frames are anchored to each other in a loop ({value}) — this anchor reads as the area")
        }
        "frameAnchorUnknown" => {
            format!("the template has no frame, group or element \"{value}\"{} — the anchor reads as the area", hint(w))
        }
        "frameMinMax" => format!("{value} — the frame takes {used}"),
        "groupFrameUnknown" => format!(r#"the template has no frame "{value}"{} — the group skips it"#, hint(w)),
        "groupFrameTwice" => format!(
            "the frame \"{value}\" is already in a group — a frame belongs to one group, this listing is \
             skipped"
        ),
        "frameChainLoop" => format!("the frames continue into each other in a loop ({value}) — this link is dropped"),
        "overflowTargetUnknown" => {
            format!(r#""{value}" names no frame or template{} — the content does not continue there"#, hint(w))
        }
        "labelStyleUnknown" => {
            let id = if has(w, "resourceId") { s(w, "resourceId") } else { String::new() };
            format!(
                "an anchor of \"{id}\" names the label style \"{value}\", which labelStyles does not have{} — its \
                 labels take the default look",
                hint(w)
            )
        }
        _ => return None,
    };
    Some(format!("{path}: {rest}"))
}

/// A value that nothing can use, and what applies in its place.
fn unused(w: &Value, path: &str, value: &str, used: &str) -> String {
    if path.ends_with(".unit") && path.contains(".placement.size.") {
        return format!(r#"unknown unit "{value}" — {used} applies. Use px, pt, mm, cm, in, em or rem"#);
    }
    let reason = match value {
        "badText" => "has a value of the wrong kind",
        "badNumber" => "has no number that can be used",
        "badMeasure" => "is no measure of a binding",
        "missingId" => "needs an identifier that no other entry has",
        "unknownStyle" => "names no binding style",
        _ => "",
    };
    if path.starts_with("production") && !reason.is_empty() {
        return format!("{reason} — left out");
    }
    let applies = if used.is_empty() { String::new() } else { format!(" — {used} applies") };
    let what = if value.is_empty() { "this value".into() } else { format!("\"{value}\"") };
    format!("{what} cannot be used here{applies}{}", hint(w))
}

/// Two things asked of a PDF that no file can have together.
fn conflict(problem: &str, value: &str, used: &str) -> Option<String> {
    Some(match problem {
        "unknown" => format!("\"{value}\" names no conformance target — left out"),
        "twoPdfA" => format!("a file meets one PDF/A target — the first is kept and {value} is left out"),
        "twoPdfUa" => format!("a file meets one part of PDF/UA — {used} is kept"),
        "pdfA4WithUa1" => format!("{value} is PDF 2.0 and PDF/UA-1 is not — {used} is kept and {value} is left out"),
        "pdfA4WithPdfX" => {
            format!("{value} is PDF 2.0 and the PDF/X standard of the book is not — {value} is left out")
        }
        "pdfUa2WithEarlierPdfA" => format!("PDF/UA-2 needs PDF 2.0, which this PDF/A part is not — tagged as {used}"),
        "pdfUa2WithPdfX" => format!("PDF/UA-2 needs PDF 2.0, which PDF/X is not — tagged as {used}"),
        "untagged" => format!("{value} needs an accessible file — the file is tagged"),
        "attachNotAllowed" => format!("this PDF/A part takes no attachments — {value} not attached"),
        "mathmlWithoutUa2" => "only PDF/UA-2 has a place for MathML — the formulas keep their descriptions".into(),
        "mathmlFileWithPdfA4" => "PDF/A-4 takes no attachments — the MathML is written as structure elements".into(),
        _ => return None,
    })
}

/// Words of the book written in a design instead of the Markdown.
fn content(w: &Value) -> String {
    let n = if has(w, "count") { num(w, "count") } else { 1. };
    let (texts, hold) = if n == 1. { ("text", "holds") } else { ("texts", "hold") };
    let chars = if has(w, "chars") { s(w, "chars") } else { "0".into() };
    format!(
        "{}{}: {} design {texts} {hold} {chars} characters of content (\"{}\") — move the text into the \
         Markdown and keep only placeholders in the design",
        s(w, "path"),
        around(w, "ownerId", " (", ")"),
        js(n),
        s(w, "value")
    )
}

/// Whether JavaScript reads a text as a finite number.
fn numeric(text: &str) -> bool {
    let text = trim(text);
    let radix = |digits: &str, base| !digits.is_empty() && digits.chars().all(|c| c.is_digit(base));
    match text.get(..2) {
        Some("0x" | "0X") => radix(&text[2..], 16),
        Some("0o" | "0O") => radix(&text[2..], 8),
        Some("0b" | "0B") => radix(&text[2..], 2),
        _ => text.parse::<f64>().is_ok_and(f64::is_finite),
    }
}
