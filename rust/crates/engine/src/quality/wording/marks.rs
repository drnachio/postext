//! Findings about what the Markdown writes: names, directives, exercises,
//! notes, index marks, lists of resources and tables.
use super::{around, has, is, join, list, next, num, s, say, truthy};
use serde_json::Value;

/// The line of a finding about the source, or `None` for another kind.
pub(super) fn text(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    let inside = if has(w, "inResource") { format!(r#" in resource "{}""#, f("inResource")) } else { String::new() };
    Some(match w["kind"].as_str()? {
        "duplicateAnchor" => format!(r#"Duplicate anchor "{}" — references go to the first occurrence"#, f("anchorId")),
        "rotateIgnoredVertical" => {
            format!(r#"Resource "{}" stays upright in vertical text — rotation is ignored"#, f("resourceId"))
        }
        "videoWithoutPoster" => format!(r#"Video "{}" has no poster — print shows a placeholder"#, f("resourceId")),
        "videoWithoutUrl" => {
            format!(r#"Video "{}" needs an HTTP or HTTPS address for the printed link and QR code"#, f("resourceId"))
        }
        "videoUrlInvalid" => format!(
            r#"Video "{}" has an invalid provider address "{}" — the player is omitted"#,
            f("resourceId"),
            f("url")
        ),
        "unknownResourceId" => match w["usage"].as_str() {
            Some("embed") => {
                format!(r#"Unknown resource id "{}" in ::resource — nothing is embedded"#, f("resourceId"))
            }
            Some("cellImage") => format!(
                "Unknown resource id \"{}\" for a table cell image{inside} — the cell stays text-only",
                f("resourceId")
            ),
            _ => format!(
                "Unknown resource id \"{}\" in :ref{inside} — it prints \"?\" (or its text= label), with no number \
                 or link",
                f("resourceId")
            ),
        },
        "invalidFrontmatter" => {
            format!("The front matter cannot be read: {} — the document is set without its metadata", f("message"))
        }
        "unknownDirective" => format!(r#"Unknown directive ":::{}" — the line is set as text"#, f("name")),
        "unknownCitationKey" => format!(r#"No reference defines "@{}" — the citation prints without it"#, f("key")),
        "citationsUnavailable" => {
            "Citations need a citation engine (import \"postext-citeproc/register\") — they print as written".into()
        }
        "referencesUnreadable" => format!("A :::references block cannot be read: {}", f("message")),
        "malformedEmbed" => format!(
            "The embed line \"::{}\" is set as text — write ::resource{{id=\"…\"}} alone on its line, after a \
             blank line",
            f("name")
        ),
        "unknownParagraphStyle" => {
            format!(r#"Unknown paragraph style "{}" — the paragraphs are set as body text"#, f("style"))
        }
        "chapterStyleUnknown" if is(w, "source", "part") => format!(
            "The part names the chapter style \"{}\", which the book does not define — its chapters are set in \
             the book's settings",
            f("style")
        ),
        "chapterStyleUnknown" => format!(
            "The chapter names the chapter style \"{}\", which the book does not define — it is set in the \
             book's settings",
            f("style")
        ),
        "partStyleMidChapter" => part_style(w),
        "unknownCalloutType" if is(w, "attribute", "style") => format!(
            "A box names its style with type, not style: :::callout{{style=\"{0}\"}} takes the first callout \
             style; write type=\"{0}\"",
            f("type")
        ),
        "unknownCalloutType" => {
            format!(r#"Unknown callout type "{}" — the box takes the first callout style"#, f("type"))
        }
        "pageFenceLength" => {
            "A composed page needs four colons (::::page{template=\"…\"} … ::::) — this :::page is read as a \
             comic page"
                .into()
        }
        "columnsFlowUnknown" => format!(
            "Unknown flow \"{}\" for :::columns — the group fills its columns in turn (\"snake\"), or stream \
             by stream (\"parallel\") when it sets breaks",
            f("value")
        ),
        "paperAttributeInvalid" => format!(
            ":::paper {}=\"{}\" is not a value it reads — dropped, the pages keep the document's paper for it",
            f("key"),
            f("value")
        ),
        "unknownChipStyle" => {
            format!(r#"Unknown chip style "{}"{inside} — the chip takes the first chip style"#, f("style"))
        }
        "unknownCharacterStyle" => {
            format!("Unknown character style \"{}\"{inside} — the words are set as the text around them", f("style"))
        }
        "unknownMarkStyle" => {
            format!(r#"Unknown highlight style "{}"{inside} — the mark takes the first highlight style"#, f("style"))
        }
        "undefinedFootnote" => {
            format!("Footnote [^{0}] has no definition — write [^{0}]: text on a line of its own", f("id"))
        }
        "unusedFootnote" => format!("Footnote definition [^{}]: is never cited — it is not set", f("id")),
        "unknownHeadingStyle" => {
            format!(r#"Unknown heading style "{}" on an H{} — the level's own settings apply"#, f("style"), f("level"))
        }
        "unknownTableStyle" => format!(
            r#"Unknown table style "{}" on table "{}" — the document's table style applies"#,
            f("styleId"),
            f("resourceId")
        ),
        "fullwidthMarkup" => format!(
            r#"Markup typed in fullwidth characters "{}" is set as text — type {} instead"#,
            f("typed"),
            f("ascii")
        ),
        "attributeKeyInvalid" => format!(
            "The attribute key \"{}\" is not read — keys are written in ASCII letters, digits, _ and -",
            f("key")
        ),
        "tabInVerticalText" => {
            "A :tab in vertical text is set as a word space — tab stops are set in horizontal text only".into()
        }
        "raggedTableGrid" => grid(w),
        _ => return exercise(w).or_else(|| listed(w)),
    })
}

/// A part that sets a style after text of its chapter.
fn part_style(w: &Value) -> String {
    let style = s(w, "style");
    if !is(w, "source", "section") {
        format!(
            "The part with the chapter style \"{style}\" stands after text of its chapter — the style starts \
             with the next chapter; open a chapter with the fence to set it from there"
        )
    } else if style.is_empty() || !has(w, "style") {
        "The line ::section of postext 1.78 is no longer read — the chapter goes on in its own settings; \
         the line can go"
            .into()
    } else {
        format!(
            "The line ::section{{style=\"{style}\"}} of postext 1.78 is no longer read — the text after it \
             stays in the chapter, in the chapter's settings; make that text a chapter of its own inside \
             :::part{{style=\"{style}\"}}, or give that chapter chapterStyle: {style} in its front matter"
        )
    }
}

/// A table whose rows do not fill its grid.
fn grid(w: &Value) -> String {
    let (id, row, col) = (s(w, "resourceId"), next(w, "row"), next(w, "col"));
    let text = if is(w, "reason", "spanOverlap") {
        format!(
            "Table \"{id}\": the cell at row {row}, column {col} sits under a merged cell — keep covered cells \
             with hiddenBy (mergeCells) or the cells shift"
        )
    } else {
        format!(r#"Table "{id}": row {row} has no cell from column {col} on — the grid has a hole"#)
    };
    if num(w, "count") > 1. { format!("{text} ({} issues)", s(w, "count")) } else { text }
}

/// Exercises and their answers.
fn exercise(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    Some(match w["kind"].as_str()? {
        "exerciseUnknownType" => {
            format!(r#"Unknown exercise type "{}" — the exercise takes the kind its content tells"#, f("type"))
        }
        "exerciseUnknownStyle" => {
            format!(r#"Unknown exercise style "{}" — the exercise takes the first exercise style"#, f("style"))
        }
        "exerciseNoAnswer" => format!(
            "A {} exercise has no right answer to check — tick an option with [x], or write the answers as \
             [[…]]",
            f("exerciseKind")
        ),
        "exerciseUnreadItem" => format!(r#"An item the exercise cannot read is set as written: "{}""#, f("text")),
        "exerciseNested" => "An exercise inside another exercise is set as part of the outer one".into(),
        "exerciseWordUnplaced" => format!(
            "\"{}\" does not fit the grid and is left out — a crossword word needs a letter in common with \
             another",
            f("word")
        ),
        "solutionOutside" => "A :::solution or :::hint outside an exercise prints nothing".into(),
        "exerciseOverflow" => {
            let which = if truthy(w, "number") {
                format!("Exercise {}", f("number"))
            } else if has(w, "ordinal") {
                format!("The exercise #{}", next(w, "ordinal"))
            } else {
                "An exercise".into()
            };
            let part = if is(w, "part", "area") { "answer area" } else { "grid" };
            format!(
                "{which}{}: its {part} runs {} pt past the box that holds it — give it more room, fewer or shorter \
                 items, or a narrower part (`area`, a grid's cell size)",
                around(w, "exerciseKind", " (", ")"),
                f("overflowPt")
            )
        }
        _ => return None,
    })
}

/// Index marks, lists of resources and captions.
fn listed(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    Some(match w["kind"].as_str()? {
        "indexMarkInvalid" => {
            "An index mark names no term — write :index[word] or :index{term=\"…\"}; it indexes nothing".into()
        }
        "indexSeeUnknown" => format!(
            "The index{} has no entry \"{}\" for a see / see also reference — the reference still prints",
            around(w, "index", r#" ""#, r#"""#),
            f("target")
        ),
        "indexRangeUnclosed" => format!(
            r#"The index range of "{}" has no range="{}" mark — it prints a single page"#,
            f("term"),
            f("missing")
        ),
        "indexReadingMissing" => format!(
            "The index entry \"{}\" has a kanji and no reading — add yomi=\"…\" in kana to its mark; it files \
             after the kana entries",
            f("term")
        ),
        "listCaptionMissing" => format!(
            "The {} \"{}\" in a list of resources has no caption — its row prints the number and the page \
             alone; give it a caption or a listCaption",
            f("typeId"),
            f("resourceId")
        ),
        "listCaptionLonger" => format!(
            "The short caption of the {} \"{}\" is longer than its caption — the list prints the short one; \
             shorten it or drop it",
            f("typeId"),
            f("resourceId")
        ),
        "emptyCaption" => format!(
            "The resource \"{}\" has no caption, so its caption line prints \"{}\" alone — write its caption, \
             or leave it as a numbered label if that is meant",
            f("resourceId"),
            f("label")
        ),
        "figureWordsShared" => {
            let words = join(list(w, "words"), " and ", |v| if v == "alt" { "alt text".into() } else { say(v) });
            format!(
                "Figure of \"{}\" gives its {words} to a resource an earlier figure of this chapter already worded \
                 — the pages show the first figure's words and drop these; give this figure a resource of its own \
                 (a second entry for the same file) to keep both",
                f("resourceId")
            )
        }
        _ => return None,
    })
}
