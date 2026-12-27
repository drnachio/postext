//! The columns of a page as an editor has them. It pours the text into
//! every column that a section has, so one that holds only figures is room
//! in the margin.
use super::twips;
use crate::PageStyle;

/// The page with the side column of its figures in the margin. The share of
/// that column is kept, now of the width that is left.
pub(super) fn poured(page: &PageStyle, rtl: bool) -> PageStyle {
    let mut out = page.clone();
    if !page.has_float_side() {
        return out;
    }
    // The page that has its margins as they are written.
    let index = usize::from(page.mirror && page.recto(0) == page.right_binding);
    let area = page.content_area(index);
    if let [main, side, ..] = page.slots(index, rtl)[..] {
        let m = &mut out.margins;
        m.left += main.x - area.x;
        m.right += area.right() - main.right();
        m.top += main.y - area.y;
        m.bottom += area.bottom() - main.bottom();
        out.side = Some(page.writing.measure(side) / page.writing.measure(main).max(1.));
        out.columns = 1;
    }
    out
}

/// The columns that text runs in, when there are several.
pub(super) fn columns(page: &PageStyle) -> Option<String> {
    let gap = twips(page.gutter, page.dpi);
    match page.columns {
        0 | 1 => None,
        n if page.side.is_none() => Some(format!(r#"<w:cols w:num="{n}" w:space="{gap}"/>"#)),
        _ => {
            let slots = page.slots(0, false);
            let [mut a, mut b] = [0, 1].map(|i| twips(page.writing.measure(slots[i]), page.dpi));
            if page.side_left {
                std::mem::swap(&mut a, &mut b);
            }
            Some(format!(
                r#"<w:cols w:num="2" w:equalWidth="0" w:space="{gap}"><w:col w:w="{a}" w:space="{gap}"/><w:col w:w="{b}"/></w:cols>"#
            ))
        }
    }
}

/// The columns that a figure as wide as all of them crosses.
pub(super) fn crossed(page: &PageStyle) -> usize {
    if page.side.is_some() { 1 } else { page.columns }
}

/// The width of the column that the text of a page runs in.
pub(super) fn measure(page: &PageStyle) -> f64 {
    page.frames(0, false).first().map_or(1., |r| page.writing.measure(*r)).max(1.)
}
