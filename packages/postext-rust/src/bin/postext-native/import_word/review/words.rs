//! The changes of a returned Word file in the words of the 1.x command.
use crate::terminal::count;
use postext::engine::publication::word::{LeftAlone, RecoveryNote};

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

/// The passages that a changed book leaves out of the comparison.
fn left_alone(left: &LeftAlone) -> String {
    let mut out = vec![];
    if left.unplaced > 0 {
        out.push(format!("{} of the book not found in the file", count(left.unplaced, "passage")));
    }
    if left.foreign > 0 {
        out.push(format!("{} of the file no longer in the book", count(left.foreign, "passage")));
    }
    if out.is_empty() { String::new() } else { format!("; left alone: {}", out.join(", ")) }
}

/// What an import says of the file as a whole, and whether it warns.
pub(super) fn note(note: &RecoveryNote, file: &str) -> (bool, String) {
    match note {
        RecoveryNote::MapRebuilt => (
            false,
            format!(
                "{file} came back without its export map (Google Docs leaves it out): the map was written again from the book"
            ),
        ),
        RecoveryNote::BookUnverified => (
            false,
            format!(
                "{file} does not say what the book was like when it was exported: if the book changed since, those changes may show below as edits that undo them"
            ),
        ),
        RecoveryNote::WriterChanged { left } => (
            true,
            format!(
                "{file} was written by another version of postext: its text was matched with the book's passage by passage{}",
                left.as_ref().map(left_alone).unwrap_or_default()
            ),
        ),
        RecoveryNote::BookChanged { chapters, unverified, left } => {
            let what = if *unverified {
                format!("the book, or the version of postext that writes it, changed since {file} was exported")
            } else if chapters.is_empty() {
                format!("the book's settings or resources changed since {file} was exported")
            } else {
                format!("the book changed since {file} was exported ({})", chapters.join(", "))
            };
            (
                true,
                format!(
                    "{what}, and the file carries no copy of the text it was exported with: it was compared with the book as it is now, so a change made in the book since then may show below as an edit that undoes it{}",
                    left_alone(left)
                ),
            )
        }
        RecoveryNote::ChaptersMissing { count: n } => {
            let (verb, whose) = if *n == 1 { ("is", "its") } else { ("are", "their") };
            (
                true,
                format!(
                    "{} of {file} {verb} no longer in the book: {whose} edits were not applied",
                    count(*n, "chapter")
                ),
            )
        }
        other => (true, other.code().to_owned()),
    }
}
