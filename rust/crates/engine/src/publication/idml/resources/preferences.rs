use super::{Direction, Edges, Element, Grid, Margins, Preferences, Properties};
use indexmap::IndexMap;

fn direction(el: &Element) -> Direction {
    if el.attr("ColumnDirection") == Some("Vertical") { Direction::Vertical } else { Direction::Horizontal }
}

impl Margins {
    pub(in super::super) fn read(el: Option<&Element>) -> Self {
        let val = |k| el.and_then(|e| e.number(k)).unwrap_or(0.0);
        Self {
            top: val("Top"),
            bottom: val("Bottom"),
            left: val("Left"),
            right: val("Right"),
            column_count: val("ColumnCount").round().max(1.0) as usize,
            column_gutter: val("ColumnGutter"),
            columns_positions: el.and_then(|e| e.numbers("ColumnsPositions")).unwrap_or_default(),
            column_direction: el.map(direction).unwrap_or_default(),
        }
    }
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            page_width: 612.,
            page_height: 792.,
            facing_pages: false,
            right_to_left: false,
            bleed: Edges::default(),
            slug: Edges::default(),
            start_page_number: 1.,
            column_direction: Direction::Horizontal,
            baseline_grid: Grid {
                start: 0.,
                division: 12.,
                relative_to: "TopOfPageOfBaselineGridRelativeOption".into(),
                shown: false,
            },
            intent: None,
            margins: None,
            all: None,
        }
    }
}
impl Preferences {
    pub(super) fn read(root: Element) -> Self {
        let mut p = Self::default();
        if let Some(d) = root.child("DocumentPreference") {
            let v = |name| d.number(name).unwrap_or(0.0);
            p.page_width = d.number("PageWidth").unwrap_or(p.page_width);
            p.page_height = d.number("PageHeight").unwrap_or(p.page_height);
            p.facing_pages = d.boolean("FacingPages") == Some(true);
            p.right_to_left = d.attr("PageBinding") == Some("RightToLeft");
            p.bleed = Edges {
                top: v("DocumentBleedTopOffset"),
                bottom: v("DocumentBleedBottomOffset"),
                inside: v("DocumentBleedInsideOrLeftOffset"),
                outside: v("DocumentBleedOutsideOrRightOffset"),
            };
            p.slug = Edges {
                top: v("SlugTopOffset"),
                bottom: v("SlugBottomOffset"),
                inside: v("SlugInsideOrLeftOffset"),
                outside: v("SlugRightOrOutsideOffset"),
            };
            p.intent = d.attr("Intent").filter(|s| !s.is_empty()).map(String::from);
            p.start_page_number = d.number("StartPageNumber").unwrap_or(1.0);
            p.column_direction = direction(d);
        }
        if let Some(g) = root.child("GridPreference") {
            let grid = &mut p.baseline_grid;
            grid.start = g.number("BaselineStart").unwrap_or(grid.start);
            grid.division = g.number("BaselineDivision").unwrap_or(grid.division);
            if let Some(value) = g.attr("BaselineGridRelativeOption") {
                grid.relative_to = value.into()
            }
            grid.shown = g.boolean("BaselineGridShown") == Some(true);
        }
        p.margins = root.child("MarginPreference").map(|m| Margins::read(Some(m)));
        let mut all = IndexMap::new();
        for el in root.into_elements() {
            all.entry(el.local().to_owned()).or_insert_with(|| Properties::from_owned(el, false));
        }
        p.all = Some(all);
        p
    }
}
