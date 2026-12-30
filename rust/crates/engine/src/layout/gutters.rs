//! The lines between the columns of a page.
use crate::{Color, Rect, style::dim, vdt::Page};

/// The line between the columns of a page: whether it is painted, its width and
/// its colour. A styled section can have a line of its own.
pub(crate) fn column_rule(styles: &crate::Styles, section: Option<&crate::HeadingSection>) -> (bool, f64, Color) {
    let own = section.map(|s| &styles.settings["headingStyles"][s.index]["layout"]["columnRule"]);
    let book = &styles.settings["layout"]["columnRule"];
    let field = |key: &str| own.map(|o| &o[key]).filter(|v| !v.is_null()).unwrap_or(&book[key]);
    let width = dim(field("lineWidth"), styles.page.dpi, styles.body.text.size, 1.0);
    (field("enabled") == true, width, Color::read(field("color"), Color::BLACK))
}

/// Where a gutter can start, and whether the column has text below
/// its opener. The exchange tree also needs the foot of the head float.
pub(crate) struct Head {
    top: f64,
    empty: bool,
    pub float_foot: Option<f64>,
}

pub(crate) fn head(page: &Page, c: &crate::vdt::Column, axes: crate::Transform) -> Head {
    let opener = |i: usize| page.heading_bands.iter().any(|b| b.opener && b.fragment == i);
    let own = || c.fragments.iter().filter_map(|&i| Some((i, page.fragments.get(i)?)));
    let mut text = own().filter(|(_, f)| f.parent.is_none() && !f.floating).peekable();
    let mut top = axes.bounds(c.flow_bounds).y;
    let mut float_foot = None;
    let mut opened = false;
    while let Some((i, f)) = text.next_if(|(i, f)| f.hidden || opener(*i)) {
        opened |= opener(i);
        top = top.max(axes.bounds(f.bounds).bottom());
    }
    let first = text.next().map(|(_, f)| axes.bounds(f.bounds).y);
    if opened {
        let heads = own().filter(|(_, f)| f.floating && f.parent.is_none()).map(|(_, f)| axes.bounds(f.bounds));
        let foot = heads.filter(|r| r.y >= top - 1. && first.is_none_or(|y| r.bottom() <= y + 0.5));
        if let Some(foot) = foot.map(|r| r.bottom()).reduce(f64::max) {
            top = first.unwrap_or(foot);
            float_foot = Some(top);
        }
    }
    Head { top, empty: first.is_none(), float_foot }
}

/// The lines between the columns of a page. One runs for each gutter of a
/// band, beside the taller of its two columns and the notes at its foot. It
/// starts under the opener of the page and under a figure at the head of the
/// column. Blocks across the page end the band, so no line crosses them.
pub(super) fn gutters(page: &Page, style: &crate::PageStyle, thickness: f64) -> Vec<Rect> {
    if page.composed.is_some() {
        return vec![];
    }
    let axes = page.flow_axes(style);
    let Some(back) = axes.inverse() else { return vec![] };
    struct Lane {
        area: Rect,
        top: f64,
        foot: f64,
        band: usize,
        /// Holds nothing that the line can stand beside.
        void: bool,
    }
    let mut lanes: Vec<Lane> = (page.columns.iter())
        .filter(|c| !c.spanning)
        .map(|c| {
            let area = axes.bounds(c.flow_bounds);
            let Head { top, empty, .. } = head(page, c, axes);
            let notes = page.note_areas.iter().filter(|a| a.column == c.index).map(|a| axes.bounds(a.bounds).bottom());
            let foot = notes.fold(area.bottom(), f64::max);
            Lane { area, top, foot, band: c.band, void: empty && !c.reserved_for_floats }
        })
        .collect();
    let text = lanes.iter().any(|l| !l.void);
    lanes.sort_by(|a, b| a.band.cmp(&b.band).then(a.area.x.total_cmp(&b.area.x)));
    let tall = |l: &&Lane| l.area.height > 0.5;
    let line = |pair: &[Lane]| {
        let [a, b] = pair else { return None };
        if a.band != b.band || text && a.void && b.void {
            return None;
        }
        let top = [a, b].into_iter().filter(tall).map(|l| l.top).reduce(f64::min)?;
        let foot = [a, b].into_iter().filter(tall).map(|l| l.foot).reduce(f64::max)?;
        let x = (a.area.right() + b.area.x - thickness) / 2.;
        (foot > top).then(|| back.bounds(Rect::new(x, top, thickness, foot - top)))
    };
    lanes.windows(2).filter_map(line).collect()
}
