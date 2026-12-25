//! The changes of a returned Word file in the words of the 1.x command.

/// Why a change was not applied.
pub(super) fn reason(code: &str) -> &str {
    match code {
        "generated" => "generated text (numbers, labels) is written by postext",
        "bookmarks-lost" => "the file lost the bookmarks that place its text",
        "resource-removed" => {
            "a figure or table deleted in Word stays in the book (delete its reference in the Markdown)"
        }
        "changed-since-export" => "the text was changed in the book since the export",
        "target-missing" => "the book no longer has this chapter or resource",
        "no-snapshot" => "the file carries no copy of the exported text to merge against",
        "overlap" => "overlaps another edit",
        "format-crosses-markup" => "the formatting crosses Markdown markup",
        "format-partial" => "the formatting covers only part of a marked span",
        "moved" => "a paragraph moved in Word stays where it is in the book (move it in the Markdown)",
        "table-row" => {
            "a row or a line added to a table in Word does not come into the book (add it to the table in the book)"
        }
        "bookmark-unpaired" => {
            "its bookmark is gone and none of the text that stands around its place could be told to be its own: read as deleted, and that text as added"
        }
        "bookmark-placed" => {
            "its bookmark is gone: read from the text most like it among the text that stands in its place, the rest as added"
        }
        "citation" => {
            "citation text is written from the bibliography (change the reference, or the citation, in the book)"
        }
        other => other,
    }
}

/// One line of at most 60 characters.
pub(super) fn clip(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > 60 { format!("{}…", flat.chars().take(57).collect::<String>()) } else { flat }
}

pub(super) fn change(before: &str, after: &str) -> String {
    match (clip(before).as_str(), clip(after).as_str()) {
        ("", "") => match (before.contains('\n'), after.contains('\n')) {
            (false, true) => "paragraph break added",
            (true, false) => "paragraphs joined",
            _ if before.len() > after.len() => "white space removed",
            _ => "white space added",
        }
        .into(),
        ("", after) => format!("+ \"{after}\""),
        (before, "") => format!("- \"{before}\""),
        (before, after) => format!("\"{before}\" → \"{after}\""),
    }
}
