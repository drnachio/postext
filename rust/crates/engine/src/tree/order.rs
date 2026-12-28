//! The order of the findings: chapter by chapter, first those of the text as
//! it is written, then those of the finished pages by what they look at.
use super::notices::CHAPTER;
use crate::{Snapshot, tree::value::Value};

/// The findings of the pages, in groups. All the others are of the text.
const GROUPS: &[&[&str]] = &[
    &["cjkLooseLine"],
    &["raggedLine"],
    &["stack", "citationBreak", "operatorBreak", "wordTie"],
    &["hyphenLadder", "lastWordDivided"],
    &["unbreakableWordOverflow", "numberOverflow", "wordDividedByCharacter", "wordDividedBySyllable"],
    &["joiningScriptLetterSpacing"],
    &["dropCap"],
    &["lineNumberOverlap"],
    &["codeOverflow"],
    &["exerciseOverflow"],
    &["floatShrunk", "floatCropped"],
    &["pictureBelowPrintSize"],
    &["emptyCaption"],
    &["floatPinMissed"],
    &["diagram"],
    &["math"],
    &["textWrap"],
    &["columnsTooNarrow"],
    &["resourceMoved"],
    &["shortListSplit"],
    &["openerFloat"],
    &["tocGroupSplit"],
    &["headingClaimsColumn"],
    FRAMES,
    &["afterText"],
    &["unplaced"],
    &["hereNotEmbedded"],
    &["paragraphCitedInNote"],
    &["glossaryMarginUnplaced"],
    &["designTextTruncated"],
    &["imageSliceClamped"],
    &["hyphenationFallback"],
    &["labelAnchorUnknown", "anchorUnlabelled", "labelOverflow", "labelOverlap"],
    &["folioMissing"],
    &["decorationOverlap", "decorationPairOverlap"],
    &["comicPanelLetterbox", "comicBalloonOverflow", "comicPanelFrame"],
    &["cjkMarksExceedLeading", "rubyExceedsLeading", "kuntenExceedsLeading"],
    &["arabicMarksExceedLeading"],
    &["fontFallback"],
    &["glyphFallback"],
    &["glyphFallbackAt"],
    &["duplicatePageId"],
    &["duplicatePageLabel", "pageLabelOutOfSequence"],
];

/// Those of the frames go page by page.
const FRAMES: &[&str] =
    &["frameOverflow", "continueTargetMissing", "frameContinuationLimit", "frameCovered", "frameOutsideArea"];

/// Those of loose lines go page by page, in the order of the text.
const LINES: [&[&str]; 2] = [&["cjkLooseLine"], &["raggedLine"]];

/// Put the findings in their order. Those of a group keep the one they have.
pub(super) fn sort(book: &Snapshot, found: &mut [Value]) {
    let number = |item: &Value, key: &str| item[key].as_f64().map(|n| n as usize);
    let chapter = |item: &Value| {
        number(item, CHAPTER).or_else(|| {
            let page = book.page(number(item, "pageIndex")?)?;
            Some(page.fragments.iter().find(|f| f.generated.is_none())?.block.chapter)
        })
    };
    // What the whole book has is told with its last chapter.
    let last = book.document().chapters().count().saturating_sub(1);
    found.sort_by_cached_key(|item| {
        let kind = item["kind"].as_str();
        let group = GROUPS.iter().position(|g| kind.is_some_and(|kind| g.contains(&kind)));
        // MathML that is not read is so in the text, and the box that a panel
        // names is in its script.
        let group = group.filter(|_| match kind {
            Some("math") => {
                !matches!(item["problem"].as_str(), Some("mathmlInvalid" | "mathmlContentOnly" | "mathmlElement"))
            }
            Some("comicPanelFrame") => item["reason"] != "unknownBox",
            _ => true,
        });
        let place = match group {
            None => (number(item, "sourceStart"), None),
            Some(n) if GROUPS[n] == FRAMES => {
                (number(item, "pageIndex"), FRAMES.iter().position(|name| kind == Some(name)))
            }
            // A box at the foot comes where the text has it, not after the text.
            Some(n) if LINES.contains(&GROUPS[n]) => (number(item, "pageIndex"), number(item, "sourceStart")),
            Some(_) => (None, None),
        };
        (chapter(item).unwrap_or(last), group, place)
    });
}
