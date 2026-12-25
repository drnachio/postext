//! Findings about where boxes, pictures, headings and running texts land on
//! the page, and the files they draw.
use super::{has, is, js, num, owner, percent, round, s, truthy, whole};
use serde_json::Value;

/// How many pages after its citation a figure may be pinned.
const MAX_PIN_PAGES: u32 = 3;

/// The line of a finding about the page, or `None` for another kind.
pub(super) fn text(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    Some(match w["kind"].as_str()? {
        "calloutOverflow" => format!("A box fits no column and overflows its column by {}px", whole(w, "overflowPx")),
        "headingClaimsColumn" if has(w, "element") => format!(
            "The design of an H{} reserves its whole column: the element \"{}\" reaches the foot of it, so the \
             text after the heading starts in the next column — set reserve: false on the element if it is \
             decoration, or span: 'page' on the level if the page is meant to be the heading's",
            f("level"),
            f("element")
        ),
        "headingClaimsColumn" => format!(
            "The design of an H{} reserves its whole column: its minHeight is as tall as the column, so the \
             text after the heading starts in the next column — lower minHeight, or set span: 'page' on the \
             level if the page is meant to be the heading's",
            f("level")
        ),
        "headingDesignCut" => format!(
            "The design of an H{} runs {}px past the foot of its {} — that part is cut off",
            f("level"),
            whole(w, "overflowPx"),
            f("where")
        ),
        "missingImage" => format!(r#"No image for file "{}"{} — painted as a placeholder"#, f("fileId"), owner(w)),
        "svgFontsTooLarge" => {
            let size = |key| js(round(num(w, key) / 1024.));
            format!(
                "The fonts of the SVG \"{}\"{} come to {} KB, over the {} KB cap — none was embedded",
                f("fileId"),
                owner(w),
                size("bytes"),
                size("maxBytes")
            )
        }
        "designTextTruncated" if is(w, "mode", "clip") => format!(
            r#"The {} text "{}" (element "{}") is wider than its box and clipped"#,
            f("slot"),
            f("text"),
            f("elementId")
        ),
        "designTextTruncated" => format!(
            "The {} text \"{}\" (element \"{}\") does not fit its width and ends in an ellipsis — set \
             overflow: 'wrap' to break it onto more lines, or give it more room",
            f("slot"),
            f("text"),
            f("elementId")
        ),
        "folioMissing" => {
            let what = match w["slot"].as_str() {
                _ if truthy(w, "folio") => "folio",
                Some("header") => "running head",
                Some("footer") => "running foot",
                _ => "running text",
            };
            format!(
                "This page of the template \"{}\" draws no {what} \"{}\" ({}), which {} of the other {} {} pages \
                 of the template draw — check what the element reads on this page (an {{attr.x}} the page fence \
                 leaves unset, a name empty here), or switch it off on purpose with when / unless on the element \
                 and an attribute on the page fence",
                f("template"),
                f("elementId"),
                f("slot"),
                f("drawnOn"),
                f("siblings"),
                f("side")
            )
        }
        "tocGroupSplit" => format!(
            "The contents block \"{}\" is cut between {} columns — it is taller than a full column, or its \
             column is too short to hold it; list fewer levels (:::toc{{levels=\"1\"}}), head the blocks with \
             a lower level (toc.groups.head) or make the rows smaller",
            f("title"),
            f("columns")
        ),
        "shortListSplit" => format!(
            "A list of {} {} is cut between two columns — bodyText.shortListSplit: \"avoid\" sets a short list \
             whole when a column can hold it",
            f("items"),
            if num(w, "items") == 1. { "item" } else { "items" }
        ),
        _ => return resource(w),
    })
}

/// The resource a finding is about, or another name for it.
fn named(w: &Value, other: &str) -> String {
    if has(w, "resourceId") { format!(r#"The resource "{}""#, s(w, "resourceId")) } else { other.into() }
}

/// Figures, tables and boxes placed away from their line, or on no page.
fn resource(w: &Value) -> Option<String> {
    let id = s(w, "resourceId");
    Some(match w["kind"].as_str()? {
        "afterText" => format!(
            "{} stands in the side column of a page with no text — the text ended before the side column had \
             room for it; fence it earlier or make it shorter",
            named(w, "A side box")
        ),
        "unplaced" => format!("{} found no slot before the layout ended — it is on no page", named(w, "A box")),
        "hereNotEmbedded" => format!(
            "The resource \"{id}\" is placed \"here\" and cited with :ref, but no ::resource line embeds it — \
             it is on no page; embed it where it belongs or give it a floating position (top, bottom or auto)"
        ),
        "paragraphCitedInNote" => format!(
            "The resource \"{id}\" is placed after the paragraph that cites it, but only a note cites it: a \
             note has no paragraph in the running text to follow, so it is on no page; cite it in the text \
             too, embed it with ::resource or give it a floating position"
        ),
        "openerFloat" => format!(
            "{} is set on an opener page — layout.openerFloats: \"avoid\" moves it to the first slot after \
             that page",
            named(w, "A floated box")
        ),
        "textWrap" => wrap(w),
        "pictureBelowPrintSize" => format!(
            "The picture \"{id}\" is set at {} % of its print size: its column is {} px wide, the picture {} \
             px at its resolution, the text block {} px. A picture in the flow is never wider than its column, \
             and the default page has two. Span the page (placement.span: 'page'), set the page in one column \
             (layout.layoutType: 'single'), or give the picture a higher resolution if this size is the one \
             you want",
            percent(w, "scale"),
            s(w, "widthPx"),
            s(w, "printWidthPx"),
            s(w, "pageWidthPx")
        ),
        "resourceMoved" => format!(
            "The resource \"{id}\" set in the text is too tall for the room left in its column and moved on to \
             the next, leaving {} mm of the column empty — make it smaller, move its ::resource line, or float \
             it (placement.position: 'auto')",
            s(w, "emptyMm")
        ),
        "floatShrunk" if has(w, "overflowPx") => format!(
            "The picture \"{id}\" is set at its smallest scale, {} % of its size, and still runs {} px past \
             the foot of the page's text block",
            percent(w, "scale"),
            s(w, "overflowPx")
        ),
        "floatShrunk" => format!(
            r#"The picture "{id}" is set at {} % of its size to fit the room left on its page"#,
            percent(w, "scale")
        ),
        "floatPinMissed" => match w["reason"].as_str() {
            Some("tooFar") => format!(
                "The pin of resource \"{id}\" names a page more than {MAX_PIN_PAGES} pages after the one citing \
                 it: it is placed as usual"
            ),
            Some("column") => {
                format!("The pin of resource \"{id}\" names a column its page does not have: another column took it")
            }
            Some("unsupported") => format!(
                "Resource \"{id}\" has a pin, but only a figure or table floated to a column or across the page \
                 can have one: the pin is ignored"
            ),
            _ => format!("Resource \"{id}\" does not fit the slot it was set in by hand: it is placed as usual"),
        },
        "floatCropped" => {
            let why = if is(w, "reason", "row") {
                "toward the height of the figure beside it at the foot (layout.footFloatRow)"
            } else {
                "to stay on the page that cites it (layout.pullFloatsToCitation)"
            };
            format!(
                r#"The picture "{id}" is cropped within its safe area, {} % of its height, {why}"#,
                percent(w, "share")
            )
        }
        _ => return None,
    })
}

/// A figure or box whose text wrap is not set as asked.
fn wrap(w: &Value) -> String {
    let kind = if has(w, "box") { s(w, "box") } else { "callout".into() };
    let what = named(w, &format!(r#"A "{kind}" box"#));
    let why = match w["reason"].as_str() {
        Some("moved") => {
            "wraps text round it but is too tall for the room left in its column — it moved on to the next \
             column with its anchor"
        }
        Some("tooNarrow") => {
            "would leave the text beside it narrower than layout.wrap.minTextWidth — it takes its band whole, \
             with no text beside it"
        }
        Some("verticalText") => {
            "asks for text wrap, which is set in horizontal text only — in vertical text it takes its band \
             whole"
        }
        Some("noContour") => {
            "wraps text round its contour, but its shape is not known (no contour.points, no transparency, or \
             an alpha channel the host did not trace) — the text runs round its box"
        }
        _ => "is shorter than layout.wrap.minLinesBeside lines — it takes its band whole, with no text beside it",
    };
    format!("{what} {why}")
}
