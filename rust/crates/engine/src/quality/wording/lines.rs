//! Findings about the lines of text: faces and glyphs, division of words,
//! line edges, drop caps, and marks that need more leading.
use super::{has, is, join, js, list, next, num, owner, quoted, round, s, say, trim, truthy, whole};
use serde_json::Value;

/// The line of a finding about set lines, or `None` for another kind.
pub(super) fn text(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    Some(match w["kind"].as_str()? {
        "lineNumberOverlap" => format!("Line number {} overlaps a floating object", f("number")),
        "cjkLooseLine" => format!(
            "The justified line \"{}\" needs more space between its characters than the cap allows — it is set \
             short of the measure",
            f("text")
        ),
        "hyphenationFallback" => format!(
            "No hyphenation patterns ship for \"{}\" — its text is hyphenated with the {} ones; switch \
             hyphenation off to keep its words whole",
            f("locale"),
            f("used")
        ),
        "raggedLine" => format!(
            "The justified line \"{}\" would need its word spaces at {}× their width: it is set ragged",
            trim(&f("text")),
            js(round(num(w, "ratio") * 10.) / 10.)
        ),
        "unbreakableWordOverflow" => format!(
            "The line \"{}\" holds an Arabic-script word wider than the line — such a word is never divided, \
             so it runs past the measure",
            f("text")
        ),
        "numberOverflow" => format!(
            "{}The number \"{}\" is wider than its line — a number is never divided as a word, so it runs past \
             the measure: widen the column, set the text smaller, or group its digits with no-break spaces",
            snippet(w),
            f("text")
        ),
        "wordDividedByCharacter" => format!(
            "The line \"{}\" ends in a word wider than the whole line, cut between two of its letters with no \
             hyphen to fit — give the text more room or a smaller size",
            f("text")
        ),
        "wordDividedBySyllable" => {
            format!("The line \"{}\" ends in a word wider than the whole line, divided at a syllable to fit", f("text"))
        }
        "joiningScriptLetterSpacing" => format!(
            "\"{}\": its style sets letter-spacing, which Arabic-script words do not take (it breaks their \
             joins) — they are set without it",
            f("text")
        ),
        "dropCap" => format!(r#""{}": {}"#, f("text"), drop_cap(w)),
        _ => return face(w).or_else(|| edge(w)).or_else(|| leading(w)),
    })
}

/// Why a paragraph has no drop cap, or one that does not fit.
fn drop_cap(w: &Value) -> String {
    match w["reason"].as_str() {
        Some("shortParagraph") => {
            let lines = if has(w, "lines") { num(w, "lines") } else { 1. };
            let set = match w["handling"].as_str() {
                Some("shrink") => {
                    format!("the initial spans its {} line{}", js(lines), if lines == 1. { "" } else { "s" })
                }
                Some("skip") => "it is set without one".into(),
                _ => "the room under the initial is kept".into(),
            };
            return format!("the paragraph has fewer lines than its drop cap sinks — {set}");
        }
        Some("split") => {
            "the paragraph breaks before the last line of its drop cap — alone in a column too short for the \
             initial"
        }
        Some("joiningScript") => "its first letter joins the next — the drop cap is not set",
        Some("verticalText") => "drop caps are set in horizontal text only — the paragraph is set without one",
        Some("inBox") => {
            "a paragraph inside a box takes no drop cap — it is set without one; set the paragraphs outside \
             the :::callout, or in a frame of a composed page"
        }
        _ => "the paragraph opens with no letter to set as a drop cap — it is set without one",
    }
    .into()
}

/// The face a finding is about: `"Lora" 700 italic`.
fn face_name(w: &Value) -> String {
    format!(r#""{}" {}{}"#, s(w, "family"), s(w, "weight"), if is(w, "style", "italic") { " italic" } else { "" })
}

/// Faces and glyphs the text asks for and does not have.
fn face(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    Some(match w["kind"].as_str()? {
        "fontFallback" if is(w, "reason", "missing") => format!(
            "The face {} was not loaded when the document was laid out — its text was measured with a fallback \
             face; load it first (prepareFonts, buildDocumentWithFonts)",
            face_name(w)
        ),
        "fontFallback" => format!(
            "The face {} has no file of its own — the browser draws it from another weight or slant of the \
             family; load that face or set a weight the family has",
            face_name(w)
        ),
        "glyphFallback" => {
            let characters = list(w, "characters");
            let (count, shown) = (num(w, "count"), characters.iter().fold(0., |n, _| n + 1.));
            let more = if count > shown { format!(" and {} more", js(count - shown)) } else { String::new() };
            let by = if !truthy(w, "supplier") {
                "a face the system picks".into()
            } else if generic(&f("supplier")) {
                format!("the face of {}", f("supplier"))
            } else {
                format!("the face of {}", quoted(&w["supplier"]))
            };
            let what = if count == 1. { "1 character".into() } else { format!("{} characters", f("count")) };
            format!(
                "The face {} has no glyph for {what} ({}{more}); {by} draws them instead — choose a family that \
                 covers them or name one after it",
                face_name(w),
                join(characters, " ", say)
            )
        }
        "glyphFallbackAt" => {
            let lead = format!(
                "This paragraph sets {}, which the face {} has no glyph for",
                join(list(w, "characters"), " ", say),
                face_name(w)
            );
            if truthy(w, "supplier") {
                format!(r#"{lead}; "{}" draws them"#, f("supplier"))
            } else {
                format!(
                    "{lead} and no family of its list has — the PDF prints them as empty boxes; name a symbolFont that \
                     covers them"
                )
            }
        }
        "svgFontUnavailable" => format!(
            "The SVG \"{}\"{} sets text in {}, which has no face to embed — the image sets it in a fallback \
             face",
            f("fileId"),
            owner(w),
            face_name(w)
        ),
        _ => return None,
    })
}

/// Whether a family is one of the generic names of CSS.
fn generic(family: &str) -> bool {
    let name = trim(family).to_lowercase();
    matches!(
        name.as_str(),
        "serif"
            | "sans-serif"
            | "monospace"
            | "cursive"
            | "fantasy"
            | "system-ui"
            | "ui-serif"
            | "ui-sans-serif"
            | "ui-monospace"
            | "ui-rounded"
            | "emoji"
            | "math"
            | "fangsong"
            | "-apple-system"
    )
}

/// Where a fault lies when it is in the caption, a note or a cell of a
/// resource: `In the caption of "fig": `.
fn snippet(w: &Value) -> String {
    if !has(w, "resourceId") || !has(w, "part") {
        return String::new();
    }
    let part = if is(w, "part", "cell") {
        let at = |key| if has(&w["cell"], key) { next(&w["cell"], key) } else { "1".into() };
        format!("cell {}, {} of the table", at("row"), at("col"))
    } else {
        format!("the {} of", s(w, "part"))
    };
    format!(r#"In {part} "{}": "#, s(w, "resourceId"))
}

/// Line edges the composition rules avoid.
fn edge(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    let end = is(w, "edge", "end");
    Some(match w["kind"].as_str()? {
        "hyphenLadder" => format!(
            "{} lines in a row end on a hyphen, more than {} — with bodyText.hyphenation.ladders: \"avoid\" \
             the line breaker sets the paragraph otherwise where the word spacing allows",
            f("lines"),
            f("max")
        ),
        "lastWordDivided" => format!(
            "The last word of a paragraph is divided (\"{}\") — with bodyText.hyphenation.lastWord: \"avoid\" \
             the line breaker keeps it whole where the word spacing allows",
            f("word")
        ),
        "stack" => format!(
            "{}Two lines in a row {} on \"{}\", a stack. With bodyText.stacks: \"avoid\" the line breaker sets \
             the paragraph otherwise where the word spacing allows",
            snippet(w),
            if end { "end" } else { "start" },
            f("text")
        ),
        "citationBreak" => format!(
            "{}A line starts with the citation \"{}\" — with bodyText.citationBreaks: \"avoid\" the line \
             breaker keeps it with the word before it where the word spacing allows",
            snippet(w),
            f("text")
        ),
        "operatorBreak" => format!(
            "{}A line {} \"{}\", set between spaces — with bodyText.operatorBreaks: \"avoid\" the line breaker \
             keeps it with its terms where the word spacing allows",
            snippet(w),
            if end { "ends on" } else { "starts with" },
            f("text")
        ),
        "wordTie" => format!(
            "{}A line breaks between \"{}\", words the language keeps together — with bodyText.wordTies: \
             \"avoid\" the line breaker keeps them in one line where the word spacing allows",
            snippet(w),
            f("text")
        ),
        "columnsTooNarrow" => format!(
            "The {} columns of a :::columns group are {} px wide, narrower than six ems of their text — few \
             words fit a line; set fewer columns or a smaller gap",
            f("columns"),
            whole(w, "widthPx")
        ),
        _ => return None,
    })
}

/// Marks that reach the next line.
fn leading(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    Some(match w["kind"].as_str()? {
        "cjkMarksExceedLeading" => format!(
            "The paragraph \"{}\" has emphasis dots or name and title lines in a line gap of {} em — they need \
             {} em; set it with more leading",
            f("text"),
            f("gapEm"),
            f("neededEm")
        ),
        "rubyExceedsLeading" => format!(
            "The paragraph \"{}\" has ruby readings {} em high in a line gap of {} em — they touch the next \
             line; set it with more leading",
            f("text"),
            f("neededEm"),
            f("gapEm")
        ),
        "kuntenExceedsLeading" => format!(
            "The kanbun \"{}\" has reading marks {} em out of its lines in a line gap of {} em — they touch \
             the next line; set it with more leading",
            f("text"),
            f("neededEm"),
            f("gapEm")
        ),
        "arabicMarksExceedLeading" => format!(
            "The vowel marks of \"{}\" meet the next line: the two lines' ink takes {} em, and their baselines \
             are {} em apart; set the paragraph with more leading",
            f("text"),
            f("neededEm"),
            f("lineHeightEm")
        ),
        _ => return None,
    })
}
